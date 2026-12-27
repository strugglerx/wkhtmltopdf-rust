package wkrs

import (
	"bytes"
	"context"
	"encoding/base64"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"os"
	"os/exec"
	"path/filepath"
	"sort"
	"strconv"
	"strings"
	"time"
)

const (
	defaultHTTPTimeout = 30 * time.Second
	maxErrorBodyBytes  = 64 * 1024
)

// Client defines the common rendering contract implemented by HTTPClient and CLIClient.
type Client interface {
	RenderPDF(ctx context.Context, opts RenderOptions) ([]byte, error)
	RenderImage(ctx context.Context, opts ImageOptions) ([]byte, error)
	Health(ctx context.Context) error
}

// HTTPOption configures an HTTPClient.
type HTTPOption func(*HTTPClient)

// WithHTTPClient replaces the underlying *http.Client.
func WithHTTPClient(hc *http.Client) HTTPOption {
	return func(c *HTTPClient) {
		if hc != nil {
			c.httpClient = hc
		}
	}
}

// WithTimeout sets the timeout on the underlying *http.Client.
func WithTimeout(d time.Duration) HTTPOption {
	return func(c *HTTPClient) {
		if d > 0 {
			c.httpClient.Timeout = d
		}
	}
}

// WithHeader sets a custom header sent on every HTTP request.
func WithHeader(key, value string) HTTPOption {
	return func(c *HTTPClient) {
		c.headers.Set(key, value)
	}
}

// WithBearerToken sets the Authorization: Bearer <token> header on every HTTP request.
func WithBearerToken(token string) HTTPOption {
	return func(c *HTTPClient) {
		if token != "" {
			c.headers.Set("Authorization", "Bearer "+token)
		}
	}
}

// HTTPClient sends rendering requests to a running `wkrs --serve` HTTP server.
type HTTPClient struct {
	baseURL    string
	httpClient *http.Client
	headers    http.Header
}

// NewHTTPClient creates an HTTPClient targeting baseURL (e.g. "http://127.0.0.1:8080").
func NewHTTPClient(baseURL string, opts ...HTTPOption) *HTTPClient {
	c := &HTTPClient{
		baseURL: strings.TrimRight(strings.TrimSpace(baseURL), "/"),
		httpClient: &http.Client{
			Timeout: defaultHTTPTimeout,
		},
		headers: make(http.Header),
	}
	for _, opt := range opts {
		if opt != nil {
			opt(c)
		}
	}
	return c
}

// Health calls GET /health and verifies a 2xx response.
func (c *HTTPClient) Health(ctx context.Context) error {
	_, err := c.do(ctx, http.MethodGet, "/health", nil, "")
	return err
}

// RenderPDF calls POST /render with a JSON payload and returns the generated PDF bytes.
func (c *HTTPClient) RenderPDF(ctx context.Context, opts RenderOptions) ([]byte, error) {
	if err := opts.validate(); err != nil {
		return nil, err
	}
	payload, err := json.Marshal(opts)
	if err != nil {
		return nil, fmt.Errorf("wkrs: marshal render options: %w", err)
	}
	return c.do(ctx, http.MethodPost, "/render", payload, "application/json")
}

// RenderImage calls POST /render-image with a JSON payload and returns PNG or JPEG bytes.
func (c *HTTPClient) RenderImage(ctx context.Context, opts ImageOptions) ([]byte, error) {
	if err := opts.validate(); err != nil {
		return nil, err
	}
	fmtNormalized, err := opts.resolvedFormat()
	if err != nil {
		return nil, err
	}
	opts.Format = fmtNormalized

	payload, err := json.Marshal(opts)
	if err != nil {
		return nil, fmt.Errorf("wkrs: marshal image options: %w", err)
	}
	return c.do(ctx, http.MethodPost, "/render-image", payload, "application/json")
}

