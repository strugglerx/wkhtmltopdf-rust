package io.github.wkrs;

import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;

/**
 * Request payload for PDF rendering via {@code wkrs} ({@code POST /render} or CLI).
 */
public final class RenderRequest {

    private final String html;
    private final String url;
    private final Map<String, String> headers;
    private final List<String> cookies;
    private final Integer httpTimeout;
    private final Boolean insecure;
    private final String pdfTitle;
    private final String pdfAuthor;
    private final String pdfSubject;
    private final String engine;
    private final String cdpUrl;
    private final String waitForSelector;
    private final Integer waitMs;
    private final String coverHtml;
    private final String backCoverHtml;
    private final Boolean toc;
    private final String tocTitle;
    private final String tocSubtitle;
    private final String tocTheme;
    private final Integer tocDepth;
    private final String tocCss;
    private final String tocHtml;
    private final Boolean tocHeaderFooter;
    private final String tocHeaderHtml;
    private final String tocFooterHtml;
    private final String headerHtml;
    private final String footerHtml;
    private final String headerLeft;
    private final String headerCenter;
    private final String headerRight;
    private final Boolean headerLine;
    private final Float headerSpacing;
    private final String footerLeft;
    private final String footerCenter;
    private final String footerRight;
    private final Boolean footerLine;
    private final Float footerSpacing;
    private final Integer pageOffset;
    private final Boolean noHeaderOnFirstPage;
    private final Boolean noFooterOnFirstPage;
    private final String watermark;
    private final Float watermarkOpacity;
    private final Float watermarkAngle;
    private final Float watermarkSize;
    private final String stampBase64;
    private final String stampPages;
    private final Float stampWidth;
    private final Float stampRight;
    private final Float stampBottom;
    private final Float stampOpacity;
    private final Float stampAngle;
    private final String pagingSealBase64;
    private final Float pagingSealWidth;
    private final Float pagingSealY;
    private final Float pagingSealOpacity;
    private final PageSize pageSize;
    private final Float pageWidthMm;
    private final Float pageHeightMm;
    private final Orientation orientation;
    private final Float marginTop;
    private final Float marginRight;
    private final Float marginBottom;
    private final Float marginLeft;

    private RenderRequest(Builder b) {
        this.html = b.html;
        this.url = b.url;
        this.headers = b.headers.isEmpty()
                ? Collections.emptyMap()
                : Collections.unmodifiableMap(new LinkedHashMap<>(b.headers));
        this.cookies = b.cookies.isEmpty()
                ? Collections.emptyList()
                : Collections.unmodifiableList(new ArrayList<>(b.cookies));
        this.httpTimeout = b.httpTimeout;
        this.insecure = b.insecure;
        this.pdfTitle = b.pdfTitle;
        this.pdfAuthor = b.pdfAuthor;
        this.pdfSubject = b.pdfSubject;
        this.engine = b.engine;
        this.cdpUrl = b.cdpUrl;
        this.waitForSelector = b.waitForSelector;
        this.waitMs = b.waitMs;
        this.coverHtml = b.coverHtml;
        this.backCoverHtml = b.backCoverHtml;
        this.toc = b.toc;
        this.tocTitle = b.tocTitle;
        this.tocSubtitle = b.tocSubtitle;
        this.tocTheme = b.tocTheme;
        this.tocDepth = b.tocDepth;
        this.tocCss = b.tocCss;
        this.tocHtml = b.tocHtml;
        this.tocHeaderFooter = b.tocHeaderFooter;
        this.tocHeaderHtml = b.tocHeaderHtml;
        this.tocFooterHtml = b.tocFooterHtml;
        this.headerHtml = b.headerHtml;
        this.footerHtml = b.footerHtml;
        this.headerLeft = b.headerLeft;
        this.headerCenter = b.headerCenter;
        this.headerRight = b.headerRight;
        this.headerLine = b.headerLine;
        this.headerSpacing = b.headerSpacing;
        this.footerLeft = b.footerLeft;
        this.footerCenter = b.footerCenter;
        this.footerRight = b.footerRight;
        this.footerLine = b.footerLine;
        this.footerSpacing = b.footerSpacing;
        this.pageOffset = b.pageOffset;
        this.noHeaderOnFirstPage = b.noHeaderOnFirstPage;
        this.noFooterOnFirstPage = b.noFooterOnFirstPage;
        this.watermark = b.watermark;
        this.watermarkOpacity = b.watermarkOpacity;
        this.watermarkAngle = b.watermarkAngle;
        this.watermarkSize = b.watermarkSize;
        this.stampBase64 = b.stampBase64;
        this.stampPages = b.stampPages;
        this.stampWidth = b.stampWidth;
        this.stampRight = b.stampRight;
        this.stampBottom = b.stampBottom;
        this.stampOpacity = b.stampOpacity;
        this.stampAngle = b.stampAngle;
        this.pagingSealBase64 = b.pagingSealBase64;
        this.pagingSealWidth = b.pagingSealWidth;
        this.pagingSealY = b.pagingSealY;
        this.pagingSealOpacity = b.pagingSealOpacity;
        this.pageSize = b.pageSize;
        this.pageWidthMm = b.pageWidthMm;
        this.pageHeightMm = b.pageHeightMm;
        this.orientation = b.orientation;
        this.marginTop = b.marginTop;
        this.marginRight = b.marginRight;
        this.marginBottom = b.marginBottom;
        this.marginLeft = b.marginLeft;
    }

