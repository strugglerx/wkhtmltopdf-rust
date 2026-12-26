package io.github.wkrs;

import java.util.Objects;

/**
 * Request payload for raster image rendering via {@code wkrs} ({@code POST /render-image} or CLI).
 */
public final class ImageRequest {

    private final String html;
    private final ImageFormat format;
    private final Float dpi;
    private final Integer quality;
    private final Boolean longImage;
    private final Integer page;
    private final PageSize pageSize;
    private final Float pageWidthMm;
    private final Float pageHeightMm;
    private final Orientation orientation;
    private final Float marginTop;
    private final Float marginRight;
    private final Float marginBottom;
    private final Float marginLeft;

    private ImageRequest(Builder b) {
        this.html = b.html;
        this.format = b.format;
        this.dpi = b.dpi;
        this.quality = b.quality;
        this.longImage = b.longImage;
        this.page = b.page;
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
        return new Builder(html);
    }

    /**
     * Serializes this request to the exact JSON payload expected by {@code POST /render-image}.
     */
    public String toJson() {
        return new JsonWriter()
                .field("html", html)
                .field("format", format != null ? format.toJsonValue() : null)
                .field("dpi", dpi)
                .field("quality", quality)
                .field("long_image", longImage)
                .field("page", page)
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
    public ImageFormat getFormat() { return format; }
    public Float getDpi() { return dpi; }
    public Integer getQuality() { return quality; }
    public Boolean getLongImage() { return longImage; }
    public Integer getPage() { return page; }
    public PageSize getPageSize() { return pageSize; }
    public Float getPageWidthMm() { return pageWidthMm; }
    public Float getPageHeightMm() { return pageHeightMm; }
    public Orientation getOrientation() { return orientation; }
    public Float getMarginTop() { return marginTop; }
    public Float getMarginRight() { return marginRight; }
    public Float getMarginBottom() { return marginBottom; }
    public Float getMarginLeft() { return marginLeft; }

    public static final class Builder {
        private final String html;
        private ImageFormat format;
        private Float dpi;
        private Integer quality;
        private Boolean longImage;
        private Integer page;
        private PageSize pageSize;
        private Float pageWidthMm;
        private Float pageHeightMm;
        private Orientation orientation;
        private Float marginTop;
        private Float marginRight;
        private Float marginBottom;
        private Float marginLeft;

        private Builder(String html) {
            if (html == null || html.isBlank()) {
                throw new IllegalArgumentException("html must not be null or blank");
            }
            this.html = html;
        }

        public Builder format(ImageFormat format) {
            this.format = Objects.requireNonNull(format, "format must not be null");
            return this;
        }

        public Builder dpi(float dpi) {
            if (!Float.isFinite(dpi) || dpi <= 0.0f) {
                throw new IllegalArgumentException("dpi must be positive and finite, got: " + dpi);
            }
            this.dpi = dpi;
            return this;
        }

        public Builder quality(int quality) {
            if (quality < 1 || quality > 100) {
                throw new IllegalArgumentException("quality must be in [1, 100], got: " + quality);
            }
            this.quality = quality;
            return this;
        }

        public Builder longImage(boolean longImage) {
            this.longImage = longImage;
            return this;
        }

        public Builder page(int page) {
            if (page < 1) {
                throw new IllegalArgumentException("page must be >= 1 (1-based), got: " + page);
            }
            this.page = page;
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

        public ImageRequest build() {
            return new ImageRequest(this);
        }
    }
}
