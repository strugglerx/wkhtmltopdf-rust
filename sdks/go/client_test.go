package wkrs

import (
	"bytes"
	"context"
	"encoding/base64"
	"encoding/json"
	"errors"
	"io"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"
	"time"
)

func TestHTTPClientHealth(t *testing.T) {
	var gotAuth string
	var gotCustom string
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodGet || r.URL.Path != "/health" {
			t.Errorf("unexpected request: %s %s", r.Method, r.URL.Path)
			w.WriteHeader(http.StatusNotFound)
			return
		}
		gotAuth = r.Header.Get("Authorization")
		gotCustom = r.Header.Get("X-Trace-Id")
		w.WriteHeader(http.StatusOK)
		_, _ = w.Write([]byte("ok"))
	}))
	defer srv.Close()

	client := NewHTTPClient(
		srv.URL+"/",
		WithBearerToken("secret-token"),
		WithHeader("X-Trace-Id", "abc-123"),
	)
	if err := client.Health(context.Background()); err != nil {
		t.Fatalf("Health returned unexpected error: %v", err)
	}
	if gotAuth != "Bearer secret-token" {
		t.Errorf("Authorization header = %q, want %q", gotAuth, "Bearer secret-token")
	}
	if gotCustom != "abc-123" {
		t.Errorf("X-Trace-Id header = %q, want %q", gotCustom, "abc-123")
	}
}

func TestHTTPClientRenderPDF(t *testing.T) {
	wantPDF := []byte("%PDF-1.7\nfake")
	var gotContentType string
	var gotBody map[string]any

	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodPost || r.URL.Path != "/render" {
			t.Errorf("unexpected request: %s %s", r.Method, r.URL.Path)
			w.WriteHeader(http.StatusNotFound)
			return
		}
		gotContentType = r.Header.Get("Content-Type")
		raw, _ := io.ReadAll(r.Body)
		if err := json.Unmarshal(raw, &gotBody); err != nil {
			t.Errorf("invalid JSON body: %v", err)
		}
		w.Header().Set("Content-Type", "application/pdf")
		_, _ = w.Write(wantPDF)
	}))
	defer srv.Close()

	client := NewHTTPClient(srv.URL)
	opts := RenderOptions{
		HTML:                "<h1>合同报告</h1>",
		PageSize:            PageSizeA4,
		Orientation:         OrientationLandscape,
		MarginTop:           Float32(0),
		MarginRight:         Float32(12),
		MarginBottom:        Float32(15),
		MarginLeft:          Float32(12),
		CoverHTML:           "<div>Cover</div>",
		BackCoverHTML:       "<div>Back</div>",
		TOC:                 true,
		TOCTitle:            "目录",
		TOCDepth:            2,
		TOCCSS:              "h1 { color: #111; }",
		TOCHTML:             "<div>{{toc_items}}</div>",
		HeaderHTML:          "<header>H</header>",
		FooterHTML:          "<footer>F</footer>",
		HeaderLeft:          "Left",
		HeaderCenter:        "Center",
		HeaderRight:         "Right",
		HeaderLine:          true,
		HeaderSpacing:       Float32(6),
		FooterLeft:          "FL",
		FooterCenter:        "FC",
		FooterRight:         "FR",
		FooterLine:          true,
		FooterSpacing:       Float32(5),
		PageOffset:          2,
		NoHeaderOnFirstPage: true,
		NoFooterOnFirstPage: true,
		Watermark:           "CONFIDENTIAL",
		WatermarkOpacity:    Float32(0.15),
		WatermarkAngle:      Float32(-30),
		WatermarkSize:       Float32(32),
		StampBase64:         "data:image/png;base64,iVBORw0KGgo=",
		StampPages:          "last",
		StampWidth:          Float32(42),
		StampRight:          Float32(20),
		StampBottom:         Float32(20),
		StampOpacity:        Float32(0.9),
		StampAngle:          Float32(-6),
		PagingSealBase64:    "iVBORw0KGgo=",
		PagingSealWidth:     Float32(40),
		PagingSealY:         Float32(0.5),
		PagingSealOpacity:   Float32(0.85),
	}

	got, err := client.RenderPDF(context.Background(), opts)
	if err != nil {
		t.Fatalf("RenderPDF failed: %v", err)
	}
	if !bytes.Equal(got, wantPDF) {
		t.Fatalf("PDF bytes = %q, want %q", got, wantPDF)
	}
	if gotContentType != "application/json" {
		t.Errorf("Content-Type = %q, want application/json", gotContentType)
	}

	// Verify exact JSON keys expected by crates/wkrs-cli/src/server.rs.
	requiredKeys := []string{
		"html", "page_size", "orientation",
		"margin_top", "margin_right", "margin_bottom", "margin_left",
		"cover_html", "back_cover_html",
		"toc", "toc_title", "toc_depth", "toc_css", "toc_html",
		"header_html", "footer_html",
		"header_left", "header_center", "header_right", "header_line", "header_spacing",
		"footer_left", "footer_center", "footer_right", "footer_line", "footer_spacing",
		"page_offset", "no_header_on_first_page", "no_footer_on_first_page",
		"watermark", "watermark_opacity", "watermark_angle", "watermark_size",
		"stamp_base64", "stamp_pages", "stamp_width", "stamp_right", "stamp_bottom", "stamp_opacity", "stamp_angle",
		"paging_seal_base64", "paging_seal_width", "paging_seal_y", "paging_seal_opacity",
	}
	for _, k := range requiredKeys {
		if _, ok := gotBody[k]; !ok {
			t.Errorf("missing expected JSON key %q in /render request payload", k)
		}
	}
	if gotBody["margin_top"] != float64(0) {
		t.Errorf("margin_top = %v, want 0 (explicit zero pointer must be serialized)", gotBody["margin_top"])
	}
	if gotBody["page_size"] != "A4" {
		t.Errorf("page_size = %v, want A4", gotBody["page_size"])
	}
	if gotBody["orientation"] != "landscape" {
		t.Errorf("orientation = %v, want landscape", gotBody["orientation"])
	}
}