    public static Builder builder(String html) {
        return new Builder().html(html);
    }

    public static Builder builderForUrl(String url) {
        return new Builder().url(url);
    }

    public static Builder builder() {
        return new Builder();
    }

    /**
     * Serializes this request to the exact JSON payload expected by {@code POST /render}.
     */
    public String toJson() {
        return new JsonWriter()
                .field("html", html)
                .field("url", url)
                .field("headers", headers)
                .field("cookies", cookies)
                .field("http_timeout", httpTimeout)
                .field("insecure", insecure)
                .field("pdf_title", pdfTitle)
                .field("pdf_author", pdfAuthor)
                .field("pdf_subject", pdfSubject)
                .field("engine", engine)
                .field("cdp_url", cdpUrl)
                .field("wait_for_selector", waitForSelector)
                .field("wait_ms", waitMs)
                .field("cover_html", coverHtml)
                .field("back_cover_html", backCoverHtml)
                .field("toc", toc)
                .field("toc_title", tocTitle)
                .field("toc_subtitle", tocSubtitle)
                .field("toc_theme", tocTheme)
                .field("toc_depth", tocDepth)
                .field("toc_css", tocCss)
                .field("toc_html", tocHtml)
                .field("toc_header_footer", tocHeaderFooter)
                .field("toc_header_html", tocHeaderHtml)
                .field("toc_footer_html", tocFooterHtml)
                .field("header_html", headerHtml)
                .field("footer_html", footerHtml)
                .field("header_left", headerLeft)
                .field("header_center", headerCenter)
                .field("header_right", headerRight)
                .field("header_line", headerLine)
                .field("header_spacing", headerSpacing)
                .field("footer_left", footerLeft)
                .field("footer_center", footerCenter)
                .field("footer_right", footerRight)
                .field("footer_line", footerLine)
                .field("footer_spacing", footerSpacing)
                .field("page_offset", pageOffset)
                .field("no_header_on_first_page", noHeaderOnFirstPage)
                .field("no_footer_on_first_page", noFooterOnFirstPage)
                .field("watermark", watermark)
                .field("watermark_opacity", watermarkOpacity)
                .field("watermark_angle", watermarkAngle)
                .field("watermark_size", watermarkSize)
                .field("stamp_base64", stampBase64)
                .field("stamp_pages", stampPages)
                .field("stamp_width", stampWidth)
                .field("stamp_right", stampRight)
                .field("stamp_bottom", stampBottom)
                .field("stamp_opacity", stampOpacity)
                .field("stamp_angle", stampAngle)
                .field("paging_seal_base64", pagingSealBase64)
                .field("paging_seal_width", pagingSealWidth)
                .field("paging_seal_y", pagingSealY)
                .field("paging_seal_opacity", pagingSealOpacity)
                .field("page_size", pageSize != null ? pageSize.toJsonValue() : null)
                .field("page_width_mm", pageWidthMm)
                .field("page_height_mm", pageHeightMm)
                .field("orientation", orientation != null ? orientation.toJsonValue() : null)
                .field("margin_top", marginTop)
                .field("margin_right", marginRight)
                .field("margin_bottom", marginBottom)
                .field("margin_left", marginLeft)
                .build();
    }

