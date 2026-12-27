// Package wkrs provides a zero-dependency Go SDK for wkhtmltopdf-rust (`wkrs`),
// supporting both persistent HTTP server mode and local CLI subprocess mode for
// HTML/CSS to PDF and PNG/JPEG image rendering.
package wkrs

import (
	"fmt"
	"strings"
)

// PageSize identifies a standard PDF/image page size.
type PageSize string

const (
	PageSizeA4           PageSize = "A4"
	PageSizeLetter       PageSize = "Letter"
	PageSizeLegal        PageSize = "Legal"
	PageSizeA3           PageSize = "A3"
	PageSizeA5           PageSize = "A5"
	PageSizeReceipt58    PageSize = "58mm"
	PageSizeReceipt80    PageSize = "80mm"
	PageSizeLabel100x180 PageSize = "100x180"
)

// Orientation identifies page orientation.
type Orientation string

const (
	OrientationPortrait  Orientation = "portrait"
	OrientationLandscape Orientation = "landscape"
)

// ImageFormat identifies the output raster image format.
type ImageFormat string

const (
	ImageFormatPNG  ImageFormat = "png"
	ImageFormatJPEG ImageFormat = "jpeg"
)

// Float32 returns a pointer to v for optional numeric fields where zero is meaningful.
func Float32(v float32) *float32 { return &v }

// Uint8 returns a pointer to v for optional uint8 fields.
func Uint8(v uint8) *uint8 { return &v }

// Int returns a pointer to v for optional int fields.
func Int(v int) *int { return &v }

// Bool returns a pointer to v for optional bool fields.
func Bool(v bool) *bool { return &v }

// RenderOptions mirrors wkrs HTTP `POST /render` JSON payload (`RenderJsonRequest`)
// and corresponding CLI flags.
type RenderOptions struct {
	HTML        string            `json:"html,omitempty"`
	URL         string            `json:"url,omitempty"`
	Headers     map[string]string `json:"headers,omitempty"`
	Cookies     []string          `json:"cookies,omitempty"`
	HTTPTimeout     *int              `json:"http_timeout,omitempty"`
	Insecure        *bool             `json:"insecure,omitempty"`
	PDFTitle        string            `json:"pdf_title,omitempty"`
	PDFAuthor       string            `json:"pdf_author,omitempty"`
	PDFSubject      string            `json:"pdf_subject,omitempty"`
	Engine          string            `json:"engine,omitempty"`
	CDPURL          string            `json:"cdp_url,omitempty"`
	WaitForSelector string            `json:"wait_for_selector,omitempty"`
	WaitMS          *int              `json:"wait_ms,omitempty"`

	PageSize     PageSize    `json:"page_size,omitempty"`
	PageWidthMM  *float32    `json:"page_width_mm,omitempty"`
	PageHeightMM *float32    `json:"page_height_mm,omitempty"`
	Orientation  Orientation `json:"orientation,omitempty"`
	MarginTop    *float32    `json:"margin_top,omitempty"`
	MarginRight  *float32    `json:"margin_right,omitempty"`
	MarginBottom *float32    `json:"margin_bottom,omitempty"`
	MarginLeft   *float32    `json:"margin_left,omitempty"`

	CoverHTML     string `json:"cover_html,omitempty"`
	BackCoverHTML string `json:"back_cover_html,omitempty"`

	TOC         bool   `json:"toc,omitempty"`
	TOCTitle    string `json:"toc_title,omitempty"`
	TOCSubtitle string `json:"toc_subtitle,omitempty"`
	TOCTheme    string `json:"toc_theme,omitempty"`
	TOCDepth    uint8  `json:"toc_depth,omitempty"`
	TOCCSS          string `json:"toc_css,omitempty"`
	TOCHTML         string `json:"toc_html,omitempty"`
	TOCHeaderFooter bool   `json:"toc_header_footer,omitempty"`
	TOCHeaderHTML   string `json:"toc_header_html,omitempty"`
	TOCFooterHTML   string `json:"toc_footer_html,omitempty"`

	HeaderHTML    string   `json:"header_html,omitempty"`
	FooterHTML    string   `json:"footer_html,omitempty"`
	HeaderLeft    string   `json:"header_left,omitempty"`
	HeaderCenter  string   `json:"header_center,omitempty"`
	HeaderRight   string   `json:"header_right,omitempty"`
	HeaderLine    bool     `json:"header_line,omitempty"`
	HeaderSpacing *float32 `json:"header_spacing,omitempty"`
	FooterLeft    string   `json:"footer_left,omitempty"`
	FooterCenter  string   `json:"footer_center,omitempty"`
	FooterRight   string   `json:"footer_right,omitempty"`
	FooterLine    bool     `json:"footer_line,omitempty"`
	FooterSpacing *float32 `json:"footer_spacing,omitempty"`

	PageOffset          int  `json:"page_offset,omitempty"`
	NoHeaderOnFirstPage bool `json:"no_header_on_first_page,omitempty"`
	NoFooterOnFirstPage bool `json:"no_footer_on_first_page,omitempty"`

	Watermark        string   `json:"watermark,omitempty"`
	WatermarkOpacity *float32 `json:"watermark_opacity,omitempty"`
	WatermarkAngle   *float32 `json:"watermark_angle,omitempty"`
	WatermarkSize    *float32 `json:"watermark_size,omitempty"`

	StampBase64  string   `json:"stamp_base64,omitempty"`
	StampPages   string   `json:"stamp_pages,omitempty"`
	StampWidth   *float32 `json:"stamp_width,omitempty"`
	StampRight   *float32 `json:"stamp_right,omitempty"`
	StampBottom  *float32 `json:"stamp_bottom,omitempty"`
	StampOpacity *float32 `json:"stamp_opacity,omitempty"`
	StampAngle   *float32 `json:"stamp_angle,omitempty"`

	PagingSealBase64  string   `json:"paging_seal_base64,omitempty"`
	PagingSealWidth   *float32 `json:"paging_seal_width,omitempty"`
	PagingSealY       *float32 `json:"paging_seal_y,omitempty"`
	PagingSealOpacity *float32 `json:"paging_seal_opacity,omitempty"`
}