func (c *HTTPClient) do(ctx context.Context, method, path string, body []byte, contentType string) ([]byte, error) {
	if c.baseURL == "" {
		return nil, fmt.Errorf("wkrs: base URL must not be empty")
	}

	var reader io.Reader
	if body != nil {
		reader = bytes.NewReader(body)
	}

	req, err := http.NewRequestWithContext(ctx, method, c.baseURL+path, reader)
	if err != nil {
		return nil, fmt.Errorf("wkrs: build %s %s request: %w", method, path, err)
	}
	for k, vals := range c.headers {
		for _, v := range vals {
			req.Header.Add(k, v)
		}
	}
	if contentType != "" {
		req.Header.Set("Content-Type", contentType)
	}

	resp, err := c.httpClient.Do(req)
	if err != nil {
		return nil, fmt.Errorf("wkrs: %s %s request failed: %w", method, path, err)
	}
	defer resp.Body.Close()

	if resp.StatusCode < 200 || resp.StatusCode >= 300 {
		errBytes, _ := io.ReadAll(io.LimitReader(resp.Body, maxErrorBodyBytes))
		return nil, &APIError{
			Method:     method,
			Path:       path,
			StatusCode: resp.StatusCode,
			Body:       string(errBytes),
		}
	}

	data, err := io.ReadAll(resp.Body)
	if err != nil {
		return nil, fmt.Errorf("wkrs: read %s %s response body: %w", method, path, err)
	}
	return data, nil
}

// CLIOption configures a CLIClient.
type CLIOption func(*CLIClient)

// WithFontDir passes --font-dir <dir> to wkrs invocations.
func WithFontDir(dir string) CLIOption {
	return func(c *CLIClient) {
		c.fontDir = dir
	}
}

// CLIClient executes a local `wkrs` binary via exec.CommandContext using temporary files.
type CLIClient struct {
	binPath string
	fontDir string
}

// NewCLIClient creates a CLIClient invoking binPath (defaults to "wkrs" on PATH if empty).
func NewCLIClient(binPath string, opts ...CLIOption) *CLIClient {
	if strings.TrimSpace(binPath) == "" {
		binPath = "wkrs"
	}
	c := &CLIClient{binPath: binPath}
	for _, opt := range opts {
		if opt != nil {
			opt(c)
		}
	}
	return c
}

// Health verifies that the configured wkrs binary responds to `--version`.
func (c *CLIClient) Health(ctx context.Context) error {
	cmd := exec.CommandContext(ctx, c.binPath, "--version")
	out, err := cmd.CombinedOutput()
	if err != nil {
		return fmt.Errorf("wkrs: binary health check failed (%s --version): %w: %s", c.binPath, err, strings.TrimSpace(string(out)))
	}
	return nil
}

// RenderPDF invokes the local wkrs binary to render HTML to PDF bytes.
func (c *CLIClient) RenderPDF(ctx context.Context, opts RenderOptions) ([]byte, error) {
	if err := opts.validate(); err != nil {
		return nil, err
	}

	tmpDir, err := os.MkdirTemp("", "wkrs-go-*")
	if err != nil {
		return nil, fmt.Errorf("wkrs: create temp dir: %w", err)
	}
	defer os.RemoveAll(tmpDir)

	outputPath := filepath.Join(tmpDir, "output.pdf")
	inputSource := strings.TrimSpace(opts.URL)
	if inputSource == "" {
		inputSource = filepath.Join(tmpDir, "input.html")
		if err := os.WriteFile(inputSource, []byte(opts.HTML), 0o600); err != nil {
			return nil, fmt.Errorf("wkrs: write input HTML: %w", err)
		}
	}

	args, err := c.buildRenderPDFArgs(opts, tmpDir, inputSource, outputPath)
	if err != nil {
		return nil, err
	}

	if err := c.run(ctx, args); err != nil {
		return nil, err
	}

	data, err := os.ReadFile(outputPath)
	if err != nil {
		return nil, fmt.Errorf("wkrs: read rendered PDF: %w", err)
	}
	return data, nil
}

// RenderImage invokes the local wkrs binary to render HTML to PNG or JPEG bytes.
func (c *CLIClient) RenderImage(ctx context.Context, opts ImageOptions) ([]byte, error) {
	if err := opts.validate(); err != nil {
		return nil, err
	}
	format, err := opts.resolvedFormat()
	if err != nil {
		return nil, err
	}
	opts.Format = format

	tmpDir, err := os.MkdirTemp("", "wkrs-go-*")
	if err != nil {
		return nil, fmt.Errorf("wkrs: create temp dir: %w", err)
	}
	defer os.RemoveAll(tmpDir)

	outputPath := filepath.Join(tmpDir, "output."+string(format))
	inputSource := strings.TrimSpace(opts.URL)
	if inputSource == "" {
		inputSource = filepath.Join(tmpDir, "input.html")
		if err := os.WriteFile(inputSource, []byte(opts.HTML), 0o600); err != nil {
			return nil, fmt.Errorf("wkrs: write input HTML: %w", err)
		}
	}

	args := c.buildRenderImageArgs(opts, inputSource, outputPath)
	if err := c.run(ctx, args); err != nil {
		return nil, err
	}

	data, err := os.ReadFile(outputPath)
	if err == nil {
		return data, nil
	}
	// On multi-page docs without --page/--long-image, wkrs writes stem-1.<ext>.
	if os.IsNotExist(err) {
		firstPage := filepath.Join(tmpDir, "output-1."+string(format))
		if fallback, ferr := os.ReadFile(firstPage); ferr == nil {
			return fallback, nil
		}
	}
	return nil, fmt.Errorf("wkrs: read rendered image: %w", err)
}

