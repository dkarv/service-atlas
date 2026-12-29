FROM debian:13-slim AS builder
RUN apt-get update && apt-get install -y --no-install-recommends binutils ca-certificates clang curl git libc6-dev
# The installer of the pinned release verifies the checksum of the compiler.
ADD https://raw.githubusercontent.com/anomalyco/blood/v0.0.26/tools/install/install.sh /tmp/install.sh
RUN sh /tmp/install.sh --version 0.0.26
WORKDIR /app
COPY backend ./backend
RUN cd backend && /root/.blood/bin/blood build -o /app/app && mkdir /app/cache

# Distroless image with glibc: CA certificates included, no shell, runs as nonroot
FROM gcr.io/distroless/base-debian13:nonroot
LABEL org.opencontainers.image.source="https://github.com/dkarv/service-atlas" org.opencontainers.image.licenses="MIT"
WORKDIR /app
COPY --from=builder /app/app .
COPY --from=builder --chown=nonroot:nonroot /app/cache ./cache
COPY frontend ./frontend
EXPOSE 8080
CMD ["/app/app"]
