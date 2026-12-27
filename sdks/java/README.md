# wkrs Java SDK

Zero-runtime-dependency **Java 11+** SDK for [`wkhtmltopdf-rust`](../../README.md) (`wkrs`).  
Supports both **HTTP server mode** (`wkrs --serve`) via JDK 11's built-in `java.net.http.HttpClient` and **local CLI mode** via `ProcessBuilder`, for **PDF** and **PNG/JPEG** rendering.

## Maven Dependency

```xml
<dependency>
    <groupId>io.github.wkrs</groupId>
    <artifactId>wkrs-java-sdk</artifactId>
    <version>0.7.0</version>
</dependency>
```

Install locally from this directory:

```bash
cd sdks/java && mvn clean install
```

## HTTP Mode (`wkrs --serve`)

```java
import io.github.wkrs.*;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;

WkrsClient client = WkrsHttpClient.builder("http://127.0.0.1:8080")
        .connectTimeout(Duration.ofSeconds(5))
        .requestTimeout(Duration.ofSeconds(60))
        .build();

if (!client.health()) {
    throw new IllegalStateException("wkrs server is unavailable");
}

// 1. Render PDF (POST /render)
byte[] pdf = client.renderPdf(RenderRequest.builder("<h1>年度报告</h1>")
        .pageSize(PageSize.A4)
        .orientation(Orientation.PORTRAIT)
        .margins(18, 16, 18, 16)
        .toc(true)
        .tocTitle("目录")
        .tocDepth(2)
        .headerCenter("内部报告")
        .headerLine(true)
        .watermark("CONFIDENTIAL")
        .watermarkOpacity(0.12f)
        .build());
Files.write(Path.of("report.pdf"), pdf);

// 2. Render PNG / JPEG long image (POST /render-image, incl. 58mm/80mm thermal receipts & 100x180 labels)
byte[] png = client.renderImage(ImageRequest.builder("<h1>80mm 小票</h1>")
        .pageSize(PageSize.RECEIPT_80) // or RECEIPT_58, LABEL_100X180, or pageWidthMm/pageHeightMm
        .format(ImageFormat.PNG)
        .dpi(203.0f)
        .longImage(true)
        .build());
Files.write(Path.of("snapshot.png"), png);

// 3. Render an authenticated HTTP/HTTPS URL directly (same-origin auth isolation;
//    use .engine("cdp") + .waitForSelector(...) for dynamic Vue/React/ECharts SPAs)
byte[] urlPdf = client.renderPdf(RenderRequest.builderForUrl("https://intranet.corp.local/reports/q4")
        .header("Authorization", "Bearer secret")
        .cookie("sid=abc123")
        .httpTimeout(20)
        .insecure(true)
        .pdfTitle("Q4 Executive Report")
        .pdfAuthor("Platform Team")
        .engine("native") // or "cdp" with .waitForSelector(".chart-ready").waitMs(800)
        .toc(true)
        .build());
Files.write(Path.of("remote_report.pdf"), urlPdf);
```

## CLI Mode

```java
WkrsClient client = WkrsCliClient.builder()
        .binaryPath("/usr/local/bin/wkrs")
        .timeout(Duration.ofSeconds(60))
        .fontDir(Path.of("/usr/share/fonts")) // optional
        .build();

byte[] pdf = client.renderPdf(RenderRequest.builder("<h1>Hello wkrs</h1>").build());
byte[] jpeg = client.renderImage(ImageRequest.builder("<h1>Hello</h1>")
        .format(ImageFormat.JPEG)
        .dpi(144.0f)
        .quality(88)
        .page(1)
        .build());
```

Temporary input/output files (including Base64-decoded stamp/seal PNGs) are isolated per invocation and automatically removed in a `finally` block.

## Spring Boot Integration

```java
import io.github.wkrs.WkrsClient;
import io.github.wkrs.WkrsHttpClient;
import org.springframework.beans.factory.annotation.Value;
import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;
import java.time.Duration;

@Configuration
public class WkrsConfig {

    @Bean
    public WkrsClient wkrsClient(@Value("${wkrs.url:http://127.0.0.1:8080}") String url) {
        return WkrsHttpClient.builder(url)
                .connectTimeout(Duration.ofSeconds(5))
                .requestTimeout(Duration.ofSeconds(60))
                .build();
    }
}
```

## Error Handling

All failures throw the unchecked `WkrsException`:

- `ex.getStatusCode()` — HTTP status code returned by `wkrs --serve` (non-2xx responses).
- `ex.getExitCode()` — process exit code when invoking the local `wkrs` CLI binary.

## Running Tests

```bash
cd sdks/java && mvn test
```
