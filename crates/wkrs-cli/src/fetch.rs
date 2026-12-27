//! Native HTTP/HTTPS document and remote asset fetcher for `wkrs-cli`.
//!
//! Keeps `wkrs-core` completely free of networking dependencies so the core engine
//! remains pure and WebAssembly-portable. Enforces strict **same-origin scoping**
//! for custom headers and cookies so credentials never leak to third-party domains
//! or across cross-origin HTTP redirects.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use reqwest::header::{COOKIE, HeaderMap, HeaderName, HeaderValue, LOCATION};
use reqwest::redirect::Policy;
use reqwest::{Client, StatusCode};
use tracing::warn;
use url::Url;

const MAX_REDIRECTS: usize = 10;

/// Options controlling outbound HTTP/HTTPS requests when fetching URLs or remote assets.
#[derive(Debug, Clone)]
pub struct HttpClientOptions {
    pub headers: Vec<(String, String)>,
    pub cookies: Vec<String>,
    pub timeout_secs: u64,
    pub insecure: bool,
}

impl Default for HttpClientOptions {
    fn default() -> Self {
        Self {
            headers: Vec::new(),
            cookies: Vec::new(),
            timeout_secs: 15,
            insecure: false,
        }
    }
}

impl HttpClientOptions {
    pub fn has_auth(&self) -> bool {
        !self.headers.is_empty() || !self.cookies.is_empty()
    }
}

/// Result of hydrating external stylesheets (`<link rel="stylesheet">`) and pre-fetching
/// remote images (`<img src="...">`) into memory for `wkrs-core`.
#[derive(Debug, Default)]
pub struct HydratedHtml {
    pub html: String,
    pub images: HashMap<String, Arc<Vec<u8>>>,
}

/// Parses a `KEY:VALUE` CLI header string (splitting on the first colon).
pub fn parse_header_kv(raw: &str) -> Result<(String, String)> {
    let Some((name, value)) = raw.split_once(':') else {
        bail!("invalid header {raw:?}: expected 'Name: Value' format");
    };
    let name = name.trim();
    let value = value.trim();
    if name.is_empty() {
        bail!("invalid header {raw:?}: header name must not be empty");
    }
    HeaderName::from_bytes(name.as_bytes())
        .with_context(|| format!("invalid HTTP header name {name:?}"))?;
    HeaderValue::from_str(value)
        .with_context(|| format!("invalid HTTP header value for {name}"))?;
    Ok((name.to_string(), value.to_string()))
}

