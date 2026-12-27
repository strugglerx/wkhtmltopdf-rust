# wkrs Go SDK

Zero-dependency Go 1.22+ client SDK for [`wkhtmltopdf-rust` (`wkrs`)](../../README.md), supporting both:

- **HTTP mode** (`wkrs --serve`): `POST /render`, `POST /render-image`, `GET /health`
- **CLI mode** (local `wkrs` binary): subprocess invocation with automatic temp-file cleanup

Both clients implement the shared `wkrs.Client` interface.

## Install

```bash
go get github.com/strugglerx/wkhtmltopdf-rust/sdks/go
```

## HTTP Mode (Recommended for Services)

Start the server:

```bash
wkrs --serve --host 127.0.0.1 --port 8080
```

Render PDF and PNG/JPEG images:

```go
package main

import (
	"context"
	"log"
	"os"
	"time"

	wkrs "github.com/strugglerx/wkhtmltopdf-rust/sdks/go"
)

func main() {
	client := wkrs.NewHTTPClient(
		"http://127.0.0.1:8080",
		wkrs.WithTimeout(30*time.Second),
		// wkrs.WithBearerToken("optional-token"),
		// wkrs.WithHeader("X-Request-Id", "req-1"),
	)

	ctx := context.Background()
	if err := client.Health(ctx); err != nil {
		log.Fatal(err)
	}

	// PDF export
	pdf, err := client.RenderPDF(ctx, wkrs.RenderOptions{
		HTML:        "<h1>Monthly Report</h1><p>Hello wkrs</p>",
		PageSize:    wkrs.PageSizeA4,
		Orientation: wkrs.OrientationPortrait,
		MarginTop:   wkrs.Float32(15),
		TOC:         true,
		TOCTitle:    "Contents",
		HeaderLeft:  "Acme Corp",
		HeaderLine:  true,
		FooterRight: "{{page}} / {{pages}}",
		Watermark:   "CONFIDENTIAL",
	})
	if err != nil {
		log.Fatal(err)
	}
	_ = os.WriteFile("report.pdf", pdf, 0o644)

	// Long-image PNG export (wkhtmltoimage replacement, including 58mm/80mm thermal receipts)
	png, err := client.RenderImage(ctx, wkrs.ImageOptions{
		HTML:      "<h1>Snapshot</h1><p>Crisp 203 DPI thermal receipt</p>",
		PageSize:  wkrs.PageSizeReceipt80, // or PageSizeReceipt58 / PageSizeLabel100x180 / PageWidthMM+PageHeightMM
		Format:    wkrs.ImageFormatPNG,
		DPI:       wkrs.Float32(203),
		LongImage: true,
	})
	if err != nil {
		log.Fatal(err)
	}
	_ = os.WriteFile("snapshot.png", png, 0o644)

	// Render an authenticated HTTP/HTTPS URL directly (headers/cookies stay same-origin only;
	// set Engine: "cdp" + WaitForSelector for dynamic Vue/React/ECharts pages)
	urlPDF, err := client.RenderPDF(ctx, wkrs.RenderOptions{
		URL:             "https://intranet.corp.local/reports/q4",
		Headers:         map[string]string{"Authorization": "Bearer secret"},
		Cookies:         []string{"sid=abc123"},
		HTTPTimeout:     wkrs.Int(20),
		Insecure:        wkrs.Bool(true),
		PDFTitle:        "Q4 Executive Report",
		PDFAuthor:       "Platform Team",
		Engine:          "native", // or "cdp" with WaitForSelector / WaitMs
		TOC:             true,
	})
	if err != nil {
		log.Fatal(err)
	}
	_ = os.WriteFile("remote_report.pdf", urlPDF, 0o644)
}
```

Non-2xx HTTP responses return `*wkrs.APIError` with `StatusCode`, `Method`, `Path`, and response `Body`.

## CLI Mode

```go
client := wkrs.NewCLIClient("/usr/local/bin/wkrs", wkrs.WithFontDir("/usr/share/fonts"))

pdf, err := client.RenderPDF(ctx, wkrs.RenderOptions{
	HTML:     "<h1>Local CLI Render</h1>",
	PageSize: wkrs.PageSizeA4,
})

jpeg, err := client.RenderImage(ctx, wkrs.ImageOptions{
	HTML:    "<h1>Page 1 Preview</h1>",
	Format:  wkrs.ImageFormatJPEG,
	DPI:     wkrs.Float32(144),
	Quality: wkrs.Uint8(88),
	Page:    wkrs.Int(1),
})
```

## Run Tests & Example

```bash
cd sdks/go
go test -v ./...
go vet ./...
go run ./examples
```
