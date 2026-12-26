package io.github.wkrs;

/**
 * Target page sizes supported by {@code wkrs}.
 */
public enum PageSize {
    A4("A4", "a4"),
    LETTER("LETTER", "letter"),
    LEGAL("LEGAL", "legal"),
    A3("A3", "a3"),
    A5("A5", "a5");

    private final String jsonValue;
    private final String cliValue;

    PageSize(String jsonValue, String cliValue) {
        this.jsonValue = jsonValue;
        this.cliValue = cliValue;
    }

    public String toJsonValue() {
        return jsonValue;
    }

    public String toCliValue() {
        return cliValue;
    }
}
