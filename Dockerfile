FROM rust:1-alpine AS builder
WORKDIR /app
COPY backend ./backend
COPY frontend ./frontend
# No Cargo: a single file with only the standard library, the frontend is embedded with include_bytes!.
RUN rustc --edition 2024 -C opt-level=3 -C strip=symbols -o app backend/main.rs && mkdir cache

# The standard library has no TLS and no signal handling: curl makes the HTTPS requests, tini stops on SIGTERM.
FROM alpine:3.22
RUN apk add --no-cache curl tini
WORKDIR /app
COPY --from=builder /app/app .
COPY --from=builder --chown=nobody /app/cache ./cache
USER nobody
EXPOSE 8080
ENTRYPOINT ["/sbin/tini", "--"]
CMD ["/app/app"]
