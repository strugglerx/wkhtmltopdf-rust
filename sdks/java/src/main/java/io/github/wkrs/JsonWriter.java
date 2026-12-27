package io.github.wkrs;

import java.util.List;
import java.util.Map;

/**
 * Minimal, zero-dependency JSON object writer with strict RFC 8259 string escaping.
 * Package-private helper for serializing {@link RenderRequest} and {@link ImageRequest}.
 */
final class JsonWriter {

    private final StringBuilder sb = new StringBuilder(256);
    private boolean firstField = true;

    JsonWriter() {
        sb.append('{');
    }

    JsonWriter field(String name, String value) {
        if (value == null) {
            return this;
        }
        writeKey(name);
        writeString(value);
        return this;
    }

    JsonWriter field(String name, Boolean value) {
        if (value == null) {
            return this;
        }
        writeKey(name);
        sb.append(value.booleanValue() ? "true" : "false");
        return this;
    }

    JsonWriter field(String name, Integer value) {
        if (value == null) {
            return this;
        }
        writeKey(name);
        sb.append(value.intValue());
        return this;
    }

    JsonWriter field(String name, Float value) {
        if (value == null) {
            return this;
        }
        float v = value.floatValue();
        if (!Float.isFinite(v)) {
            throw new IllegalArgumentException("JSON numeric field '" + name + "' must be finite, got: " + v);
        }
        writeKey(name);
        sb.append(v);
        return this;
    }

    JsonWriter field(String name, Map<String, String> value) {
        if (value == null || value.isEmpty()) {
            return this;
        }
        writeKey(name);
        sb.append('{');
        boolean first = true;
        for (Map.Entry<String, String> entry : value.entrySet()) {
            if (entry.getKey() == null || entry.getValue() == null) {
                continue;
            }
            if (!first) {
                sb.append(',');
            }
            first = false;
            writeString(entry.getKey());
            sb.append(':');
            writeString(entry.getValue());
        }
        sb.append('}');
        return this;
    }

    JsonWriter field(String name, List<String> value) {
        if (value == null || value.isEmpty()) {
            return this;
        }
        writeKey(name);
        sb.append('[');
        boolean first = true;
        for (String item : value) {
            if (item == null) {
                continue;
            }
            if (!first) {
                sb.append(',');
            }
            first = false;
            writeString(item);
        }
        sb.append(']');
        return this;
    }

    String build() {
        return sb.append('}').toString();
    }

    private void writeKey(String name) {
        if (!firstField) {
            sb.append(',');
        }
        firstField = false;
        writeString(name);
        sb.append(':');
    }

    private void writeString(String value) {
        sb.append('"');
        int len = value.length();
        for (int i = 0; i < len; i++) {
            char ch = value.charAt(i);
            switch (ch) {
                case '"':
                    sb.append("\\\"");
                    break;
                case '\\':
                    sb.append("\\\\");
                    break;
                case '\b':
                    sb.append("\\b");
                    break;
                case '\f':
                    sb.append("\\f");
                    break;
                case '\n':
                    sb.append("\\n");
                    break;
                case '\r':
                    sb.append("\\r");
                    break;
                case '\t':
                    sb.append("\\t");
                    break;
                default:
                    if (ch < 0x20) {
                        sb.append(String.format("\\u%04x", (int) ch));
                    } else {
                        sb.append(ch);
                    }
                    break;
            }
        }
        sb.append('"');
    }

    /**
     * Escapes a single string value into a quoted JSON string literal.
     * Useful for unit testing escaping rules directly.
     */
    static String quote(String value) {
        JsonWriter w = new JsonWriter();
        w.sb.setLength(0);
        w.writeString(value);
        return w.sb.toString();
    }
}