    public String getHtml() { return html; }
    public String getUrl() { return url; }
    public Map<String, String> getHeaders() { return headers; }
    public List<String> getCookies() { return cookies; }
    public Integer getHttpTimeout() { return httpTimeout; }
    public Boolean getInsecure() { return insecure; }
    public String getPdfTitle() { return pdfTitle; }
    public String getPdfAuthor() { return pdfAuthor; }
    public String getPdfSubject() { return pdfSubject; }
    public String getEngine() { return engine; }
    public String getCdpUrl() { return cdpUrl; }
    public String getWaitForSelector() { return waitForSelector; }
    public Integer getWaitMs() { return waitMs; }
    public String getCoverHtml() { return coverHtml; }
    public String getBackCoverHtml() { return backCoverHtml; }
    public Boolean getToc() { return toc; }
    public String getTocTitle() { return tocTitle; }
    public String getTocSubtitle() { return tocSubtitle; }
    public String getTocTheme() { return tocTheme; }
    public Integer getTocDepth() { return tocDepth; }
    public String getTocCss() { return tocCss; }
    public String getTocHtml() { return tocHtml; }
    public Boolean getTocHeaderFooter() { return tocHeaderFooter; }
    public String getTocHeaderHtml() { return tocHeaderHtml; }
    public String getTocFooterHtml() { return tocFooterHtml; }
    public String getHeaderHtml() { return headerHtml; }
    public String getFooterHtml() { return footerHtml; }
    public String getHeaderLeft() { return headerLeft; }
    public String getHeaderCenter() { return headerCenter; }
    public String getHeaderRight() { return headerRight; }
    public Boolean getHeaderLine() { return headerLine; }
    public Float getHeaderSpacing() { return headerSpacing; }
    public String getFooterLeft() { return footerLeft; }
    public String getFooterCenter() { return footerCenter; }
    public String getFooterRight() { return footerRight; }
    public Boolean getFooterLine() { return footerLine; }
    public Float getFooterSpacing() { return footerSpacing; }
    public Integer getPageOffset() { return pageOffset; }
    public Boolean getNoHeaderOnFirstPage() { return noHeaderOnFirstPage; }
    public Boolean getNoFooterOnFirstPage() { return noFooterOnFirstPage; }
    public String getWatermark() { return watermark; }
    public Float getWatermarkOpacity() { return watermarkOpacity; }
    public Float getWatermarkAngle() { return watermarkAngle; }
    public Float getWatermarkSize() { return watermarkSize; }
    public String getStampBase64() { return stampBase64; }
    public String getStampPages() { return stampPages; }
    public Float getStampWidth() { return stampWidth; }
    public Float getStampRight() { return stampRight; }
    public Float getStampBottom() { return stampBottom; }
    public Float getStampOpacity() { return stampOpacity; }
    public Float getStampAngle() { return stampAngle; }
    public String getPagingSealBase64() { return pagingSealBase64; }
    public Float getPagingSealWidth() { return pagingSealWidth; }
    public Float getPagingSealY() { return pagingSealY; }
    public Float getPagingSealOpacity() { return pagingSealOpacity; }
    public PageSize getPageSize() { return pageSize; }
    public Float getPageWidthMm() { return pageWidthMm; }
    public Float getPageHeightMm() { return pageHeightMm; }
    public Orientation getOrientation() { return orientation; }
    public Float getMarginTop() { return marginTop; }
    public Float getMarginRight() { return marginRight; }
    public Float getMarginBottom() { return marginBottom; }
    public Float getMarginLeft() { return marginLeft; }

