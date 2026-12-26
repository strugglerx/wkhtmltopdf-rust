import io.github.wkrs.ImageFormat;
import io.github.wkrs.ImageRequest;
import io.github.wkrs.Orientation;
import io.github.wkrs.PageSize;
import io.github.wkrs.RenderRequest;
import io.github.wkrs.WkrsCliClient;
import io.github.wkrs.WkrsClient;
import io.github.wkrs.WkrsHttpClient;

import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;

/**
 * Minimal runnable example showing HTTP and CLI usage for both PDF and PNG export.
 *
 * <p>Run after {@code mvn compile}:
 * <pre>{@code
 * java -cp target/classes examples/DemoExample.java http
 * java -cp target/classes examples/DemoExample.java cli /path/to/wkrs
 * }</pre>
 */
public final class DemoExample {

    private static final String SAMPLE_HTML =
            "<!DOCTYPE html>"
            + "<html lang=\"zh-CN\">"
            + "<head><meta charset=\"utf-8\"><style>"
            + "body { font-family: sans-serif; color: #1e293b; }"
            + "h1 { color: #0f766e; }"
            + "</style></head>"
            + "<body>"
            + "<h1>wkrs Java SDK 演示报告</h1>"
            + "<p>支持零依赖 HTTP 服务模式与本地 CLI 模式，输出矢量 PDF 及高清 PNG/JPEG。</p>"
            + "</body></html>";

    public static void main(String[] args) throws Exception {
        String mode = args.length > 0 ? args[0] : "http";

        WkrsClient client;
        if ("cli".equalsIgnoreCase(mode)) {
            String binary = args.length > 1 ? args[1] : "wkrs";
            client = WkrsCliClient.builder()
                    .binaryPath(binary)
                    .timeout(Duration.ofSeconds(60))
                    .build();
        } else {
            String baseUrl = args.length > 1 ? args[1] : "http://127.0.0.1:8080";
            client = WkrsHttpClient.builder(baseUrl)
                    .connectTimeout(Duration.ofSeconds(5))
                    .requestTimeout(Duration.ofSeconds(60))
                    .build();
        }

        if (!client.health()) {
            throw new IllegalStateException("wkrs backend is not healthy (mode=" + mode + ")");
        }

        byte[] pdf = client.renderPdf(RenderRequest.builder(SAMPLE_HTML)
                .pageSize(PageSize.A4)
                .orientation(Orientation.PORTRAIT)
                .margins(18, 16, 18, 16)
                .headerCenter("wkrs Java SDK")
                .headerLine(true)
                .footerCenter("第 {{page}} 页 / 共 {{pages}} 页")
                .watermark("DEMO")
                .watermarkOpacity(0.10f)
                .build());
        Files.write(Path.of("demo-output.pdf"), pdf);

        byte[] png = client.renderImage(ImageRequest.builder(SAMPLE_HTML)
                .format(ImageFormat.PNG)
                .dpi(144.0f)
                .longImage(true)
                .pageSize(PageSize.A4)
                .build());
        Files.write(Path.of("demo-output.png"), png);

        System.out.printf("Rendered demo-output.pdf (%d bytes) and demo-output.png (%d bytes)%n",
                pdf.length, png.length);
    }
}
