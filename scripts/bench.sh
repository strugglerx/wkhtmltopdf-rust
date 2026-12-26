#!/usr/bin/env bash
set -euo pipefail

BIN="${BIN:-./target/release/wkrs}"
TRIALS="${TRIALS:-3}"
HTTP_PORT="${HTTP_PORT:-18089}"
HTTP_REQS="${HTTP_REQS:-10}"

if [[ ! -x "$BIN" ]]; then
  echo "Release binary not found at $BIN. Run 'make release' first." >&2
  exit 1
fi

TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/wkrs-bench.XXXXXX")"
SERVER_PID=""
cleanup() {
  if [[ -n "$SERVER_PID" ]] && kill -0 "$SERVER_PID" 2>/dev/null; then
    kill "$SERVER_PID" 2>/dev/null || true
    wait "$SERVER_PID" 2>/dev/null || true
  fi
  rm -rf "$TMP_DIR"
}
trap cleanup EXIT

echo "=== wkrs Benchmark Suite ==="
echo "Binary:  $BIN ($(ls -lh "$BIN" | awk '{print $5}'))"
echo "Host:    $(uname -srm)"
if command -v sysctl >/dev/null 2>&1; then
  echo "CPU:     $(sysctl -n machdep.cpu.brand_string 2>/dev/null || echo 'unknown')"
fi
if command -v sw_vers >/dev/null 2>&1; then
  echo "OS:      macOS $(sw_vers -productVersion)"
fi
echo "Rust:    $(rustc --version 2>/dev/null || echo 'unknown')"
echo "Trials:  $TRIALS per CLI case (median reported)"
echo ""

python3 - "$BIN" "$TRIALS" "$HTTP_PORT" "$HTTP_REQS" "$TMP_DIR" <<'PY'
import json
import os
import re
import statistics
import subprocess
import sys
import time
import urllib.request

bin_path, trials_s, port_s, http_reqs_s, tmp_dir = sys.argv[1:6]
trials = int(trials_s)
port = int(port_s)
http_reqs = int(http_reqs_s)
is_macos = sys.platform == "darwin"

cases = [
    (
        "A",
        "demo.html (6p: cover+TOC+3 body+back)",
        [
            "--cover", "examples/cover.html",
            "--back-cover", "examples/back_cover.html",
            "--toc",
            "--header-html", "examples/header.html",
            "--footer-html", "examples/footer.html",
            "--margin-top", "22",
            "--margin-bottom", "20",
            "examples/demo.html",
            os.path.join(tmp_dir, "demo.pdf"),
        ],
    ),
    (
        "B",
        "report_images.html (2p: PNG+B64 JPEG+Grid)",
        [
            "--margin-top", "18",
            "--margin-bottom", "18",
            "--header-left", "wkrs 图文与 Grid 报告",
            "--header-right", "{{section}}",
            "--header-line",
            "--footer-left", "wkrs Image Suite",
            "--footer-right", "第 {{page}} 页 / 共 {{total_pages}} 页",
            "--footer-line",
            "examples/report_images.html",
            os.path.join(tmp_dir, "report_images.pdf"),
        ],
    ),
    (
        "C",
        "report_financial_landscape.html (5p A4-L)",
        [
            "--orientation", "landscape",
            "--margin-top", "20",
            "--margin-bottom", "18",
            "--header-left", "2026 年度财务预算与审计明细",
            "--header-right", "Landscape A4",
            "--header-line",
            "--footer-left", "财务合规审计部 · 机密",
            "--footer-right", "第 {{page}} 页 / 共 {{total_pages}} 页",
            "--footer-line",
            "examples/report_financial_landscape.html",
            os.path.join(tmp_dir, "report_financial_landscape.pdf"),
        ],
    ),
    (
        "D",
        "report_stress.html (32p: 294 rows+14 imgs)",
        [
            "--cover", "examples/cover.html",
            "--back-cover", "examples/back_cover.html",
            "--toc",
            "--header-html", "examples/header.html",
            "--footer-html", "examples/footer.html",
            "--margin-top", "22",
            "--margin-bottom", "20",
            "examples/report_stress.html",
            os.path.join(tmp_dir, "report_stress.pdf"),
        ],
    ),
]

