package io.github.wkrs;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Base64;
import java.util.Comparator;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.concurrent.TimeUnit;
import java.util.stream.Stream;

/**
 * CLI-backed client that invokes a local {@code wkrs} binary via {@link ProcessBuilder}.
 * Automatically isolates temporary files per invocation and cleans them up in a {@code finally} block.
 */
public final class WkrsCliClient implements WkrsClient {

    public static final String DEFAULT_BINARY = "wkrs";
    public static final Duration DEFAULT_TIMEOUT = Duration.ofSeconds(60);

    private final String binaryPath;
    private final Duration timeout;
    private final Path fontDir;

    private WkrsCliClient(Builder builder) {
        this.binaryPath = builder.binaryPath;
        this.timeout = builder.timeout;
        this.fontDir = builder.fontDir;
    }

    public static WkrsCliClient create() {
        return builder().build();
    }

    public static WkrsCliClient create(String binaryPath) {
        return builder().binaryPath(binaryPath).build();
    }

    public static Builder builder() {
        return new Builder();
    }

    @Override
    public byte[] renderPdf(RenderRequest request) {
        Objects.requireNonNull(request, "request must not be null");
        Path workDir = createTempDir();
        try {
            String inputArg = (request.getUrl() != null && !request.getUrl().isBlank())
                    ? request.getUrl().trim()
                    : writeUtf8(workDir.resolve("input.html"), request.getHtml()).toString();
            Path outputFile = workDir.resolve("output.pdf");

            List<String> cmd = new ArrayList<>();
            cmd.add(binaryPath);
            cmd.add(inputArg);
            cmd.add(outputFile.toString());

            addOptionalFileArg(cmd, "--cover", workDir, "cover.html", request.getCoverHtml());
            addOptionalFileArg(cmd, "--back-cover", workDir, "back_cover.html", request.getBackCoverHtml());

            if (Boolean.TRUE.equals(request.getToc())) {
                cmd.add("--toc");
            }
            addOptionalArg(cmd, "--toc-title", request.getTocTitle());
            addOptionalArg(cmd, "--toc-subtitle", request.getTocSubtitle());
            addOptionalArg(cmd, "--toc-theme", request.getTocTheme());
            addOptionalArg(cmd, "--toc-depth", request.getTocDepth());
            addOptionalFileArg(cmd, "--toc-css", workDir, "toc.css", request.getTocCss());
            addOptionalFileArg(cmd, "--toc-html", workDir, "toc.html", request.getTocHtml());
            if (Boolean.TRUE.equals(request.getTocHeaderFooter())) {
                cmd.add("--toc-header-footer");
            }
            addOptionalFileArg(cmd, "--toc-header-html", workDir, "toc_header.html", request.getTocHeaderHtml());
            addOptionalFileArg(cmd, "--toc-footer-html", workDir, "toc_footer.html", request.getTocFooterHtml());

            addOptionalFileArg(cmd, "--header-html", workDir, "header.html", request.getHeaderHtml());
            addOptionalFileArg(cmd, "--footer-html", workDir, "footer.html", request.getFooterHtml());
            addOptionalArg(cmd, "--header-left", request.getHeaderLeft());
            addOptionalArg(cmd, "--header-center", request.getHeaderCenter());
            addOptionalArg(cmd, "--header-right", request.getHeaderRight());
            if (Boolean.TRUE.equals(request.getHeaderLine())) {
                cmd.add("--header-line");
            }
            addOptionalArg(cmd, "--header-spacing", request.getHeaderSpacing());

            addOptionalArg(cmd, "--footer-left", request.getFooterLeft());
            addOptionalArg(cmd, "--footer-center", request.getFooterCenter());
            addOptionalArg(cmd, "--footer-right", request.getFooterRight());
            if (Boolean.TRUE.equals(request.getFooterLine())) {
                cmd.add("--footer-line");
            }
            addOptionalArg(cmd, "--footer-spacing", request.getFooterSpacing());

            addOptionalArg(cmd, "--page-offset", request.getPageOffset());
            if (Boolean.TRUE.equals(request.getNoHeaderOnFirstPage())) {
                cmd.add("--no-header-on-first-page");
            }
            if (Boolean.TRUE.equals(request.getNoFooterOnFirstPage())) {
                cmd.add("--no-footer-on-first-page");
            }

            addOptionalArg(cmd, "--watermark", request.getWatermark());
            addOptionalArg(cmd, "--watermark-opacity", request.getWatermarkOpacity());
            addOptionalArg(cmd, "--watermark-angle", request.getWatermarkAngle());
            addOptionalArg(cmd, "--watermark-size", request.getWatermarkSize());

            if (request.getStampBase64() != null) {
                Path stampFile = writeBase64Png(workDir.resolve("stamp.png"), request.getStampBase64(), "stampBase64");
                cmd.add("--stamp");
                cmd.add(stampFile.toString());
            }
            addOptionalArg(cmd, "--stamp-pages", request.getStampPages());
            addOptionalArg(cmd, "--stamp-width", request.getStampWidth());
            addOptionalArg(cmd, "--stamp-right", request.getStampRight());
            addOptionalArg(cmd, "--stamp-bottom", request.getStampBottom());
            addOptionalArg(cmd, "--stamp-opacity", request.getStampOpacity());
            addOptionalArg(cmd, "--stamp-angle", request.getStampAngle());

            if (request.getPagingSealBase64() != null) {
                Path sealFile = writeBase64Png(
                        workDir.resolve("paging_seal.png"),
                        request.getPagingSealBase64(),
                        "pagingSealBase64"
                );
                cmd.add("--paging-seal");
                cmd.add(sealFile.toString());
            }
            addOptionalArg(cmd, "--paging-seal-width", request.getPagingSealWidth());
            addOptionalArg(cmd, "--paging-seal-y", request.getPagingSealY());
            addOptionalArg(cmd, "--paging-seal-opacity", request.getPagingSealOpacity());

            addOptionalArg(cmd, "--pdf-title", request.getPdfTitle());
            addOptionalArg(cmd, "--pdf-author", request.getPdfAuthor());
            addOptionalArg(cmd, "--pdf-subject", request.getPdfSubject());
            addEngineArgs(cmd, request.getEngine(), request.getCdpUrl(), request.getWaitForSelector(), request.getWaitMs());
            addHttpArgs(
                    cmd,
                    request.getHeaders(),
                    request.getCookies(),
                    request.getHttpTimeout(),
                    request.getInsecure()
            );

            addPageArgs(
                    cmd,
                    request.getPageSize(),
                    request.getPageWidthMm(),
                    request.getPageHeightMm(),
                    request.getOrientation(),
                    request.getMarginTop(),
                    request.getMarginRight(),
                    request.getMarginBottom(),
                    request.getMarginLeft()
            );

            if (fontDir != null) {
                cmd.add("--font-dir");
                cmd.add(fontDir.toString());
            }

            runProcess(cmd);
            return readOutputFile(outputFile, null);
        } finally {
            deleteQuietly(workDir);
        }
    }

