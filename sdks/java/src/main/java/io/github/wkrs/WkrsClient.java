package io.github.wkrs;

/**
 * Common client contract for rendering HTML/CSS to PDF or raster images with {@code wkrs}.
 */
public interface WkrsClient {

    /**
     * Renders HTML to a vector PDF document.
     *
     * @param request PDF rendering options and HTML payload
     * @return raw PDF bytes
     * @throws WkrsException on transport, HTTP, CLI, or rendering failure
     */
    byte[] renderPdf(RenderRequest request);

    /**
     * Renders HTML to a raster image (PNG or JPEG).
     *
     * @param request image rendering options and HTML payload
     * @return raw PNG or JPEG bytes
     * @throws WkrsException on transport, HTTP, CLI, or rendering failure
     */
    byte[] renderImage(ImageRequest request);

    /**
     * Checks whether the underlying {@code wkrs} server or CLI binary is healthy and reachable.
     *
     * @return {@code true} if healthy, {@code false} otherwise
     */
    boolean health();
}
