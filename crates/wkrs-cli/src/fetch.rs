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
use futures_util::stream::{self, StreamExt};
use reqwest::header::{COOKIE, HeaderMap, HeaderName, HeaderValue, LOCATION, USER_AGENT};
use reqwest::redirect::Policy;
use reqwest::{Client, StatusCode};
use tracing::warn;
use url::Url;

const MAX_REDIRECTS: usize = 10;
const CONCURRENT_IMAGE_FETCHES: usize = 8;
pub const DEFAULT_USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

/// Options controlling outbound HTTP/HTTPS requests when fetching URLs or remote assets.
#[derive(Debug, Clone)]
pub struct HttpClientOptions {
    pub headers: Vec<(String, String)>,
    pub cookies: Vec<String>,
    pub timeout_secs: u64,
    pub insecure: bool,
    pub user_agent: Option<String>,
}

impl Default for HttpClientOptions {
    fn default() -> Self {
        Self {
            headers: Vec::new(),
            cookies: Vec::new(),
            timeout_secs: 15,
            insecure: false,
            user_agent: None,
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
        let has_custom_ua = opts
            .headers
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case("user-agent"));
        let ua = opts
            .user_agent
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(DEFAULT_USER_AGENT);

        let mut builder = Client::builder()
            .redirect(Policy::none())
            .timeout(timeout)
            .danger_accept_invalid_certs(opts.insecure);
        if !has_custom_ua {
            builder = builder.user_agent(ua);
        }
        let client = builder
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

    /// Hydrates web articles cleanly:
    /// 1. Extracts clean print-ready HTML for WeChat (`mp.weixin.qq.com`) `#js_content` pages.
    /// 2. Inlines `<link rel="stylesheet">` as `<style>...</style>`.
    /// 3. Promotes lazy-loaded `<img data-src="..." / data-original="...">` to `src="..."`.
    /// 4. Concurrently pre-fetches remote/relative `<img src="...">` bytes (up to 8 in parallel).
    pub async fn hydrate_remote_assets(
        &self,
        html: &str,
        base_url: Option<&Url>,
        base_dir: Option<&Path>,
    ) -> HydratedHtml {
        let cleaned = if base_url.is_some_and(is_wechat_article_url) {
            extract_wechat_article(html).unwrap_or_else(|| html.to_string())
        } else {
            html.to_string()
        };
        let inlined_html = self.inline_stylesheets(&cleaned, base_url, base_dir).await;
        let promoted_html = promote_lazy_images(&inlined_html);
        let images = self.prefetch_images(&promoted_html, base_url).await;
        HydratedHtml {
            html: promoted_html,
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
                // Preserve any caller-specified User-Agent only on same-origin.
                req = req.headers(self.auth_headers.clone());
            } else if current.host_str().is_some_and(|h| h.ends_with(".qpic.cn")) {
                req = req.header(USER_AGENT, DEFAULT_USER_AGENT);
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
        let mut seen_keys: HashSet<String> = HashSet::new();
        let mut unique_urls: HashMap<String, Url> = HashMap::new();
        let mut key_to_url: Vec<(String, String)> = Vec::new();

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
            unique_urls.entry(cache_key.clone()).or_insert(target_url);
            key_to_url.push((key, cache_key));
        }

        let origin = base_url.cloned();
        let fetched_results: Vec<(String, Option<Arc<Vec<u8>>>)> =
            stream::iter(unique_urls.into_iter().map(|(cache_key, target_url)| {
                let fetcher = self.clone();
                let origin_ref = origin.clone();
                async move {
                    let res = match fetcher.fetch_bytes(&target_url, origin_ref.as_ref()).await {
                        Ok(bytes) => Some(Arc::new(bytes)),
                        Err(err) => {
                            warn!(url = %target_url, error = %err, "failed to fetch remote image");
                            None
                        }
                    };
                    (cache_key, res)
                }
            }))
            .buffer_unordered(CONCURRENT_IMAGE_FETCHES)
            .collect()
            .await;

        let url_cache: HashMap<String, Option<Arc<Vec<u8>>>> =
            fetched_results.into_iter().collect();

        let mut images: HashMap<String, Arc<Vec<u8>>> = HashMap::new();
        for (key, cache_key) in key_to_url {
            if let Some(Some(bytes)) = url_cache.get(&cache_key) {
                images.insert(key, Arc::clone(bytes));
            }
        }
        images
    }
}

fn is_wechat_article_url(url: &Url) -> bool {
    url.host_str()
        .is_some_and(|h| h.eq_ignore_ascii_case("mp.weixin.qq.com"))
}

/// Promotes lazy-load image attributes (`data-src` / `data-original`) onto `src` when `src`
/// is missing, empty, or a placeholder (`data:image/svg+xml` / `data:image/gif`).
pub fn promote_lazy_images(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    if !lower.contains("data-src=") && !lower.contains("data-original=") {
        return html.to_string();
    }

    let mut out = String::with_capacity(html.len() + 128);
    let mut cursor = 0;

    while let Some(rel_start) = lower[cursor..].find("<img") {
        let tag_start = cursor + rel_start;
        let after_name = tag_start + "<img".len();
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

        let current_src = extract_attr_value(tag, "src").unwrap_or_default();
        let src_lower = current_src.trim().to_ascii_lowercase();
        let is_placeholder = src_lower.is_empty()
            || src_lower.starts_with("data:image/svg+xml")
            || src_lower.starts_with("data:image/gif");

        let lazy = extract_attr_value(tag, "data-src")
            .or_else(|| extract_attr_value(tag, "data-original"))
            .map(|s| decode_html_entities(s.trim()))
            .filter(|s| !s.is_empty());

        if is_placeholder && let Some(real_src) = lazy {
            let escaped = real_src.replace('"', "&quot;");
            let updated = replace_or_insert_src_attr(tag, &escaped);
            out.push_str(&updated);
        } else {
            out.push_str(tag);
        }
        cursor = tag_end;
    }

    out.push_str(&html[cursor..]);
    out
}

fn replace_or_insert_src_attr(tag: &str, new_src: &str) -> String {
    let bytes = tag.as_bytes();
    let mut i = 0;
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
        let val_end = if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i >= bytes.len() {
                i
            } else if bytes[i] == b'"' || bytes[i] == b'\'' {
                let quote = bytes[i];
                i += 1;
                while i < bytes.len() && bytes[i] != quote {
                    i += 1;
                }
                if i < bytes.len() { i + 1 } else { i }
            } else {
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'>' {
                    i += 1;
                }
                i
            }
        } else {
            i
        };