    @Override
    public byte[] renderImage(ImageRequest request) {
        Objects.requireNonNull(request, "request must not be null");
        ImageFormat format = request.getFormat() != null ? request.getFormat() : ImageFormat.PNG;
        Path workDir = createTempDir();
        try {
            String inputArg = (request.getUrl() != null && !request.getUrl().isBlank())
                    ? request.getUrl().trim()
                    : writeUtf8(workDir.resolve("input.html"), request.getHtml()).toString();
            Path outputFile = workDir.resolve("output" + format.extension());
            Path fallbackPage1 = workDir.resolve("output-1" + format.extension());

            List<String> cmd = new ArrayList<>();
            cmd.add(binaryPath);
            cmd.add(inputArg);
            cmd.add(outputFile.toString());

            cmd.add("--format");
            cmd.add(format.toCliValue());
            addOptionalArg(cmd, "--dpi", request.getDpi());
            addOptionalArg(cmd, "--quality", request.getQuality());
            addOptionalArg(cmd, "--png-compression", request.getPngCompression());
            if (Boolean.TRUE.equals(request.getLongImage())) {
                cmd.add("--long-image");
            }
            addOptionalArg(cmd, "--page", request.getPage());

            addEngineArgs(cmd, request.getEngine(), request.getCdpUrl(), request.getWaitForSelector(), request.getWaitMs());
            addHttpArgs(
                    cmd,
                    request.getHeaders(),
                    request.getCookies(),
                    request.getHttpTimeout(),
                    request.getInsecure()
            );

            addPageArgs(
                    cmd,
                    request.getPageSize(),
                    request.getPageWidthMm(),
                    request.getPageHeightMm(),
                    request.getOrientation(),
                    request.getMarginTop(),
                    request.getMarginRight(),
                    request.getMarginBottom(),
                    request.getMarginLeft()
            );

            if (fontDir != null) {
                cmd.add("--font-dir");
                cmd.add(fontDir.toString());
            }

            runProcess(cmd);
            return readOutputFile(outputFile, fallbackPage1);
        } finally {
            deleteQuietly(workDir);
        }
    }

