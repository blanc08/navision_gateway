# syntax=docker/dockerfile:1

FROM rust:1.100-bookworm AS builder

WORKDIR /app

COPY Cargo.toml Cargo.lock ./
COPY src ./src

RUN cargo build --release

FROM debian:bookworm-slim AS runtime

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    curl \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

COPY --from=builder /app/target/release/navision_gateway /app/navision_gateway
RUN mkdir -p /app/public /app/resources/views /app/storage/logs

ENV APP_ENV=production
ENV APP_DEBUG=false
ENV APP_BASE_PATH=/app
ENV SERVER_HOST=0.0.0.0
ENV SERVER_PORT=8000
ENV SESSION_DRIVER=memory
ENV CACHE_STORE=memory
ENV QUEUE_CONNECTION=sync
ENV BROADCAST_CONNECTION=discard
ENV FEATURE_STORE=memory
ENV WORKFLOW_STORE=memory
ENV OTEL_SDK_DISABLED=true

EXPOSE 8000

HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD curl -fsS http://127.0.0.1:8000/up || exit 1

CMD ["/app/navision_gateway"]