/// Returns `true` if `s` starts with an `http://` or `https://` scheme (case-insensitive).
pub fn is_http_url(s: &str) -> bool {
    let trimmed = s.trim();
    let lower = trimmed.to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

/// Returns `true` if `a` and `b` share the exact same scheme, host, and effective port.
pub fn same_origin(a: &Url, b: &Url) -> bool {
    if !a.scheme().eq_ignore_ascii_case(b.scheme()) {
        return false;
    }
    let host_match = match (a.host_str(), b.host_str()) {
        (Some(ha), Some(hb)) => ha.eq_ignore_ascii_case(hb),
        _ => false,
    };
    host_match && a.port_or_known_default() == b.port_or_known_default()
}

/// Reusable async HTTP/HTTPS fetcher with strict same-origin credential isolation.
#[derive(Clone)]
pub struct HttpFetcher {
    client: Client,
    auth_headers: HeaderMap,
}

impl HttpFetcher {
    pub fn new(opts: &HttpClientOptions) -> Result<Self> {
        let timeout = Duration::from_secs(opts.timeout_secs.max(1));
        let client = Client::builder()
            .redirect(Policy::none())
            .timeout(timeout)
            .danger_accept_invalid_certs(opts.insecure)
            .build()
            .context("failed to initialize HTTP client")?;

        let mut auth_headers = HeaderMap::new();
        for (name, value) in &opts.headers {
            let hn = HeaderName::from_bytes(name.as_bytes())
                .with_context(|| format!("invalid HTTP header name {name:?}"))?;
            let hv = HeaderValue::from_str(value)
                .with_context(|| format!("invalid HTTP header value for {name}"))?;
            auth_headers.append(hn, hv);
        }
        if !opts.cookies.is_empty() {
            let joined = opts
                .cookies
                .iter()
                .map(|c| c.trim())
                .filter(|c| !c.is_empty())
                .collect::<Vec<_>>()
                .join("; ");
            if !joined.is_empty() {
                let hv = HeaderValue::from_str(&joined)
                    .context("invalid Cookie header value from --cookie")?;
                auth_headers.insert(COOKIE, hv);
            }
        }

        Ok(Self {
            client,
            auth_headers,
        })
    }

    /// Fetches a UTF-8 text resource (HTML/CSS), attaching custom headers/cookies only to the
    /// initial origin and same-origin redirects. Returns `(body, final_url)`.
    pub async fn fetch_text(&self, url_str: &str) -> Result<(String, Url)> {
        let start = Url::parse(url_str.trim())
            .with_context(|| format!("invalid URL: {}", url_str.trim()))?;
        let origin = start.clone();
        let resp = self.get_with_scoped_auth(start, Some(&origin)).await?;
        let final_url = resp.url().clone();
        let text = resp
            .text()
            .await
            .with_context(|| format!("failed to read text response from {final_url}"))?;
        Ok((text, final_url))
    }

    /// Fetches raw bytes (images, stylesheets, seals). Attaches custom headers/cookies **only**
    /// when `target` is same-origin with `page_origin`.
    pub async fn fetch_bytes(&self, target: &Url, page_origin: Option<&Url>) -> Result<Vec<u8>> {
        let resp = self
            .get_with_scoped_auth(target.clone(), page_origin)
            .await?;
        let bytes = resp
            .bytes()
            .await
            .with_context(|| format!("failed to read bytes from {target}"))?;
        Ok(bytes.to_vec())
    }

    /// Hydrates `<link rel="stylesheet">` (inlining as `<style>...</style>`) and pre-fetches
    /// remote/relative `<img src="...">` bytes into `HydratedHtml::images`.
    pub async fn hydrate_remote_assets(
        &self,
        html: &str,
        base_url: Option<&Url>,
        base_dir: Option<&Path>,
    ) -> HydratedHtml {
        let inlined_html = self.inline_stylesheets(html, base_url, base_dir).await;
        let images = self.prefetch_images(&inlined_html, base_url).await;
        HydratedHtml {
            html: inlined_html,
            images,
        }
    }

    async fn get_with_scoped_auth(
        &self,
        mut current: Url,
        page_origin: Option<&Url>,
    ) -> Result<reqwest::Response> {
        for _ in 0..=MAX_REDIRECTS {
            if current.scheme() != "http" && current.scheme() != "https" {
                bail!(
                    "unsupported URL scheme {:?} for {current}",
                    current.scheme()
                );
            }

            let mut req = self.client.get(current.clone());
            if let Some(origin) = page_origin
                && same_origin(&current, origin)
                && !self.auth_headers.is_empty()
            {
                req = req.headers(self.auth_headers.clone());
            }

            let resp = req
                .send()
                .await
                .with_context(|| format!("HTTP GET failed for {current}"))?;

            let status = resp.status();
            if is_redirect(status) {
                let Some(loc) = resp.headers().get(LOCATION).and_then(|v| v.to_str().ok()) else {
                    bail!("redirect response ({status}) missing Location header from {current}");
                };
                let next = current
                    .join(loc.trim())
                    .with_context(|| format!("invalid redirect Location {loc:?} from {current}"))?;
                current = next;
                continue;
            }

            if !status.is_success() {
                bail!("HTTP request to {current} returned status {status}");
            }
            return Ok(resp);
        }

        bail!("too many redirects (>{MAX_REDIRECTS}) while fetching {current}")
    }

    async fn inline_stylesheets(
        &self,
        html: &str,
        base_url: Option<&Url>,
        base_dir: Option<&Path>,
    ) -> String {
        let lower = html.to_ascii_lowercase();
        let mut out = String::with_capacity(html.len());
        let mut cursor = 0;

        while let Some(rel_start) = lower[cursor..].find("<link") {
            let tag_start = cursor + rel_start;
            let after_name = tag_start + "<link".len();
            if let Some(next_ch) = html[after_name..].chars().next()
                && !next_ch.is_ascii_whitespace()
                && next_ch != '>'
                && next_ch != '/'
            {
                out.push_str(&html[cursor..after_name]);
                cursor = after_name;
                continue;
            }
            let Some(rel_end) = html[tag_start..].find('>') else {
                break;
            };
            let tag_end = tag_start + rel_end + 1;
            let tag = &html[tag_start..tag_end];
            out.push_str(&html[cursor..tag_start]);

            let rel = extract_attr_value(tag, "rel").unwrap_or_default();
            let href = extract_attr_value(tag, "href").unwrap_or_default();
            let is_stylesheet = rel
                .split_whitespace()
                .any(|tok| tok.eq_ignore_ascii_case("stylesheet"));

            let inlined = if is_stylesheet && !href.is_empty() {
                let decoded_href = decode_html_entities(&href);
                if is_http_url(&decoded_href) {
                    match Url::parse(&decoded_href) {
                        Ok(url) => self.fetch_css_text(&url, base_url).await,
                        Err(err) => {
                            warn!(href = %decoded_href, error = %err, "invalid stylesheet URL");
                            None
                        }
                    }
                } else if let Some(base) = base_url {
                    match base.join(&decoded_href) {
                        Ok(url) => self.fetch_css_text(&url, Some(base)).await,
                        Err(err) => {
                            warn!(href = %decoded_href, error = %err, "failed to resolve stylesheet URL");
                            None
                        }
                    }
                } else if let Some(dir) = base_dir {
                    let css_path = Path::new(&decoded_href);
                    let resolved = if css_path.is_absolute() {
                        css_path.to_path_buf()
                    } else {
                        dir.join(css_path)
                    };
                    std::fs::read_to_string(&resolved).ok()
                } else {
                    None
                }
            } else {
                None
            };

            if let Some(css) = inlined {
                out.push_str("<style>\n");
                out.push_str(&css);
                out.push_str("\n</style>");
            } else {
                out.push_str(tag);
            }
            cursor = tag_end;
        }

        out.push_str(&html[cursor..]);
        out
    }

    async fn fetch_css_text(&self, url: &Url, page_origin: Option<&Url>) -> Option<String> {
        match self.fetch_bytes(url, page_origin).await {
            Ok(bytes) => Some(String::from_utf8_lossy(&bytes).into_owned()),
            Err(err) => {
                warn!(url = %url, error = %err, "failed to fetch remote stylesheet; keeping <link>");
                None
            }
        }
    }

    async fn prefetch_images(
        &self,
        html: &str,
        base_url: Option<&Url>,
    ) -> HashMap<String, Arc<Vec<u8>>> {
        let lower = html.to_ascii_lowercase();
        let mut cursor = 0;
        let mut images: HashMap<String, Arc<Vec<u8>>> = HashMap::new();
        let mut url_cache: HashMap<String, Option<Arc<Vec<u8>>>> = HashMap::new();
        let mut seen_keys: HashSet<String> = HashSet::new();

        while let Some(rel_start) = lower[cursor..].find("<img") {
            let tag_start = cursor + rel_start;
            let after_name = tag_start + "<img".len();
            if let Some(next_ch) = html[after_name..].chars().next()
                && !next_ch.is_ascii_whitespace()
                && next_ch != '>'
                && next_ch != '/'
            {
                cursor = after_name;
                continue;
            }
            let Some(rel_end) = html[tag_start..].find('>') else {
                break;
            };
            let tag_end = tag_start + rel_end + 1;
            let tag = &html[tag_start..tag_end];
            cursor = tag_end;

            let Some(raw_src) = extract_attr_value(tag, "src") else {
                continue;
            };
            let key = decode_html_entities(raw_src.trim());
            if key.is_empty() || key.to_ascii_lowercase().starts_with("data:") {
                continue;
            }
            if !seen_keys.insert(key.clone()) {
                continue;
            }

            let resolved_url = if is_http_url(&key) {
                Url::parse(&key).ok()
            } else if let Some(base) = base_url {
                base.join(&key).ok()
            } else {
                None
            };

            let Some(target_url) = resolved_url else {
                continue;
            };
            let cache_key = target_url.to_string();
            let fetched = if let Some(cached) = url_cache.get(&cache_key) {
                cached.clone()
            } else {
                let res = match self.fetch_bytes(&target_url, base_url).await {
                    Ok(bytes) => Some(Arc::new(bytes)),
                    Err(err) => {
                        warn!(url = %target_url, error = %err, "failed to fetch remote image");
                        None
                    }
                };
                url_cache.insert(cache_key, res.clone());
                res
            };

            if let Some(bytes) = fetched {
                images.insert(key, bytes);
            }
        }

        images
    }
}

fn is_redirect(status: StatusCode) -> bool {
    matches!(
        status,
        StatusCode::MOVED_PERMANENTLY
            | StatusCode::FOUND
            | StatusCode::SEE_OTHER
            | StatusCode::TEMPORARY_REDIRECT
            | StatusCode::PERMANENT_REDIRECT
    )
}

/// Extracts an HTML attribute value from a start tag string (supports `"..."`, `'...'`, or unquoted).
fn extract_attr_value(tag: &str, attr_name: &str) -> Option<String> {
    let bytes = tag.as_bytes();
    let mut i = 0;

    // Skip leading `<tagname`.
    if bytes.first() == Some(&b'<') {
        i += 1;
        while i < bytes.len()
            && !bytes[i].is_ascii_whitespace()
            && bytes[i] != b'>'
            && bytes[i] != b'/'
        {
            i += 1;
        }
    }

    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'/') {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] == b'>' {
            break;
        }
        let name_start = i;
        while i < bytes.len()
            && !bytes[i].is_ascii_whitespace()
            && bytes[i] != b'='
            && bytes[i] != b'>'
            && bytes[i] != b'/'
        {
            i += 1;
        }
        let name = &tag[name_start..i];
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }

        let value = if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i >= bytes.len() {
                ""
            } else if bytes[i] == b'"' || bytes[i] == b'\'' {
                let quote = bytes[i];
                i += 1;
                let v_start = i;
                while i < bytes.len() && bytes[i] != quote {
                    i += 1;
                }
                let v = &tag[v_start..i];
                if i < bytes.len() {
                    i += 1;
                }
                v
            } else {
                let v_start = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'>' {
                    i += 1;
                }
                &tag[v_start..i]
            }
        } else {
            ""
        };

        if name.eq_ignore_ascii_case(attr_name) {
            return Some(value.to_string());
        }
    }

    None
}