        if name.eq_ignore_ascii_case("src") {
            let mut out = String::with_capacity(tag.len() + new_src.len());
            out.push_str(&tag[..name_start]);
            out.push_str(&format!(r#"src="{new_src}""#));
            out.push_str(&tag[val_end..]);
            return out;
        }
        i = val_end;
    }

    // No existing `src` attribute — insert right after `<img`.
    let insert_at = tag
        .find(|c: char| c.is_ascii_whitespace() || c == '>' || c == '/')
        .unwrap_or(4);
    let mut out = String::with_capacity(tag.len() + new_src.len() + 10);
    out.push_str(&tag[..insert_at]);
    out.push_str(&format!(r#" src="{new_src}""#));
    out.push_str(&tag[insert_at..]);
    out
}

/// Extracts a clean, print-ready article HTML document from a WeChat Official Account
/// (`mp.weixin.qq.com`) page containing `id="js_content"`.
pub fn extract_wechat_article(html: &str) -> Option<String> {
    let content_inner = extract_element_inner_by_id(html, "js_content")?;
    let title = extract_element_inner_by_id(html, "activity-name")
        .map(|s| strip_html_tags(s).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_default();
    let author = extract_element_inner_by_id(html, "js_name")
        .map(|s| strip_html_tags(s).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_default();
    let pub_time = extract_element_inner_by_id(html, "publish_time")
        .map(|s| strip_html_tags(s).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_default();

    let mut meta_parts = Vec::new();
    if !author.is_empty() {
        meta_parts.push(format!(r#"<span class="wx-author">{author}</span>"#));
    }
    if !pub_time.is_empty() {
        meta_parts.push(format!(r#"<span class="wx-time">{pub_time}</span>"#));
    }
    let meta_html = if meta_parts.is_empty() {
        String::new()
    } else {
        format!(r#"<div class="wx-meta">{}</div>"#, meta_parts.join(" · "))
    };
    let title_html = if title.is_empty() {
        String::new()
    } else {
        format!(r#"<h1 class="wx-title">{title}</h1>"#)
    };

    Some(format!(
        r#"<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="UTF-8" />
<title>{title}</title>
<style>
  * {{ box-sizing: border-box; }}
  body {{
    margin: 0;
    padding: 0;
    background: #ffffff;
    color: #222222;
    font-family: "PingFang SC", "Hiragino Sans GB", "Noto Sans CJK SC", "Microsoft YaHei", sans-serif;
    font-size: 14px;
    line-height: 1.7;
  }}
  .wx-article {{
    width: 100%;
    max-width: 680px;
    margin: 0 auto;
    padding: 4px 0;
  }}
  .wx-title {{
    margin: 0 0 10px 0;
    font-size: 21px;
    font-weight: 700;
    line-height: 1.4;
    color: #111111;
  }}
  .wx-meta {{
    margin: 0 0 18px 0;
    padding-bottom: 12px;
    border-bottom: 1px solid #e5e7eb;
    font-size: 12px;
    color: #6b7280;
  }}
  .wx-author {{
    color: #576b95;
    font-weight: 600;
  }}
  #js_content {{
    visibility: visible !important;
    opacity: 1 !important;
    word-wrap: break-word;
  }}
  #js_content img {{
    max-width: 100% !important;
    height: auto !important;
  }}
  #js_content p {{
    margin: 0 0 8px 0;
  }}
  #js_content section {{
    max-width: 100%;
  }}
  #js_content pre {{
    overflow: visible !important;
    white-space: pre-wrap !important;
    word-break: break-word !important;
  }}
  #js_content pre code {{
    display: block !important;
    white-space: pre-wrap !important;
    color: inherit !important;
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, "PingFang SC", "Hiragino Sans GB", "Noto Sans CJK SC", "Microsoft YaHei", monospace !important;
  }}
</style>
</head>
<body>
  <article class="wx-article">
    {title_html}
    {meta_html}
    <div id="js_content">{content_inner}</div>
  </article>
</body>
</html>"#
    ))
}

