package io.github.wkrs;

/**
 * Page orientation supported by {@code wkrs}.
 */
public enum Orientation {
    PORTRAIT("portrait"),
    LANDSCAPE("landscape");

    private final String value;

    Orientation(String value) {
        this.value = value;
    }

    public String toJsonValue() {
        return value;
    }

    public String toCliValue() {
        return value;
    }
}