fn decode_html_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use axum::Router;
    use axum::http::{HeaderMap, StatusCode, header};
    use axum::response::IntoResponse;
    use axum::routing::get;
    use tokio::net::TcpListener;

    use super::*;

    const TINY_PNG: &[u8] = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0xDA, 0x63, 0x64,
        0xF8, 0xCF, 0x50, 0x0F, 0x00, 0x03, 0x86, 0x01, 0x80, 0x5A, 0x34, 0x7D, 0x6B, 0x00, 0x00,
        0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];

    #[test]
    fn same_origin_checks_scheme_host_and_port() {
        let a = Url::parse("https://example.com/app/report").unwrap();
        let b = Url::parse("https://EXAMPLE.COM:443/assets/logo.png").unwrap();
        let c = Url::parse("http://example.com/assets/logo.png").unwrap();
        let d = Url::parse("https://cdn.example.com/assets/logo.png").unwrap();
        let e = Url::parse("https://example.com:8443/assets/logo.png").unwrap();
        assert!(same_origin(&a, &b));
        assert!(!same_origin(&a, &c));
        assert!(!same_origin(&a, &d));
        assert!(!same_origin(&a, &e));
    }

    #[test]
    fn parse_header_kv_handles_colons_in_value() {
        let (k, v) = parse_header_kv("X-Custom: foo:bar:baz").unwrap();
        assert_eq!(k, "X-Custom");
        assert_eq!(v, "foo:bar:baz");
        assert!(parse_header_kv("MalformedHeader").is_err());
    }

    #[tokio::test]
    async fn hydrates_same_origin_assets_and_isolates_cross_origin_auth_headers() {
        let cross_auth_seen = Arc::new(Mutex::new(Vec::<Option<String>>::new()));
        let cross_auth_clone = cross_auth_seen.clone();

        // Cross-origin asset server (different port = different origin).
        let cross_app = Router::new().route(
            "/cdn.png",
            get(move |headers: HeaderMap| {
                let seen = cross_auth_clone.clone();
                async move {
                    let auth = headers
                        .get(header::AUTHORIZATION)
                        .and_then(|v| v.to_str().ok())
                        .map(str::to_string);
                    let cookie = headers
                        .get(header::COOKIE)
                        .and_then(|v| v.to_str().ok())
                        .map(str::to_string);
                    seen.lock().unwrap().push(auth);
                    seen.lock().unwrap().push(cookie);
                    (
                        StatusCode::OK,
                        [(header::CONTENT_TYPE, "image/png")],
                        TINY_PNG.to_vec(),
                    )
                }
            }),
        );
        let cross_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let cross_addr = cross_listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(cross_listener, cross_app).await.unwrap();
        });

        // Primary report server requiring Authorization header.
        let primary_app = Router::new()
            .route(
                "/report",
                get(move |headers: HeaderMap| async move {
                    let ok = headers
                        .get(header::AUTHORIZATION)
                        .and_then(|v| v.to_str().ok())
                        == Some("Bearer secret")
                        && headers
                            .get(header::COOKIE)
                            .and_then(|v| v.to_str().ok())
                            .is_some_and(|c| c.contains("sid=abc"));
                    if !ok {
                        return (StatusCode::UNAUTHORIZED, "missing auth").into_response();
                    }
                    let html = format!(
                        r#"<!DOCTYPE html><html><head>
                        <link rel="stylesheet" href="/assets/style.css" />
                        </head><body>
                        <h1>Auth Report</h1>
                        <img src="/assets/logo.png" />
                        <img src="http://{cross_addr}/cdn.png" />
                        </body></html>"#
                    );
                    (
                        StatusCode::OK,
                        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
                        html,
                    )
                        .into_response()
                }),
            )
            .route(
                "/assets/style.css",
                get(|headers: HeaderMap| async move {
                    let ok = headers
                        .get(header::AUTHORIZATION)
                        .and_then(|v| v.to_str().ok())
                        == Some("Bearer secret");
                    if !ok {
                        return (StatusCode::UNAUTHORIZED, "missing auth").into_response();
                    }
                    (
                        StatusCode::OK,
                        [(header::CONTENT_TYPE, "text/css")],
                        "h1 { color: #1d4ed8; }",
                    )
                        .into_response()
                }),
            )
            .route(
                "/assets/logo.png",
                get(|headers: HeaderMap| async move {
                    let ok = headers
                        .get(header::AUTHORIZATION)
                        .and_then(|v| v.to_str().ok())
                        == Some("Bearer secret");
                    if !ok {
                        return (StatusCode::UNAUTHORIZED, "missing auth").into_response();
                    }
                    (
                        StatusCode::OK,
                        [(header::CONTENT_TYPE, "image/png")],
                        TINY_PNG.to_vec(),
                    )
                        .into_response()
                }),
            );

        let primary_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let primary_addr = primary_listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(primary_listener, primary_app).await.unwrap();
        });

        let fetcher = HttpFetcher::new(&HttpClientOptions {
            headers: vec![("Authorization".into(), "Bearer secret".into())],
            cookies: vec!["sid=abc".into()],
            timeout_secs: 5,
            insecure: false,
        })
        .unwrap();

        let (html, final_url) = fetcher
            .fetch_text(&format!("http://{primary_addr}/report"))
            .await
            .unwrap();
        let hydrated = fetcher
            .hydrate_remote_assets(&html, Some(&final_url), None)
            .await;

        assert!(hydrated.html.contains("h1 { color: #1d4ed8; }"));
        assert!(!hydrated.html.contains("<link"));
        assert_eq!(
            hydrated
                .images
                .get("/assets/logo.png")
                .map(|b| b.as_slice()),
            Some(TINY_PNG)
        );
        let cross_key = format!("http://{cross_addr}/cdn.png");
        assert_eq!(
            hydrated.images.get(&cross_key).map(|b| b.as_slice()),
            Some(TINY_PNG)
        );

        // Verify cross-origin server NEVER received Authorization or Cookie headers.
        let seen = cross_auth_seen.lock().unwrap();
        assert_eq!(seen.len(), 2);
        assert!(
            seen.iter().all(Option::is_none),
            "auth/cookie headers leaked to cross-origin server: {seen:?}"
        );
    }
}