func TestHTTPClientRenderImage(t *testing.T) {
	wantPNG := []byte{0x89, 'P', 'N', 'G', '\r', '\n', 0x1a, '\n'}
	var gotBody map[string]any

	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodPost || r.URL.Path != "/render-image" {
			t.Errorf("unexpected request: %s %s", r.Method, r.URL.Path)
			w.WriteHeader(http.StatusNotFound)
			return
		}
		raw, _ := io.ReadAll(r.Body)
		if err := json.Unmarshal(raw, &gotBody); err != nil {
			t.Errorf("invalid JSON body: %v", err)
		}
		w.Header().Set("Content-Type", "image/jpeg")
		_, _ = w.Write(wantPNG)
	}))
	defer srv.Close()

	client := NewHTTPClient(srv.URL)
	got, err := client.RenderImage(context.Background(), ImageOptions{
		HTML:         "<h1>Snapshot</h1>",
		Format:       "jpg",
		DPI:          Float32(144),
		Quality:      Uint8(90),
		LongImage:    true,
		Page:         Int(1),
		PageSize:     PageSizeLetter,
		Orientation:  OrientationPortrait,
		MarginTop:    Float32(10),
		MarginRight:  Float32(10),
		MarginBottom: Float32(10),
		MarginLeft:   Float32(10),
	})
	if err != nil {
		t.Fatalf("RenderImage failed: %v", err)
	}
	if !bytes.Equal(got, wantPNG) {
		t.Fatalf("image bytes mismatch")
	}
	if gotBody["format"] != "jpeg" {
		t.Errorf("format = %v, want jpeg", gotBody["format"])
	}
	if gotBody["dpi"] != float64(144) {
		t.Errorf("dpi = %v, want 144", gotBody["dpi"])
	}
	if gotBody["quality"] != float64(90) {
		t.Errorf("quality = %v, want 90", gotBody["quality"])
	}
	if gotBody["long_image"] != true {
		t.Errorf("long_image = %v, want true", gotBody["long_image"])
	}
	if gotBody["page"] != float64(1) {
		t.Errorf("page = %v, want 1", gotBody["page"])
	}
	if gotBody["page_size"] != "Letter" {
		t.Errorf("page_size = %v, want Letter", gotBody["page_size"])
	}
}

