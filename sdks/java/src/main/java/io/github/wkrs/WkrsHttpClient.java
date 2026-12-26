package io.github.wkrs;

import java.io.IOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.Objects;

/**
 * Zero-dependency HTTP client for {@code wkrs --serve} backed by JDK 11 {@link HttpClient}.
 * Thread-safe and designed to be reused across requests.
 */
public final class WkrsHttpClient implements WkrsClient {

    public static final Duration DEFAULT_CONNECT_TIMEOUT = Duration.ofSeconds(5);
    public static final Duration DEFAULT_REQUEST_TIMEOUT = Duration.ofSeconds(60);

    private final String baseUrl;
    private final Duration requestTimeout;
    private final HttpClient httpClient;

    private WkrsHttpClient(Builder builder) {
        this.baseUrl = normalizeBaseUrl(builder.baseUrl);
        this.requestTimeout = builder.requestTimeout;
        this.httpClient = builder.httpClient != null
                ? builder.httpClient
                : HttpClient.newBuilder()
                        .connectTimeout(builder.connectTimeout)
                        .build();
    }

    public static WkrsHttpClient create(String baseUrl) {
        return builder(baseUrl).build();
    }

    public static Builder builder(String baseUrl) {
        return new Builder(baseUrl);
    }

    @Override
    public byte[] renderPdf(RenderRequest request) {
        Objects.requireNonNull(request, "request must not be null");
        return postJson("/render", request.toJson(), "application/pdf");
    }

    @Override
    public byte[] renderImage(ImageRequest request) {
        Objects.requireNonNull(request, "request must not be null");
        ImageFormat format = request.getFormat() != null ? request.getFormat() : ImageFormat.PNG;
        return postJson("/render-image", request.toJson(), format.contentType());
    }

    @Override
    public boolean health() {
        HttpRequest req = HttpRequest.newBuilder()
                .uri(URI.create(baseUrl + "/health"))
                .timeout(requestTimeout)
                .GET()
                .build();
        try {
            HttpResponse<String> resp = httpClient.send(req, HttpResponse.BodyHandlers.ofString(StandardCharsets.UTF_8));
            return resp.statusCode() >= 200 && resp.statusCode() < 300;
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            throw new WkrsException("Interrupted while checking wkrs health at " + baseUrl, e);
        } catch (IOException e) {
            return false;
        }
    }

    public String getBaseUrl() {
        return baseUrl;
    }

    private byte[] postJson(String path, String jsonBody, String acceptMime) {
        HttpRequest req = HttpRequest.newBuilder()
                .uri(URI.create(baseUrl + path))
                .timeout(requestTimeout)
                .header("Content-Type", "application/json; charset=utf-8")
                .header("Accept", acceptMime)
                .POST(HttpRequest.BodyPublishers.ofString(jsonBody, StandardCharsets.UTF_8))
                .build();

        try {
            HttpResponse<byte[]> resp = httpClient.send(req, HttpResponse.BodyHandlers.ofByteArray());
            int status = resp.statusCode();
            byte[] body = resp.body();
            if (status < 200 || status >= 300) {
                String text = body != null ? new String(body, StandardCharsets.UTF_8) : "";
                throw WkrsException.httpError(status, text);
            }
            return body != null ? body : new byte[0];
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            throw new WkrsException("Interrupted while calling wkrs " + path, e);
        } catch (IOException e) {
            throw new WkrsException("Failed to call wkrs " + baseUrl + path + ": " + e.getMessage(), e);
        }
    }

    private static String normalizeBaseUrl(String raw) {
        if (raw == null || raw.isBlank()) {
            throw new IllegalArgumentException("baseUrl must not be null or blank");
        }
        String trimmed = raw.trim();
        while (trimmed.endsWith("/")) {
            trimmed = trimmed.substring(0, trimmed.length() - 1);
        }
        URI uri = URI.create(trimmed);
        if (uri.getScheme() == null || uri.getHost() == null) {
            throw new IllegalArgumentException("baseUrl must include scheme and host, got: " + raw);
        }
        return trimmed;
    }

    public static final class Builder {
        private final String baseUrl;
        private Duration connectTimeout = DEFAULT_CONNECT_TIMEOUT;
        private Duration requestTimeout = DEFAULT_REQUEST_TIMEOUT;
        private HttpClient httpClient;

        private Builder(String baseUrl) {
            this.baseUrl = baseUrl;
        }

        public Builder connectTimeout(Duration connectTimeout) {
            this.connectTimeout = Objects.requireNonNull(connectTimeout, "connectTimeout must not be null");
            return this;
        }

        public Builder requestTimeout(Duration requestTimeout) {
            this.requestTimeout = Objects.requireNonNull(requestTimeout, "requestTimeout must not be null");
            return this;
        }

        public Builder httpClient(HttpClient httpClient) {
            this.httpClient = Objects.requireNonNull(httpClient, "httpClient must not be null");
            return this;
        }

        public WkrsHttpClient build() {
            return new WkrsHttpClient(this);
        }
    }
}
