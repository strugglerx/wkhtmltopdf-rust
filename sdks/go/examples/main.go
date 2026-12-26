package main

import (
	"context"
	"fmt"
	"log"
	"os"
	"time"

	wkrs "github.com/strugglerx/wkhtmltopdf-rust/sdks/go"
)

func main() {
	ctx, cancel := context.WithTimeout(context.Background(), 30*time.Second)
	defer cancel()

	html := `<!DOCTYPE html>
<html>
<head><meta charset="utf-8"><style>
  body { font-family: sans-serif; color: #1f2937; }
  h1 { color: #0f4c81; }
</style></head>
<body>
  <h1>wkrs Go SDK Demo</h1>
  <p>Rendered cleanly via HTTP or CLI mode with zero third-party dependencies.</p>
</body>
</html>`

	// 1. HTTP mode (requires `wkrs --serve --host 127.0.0.1 --port 8080`)
	httpClient := wkrs.NewHTTPClient("http://127.0.0.1:8080", wkrs.WithTimeout(15*time.Second))
	if err := httpClient.Health(ctx); err != nil {
		log.Printf("HTTP server not reachable (%v); skipping HTTP demo", err)
	} else {
		pdfBytes, err := httpClient.RenderPDF(ctx, wkrs.RenderOptions{
			HTML:       html,
			PageSize:   wkrs.PageSizeA4,
			HeaderLeft: "wkrs Report",
			HeaderLine: true,
			FooterRight: "{{page}} / {{pages}}",
			Watermark:  "SAMPLE",
		})
		if err != nil {
			log.Fatalf("HTTP RenderPDF failed: %v", err)
		}
		if err := os.WriteFile("http_demo.pdf", pdfBytes, 0o644); err != nil {
			log.Fatal(err)
		}
		fmt.Printf("wrote http_demo.pdf (%d bytes)\n", len(pdfBytes))

		pngBytes, err := httpClient.RenderImage(ctx, wkrs.ImageOptions{
			HTML:      html,
			Format:    wkrs.ImageFormatPNG,
			DPI:       wkrs.Float32(144),
			LongImage: true,
		})
		if err != nil {
			log.Fatalf("HTTP RenderImage failed: %v", err)
		}
		if err := os.WriteFile("http_demo.png", pngBytes, 0o644); err != nil {
			log.Fatal(err)
		}
		fmt.Printf("wrote http_demo.png (%d bytes)\n", len(pngBytes))
	}

	// 2. CLI mode (invokes local `wkrs` binary directly)
	cliClient := wkrs.NewCLIClient("wkrs")
	if err := cliClient.Health(ctx); err != nil {
		log.Printf("wkrs binary not found (%v); skipping CLI demo", err)
		return
	}
	pdfBytes, err := cliClient.RenderPDF(ctx, wkrs.RenderOptions{
		HTML:     html,
		PageSize: wkrs.PageSizeA4,
	})
	if err != nil {
		log.Fatalf("CLI RenderPDF failed: %v", err)
	}
	if err := os.WriteFile("cli_demo.pdf", pdfBytes, 0o644); err != nil {
		log.Fatal(err)
	}
	fmt.Printf("wrote cli_demo.pdf (%d bytes)\n", len(pdfBytes))
}