func TestHTTPClientAPIErrorAndValidation(t *testing.T) {
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.WriteHeader(http.StatusBadRequest)
		_, _ = w.Write([]byte("invalid JSON payload"))
	}))
	defer srv.Close()

	client := NewHTTPClient(srv.URL)
	_, err := client.RenderPDF(context.Background(), RenderOptions{HTML: "<p>hi</p>"})
	var apiErr *APIError
	if !errors.As(err, &apiErr) {
		t.Fatalf("expected *APIError, got %T (%v)", err, err)
	}
	if apiErr.StatusCode != http.StatusBadRequest {
		t.Errorf("StatusCode = %d, want 400", apiErr.StatusCode)
	}
	if !strings.Contains(apiErr.Error(), "invalid JSON payload") {
		t.Errorf("error string %q missing body context", apiErr.Error())
	}

	if _, err := client.RenderPDF(context.Background(), RenderOptions{}); err == nil {
		t.Error("expected validation error for empty HTML")
	}
	if _, err := client.RenderPDF(context.Background(), RenderOptions{HTML: "<p>x</p>", TOCDepth: 5}); err == nil {
		t.Error("expected validation error for toc_depth out of range")
	}
	if _, err := client.RenderImage(context.Background(), ImageOptions{HTML: "<p>x</p>", Format: "webp"}); err == nil {
		t.Error("expected validation error for unsupported image format")
	}
	if _, err := client.RenderImage(context.Background(), ImageOptions{HTML: "<p>x</p>", Quality: Uint8(101)}); err == nil {
		t.Error("expected validation error for quality > 100")
	}
	if _, err := client.RenderImage(context.Background(), ImageOptions{HTML: "<p>x</p>", Page: Int(0)}); err == nil {
		t.Error("expected validation error for page < 1")
	}
}

func TestHTTPClientContextTimeout(t *testing.T) {
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		select {
		case <-time.After(500 * time.Millisecond):
			w.WriteHeader(http.StatusOK)
		case <-r.Context().Done():
		}
	}))
	defer srv.Close()

	client := NewHTTPClient(srv.URL, WithTimeout(50*time.Millisecond))
	ctx, cancel := context.WithTimeout(context.Background(), 30*time.Millisecond)
	defer cancel()

	_, err := client.RenderPDF(ctx, RenderOptions{HTML: "<p>slow</p>"})
	if err == nil {
		t.Fatal("expected timeout error, got nil")
	}
	if !errors.Is(err, context.DeadlineExceeded) {
		t.Errorf("expected context.DeadlineExceeded, got %v", err)
	}
}