    @Override
    public boolean health() {
        List<String> cmd = List.of(binaryPath, "--version");
        try {
            ProcessResult result = exec(cmd);
            return result.exitCode == 0;
        } catch (WkrsException e) {
            return false;
        }
    }

    public String getBinaryPath() {
        return binaryPath;
    }

    private static void addEngineArgs(
            List<String> cmd,
            String engine,
            String cdpUrl,
            String waitForSelector,
            Integer waitMs
    ) {
        addOptionalArg(cmd, "--engine", engine);
        addOptionalArg(cmd, "--cdp-url", cdpUrl);
        addOptionalArg(cmd, "--wait-for-selector", waitForSelector);
        addOptionalArg(cmd, "--wait-ms", waitMs);
    }

    private static void addHttpArgs(
            List<String> cmd,
            Map<String, String> headers,
            List<String> cookies,
            Integer httpTimeout,
            Boolean insecure
    ) {
        if (headers != null) {
            headers.forEach((k, v) -> {
                if (k != null && !k.isBlank() && v != null) {
                    cmd.add("--custom-header");
                    cmd.add(k + ": " + v);
                }
            });
        }
        if (cookies != null) {
            for (String cookie : cookies) {
                if (cookie != null && !cookie.isBlank()) {
                    cmd.add("--cookie");
                    cmd.add(cookie);
                }
            }
        }
        addOptionalArg(cmd, "--http-timeout", httpTimeout);
        if (Boolean.TRUE.equals(insecure)) {
            cmd.add("--insecure");
        }
    }

    private void addPageArgs(
            List<String> cmd,
            PageSize pageSize,
            Float pageWidthMm,
            Float pageHeightMm,
            Orientation orientation,
            Float marginTop,
            Float marginRight,
            Float marginBottom,
            Float marginLeft
    ) {
        if (pageSize != null) {
            cmd.add("--page-size");
            cmd.add(pageSize.toCliValue());
        }
        addOptionalArg(cmd, "--page-width", pageWidthMm);
        addOptionalArg(cmd, "--page-height", pageHeightMm);
        if (orientation != null) {
            cmd.add("--orientation");
            cmd.add(orientation.toCliValue());
        }
        addOptionalArg(cmd, "--margin-top", marginTop);
        addOptionalArg(cmd, "--margin-right", marginRight);
        addOptionalArg(cmd, "--margin-bottom", marginBottom);
        addOptionalArg(cmd, "--margin-left", marginLeft);
    }

    private static void addOptionalArg(List<String> cmd, String flag, Object value) {
        if (value != null) {
            cmd.add(flag);
            cmd.add(String.valueOf(value));
        }
    }

    private static void addOptionalFileArg(
            List<String> cmd,
            String flag,
            Path workDir,
            String fileName,
            String content
    ) {
        if (content != null) {
            Path file = writeUtf8(workDir.resolve(fileName), content);
            cmd.add(flag);
            cmd.add(file.toString());
        }
    }

    private void runProcess(List<String> cmd) {
        ProcessResult result = exec(cmd);
        if (result.exitCode != 0) {
            throw WkrsException.cliError(result.exitCode, result.stderr);
        }
    }

    private ProcessResult exec(List<String> cmd) {
        ProcessBuilder pb = new ProcessBuilder(cmd);
        Process process;
        try {
            process = pb.start();
        } catch (IOException e) {
            throw new WkrsException("Failed to start wkrs binary '" + binaryPath + "': " + e.getMessage(), e);
        }

        // Drain stdout and stderr concurrently so the child never blocks on full OS pipes.
        StreamGobbler stdoutGobbler = new StreamGobbler(process.getInputStream());
        StreamGobbler stderrGobbler = new StreamGobbler(process.getErrorStream());
        Thread stdoutThread = new Thread(stdoutGobbler, "wkrs-cli-stdout");
        Thread stderrThread = new Thread(stderrGobbler, "wkrs-cli-stderr");
        stdoutThread.setDaemon(true);
        stderrThread.setDaemon(true);
        stdoutThread.start();
        stderrThread.start();

        try {
            boolean finished = process.waitFor(timeout.toMillis(), TimeUnit.MILLISECONDS);
            if (!finished) {
                process.destroyForcibly();
                throw new WkrsException("wkrs CLI timed out after " + timeout.toMillis() + " ms");
            }
            stdoutThread.join(1000);
            stderrThread.join(1000);
            return new ProcessResult(process.exitValue(), stderrGobbler.toUtf8String());
        } catch (InterruptedException e) {
            process.destroyForcibly();
            Thread.currentThread().interrupt();
            throw new WkrsException("Interrupted while waiting for wkrs CLI process", e);
        }
    }