    public static final class Builder {
        private String html;
        private String url;
        private final Map<String, String> headers = new LinkedHashMap<>();
        private final List<String> cookies = new ArrayList<>();
        private Integer httpTimeout;
        private Boolean insecure;
        private String pdfTitle;
        private String pdfAuthor;
        private String pdfSubject;
        private String engine;
        private String cdpUrl;
        private String waitForSelector;
        private Integer waitMs;
        private String coverHtml;
        private String backCoverHtml;
        private Boolean toc;
        private String tocTitle;
        private String tocSubtitle;
        private String tocTheme;
        private Integer tocDepth;
        private String tocCss;
        private String tocHtml;
        private Boolean tocHeaderFooter;
        private String tocHeaderHtml;
        private String tocFooterHtml;
        private String headerHtml;
        private String footerHtml;
        private String headerLeft;
        private String headerCenter;
        private String headerRight;
        private Boolean headerLine;
        private Float headerSpacing;
        private String footerLeft;
        private String footerCenter;
        private String footerRight;
        private Boolean footerLine;
        private Float footerSpacing;
        private Integer pageOffset;
        private Boolean noHeaderOnFirstPage;
        private Boolean noFooterOnFirstPage;
        private String watermark;
        private Float watermarkOpacity;
        private Float watermarkAngle;
        private Float watermarkSize;
        private String stampBase64;
        private String stampPages;
        private Float stampWidth;
        private Float stampRight;
        private Float stampBottom;
        private Float stampOpacity;
        private Float stampAngle;
        private String pagingSealBase64;
        private Float pagingSealWidth;
        private Float pagingSealY;
        private Float pagingSealOpacity;
        private PageSize pageSize;
        private Float pageWidthMm;
        private Float pageHeightMm;
        private Orientation orientation;
        private Float marginTop;
        private Float marginRight;
        private Float marginBottom;
        private Float marginLeft;

        private Builder() {
        }

        public Builder html(String html) {
            if (html == null || html.isBlank()) {
                throw new IllegalArgumentException("html must not be null or blank");
            }
            this.html = html;
            return this;
        }

        public Builder url(String url) {
            if (url == null || url.isBlank()) {
                throw new IllegalArgumentException("url must not be null or blank");
            }
            this.url = url;
            return this;
        }

        public Builder header(String name, String value) {
            if (name == null || name.isBlank()) {
                throw new IllegalArgumentException("header name must not be null or blank");
            }
            this.headers.put(name, Objects.requireNonNull(value, "header value must not be null"));
            return this;
        }

        public Builder headers(Map<String, String> headers) {
            if (headers != null) {
                headers.forEach(this::header);
            }
            return this;
        }

        public Builder cookie(String cookie) {
            if (cookie != null && !cookie.isBlank()) {
                this.cookies.add(cookie);
            }
            return this;
        }

        public Builder cookies(List<String> cookies) {
            if (cookies != null) {
                cookies.forEach(this::cookie);
            }
            return this;
        }

        public Builder httpTimeout(int seconds) {
            if (seconds <= 0) {
                throw new IllegalArgumentException("httpTimeout must be positive, got: " + seconds);
            }
            this.httpTimeout = seconds;
            return this;
        }

        public Builder insecure(boolean insecure) {
            this.insecure = insecure;
            return this;
        }

        public Builder pdfTitle(String pdfTitle) {
            this.pdfTitle = pdfTitle;
            return this;
        }

        public Builder pdfAuthor(String pdfAuthor) {
            this.pdfAuthor = pdfAuthor;
            return this;
        }

        public Builder pdfSubject(String pdfSubject) {
            this.pdfSubject = pdfSubject;
            return this;
        }

