package io.github.wkrs;

import com.sun.net.httpserver.HttpServer;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

import java.io.IOException;
import java.io.OutputStream;
import java.net.InetSocketAddress;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.concurrent.atomic.AtomicReference;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

class WkrsClientTest {

    private static final byte[] FAKE_PDF = "%PDF-1.7\nfake".getBytes(StandardCharsets.US_ASCII);
    private static final byte[] FAKE_PNG = new byte[]{(byte) 0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A};
    private static final byte[] FAKE_JPEG = new byte[]{(byte) 0xFF, (byte) 0xD8, (byte) 0xFF, (byte) 0xE0};

    private HttpServer server;
    private WkrsHttpClient client;
    private AtomicReference<String> lastPath;
    private AtomicReference<String> lastContentType;
    private AtomicReference<String> lastBody;
    private AtomicReference<Integer> nextStatus;
    private AtomicReference<byte[]> nextResponse;

    @BeforeEach
    void setUp() throws IOException {
        lastPath = new AtomicReference<>();
        lastContentType = new AtomicReference<>();
        lastBody = new AtomicReference<>();
        nextStatus = new AtomicReference<>(200);
        nextResponse = new AtomicReference<>(FAKE_PDF);

        server = HttpServer.create(new InetSocketAddress("127.0.0.1", 0), 0);
        server.createContext("/health", exchange -> {
            lastPath.set(exchange.getRequestURI().getPath());
            byte[] payload = "ok".getBytes(StandardCharsets.UTF_8);
            exchange.sendResponseHeaders(nextStatus.get(), payload.length);
            try (OutputStream out = exchange.getResponseBody()) {
                out.write(payload);
            }
        });
        server.createContext("/render", exchange -> {
            lastPath.set(exchange.getRequestURI().getPath());
            lastContentType.set(exchange.getRequestHeaders().getFirst("Content-Type"));
            lastBody.set(new String(exchange.getRequestBody().readAllBytes(), StandardCharsets.UTF_8));
            byte[] payload = nextResponse.get();
            exchange.getResponseHeaders().add("Content-Type", "application/pdf");
            exchange.sendResponseHeaders(nextStatus.get(), payload.length);
            try (OutputStream out = exchange.getResponseBody()) {
                out.write(payload);
            }
        });
        server.createContext("/render-image", exchange -> {
            lastPath.set(exchange.getRequestURI().getPath());
            lastContentType.set(exchange.getRequestHeaders().getFirst("Content-Type"));
            lastBody.set(new String(exchange.getRequestBody().readAllBytes(), StandardCharsets.UTF_8));
            byte[] payload = nextResponse.get();
            exchange.getResponseHeaders().add("Content-Type", "image/png");
            exchange.sendResponseHeaders(nextStatus.get(), payload.length);
            try (OutputStream out = exchange.getResponseBody()) {
                out.write(payload);
            }
        });
        server.start();

        int port = server.getAddress().getPort();
        client = WkrsHttpClient.builder("http://127.0.0.1:" + port + "/")
                .connectTimeout(Duration.ofSeconds(2))
                .requestTimeout(Duration.ofSeconds(5))
                .build();
    }

    @AfterEach
    void tearDown() {
        if (server != null) {
            server.stop(0);
        }
    }

    @Test
    void healthReturnsTrueOn200AndFalseOn503() {
        assertTrue(client.health());
        assertEquals("/health", lastPath.get());

        nextStatus.set(503);
        assertFalse(client.health());
    }

    @Test
    void healthReturnsFalseWhenServerUnreachable() {
        WkrsHttpClient bad = WkrsHttpClient.builder("http://127.0.0.1:1")
                .connectTimeout(Duration.ofMillis(300))
                .requestTimeout(Duration.ofMillis(300))
                .build();
        assertFalse(bad.health());
    }

    @Test
    void renderPdfSerializesAllFieldsAndReturnsPdfBytes() {
        nextResponse.set(FAKE_PDF);

        RenderRequest req = RenderRequest.builder("<h1>年度报告 \"2026\"</h1>\n<p>路径: C:\\temp</p>")
                .coverHtml("<div>封面</div>")
                .backCoverHtml("<div>封底</div>")
                .toc(true)
                .tocTitle("目录")
                .tocDepth(2)
                .tocCss(".toc { color: #333; }")
                .tocHtml("<div>{{toc_title}}{{toc_items}}</div>")
                .headerHtml("<div>页眉</div>")
                .footerHtml("<div>页脚</div>")
                .headerLeft("左")
                .headerCenter("中")
                .headerRight("右")
                .headerLine(true)
                .headerSpacing(5.0f)
                .footerLeft("FL")
                .footerCenter("FC")
                .footerRight("FR")
                .footerLine(true)
                .footerSpacing(6.0f)
                .pageOffset(1)
                .noHeaderOnFirstPage(true)
                .noFooterOnFirstPage(true)
                .watermark("内部资料")
                .watermarkOpacity(0.15f)
                .watermarkAngle(-30.0f)
                .watermarkSize(24.0f)
                .stampBase64("data:image/png;base64,AAAA")
                .stampPages("last")
                .stampWidth(40.0f)
                .stampRight(20.0f)
                .stampBottom(20.0f)
                .stampOpacity(0.85f)
                .stampAngle(-6.0f)
                .pagingSealBase64("BBBB")
                .pagingSealWidth(38.0f)
                .pagingSealY(0.5f)
                .pagingSealOpacity(0.9f)
                .pageSize(PageSize.LETTER)
                .orientation(Orientation.LANDSCAPE)
                .margins(10.0f, 12.0f, 14.0f, 16.0f)
                .build();

        byte[] pdf = client.renderPdf(req);
        assertArrayEquals(FAKE_PDF, pdf);
        assertEquals("/render", lastPath.get());
        assertTrue(lastContentType.get().startsWith("application/json"));

        String json = lastBody.get();
        assertTrue(json.contains("\"html\":\"<h1>年度报告 \\\"2026\\\"</h1>\\n<p>路径: C:\\\\temp</p>\""));
        assertTrue(json.contains("\"cover_html\":\"<div>封面</div>\""));
        assertTrue(json.contains("\"back_cover_html\":\"<div>封底</div>\""));
        assertTrue(json.contains("\"toc\":true"));
        assertTrue(json.contains("\"toc_title\":\"目录\""));
        assertTrue(json.contains("\"toc_depth\":2"));
        assertTrue(json.contains("\"header_line\":true"));
        assertTrue(json.contains("\"footer_line\":true"));
        assertTrue(json.contains("\"page_offset\":1"));
        assertTrue(json.contains("\"no_header_on_first_page\":true"));
        assertTrue(json.contains("\"no_footer_on_first_page\":true"));
        assertTrue(json.contains("\"watermark\":\"内部资料\""));
        assertTrue(json.contains("\"stamp_base64\":\"data:image/png;base64,AAAA\""));
        assertTrue(json.contains("\"stamp_pages\":\"last\""));
        assertTrue(json.contains("\"paging_seal_base64\":\"BBBB\""));
        assertTrue(json.contains("\"page_size\":\"LETTER\""));
        assertTrue(json.contains("\"orientation\":\"landscape\""));
        assertTrue(json.contains("\"margin_top\":10.0"));
        assertTrue(json.contains("\"margin_right\":12.0"));
        assertTrue(json.contains("\"margin_bottom\":14.0"));
        assertTrue(json.contains("\"margin_left\":16.0"));
    }