func (c *CLIClient) run(ctx context.Context, args []string) error {
	cmd := exec.CommandContext(ctx, c.binPath, args...)
	var stderr bytes.Buffer
	cmd.Stderr = &stderr
	if err := cmd.Run(); err != nil {
		msg := strings.TrimSpace(stderr.String())
		if msg != "" {
			return fmt.Errorf("wkrs: cli failed: %w: %s", err, msg)
		}
		return fmt.Errorf("wkrs: cli failed: %w", err)
	}
	return nil
}

func (c *CLIClient) buildRenderPDFArgs(opts RenderOptions, tmpDir, inputPath, outputPath string) ([]string, error) {
	var args []string

	writeTemp := func(name, content string) (string, error) {
		p := filepath.Join(tmpDir, name)
		if err := os.WriteFile(p, []byte(content), 0o600); err != nil {
			return "", fmt.Errorf("wkrs: write temp file %s: %w", name, err)
		}
		return p, nil
	}
	writeBase64PNG := func(name, b64 string) (string, error) {
		raw, err := decodeBase64Payload(b64)
		if err != nil {
			return "", fmt.Errorf("wkrs: decode %s: %w", name, err)
		}
		p := filepath.Join(tmpDir, name)
		if err := os.WriteFile(p, raw, 0o600); err != nil {
			return "", fmt.Errorf("wkrs: write temp file %s: %w", name, err)
		}
		return p, nil
	}

	if opts.CoverHTML != "" {
		p, err := writeTemp("cover.html", opts.CoverHTML)
		if err != nil {
			return nil, err
		}
		args = append(args, "--cover", p)
	}
	if opts.BackCoverHTML != "" {
		p, err := writeTemp("back_cover.html", opts.BackCoverHTML)
		if err != nil {
			return nil, err
		}
		args = append(args, "--back-cover", p)
	}

	if opts.TOC {
		args = append(args, "--toc")
	}
	if opts.TOCTitle != "" {
		args = append(args, "--toc-title", opts.TOCTitle)
	}
	if opts.TOCSubtitle != "" {
		args = append(args, "--toc-subtitle", opts.TOCSubtitle)
	}
	if opts.TOCTheme != "" {
		args = append(args, "--toc-theme", strings.ToLower(opts.TOCTheme))
	}
	if opts.TOCDepth != 0 {
		args = append(args, "--toc-depth", strconv.Itoa(int(opts.TOCDepth)))
	}
	if opts.TOCCSS != "" {
		p, err := writeTemp("toc.css", opts.TOCCSS)
		if err != nil {
			return nil, err
		}
		args = append(args, "--toc-css", p)
	}
	if opts.TOCHTML != "" {
		p, err := writeTemp("toc.html", opts.TOCHTML)
		if err != nil {
			return nil, err
		}
		args = append(args, "--toc-html", p)
	}
	if opts.TOCHeaderFooter {
		args = append(args, "--toc-header-footer")
	}
	if opts.TOCHeaderHTML != "" {
		p, err := writeTemp("toc_header.html", opts.TOCHeaderHTML)
		if err != nil {
			return nil, err
		}
		args = append(args, "--toc-header-html", p)
	}
	if opts.TOCFooterHTML != "" {
		p, err := writeTemp("toc_footer.html", opts.TOCFooterHTML)
		if err != nil {
			return nil, err
		}
		args = append(args, "--toc-footer-html", p)
	}

	if opts.HeaderHTML != "" {
		p, err := writeTemp("header.html", opts.HeaderHTML)
		if err != nil {
			return nil, err
		}
		args = append(args, "--header-html", p)
	}
	if opts.FooterHTML != "" {
		p, err := writeTemp("footer.html", opts.FooterHTML)
		if err != nil {
			return nil, err
		}
		args = append(args, "--footer-html", p)
	}
	if opts.HeaderLeft != "" {
		args = append(args, "--header-left", opts.HeaderLeft)
	}
	if opts.HeaderCenter != "" {
		args = append(args, "--header-center", opts.HeaderCenter)
	}
	if opts.HeaderRight != "" {
		args = append(args, "--header-right", opts.HeaderRight)
	}
	if opts.HeaderLine {
		args = append(args, "--header-line")
	}
	if opts.HeaderSpacing != nil {
		args = append(args, "--header-spacing", formatFloat(*opts.HeaderSpacing))
	}
	if opts.FooterLeft != "" {
		args = append(args, "--footer-left", opts.FooterLeft)
	}
	if opts.FooterCenter != "" {
		args = append(args, "--footer-center", opts.FooterCenter)
	}
	if opts.FooterRight != "" {
		args = append(args, "--footer-right", opts.FooterRight)
	}
	if opts.FooterLine {
		args = append(args, "--footer-line")
	}
	if opts.FooterSpacing != nil {
		args = append(args, "--footer-spacing", formatFloat(*opts.FooterSpacing))
	}
	if opts.PageOffset != 0 {
		args = append(args, "--page-offset", strconv.Itoa(opts.PageOffset))
	}
	if opts.NoHeaderOnFirstPage {
		args = append(args, "--no-header-on-first-page")
	}
	if opts.NoFooterOnFirstPage {
		args = append(args, "--no-footer-on-first-page")
	}

	if opts.Watermark != "" {
		args = append(args, "--watermark", opts.Watermark)
	}
	if opts.WatermarkOpacity != nil {
		args = append(args, "--watermark-opacity", formatFloat(*opts.WatermarkOpacity))
	}
	if opts.WatermarkAngle != nil {
		args = append(args, "--watermark-angle", formatFloat(*opts.WatermarkAngle))
	}
	if opts.WatermarkSize != nil {
		args = append(args, "--watermark-size", formatFloat(*opts.WatermarkSize))
	}

	if opts.StampBase64 != "" {
		p, err := writeBase64PNG("stamp.png", opts.StampBase64)
		if err != nil {
			return nil, err
		}
		args = append(args, "--stamp", p)
	}
	if opts.StampPages != "" {
		args = append(args, "--stamp-pages", opts.StampPages)
	}
	if opts.StampWidth != nil {
		args = append(args, "--stamp-width", formatFloat(*opts.StampWidth))
	}
	if opts.StampRight != nil {
		args = append(args, "--stamp-right", formatFloat(*opts.StampRight))
	}
	if opts.StampBottom != nil {
		args = append(args, "--stamp-bottom", formatFloat(*opts.StampBottom))
	}
	if opts.StampOpacity != nil {
		args = append(args, "--stamp-opacity", formatFloat(*opts.StampOpacity))
	}
	if opts.StampAngle != nil {
		args = append(args, "--stamp-angle", formatFloat(*opts.StampAngle))
	}

	if opts.PagingSealBase64 != "" {
		p, err := writeBase64PNG("paging_seal.png", opts.PagingSealBase64)
		if err != nil {
			return nil, err
		}
		args = append(args, "--paging-seal", p)
	}
	if opts.PagingSealWidth != nil {
		args = append(args, "--paging-seal-width", formatFloat(*opts.PagingSealWidth))
	}
	if opts.PagingSealY != nil {
		args = append(args, "--paging-seal-y", formatFloat(*opts.PagingSealY))
	}
	if opts.PagingSealOpacity != nil {
		args = append(args, "--paging-seal-opacity", formatFloat(*opts.PagingSealOpacity))
	}

	if opts.PDFTitle != "" {
		args = append(args, "--pdf-title", opts.PDFTitle)
	}
	if opts.PDFAuthor != "" {
		args = append(args, "--pdf-author", opts.PDFAuthor)
	}
	if opts.PDFSubject != "" {
		args = append(args, "--pdf-subject", opts.PDFSubject)
	}
	args = appendEngineArgs(args, opts.Engine, opts.CDPURL, opts.WaitForSelector, opts.WaitMS)
	args = appendHTTPArgs(args, opts.Headers, opts.Cookies, opts.HTTPTimeout, opts.Insecure)
	args = c.appendPageArgs(args, opts.PageSize, opts.PageWidthMM, opts.PageHeightMM, opts.Orientation, opts.MarginTop, opts.MarginRight, opts.MarginBottom, opts.MarginLeft)
	args = append(args, inputPath, outputPath)
	return args, nil
}