func TestCLIClientBuildRenderPDFArgs(t *testing.T) {
	tmpDir := t.TempDir()
	stampBytes := []byte("fake-png-stamp")
	stampB64 := "data:image/png;base64," + base64.StdEncoding.EncodeToString(stampBytes)

	client := NewCLIClient("wkrs", WithFontDir("/opt/fonts"))
	args, err := client.buildRenderPDFArgs(RenderOptions{
		HTML:                "<h1>Doc</h1>",
		CoverHTML:           "<h1>Cover</h1>",
		TOC:                 true,
		TOCTitle:            "Contents",
		TOCDepth:            2,
		HeaderLeft:          "Org",
		HeaderLine:          true,
		FooterCenter:        "Page {{page}}",
		FooterSpacing:       Float32(0),
		PageOffset:          1,
		NoHeaderOnFirstPage: true,
		Watermark:           "INTERNAL",
		WatermarkAngle:      Float32(-35),
		StampBase64:         stampB64,
		StampPages:          "1,3",
		PageSize:            PageSizeA4,
		Orientation:         OrientationLandscape,
		MarginTop:           Float32(0),
		MarginLeft:          Float32(10.5),
	}, tmpDir, filepath.Join(tmpDir, "in.html"), filepath.Join(tmpDir, "out.pdf"))
	if err != nil {
		t.Fatalf("buildRenderPDFArgs failed: %v", err)
	}

	assertFlag := func(flag, want string) {
		t.Helper()
		idx := slices.Index(args, flag)
		if idx == -1 || idx+1 >= len(args) {
			t.Errorf("missing flag %s in args: %v", flag, args)
			return
		}
		if args[idx+1] != want {
			t.Errorf("flag %s = %q, want %q", flag, args[idx+1], want)
		}
	}
	assertPresent := func(flag string) {
		t.Helper()
		if !slices.Contains(args, flag) {
			t.Errorf("missing boolean flag %s in args: %v", flag, args)
		}
	}

	assertFlag("--cover", filepath.Join(tmpDir, "cover.html"))
	assertPresent("--toc")
	assertFlag("--toc-title", "Contents")
	assertFlag("--toc-depth", "2")
	assertFlag("--header-left", "Org")
	assertPresent("--header-line")
	assertFlag("--footer-center", "Page {{page}}")
	assertFlag("--footer-spacing", "0")
	assertFlag("--page-offset", "1")
	assertPresent("--no-header-on-first-page")
	assertFlag("--watermark", "INTERNAL")
	assertFlag("--watermark-angle", "-35")
	assertFlag("--stamp", filepath.Join(tmpDir, "stamp.png"))
	assertFlag("--stamp-pages", "1,3")
	assertFlag("--page-size", "a4")
	assertFlag("--orientation", "landscape")
	assertFlag("--margin-top", "0")
	assertFlag("--margin-left", "10.5")
	assertFlag("--font-dir", "/opt/fonts")

	gotStamp, err := os.ReadFile(filepath.Join(tmpDir, "stamp.png"))
	if err != nil {
		t.Fatalf("stamp temp file not created: %v", err)
	}
	if !bytes.Equal(gotStamp, stampBytes) {
		t.Errorf("stamp bytes = %q, want %q", gotStamp, stampBytes)
	}
	if args[len(args)-2] != filepath.Join(tmpDir, "in.html") || args[len(args)-1] != filepath.Join(tmpDir, "out.pdf") {
		t.Errorf("positional input/output mismatch at tail of args: %v", args[len(args)-2:])
	}
}

func TestCLIClientBuildRenderImageArgs(t *testing.T) {
	client := NewCLIClient("wkrs")
	args := client.buildRenderImageArgs(ImageOptions{
		HTML:        "<h1>Img</h1>",
		Format:      ImageFormatJPEG,
		DPI:         Float32(144),
		Quality:     Uint8(88),
		LongImage:   true,
		Page:        Int(2),
		PageSize:    PageSizeA4,
		Orientation: OrientationPortrait,
		MarginTop:   Float32(8),
	}, "in.html", "out.jpeg")

	want := []string{
		"--format", "jpeg",
		"--dpi", "144",
		"--quality", "88",
		"--long-image",
		"--page", "2",
		"--page-size", "a4",
		"--orientation", "portrait",
		"--margin-top", "8",
		"in.html", "out.jpeg",
	}
	if !slices.Equal(args, want) {
		t.Errorf("args = %v, want %v", args, want)
	}
}

func TestCLIClientExecEndToEndAndCleanup(t *testing.T) {
	dir := t.TempDir()
	fakeBin := filepath.Join(dir, "fake-wkrs")
	script := `#!/bin/sh
if [ "$1" = "--version" ]; then
  echo "wkrs 0.1.0"
  exit 0
fi
# Write output payload to last positional argument
for last; do true; done
printf '%%PDF-1.7-mock' > "$last"
`
	if err := os.WriteFile(fakeBin, []byte(script), 0o755); err != nil {
		t.Fatalf("write fake binary: %v", err)
	}

	client := NewCLIClient(fakeBin)
	if err := client.Health(context.Background()); err != nil {
		t.Fatalf("Health failed: %v", err)
	}

	pdf, err := client.RenderPDF(context.Background(), RenderOptions{HTML: "<h1>Hello</h1>"})
	if err != nil {
		t.Fatalf("RenderPDF failed: %v", err)
	}
	if string(pdf) != "%PDF-1.7-mock" {
		t.Errorf("got %q, want %%PDF-1.7-mock", pdf)
	}

	img, err := client.RenderImage(context.Background(), ImageOptions{
		HTML:      "<h1>Hello</h1>",
		Format:    ImageFormatPNG,
		LongImage: true,
	})
	if err != nil {
		t.Fatalf("RenderImage failed: %v", err)
	}
	if len(img) == 0 {
		t.Errorf("expected non-empty image bytes")
	}
}