    @Test
    void renderImagePngAndJpegContracts() {
        nextResponse.set(FAKE_PNG);
        ImageRequest pngReq = ImageRequest.builder("<p>中文快照</p>")
                .format(ImageFormat.PNG)
                .dpi(144.0f)
                .longImage(true)
                .pageSize(PageSize.A4)
                .orientation(Orientation.PORTRAIT)
                .marginAll(8.0f)
                .build();

        byte[] png = client.renderImage(pngReq);
        assertArrayEquals(FAKE_PNG, png);
        assertEquals("/render-image", lastPath.get());
        String pngJson = lastBody.get();
        assertTrue(pngJson.contains("\"format\":\"png\""));
        assertTrue(pngJson.contains("\"dpi\":144.0"));
        assertTrue(pngJson.contains("\"long_image\":true"));
        assertTrue(pngJson.contains("\"page_size\":\"A4\""));
        assertTrue(pngJson.contains("\"orientation\":\"portrait\""));
        assertTrue(pngJson.contains("\"margin_top\":8.0"));
        assertFalse(pngJson.contains("\"quality\""));
        assertFalse(pngJson.contains("\"page\":"));

        nextResponse.set(FAKE_JPEG);
        ImageRequest jpgReq = ImageRequest.builder("<p>Page 2</p>")
                .format(ImageFormat.JPEG)
                .dpi(96.0f)
                .quality(85)
                .page(2)
                .build();
        byte[] jpg = client.renderImage(jpgReq);
        assertArrayEquals(FAKE_JPEG, jpg);
        String jpgJson = lastBody.get();
        assertTrue(jpgJson.contains("\"format\":\"jpeg\""));
        assertTrue(jpgJson.contains("\"quality\":85"));
        assertTrue(jpgJson.contains("\"page\":2"));
    }

    @Test
    void renderErrorPropagatesStatusAndBody() {
        nextStatus.set(400);
        nextResponse.set("empty HTML input".getBytes(StandardCharsets.UTF_8));

        WkrsException ex = assertThrows(
                WkrsException.class,
                () -> client.renderPdf(RenderRequest.builder("<p>ok</p>").build())
        );
        assertEquals(400, ex.getStatusCode());
        assertNull(ex.getExitCode());
        assertTrue(ex.getMessage().contains("empty HTML input"));
    }

    @Test
    void jsonEscapingHandlesCjkQuotesBackslashesAndControlChars() {
        String quoted = JsonWriter.quote("中文\"引\\用\t\r\n\b\f\u0001\u001f");
        assertEquals("\"中文\\\"引\\\\用\\t\\r\\n\\b\\f\\u0001\\u001f\"", quoted);
    }

    @Test
    void requestValidationRejectsInvalidInputs() {
        assertThrows(IllegalArgumentException.class, () -> RenderRequest.builder("   "));
        assertThrows(IllegalArgumentException.class, () -> RenderRequest.builder("<p>x</p>").tocDepth(4));
        assertThrows(IllegalArgumentException.class, () -> RenderRequest.builder("<p>x</p>").watermarkOpacity(1.5f));
        assertThrows(IllegalArgumentException.class, () -> ImageRequest.builder("<p>x</p>").quality(0));
        assertThrows(IllegalArgumentException.class, () -> ImageRequest.builder("<p>x</p>").quality(101));
        assertThrows(IllegalArgumentException.class, () -> ImageRequest.builder("<p>x</p>").dpi(0f));
        assertThrows(IllegalArgumentException.class, () -> ImageRequest.builder("<p>x</p>").page(0));
    }

    @Test
    void cliClientHealthReturnsFalseForMissingBinary() {
        WkrsCliClient missing = WkrsCliClient.create("/nonexistent/wkrs-binary-check");
        assertFalse(missing.health());
        WkrsException ex = assertThrows(
                WkrsException.class,
                () -> missing.renderPdf(RenderRequest.builder("<p>hi</p>").build())
        );
        assertTrue(ex.getMessage().contains("Failed to start wkrs binary"));
    }
}