func (o RenderOptions) validate() error {
	if strings.TrimSpace(o.HTML) == "" && strings.TrimSpace(o.URL) == "" {
		return fmt.Errorf("wkrs: either html or url must be provided")
	}
	if o.HTTPTimeout != nil && *o.HTTPTimeout <= 0 {
		return fmt.Errorf("wkrs: http_timeout must be positive, got %d", *o.HTTPTimeout)
	}
	if o.TOCDepth != 0 && (o.TOCDepth < 1 || o.TOCDepth > 3) {
		return fmt.Errorf("wkrs: toc_depth must be between 1 and 3, got %d", o.TOCDepth)
	}
	if o.PageWidthMM != nil && *o.PageWidthMM <= 0 {
		return fmt.Errorf("wkrs: page_width_mm must be positive, got %g", *o.PageWidthMM)
	}
	if o.PageHeightMM != nil && *o.PageHeightMM <= 0 {
		return fmt.Errorf("wkrs: page_height_mm must be positive, got %g", *o.PageHeightMM)
	}
	return nil
}

// ImageOptions mirrors wkrs HTTP `POST /render-image` JSON payload
// and corresponding CLI flags (`--format`, `--dpi`, `--quality`, `--long-image`, `--page`).
type ImageOptions struct {
	HTML         string            `json:"html,omitempty"`
	URL          string            `json:"url,omitempty"`
	Headers      map[string]string `json:"headers,omitempty"`
	Cookies      []string          `json:"cookies,omitempty"`
	HTTPTimeout     *int              `json:"http_timeout,omitempty"`
	Insecure        *bool             `json:"insecure,omitempty"`
	Engine          string            `json:"engine,omitempty"`
	CDPURL          string            `json:"cdp_url,omitempty"`
	WaitForSelector string            `json:"wait_for_selector,omitempty"`
	WaitMS          *int              `json:"wait_ms,omitempty"`
	Format          ImageFormat       `json:"format,omitempty"`
	DPI            *float32    `json:"dpi,omitempty"`
	Quality        *uint8      `json:"quality,omitempty"`
	PNGCompression string      `json:"png_compression,omitempty"`
	LongImage    bool        `json:"long_image,omitempty"`
	Page         *int        `json:"page,omitempty"`
	PageSize     PageSize    `json:"page_size,omitempty"`
	PageWidthMM  *float32    `json:"page_width_mm,omitempty"`
	PageHeightMM *float32    `json:"page_height_mm,omitempty"`
	Orientation  Orientation `json:"orientation,omitempty"`
	MarginTop    *float32    `json:"margin_top,omitempty"`
	MarginRight  *float32    `json:"margin_right,omitempty"`
	MarginBottom *float32    `json:"margin_bottom,omitempty"`
	MarginLeft   *float32    `json:"margin_left,omitempty"`
}

func (o ImageOptions) resolvedFormat() (ImageFormat, error) {
	if o.Format == "" {
		return ImageFormatPNG, nil
	}
	switch ImageFormat(strings.ToLower(string(o.Format))) {
	case ImageFormatPNG:
		return ImageFormatPNG, nil
	case ImageFormatJPEG, "jpg":
		return ImageFormatJPEG, nil
	default:
		return "", fmt.Errorf("wkrs: unsupported image format %q (expected \"png\" or \"jpeg\")", o.Format)
	}
}

func (o ImageOptions) validate() error {
	if strings.TrimSpace(o.HTML) == "" && strings.TrimSpace(o.URL) == "" {
		return fmt.Errorf("wkrs: either html or url must be provided")
	}
	if o.HTTPTimeout != nil && *o.HTTPTimeout <= 0 {
		return fmt.Errorf("wkrs: http_timeout must be positive, got %d", *o.HTTPTimeout)
	}
	if _, err := o.resolvedFormat(); err != nil {
		return err
	}
	if o.DPI != nil && *o.DPI <= 0 {
		return fmt.Errorf("wkrs: dpi must be positive, got %g", *o.DPI)
	}
	if o.Quality != nil && (*o.Quality < 1 || *o.Quality > 100) {
		return fmt.Errorf("wkrs: quality must be between 1 and 100, got %d", *o.Quality)
	}
	if o.Page != nil && *o.Page < 1 {
		return fmt.Errorf("wkrs: page must be >= 1, got %d", *o.Page)
	}
	if o.PageWidthMM != nil && *o.PageWidthMM <= 0 {
		return fmt.Errorf("wkrs: page_width_mm must be positive, got %g", *o.PageWidthMM)
	}
	if o.PageHeightMM != nil && *o.PageHeightMM <= 0 {
		return fmt.Errorf("wkrs: page_height_mm must be positive, got %g", *o.PageHeightMM)
	}
	return nil
}

// APIError is returned when the wkrs HTTP server responds with a non-2xx status code.
type APIError struct {
	Method     string
	Path       string
	StatusCode int
	Body       string
}

// Error implements the error interface with HTTP method, path, status code, and body context.
func (e *APIError) Error() string {
	body := strings.TrimSpace(e.Body)
	if body == "" {
		return fmt.Sprintf("wkrs: %s %s failed with status %d", e.Method, e.Path, e.StatusCode)
	}
	return fmt.Sprintf("wkrs: %s %s failed with status %d: %s", e.Method, e.Path, e.StatusCode, body)
}