    private static Path createTempDir() {
        try {
            return Files.createTempDirectory("wkrs-java-");
        } catch (IOException e) {
            throw new WkrsException("Failed to create temporary directory for wkrs CLI", e);
        }
    }

    private static Path writeUtf8(Path path, String content) {
        try {
            return Files.writeString(path, content, StandardCharsets.UTF_8);
        } catch (IOException e) {
            throw new WkrsException("Failed to write temporary input file " + path, e);
        }
    }

    private static Path writeBase64Png(Path path, String base64OrDataUri, String fieldName) {
        String payload = base64OrDataUri;
        int commaIdx = payload.indexOf(',');
        if (commaIdx >= 0) {
            payload = payload.substring(commaIdx + 1);
        }
        byte[] decoded;
        try {
            decoded = Base64.getMimeDecoder().decode(payload.trim());
        } catch (IllegalArgumentException e) {
            throw new WkrsException("Invalid Base64 PNG payload in " + fieldName, e);
        }
        try {
            return Files.write(path, decoded);
        } catch (IOException e) {
            throw new WkrsException("Failed to write temporary image file " + path, e);
        }
    }

    private static byte[] readOutputFile(Path primary, Path fallback) {
        Path target = primary;
        if (!Files.exists(primary) && fallback != null && Files.exists(fallback)) {
            target = fallback;
        }
        if (!Files.exists(target)) {
            throw new WkrsException("wkrs CLI succeeded but did not produce expected output file: " + primary);
        }
        try {
            return Files.readAllBytes(target);
        } catch (IOException e) {
            throw new WkrsException("Failed to read wkrs output file " + target, e);
        }
    }

    private static void deleteQuietly(Path dir) {
        if (dir == null || !Files.exists(dir)) {
            return;
        }
        try (Stream<Path> walk = Files.walk(dir)) {
            walk.sorted(Comparator.reverseOrder()).forEach(path -> {
                try {
                    Files.deleteIfExists(path);
                } catch (IOException ignored) {
                    // Best-effort cleanup of temp directory.
                }
            });
        } catch (IOException ignored) {
            // Best-effort cleanup of temp directory.
        }
    }

    private static final class ProcessResult {
        final int exitCode;
        final String stderr;

        ProcessResult(int exitCode, String stderr) {
            this.exitCode = exitCode;
            this.stderr = stderr;
        }
    }

    private static final class StreamGobbler implements Runnable {
        private final InputStream in;
        private final ByteArrayOutputStream buffer = new ByteArrayOutputStream();

        StreamGobbler(InputStream in) {
            this.in = in;
        }

        @Override
        public void run() {
            byte[] chunk = new byte[4096];
            try {
                int n;
                while ((n = in.read(chunk)) != -1) {
                    buffer.write(chunk, 0, n);
                }
            } catch (IOException ignored) {
                // Stream closed when process exits or is killed.
            }
        }

        String toUtf8String() {
            return buffer.toString(StandardCharsets.UTF_8);
        }
    }

    public static final class Builder {
        private String binaryPath = DEFAULT_BINARY;
        private Duration timeout = DEFAULT_TIMEOUT;
        private Path fontDir;

        public Builder binaryPath(String binaryPath) {
            if (binaryPath == null || binaryPath.isBlank()) {
                throw new IllegalArgumentException("binaryPath must not be null or blank");
            }
            this.binaryPath = binaryPath;
            return this;
        }

        public Builder timeout(Duration timeout) {
            this.timeout = Objects.requireNonNull(timeout, "timeout must not be null");
            return this;
        }

        public Builder fontDir(Path fontDir) {
            this.fontDir = fontDir;
            return this;
        }

        public WkrsCliClient build() {
            return new WkrsCliClient(this);
        }
    }
}