def run_timed(cmd):
    time_cmd = ["/usr/bin/time", "-l", *cmd] if is_macos else ["/usr/bin/time", "-v", *cmd]
    t0 = time.perf_counter()
    proc = subprocess.run(time_cmd, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True, check=True)
    wall_ms = (time.perf_counter() - t0) * 1000.0
    if is_macos:
        m = re.search(r"(\d+)\s+maximum resident set size", proc.stderr)
        rss_mb = int(m.group(1)) / (1024 * 1024) if m else 0.0
    else:
        m = re.search(r"Maximum resident set size \(kbytes\):\s*(\d+)", proc.stderr)
        rss_mb = int(m.group(1)) / 1024.0 if m else 0.0
    return wall_ms, rss_mb

print(f"{'Case':<5} {'Scenario':<44} {'PDF KB':>8} {'Med ms':>9} {'Peak RSS':>10}")
print("-" * 80)

for key, label, args in cases:
    out_pdf = args[-1]
    times, rsses = [], []
    for _ in range(trials):
        w, r = run_timed([bin_path, *args])
        times.append(w)
        rsses.append(r)
    pdf_kb = os.path.getsize(out_pdf) / 1024.0
    print(f"{key:<5} {label:<44} {pdf_kb:>8.1f} {statistics.median(times):>9.1f} {statistics.median(rsses):>8.1f} MB")

# Case E: Warm HTTP --serve mode
srv = subprocess.Popen(
    [bin_path, "--serve", "--host", "127.0.0.1", "--port", str(port)],
    stdout=subprocess.DEVNULL,
    stderr=subprocess.DEVNULL,
)
try:
    health_url = f"http://127.0.0.1:{port}/health"
    for _ in range(50):
        try:
            with urllib.request.urlopen(health_url, timeout=1) as resp:
                if resp.status == 200:
                    break
        except Exception:
            time.sleep(0.05)

    payload = json.dumps({
        "html": open("examples/demo.html", encoding="utf-8").read(),
        "cover_html": open("examples/cover.html", encoding="utf-8").read(),
        "back_cover_html": open("examples/back_cover.html", encoding="utf-8").read(),
        "toc": True,
        "header_html": open("examples/header.html", encoding="utf-8").read(),
        "footer_html": open("examples/footer.html", encoding="utf-8").read(),
        "margin_top": 22,
        "margin_bottom": 20,
    }).encode("utf-8")

    render_url = f"http://127.0.0.1:{port}/render"
    def post_once():
        req = urllib.request.Request(
            render_url,
            data=payload,
            headers={"Content-Type": "application/json"},
            method="POST",
        )
        t0 = time.perf_counter()
        with urllib.request.urlopen(req, timeout=30) as resp:
            data = resp.read()
            assert resp.status == 200 and data.startswith(b"%PDF-")
        return (time.perf_counter() - t0) * 1000.0, len(data)

    # Warmup
    post_once()
    latencies = []
    size_bytes = 0
    for _ in range(http_reqs):
        ms, sz = post_once()
        latencies.append(ms)
        size_bytes = sz

    latencies.sort()
    avg_ms = statistics.mean(latencies)
    med_ms = statistics.median(latencies)
    p95_idx = min(len(latencies) - 1, max(0, int(round(0.95 * (len(latencies) - 1)))))
    p95_ms = latencies[p95_idx]

    ps = subprocess.run(["ps", "-o", "rss=", "-p", str(srv.pid)], capture_output=True, text=True)
    srv_rss_mb = int(ps.stdout.strip()) / 1024.0 if ps.stdout.strip().isdigit() else 0.0

    print(f"{'E':<5} {'HTTP --serve (6p demo, warm avg/med/p95)':<44} {size_bytes/1024.0:>8.1f} {avg_ms:>9.1f} {srv_rss_mb:>8.1f} MB")
    print(f"      -> min={latencies[0]:.1f} ms, med={med_ms:.1f} ms, p95={p95_ms:.1f} ms over {http_reqs} reqs")
finally:
    srv.terminate()
    try:
        srv.wait(timeout=5)
    except subprocess.TimeoutExpired:
        srv.kill()
        srv.wait()
PY