        public Builder engine(String engine) {
            this.engine = engine;
            return this;
        }

        public Builder cdpUrl(String cdpUrl) {
            this.cdpUrl = cdpUrl;
            return this;
        }

        public Builder waitForSelector(String waitForSelector) {
            this.waitForSelector = waitForSelector;
            return this;
        }

        public Builder waitMs(int waitMs) {
            if (waitMs < 0) {
                throw new IllegalArgumentException("waitMs must be >= 0, got: " + waitMs);
            }
            this.waitMs = waitMs;
            return this;
        }

        public Builder coverHtml(String coverHtml) {
            this.coverHtml = coverHtml;
            return this;
        }

        public Builder backCoverHtml(String backCoverHtml) {
            this.backCoverHtml = backCoverHtml;
            return this;
        }

        public Builder toc(boolean toc) {
            this.toc = toc;
            return this;
        }

        public Builder tocTitle(String tocTitle) {
            this.tocTitle = tocTitle;
            return this;
        }

        public Builder tocSubtitle(String tocSubtitle) {
            this.tocSubtitle = tocSubtitle;
            return this;
        }

        public Builder tocTheme(String tocTheme) {
            this.tocTheme = tocTheme;
            return this;
        }

        public Builder tocDepth(int tocDepth) {
            if (tocDepth < 1 || tocDepth > 3) {
                throw new IllegalArgumentException("tocDepth must be in [1, 3], got: " + tocDepth);
            }
            this.tocDepth = tocDepth;
            return this;
        }

        public Builder tocCss(String tocCss) {
            this.tocCss = tocCss;
            return this;
        }

        public Builder tocHtml(String tocHtml) {
            this.tocHtml = tocHtml;
            return this;
        }

        public Builder tocHeaderFooter(boolean tocHeaderFooter) {
            this.tocHeaderFooter = tocHeaderFooter;
            return this;
        }

        public Builder tocHeaderHtml(String tocHeaderHtml) {
            this.tocHeaderHtml = tocHeaderHtml;
            return this;
        }

        public Builder tocFooterHtml(String tocFooterHtml) {
            this.tocFooterHtml = tocFooterHtml;
            return this;
        }

        public Builder headerHtml(String headerHtml) {
            this.headerHtml = headerHtml;
            return this;
        }

        public Builder footerHtml(String footerHtml) {
            this.footerHtml = footerHtml;
            return this;
        }

        public Builder headerLeft(String headerLeft) {
            this.headerLeft = headerLeft;
            return this;
        }

        public Builder headerCenter(String headerCenter) {
            this.headerCenter = headerCenter;
            return this;
        }

        public Builder headerRight(String headerRight) {
            this.headerRight = headerRight;
            return this;
        }

        public Builder headerLine(boolean headerLine) {
            this.headerLine = headerLine;
            return this;
        }

        public Builder headerSpacing(float mm) {
            this.headerSpacing = mm;
            return this;
        }

        public Builder footerLeft(String footerLeft) {
            this.footerLeft = footerLeft;
            return this;
        }

        public Builder footerCenter(String footerCenter) {
            this.footerCenter = footerCenter;
            return this;
        }

        public Builder footerRight(String footerRight) {
            this.footerRight = footerRight;
            return this;
        }

        public Builder footerLine(boolean footerLine) {
            this.footerLine = footerLine;
            return this;
        }

        public Builder footerSpacing(float mm) {
            this.footerSpacing = mm;
            return this;
        }

        public Builder pageOffset(int pageOffset) {
            this.pageOffset = pageOffset;
            return this;
        }

        public Builder noHeaderOnFirstPage(boolean noHeaderOnFirstPage) {
            this.noHeaderOnFirstPage = noHeaderOnFirstPage;
            return this;
        }

        public Builder noFooterOnFirstPage(boolean noFooterOnFirstPage) {
            this.noFooterOnFirstPage = noFooterOnFirstPage;
            return this;
        }

