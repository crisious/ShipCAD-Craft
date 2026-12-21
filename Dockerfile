FROM rust:bookworm AS builder
RUN apt-get update && apt-get install -y --no-install-recommends \
    pkg-config libxkbcommon-dev libwayland-dev libgl1-mesa-dev libxcb1-dev libssl-dev \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY src/ src/
COPY assets/ assets/
COPY web/ web/
RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates curl fonts-nanum libxkbcommon0 libx11-6 libx11-xcb1 libxcb1 \
    libwayland-client0 libegl1 libgl1 libssl3 && rm -rf /var/lib/apt/lists/* \
    && useradd --uid 10001 --home-dir /data --create-home --shell /usr/sbin/nologin shipcad \
    && test -r /usr/share/fonts/truetype/nanum/NanumGothic.ttf
COPY --from=builder /build/target/release/shipcad-ai /usr/local/bin/shipcad-ai
USER shipcad
WORKDIR /data
ENV SHIPCAD_LISTEN=0.0.0.0:8787 SHIPCAD_DATA_DIR=/data
EXPOSE 8787
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD curl --fail --silent http://127.0.0.1:8787/healthz || exit 1
ENTRYPOINT ["/usr/local/bin/shipcad-ai", "--web"]