func (c *CLIClient) buildRenderImageArgs(opts ImageOptions, inputPath, outputPath string) []string {
	var args []string
	format := opts.Format
	if format == "" {
		format = ImageFormatPNG
	}
	args = append(args, "--format", string(format))
	if opts.DPI != nil {
		args = append(args, "--dpi", formatFloat(*opts.DPI))
	}
	if opts.Quality != nil {
		args = append(args, "--quality", strconv.Itoa(int(*opts.Quality)))
	}
	if strings.TrimSpace(opts.PNGCompression) != "" {
		args = append(args, "--png-compression", strings.ToLower(strings.TrimSpace(opts.PNGCompression)))
	}
	if opts.LongImage {
		args = append(args, "--long-image")
	}
	if opts.Page != nil {
		args = append(args, "--page", strconv.Itoa(*opts.Page))
	}
	args = appendEngineArgs(args, opts.Engine, opts.CDPURL, opts.WaitForSelector, opts.WaitMS)
	args = appendHTTPArgs(args, opts.Headers, opts.Cookies, opts.HTTPTimeout, opts.Insecure)
	args = c.appendPageArgs(args, opts.PageSize, opts.PageWidthMM, opts.PageHeightMM, opts.Orientation, opts.MarginTop, opts.MarginRight, opts.MarginBottom, opts.MarginLeft)
	args = append(args, inputPath, outputPath)
	return args
}

