# syntax=docker/dockerfile:1

# --- Stage 1: Build pure-Rust wkrs release binary ---
FROM rust:1-slim-bookworm AS builder

WORKDIR /src

# Copy workspace manifests, license, and crates
COPY Cargo.toml Cargo.lock LICENSE ./
COPY crates ./crates

# Build stripped LTO release binary (pure-Rust rustls, zero Chromium/Qt deps)
RUN cargo build --release --locked --bin wkrs

# --- Stage 2: Minimal runtime image with built-in SIL OFL 1.1 CJK font ---
FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --create-home wkrs \
    && mkdir -p /usr/share/fonts/noto

COPY --from=builder /src/target/release/wkrs /usr/local/bin/wkrs
COPY examples/wasm-demo/fonts/noto-sans-sc-subset.ttf /usr/share/fonts/noto/noto-sans-sc-subset.ttf
COPY examples/wasm-demo/fonts/OFL-LICENSE.txt /usr/share/fonts/noto/OFL-LICENSE.txt

USER wkrs
WORKDIR /home/wkrs

EXPOSE 8080

ENTRYPOINT ["wkrs"]
CMD ["--serve", "--host", "0.0.0.0", "--port", "8080", "--font-dir", "/usr/share/fonts/noto"]