        public Builder watermark(String watermark) {
            this.watermark = watermark;
            return this;
        }

        public Builder watermarkOpacity(float opacity) {
            requireUnitRange("watermarkOpacity", opacity);
            this.watermarkOpacity = opacity;
            return this;
        }

        public Builder watermarkAngle(float angleDeg) {
            this.watermarkAngle = angleDeg;
            return this;
        }

        public Builder watermarkSize(float sizePt) {
            this.watermarkSize = sizePt;
            return this;
        }

        public Builder stampBase64(String stampBase64) {
            this.stampBase64 = stampBase64;
            return this;
        }

        public Builder stampPages(String stampPages) {
            this.stampPages = stampPages;
            return this;
        }

        public Builder stampWidth(float mm) {
            this.stampWidth = mm;
            return this;
        }

        public Builder stampRight(float mm) {
            this.stampRight = mm;
            return this;
        }

        public Builder stampBottom(float mm) {
            this.stampBottom = mm;
            return this;
        }

        public Builder stampOpacity(float opacity) {
            requireUnitRange("stampOpacity", opacity);
            this.stampOpacity = opacity;
            return this;
        }

        public Builder stampAngle(float angleDeg) {
            this.stampAngle = angleDeg;
            return this;
        }

        public Builder pagingSealBase64(String pagingSealBase64) {
            this.pagingSealBase64 = pagingSealBase64;
            return this;
        }

        public Builder pagingSealWidth(float mm) {
            this.pagingSealWidth = mm;
            return this;
        }

        public Builder pagingSealY(float ratio) {
            requireUnitRange("pagingSealY", ratio);
            this.pagingSealY = ratio;
            return this;
        }

        public Builder pagingSealOpacity(float opacity) {
            requireUnitRange("pagingSealOpacity", opacity);
            this.pagingSealOpacity = opacity;
            return this;
        }

        public Builder pageSize(PageSize pageSize) {
            this.pageSize = Objects.requireNonNull(pageSize, "pageSize must not be null");
            return this;
        }

        public Builder pageWidthMm(float widthMm) {
            if (!Float.isFinite(widthMm) || widthMm <= 0.0f) {
                throw new IllegalArgumentException("pageWidthMm must be positive and finite, got: " + widthMm);
            }
            this.pageWidthMm = widthMm;
            return this;
        }

        public Builder pageHeightMm(float heightMm) {
            if (!Float.isFinite(heightMm) || heightMm <= 0.0f) {
                throw new IllegalArgumentException("pageHeightMm must be positive and finite, got: " + heightMm);
            }
            this.pageHeightMm = heightMm;
            return this;
        }

        public Builder orientation(Orientation orientation) {
            this.orientation = Objects.requireNonNull(orientation, "orientation must not be null");
            return this;
        }

        public Builder marginTop(float mm) {
            this.marginTop = mm;
            return this;
        }

        public Builder marginRight(float mm) {
            this.marginRight = mm;
            return this;
        }

        public Builder marginBottom(float mm) {
            this.marginBottom = mm;
            return this;
        }

        public Builder marginLeft(float mm) {
            this.marginLeft = mm;
            return this;
        }

        public Builder margins(float topMm, float rightMm, float bottomMm, float leftMm) {
            this.marginTop = topMm;
            this.marginRight = rightMm;
            this.marginBottom = bottomMm;
            this.marginLeft = leftMm;
            return this;
        }

        public Builder marginAll(float mm) {
            return margins(mm, mm, mm, mm);
        }

        public RenderRequest build() {
            if ((html == null || html.isBlank()) && (url == null || url.isBlank())) {
                throw new IllegalArgumentException("Either html or url must be provided");
            }
            return new RenderRequest(this);
        }

        private static void requireUnitRange(String name, float value) {
            if (!Float.isFinite(value) || value < 0.0f || value > 1.0f) {
                throw new IllegalArgumentException(name + " must be in [0.0, 1.0], got: " + value);
            }
        }
    }
}