func appendEngineArgs(args []string, engine, cdpURL, waitForSelector string, waitMS *int) []string {
	if strings.TrimSpace(engine) != "" {
		args = append(args, "--engine", strings.ToLower(strings.TrimSpace(engine)))
	}
	if strings.TrimSpace(cdpURL) != "" {
		args = append(args, "--cdp-url", strings.TrimSpace(cdpURL))
	}
	if strings.TrimSpace(waitForSelector) != "" {
		args = append(args, "--wait-for-selector", waitForSelector)
	}
	if waitMS != nil {
		args = append(args, "--wait-ms", strconv.Itoa(*waitMS))
	}
	return args
}

func appendHTTPArgs(args []string, headers map[string]string, cookies []string, httpTimeout *int, insecure *bool) []string {
	if len(headers) > 0 {
		keys := make([]string, 0, len(headers))
		for k := range headers {
			keys = append(keys, k)
		}
		sort.Strings(keys)
		for _, k := range keys {
			args = append(args, "--custom-header", k+": "+headers[k])
		}
	}
	for _, cookie := range cookies {
		if strings.TrimSpace(cookie) != "" {
			args = append(args, "--cookie", cookie)
		}
	}
	if httpTimeout != nil {
		args = append(args, "--http-timeout", strconv.Itoa(*httpTimeout))
	}
	if insecure != nil && *insecure {
		args = append(args, "--insecure")
	}
	return args
}

func (c *CLIClient) appendPageArgs(args []string, ps PageSize, pageWidthMM, pageHeightMM *float32, ori Orientation, top, right, bottom, left *float32) []string {
	if ps != "" {
		args = append(args, "--page-size", strings.ToLower(string(ps)))
	}
	if pageWidthMM != nil {
		args = append(args, "--page-width", formatFloat(*pageWidthMM))
	}
	if pageHeightMM != nil {
		args = append(args, "--page-height", formatFloat(*pageHeightMM))
	}
	if ori != "" {
		args = append(args, "--orientation", strings.ToLower(string(ori)))
	}
	if top != nil {
		args = append(args, "--margin-top", formatFloat(*top))
	}
	if right != nil {
		args = append(args, "--margin-right", formatFloat(*right))
	}
	if bottom != nil {
		args = append(args, "--margin-bottom", formatFloat(*bottom))
	}
	if left != nil {
		args = append(args, "--margin-left", formatFloat(*left))
	}
	if c.fontDir != "" {
		args = append(args, "--font-dir", c.fontDir)
	}
	return args
}

func formatFloat(v float32) string {
	return strconv.FormatFloat(float64(v), 'f', -1, 32)
}

func decodeBase64Payload(s string) ([]byte, error) {
	if _, payload, ok := strings.Cut(s, ","); ok {
		s = payload
	}
	return base64.StdEncoding.DecodeString(strings.TrimSpace(s))
}
