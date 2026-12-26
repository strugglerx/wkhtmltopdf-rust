package io.github.wkrs;

/**
 * Unchecked exception raised when a {@code wkrs} HTTP or CLI rendering operation fails.
 */
public class WkrsException extends RuntimeException {

    private final Integer statusCode;
    private final Integer exitCode;

    public WkrsException(String message) {
        super(message);
        this.statusCode = null;
        this.exitCode = null;
    }

    public WkrsException(String message, Throwable cause) {
        super(message, cause);
        this.statusCode = null;
        this.exitCode = null;
    }

    private WkrsException(String message, Integer statusCode, Integer exitCode, Throwable cause) {
        super(message, cause);
        this.statusCode = statusCode;
        this.exitCode = exitCode;
    }

    public static WkrsException httpError(int statusCode, String body) {
        String detail = (body == null || body.isBlank()) ? "<empty body>" : body.trim();
        return new WkrsException(
                "wkrs HTTP error " + statusCode + ": " + detail,
                statusCode,
                null,
                null
        );
    }

    public static WkrsException cliError(int exitCode, String stderr) {
        String detail = (stderr == null || stderr.isBlank()) ? "<empty stderr>" : stderr.trim();
        return new WkrsException(
                "wkrs CLI exited with code " + exitCode + ": " + detail,
                null,
                exitCode,
                null
        );
    }

    /**
     * HTTP status code returned by the server, or {@code null} if not an HTTP error.
     */
    public Integer getStatusCode() {
        return statusCode;
    }

    /**
     * Process exit code returned by the {@code wkrs} binary, or {@code null} if not a CLI error.
     */
    public Integer getExitCode() {
        return exitCode;
    }
}
