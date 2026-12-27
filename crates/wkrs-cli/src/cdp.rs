//! Optional hybrid CDP (`--engine cdp`) pre-renderer for SPA frameworks (Vue/React) and
//! `<canvas>` charting libraries (ECharts, Chart.js).
//!
//! Connects to an external Chrome DevTools Protocol WebSocket (`--cdp-url`) or auto-launches
//! a temporary headless Chrome/Chromium process (killed cleanly on exit via `Drop`), waits
//! for dynamic DOM readiness (`--wait-for-selector` + `--wait-ms`), converts `<canvas>` nodes
//! into crisp PNG `<img>` elements, and returns `document.documentElement.outerHTML` so the
//! native `wkrs-core` pipeline still handles `--cover`, `--toc`, `--watermark`, `--stamp`,
//! and `--paging-seal`.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;
use tracing::{debug, info};

/// Options controlling optional `--engine cdp` JavaScript hydration.
#[derive(Debug, Clone)]
pub struct CdpOptions {
    pub cdp_url: Option<String>,
    pub wait_for_selector: Option<String>,
    pub wait_ms: u64,
    pub extra_headers: Vec<(String, String)>,
    pub timeout_secs: u64,
}

impl Default for CdpOptions {
    fn default() -> Self {
        Self {
            cdp_url: None,
            wait_for_selector: None,
            wait_ms: 500,
            extra_headers: Vec::new(),
            timeout_secs: 30,
        }
    }
}

/// Guard that terminates only the specific headless browser child spawned by this invocation
/// and removes its temporary profile directory on drop.
struct BrowserGuard {
    child: Option<Child>,
    temp_profile: Option<PathBuf>,
}

impl Drop for BrowserGuard {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(dir) = self.temp_profile.take() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// JS snippet executed after page load to freeze `<canvas>` drawings (ECharts/Chart.js)
/// into inline PNG `<img>` tags and serialize the hydrated DOM.
const HYDRATE_AND_EXTRACT_JS: &str = r#"(() => {
  const canvases = Array.from(document.querySelectorAll('canvas'));
  for (const c of canvases) {
    try {
      const rect = c.getBoundingClientRect();
      const dataUrl = c.toDataURL('image/png');
      const img = document.createElement('img');
      img.src = dataUrl;
      if (rect.width > 0) img.style.width = rect.width + 'px';
      if (rect.height > 0) img.style.height = rect.height + 'px';
      if (c.className) img.className = c.className;
      if (c.id) img.id = c.id;
      const inlineStyle = c.getAttribute('style');
      if (inlineStyle) img.setAttribute('style', inlineStyle + (rect.width > 0 ? ';width:' + rect.width + 'px' : '') + (rect.height > 0 ? ';height:' + rect.height + 'px' : ''));
      if (c.parentNode) c.parentNode.replaceChild(img, c);
    } catch (_) {}
  }
  return '<!DOCTYPE html>\n' + document.documentElement.outerHTML;
})()"#;