fn extract_element_inner_by_id<'a>(html: &'a str, target_id: &str) -> Option<&'a str> {
    let patterns = [
        format!(r#"id="{target_id}""#),
        format!(r#"id='{target_id}'"#),
    ];
    let pos = patterns.iter().find_map(|p| html.find(p.as_str()))?;
    let tag_start = html[..pos].rfind('<')?;
    let tag_end_rel = html[tag_start..].find('>')?;
    let inner_start = tag_start + tag_end_rel + 1;

    let name_slice = &html[tag_start + 1..];
    let name_len = name_slice
        .find(|c: char| c.is_ascii_whitespace() || c == '>' || c == '/')
        .unwrap_or(0);
    let tag_name = name_slice[..name_len].to_ascii_lowercase();
    if tag_name.is_empty() {
        return None;
    }

    let open_pat = format!("<{tag_name}");
    let close_pat = format!("</{tag_name}");
    let lower = html.to_ascii_lowercase();

    let mut depth = 1usize;
    let mut scan = inner_start;
    while scan < lower.len() && depth > 0 {
        let next_open = lower[scan..].find(&open_pat).map(|r| scan + r);
        let next_close = lower[scan..].find(&close_pat).map(|r| scan + r);
        match (next_open, next_close) {
            (Some(o), Some(c)) if o < c => {
                let after = o + open_pat.len();
                let is_tag = lower[after..]
                    .chars()
                    .next()
                    .is_some_and(|ch| ch.is_ascii_whitespace() || ch == '>' || ch == '/');
                if is_tag {
                    let gt = lower[o..].find('>').map(|r| o + r + 1)?;
                    if !lower[o..gt].trim_end().ends_with("/>") {
                        depth += 1;
                    }
                    scan = gt;
                } else {
                    scan = after;
                }
            }
            (_, Some(c)) => {
                depth -= 1;
                if depth == 0 {
                    return Some(&html[inner_start..c]);
                }
                scan = lower[c..]
                    .find('>')
                    .map(|r| c + r + 1)
                    .unwrap_or(lower.len());
            }
            _ => return None,
        }
    }
    None
}

fn strip_html_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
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
            user_agent: None,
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

    #[test]
    fn promotes_lazy_data_src_and_extracts_wechat_article() {
        let html = r#"<html><body>
            <div id="noise">ignored</div>
            <h1 id="activity-name">  测试公众号标题  </h1>
            <a id="js_name">星辰架构</a>
            <em id="publish_time">2026-12-27</em>
            <div id="js_content" style="visibility:hidden">
                <section><p>正文内容</p></section>
                <img src="data:image/svg+xml;utf8,%3Csvg%3E%3C/svg%3E" data-src="https://mmbiz.qpic.cn/a?x=1&amp;y=2" />
                <img data-original="https://example.com/b.webp" />
            </div>
        </body></html>"#;

        let extracted = extract_wechat_article(html).expect("should extract #js_content");
        assert!(extracted.contains("测试公众号标题"));
        assert!(extracted.contains("星辰架构"));
        assert!(extracted.contains("正文内容"));
        assert!(!extracted.contains("ignored"));

        let promoted = promote_lazy_images(&extracted);
        assert!(promoted.contains(r#"src="https://mmbiz.qpic.cn/a?x=1&y=2""#));
        assert!(promoted.contains(r#"src="https://example.com/b.webp""#));
    }
}
