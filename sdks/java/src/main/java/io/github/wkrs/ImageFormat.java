package io.github.wkrs;

/**
 * Raster image output formats supported by {@code wkrs} ({@code POST /render-image} and CLI).
 */
public enum ImageFormat {
    PNG("png", "image/png", ".png"),
    JPEG("jpeg", "image/jpeg", ".jpg");

    private final String value;
    private final String contentType;
    private final String extension;

    ImageFormat(String value, String contentType, String extension) {
        this.value = value;
        this.contentType = contentType;
        this.extension = extension;
    }

    public String toJsonValue() {
        return value;
    }

    public String toCliValue() {
        return value;
    }

    public String contentType() {
        return contentType;
    }

    public String extension() {
        return extension;
    }
}