/// Hydrates either a remote `target_url` or raw `raw_html` via CDP and returns final HTML.
pub async fn render_via_cdp(
    target_url: Option<&str>,
    raw_html: Option<&str>,
    opts: &CdpOptions,
) -> Result<String> {
    if target_url.is_none() && raw_html.is_none() {
        bail!("CDP engine requires either a target URL or raw HTML input");
    }

    let timeout = Duration::from_secs(opts.timeout_secs.max(1));
    let mut _guard = BrowserGuard {
        child: None,
        temp_profile: None,
    };

    let ws_endpoint = if let Some(url) = opts
        .cdp_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        resolve_ws_endpoint(url).await?
    } else {
        let (child_guard, ws_url) = launch_local_browser(timeout).await?;
        _guard = child_guard;
        ws_url
    };

    debug!(ws = %ws_endpoint, "connecting to CDP WebSocket");
    let (mut ws, _) = tokio::time::timeout(timeout, connect_async(&ws_endpoint))
        .await
        .context("timed out connecting to CDP WebSocket")?
        .with_context(|| format!("failed to connect to CDP WebSocket at {ws_endpoint}"))?;

    let mut next_id: u64 = 1;

    // Determine whether we are talking to a browser-level endpoint (need Target.createTarget)
    // or directly to a page-level WebSocket endpoint.
    let session_id = if ws_endpoint.contains("/devtools/browser/") {
        let target_res = cdp_call(
            &mut ws,
            &mut next_id,
            None,
            "Target.createTarget",
            json!({ "url": "about:blank" }),
            timeout,
        )
        .await?;
        let target_id = target_res
            .get("targetId")
            .and_then(Value::as_str)
            .ok_or_else(|| anyhow!("CDP Target.createTarget missing targetId"))?
            .to_string();
        let attach_res = cdp_call(
            &mut ws,
            &mut next_id,
            None,
            "Target.attachToTarget",
            json!({ "targetId": target_id, "flatten": true }),
            timeout,
        )
        .await?;
        Some(
            attach_res
                .get("sessionId")
                .and_then(Value::as_str)
                .ok_or_else(|| anyhow!("CDP Target.attachToTarget missing sessionId"))?
                .to_string(),
        )
    } else {
        None
    };

    let sid = session_id.as_deref();
    cdp_call(
        &mut ws,
        &mut next_id,
        sid,
        "Page.enable",
        json!({}),
        timeout,
    )
    .await?;
    cdp_call(
        &mut ws,
        &mut next_id,
        sid,
        "Runtime.enable",
        json!({}),
        timeout,
    )
    .await?;
    cdp_call(
        &mut ws,
        &mut next_id,
        sid,
        "Network.enable",
        json!({}),
        timeout,
    )
    .await?;

    if !opts.extra_headers.is_empty() {
        let mut header_obj = serde_json::Map::new();
        for (k, v) in &opts.extra_headers {
            header_obj.insert(k.clone(), Value::String(v.clone()));
        }
        cdp_call(
            &mut ws,
            &mut next_id,
            sid,
            "Network.setExtraHTTPHeaders",
            json!({ "headers": header_obj }),
            timeout,
        )
        .await?;
    }

    if let Some(url) = target_url {
        cdp_call(
            &mut ws,
            &mut next_id,
            sid,
            "Page.navigate",
            json!({ "url": url }),
            timeout,
        )
        .await?;
    } else if let Some(html) = raw_html {
        let tree_res = cdp_call(
            &mut ws,
            &mut next_id,
            sid,
            "Page.getFrameTree",
            json!({}),
            timeout,
        )
        .await?;
        let frame_id = tree_res
            .pointer("/frameTree/frame/id")
            .and_then(Value::as_str)
            .ok_or_else(|| anyhow!("CDP Page.getFrameTree missing frame.id"))?;
        cdp_call(
            &mut ws,
            &mut next_id,
            sid,
            "Page.setDocumentContent",
            json!({ "frameId": frame_id, "html": html }),
            timeout,
        )
        .await?;
    }

    // Wait for document.readyState === 'complete'.
    let deadline = Instant::now() + timeout;
    loop {
        if Instant::now() >= deadline {
            break;
        }
        let state = eval_string(
            &mut ws,
            &mut next_id,
            sid,
            "document.readyState",
            Duration::from_secs(5),
        )
        .await
        .unwrap_or_default();
        if state == "complete" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(80)).await;
    }

    // Optional wait for dynamic SPA/chart selector.
    if let Some(selector) = opts
        .wait_for_selector
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let escaped = serde_json::to_string(selector)?;
        let check_js = format!("Boolean(document.querySelector({escaped})) ? '1' : '0'");
        loop {
            let found = eval_string(
                &mut ws,
                &mut next_id,
                sid,
                &check_js,
                Duration::from_secs(5),
            )
            .await
            .unwrap_or_default();
            if found == "1" {
                break;
            }
            if Instant::now() >= deadline {
                bail!("timed out waiting for selector {selector:?} via CDP");
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    if opts.wait_ms > 0 {
        tokio::time::sleep(Duration::from_millis(opts.wait_ms)).await;
    }

    let html = eval_string(&mut ws, &mut next_id, sid, HYDRATE_AND_EXTRACT_JS, timeout).await?;
    let _ = ws.close(None).await;
    Ok(html)
}

async fn resolve_ws_endpoint(url: &str) -> Result<String> {
    if url.starts_with("ws://") || url.starts_with("wss://") {
        return Ok(url.to_string());
    }
    if url.starts_with("http://") || url.starts_with("https://") {
        let base = url.trim_end_matches('/');
        let version_url = format!("{base}/json/version");
        let resp = reqwest::get(&version_url)
            .await
            .with_context(|| format!("failed to query CDP endpoint {version_url}"))?
            .text()
            .await?;
        let parsed: Value = serde_json::from_str(&resp)
            .with_context(|| format!("invalid JSON from CDP {version_url}"))?;
        if let Some(ws) = parsed.get("webSocketDebuggerUrl").and_then(Value::as_str) {
            return Ok(ws.to_string());
        }
        bail!("CDP {version_url} did not return webSocketDebuggerUrl");
    }
    bail!("invalid --cdp-url {url:?}: expected ws://, wss://, http://, or https://")
}

async fn launch_local_browser(timeout: Duration) -> Result<(BrowserGuard, String)> {
    let browser_bin = find_browser_binary().ok_or_else(|| {
        anyhow!(
            "no local Chrome/Chromium found for --engine cdp; install Chromium or pass --cdp-url <WS_URL>"
        )
    })?;
    info!(browser = %browser_bin.display(), "launching temporary headless browser for CDP hydration");

    let temp_profile = std::env::temp_dir().join(format!(
        "wkrs-cdp-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&temp_profile).with_context(|| {
        format!(
            "failed to create temp browser profile {}",
            temp_profile.display()
        )
    })?;

    let mut std_child = Command::new(&browser_bin)
        .arg("--headless=new")
        .arg("--disable-gpu")
        .arg("--no-first-run")
        .arg("--no-default-browser-check")
        .arg("--remote-debugging-port=0")
        .arg(format!("--user-data-dir={}", temp_profile.display()))
        .arg("about:blank")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .with_context(|| format!("failed to spawn browser {}", browser_bin.display()))?;

    let active_port_file = temp_profile.join("DevToolsActivePort");
    let wait_deadline = Instant::now() + timeout;
    let found_ws = loop {
        if let Ok(content) = std::fs::read_to_string(&active_port_file) {
            let mut it = content.lines();
            if let (Some(port), Some(path)) = (it.next(), it.next()) {
                break format!("ws://127.0.0.1:{}{}", port.trim(), path.trim());
            }
        }
        if Instant::now() >= wait_deadline {
            let _ = std_child.kill();
            let _ = std_child.wait();
            let _ = std::fs::remove_dir_all(&temp_profile);
            bail!("timed out waiting for headless browser DevToolsActivePort");
        }
        tokio::time::sleep(Duration::from_millis(80)).await;
    };

    Ok((
        BrowserGuard {
            child: Some(std_child),
            temp_profile: Some(temp_profile),
        },
        found_ws,
    ))
}

fn find_browser_binary() -> Option<PathBuf> {
    if let Ok(explicit) = std::env::var("CHROME_PATH") {
        let p = PathBuf::from(explicit);
        if p.exists() {
            return Some(p);
        }
    }

    const CANDIDATES: &[&str] = &[
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        "/Applications/Chromium.app/Contents/MacOS/Chromium",
        "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
        "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
        "/usr/bin/google-chrome",
        "/usr/bin/chromium",
        "/usr/bin/chromium-browser",
        "/snap/bin/chromium",
    ];
    for c in CANDIDATES {
        let p = Path::new(c);
        if p.exists() {
            return Some(p.to_path_buf());
        }
    }

    if let Ok(path_env) = std::env::var("PATH") {
        for name in ["google-chrome", "chromium", "chromium-browser", "chrome"] {
            for dir in std::env::split_paths(&path_env) {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }

    None
}

async fn cdp_call<S>(
    ws: &mut S,
    next_id: &mut u64,
    session_id: Option<&str>,
    method: &str,
    params: Value,
    timeout: Duration,
) -> Result<Value>
where
    S: SinkExt<Message>
        + StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>>
        + Unpin,
    S::Error: std::fmt::Display,
{
    let id = *next_id;
    *next_id += 1;

    let mut payload = json!({
        "id": id,
        "method": method,
        "params": params,
    });
    if let Some(sid) = session_id {
        payload["sessionId"] = Value::String(sid.to_string());
    }

    ws.send(Message::Text(payload.to_string().into()))
        .await
        .map_err(|err| anyhow!("failed to send CDP command {method}: {err}"))?;

    let deadline = Instant::now() + timeout;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            bail!("timed out waiting for CDP response to {method}");
        }
        let next = tokio::time::timeout(remaining, ws.next())
            .await
            .with_context(|| format!("timed out waiting for CDP {method}"))?;
        let Some(frame) = next else {
            bail!("CDP WebSocket closed while waiting for {method}");
        };
        let msg = frame.with_context(|| format!("CDP WebSocket read error during {method}"))?;
        let Message::Text(text) = msg else {
            continue;
        };
        let parsed: Value = serde_json::from_str(&text)
            .with_context(|| format!("invalid JSON from CDP during {method}"))?;
        if parsed.get("id").and_then(Value::as_u64) != Some(id) {
            continue;
        }
        if let Some(err) = parsed.get("error") {
            bail!("CDP error in {method}: {err}");
        }
        return Ok(parsed.get("result").cloned().unwrap_or(Value::Null));
    }
}

async fn eval_string<S>(
    ws: &mut S,
    next_id: &mut u64,
    session_id: Option<&str>,
    expression: &str,
    timeout: Duration,
) -> Result<String>
where
    S: SinkExt<Message>
        + StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>>
        + Unpin,
    S::Error: std::fmt::Display,
{
    let res = cdp_call(
        ws,
        next_id,
        session_id,
        "Runtime.evaluate",
        json!({
            "expression": expression,
            "returnByValue": true,
            "awaitPromise": true
        }),
        timeout,
    )
    .await?;
    Ok(res
        .pointer("/result/value")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cdp_options_defaults_are_sane() {
        let opts = CdpOptions::default();
        assert!(opts.cdp_url.is_none());
        assert_eq!(opts.wait_ms, 500);
        assert_eq!(opts.timeout_secs, 30);
    }
}
