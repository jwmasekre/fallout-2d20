# The web server and its pages: docs/web.md. Built from the repository's root:
#   docker build -f tools/web/Dockerfile .
# Nobody's characters are in it: the game arrives from the GM's app.

# the site's pages (the same for every processor, so built once)
FROM --platform=$BUILDPLATFORM node:26-bookworm-slim AS pages
WORKDIR /web
COPY web/package.json web/package-lock.json ./
RUN npm ci
COPY web .
RUN npm run check && npm run build

# the app for browsers
FROM --platform=$BUILDPLATFORM rust:1.90-trixie AS app
RUN apt-get update && apt-get install -y --no-install-recommends clang llvm && rm -rf /var/lib/apt/lists/*
RUN rustup target add wasm32-unknown-unknown && cargo install trunk --locked --version 0.21.14
WORKDIR /src
COPY . .
RUN cd crates/app/web && trunk build --locked --dist /app

# the server, for the processor it will run on (on a PC, for both kinds; on an
# ARM computer only for itself)
FROM --platform=$BUILDPLATFORM rust:1.90-bookworm AS server
ARG TARGETARCH
RUN apt-get update && apt-get install -y --no-install-recommends gcc-aarch64-linux-gnu libc6-dev-arm64-cross && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY . .
ENV CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc
RUN case "$TARGETARCH" in arm64) t=aarch64 ;; amd64) t=x86_64 ;; *) echo "not for $TARGETARCH"; exit 1 ;; esac \
 && t=$t-unknown-linux-gnu && rustup target add $t \
 && cargo build --locked --release -p fallout_server --target $t \
 && mkdir -p /out/data && cp target/$t/release/fallout_server /out/

FROM --platform=$BUILDPLATFORM debian:bookworm-slim AS site
COPY --from=pages /web/build /site
COPY --from=app /app /site/app
# sent as they are to browsers that take gzip, which is all of them
RUN find /site -type f \( -name '*.wasm' -o -name '*.js' -o -name '*.css' -o -name '*.svg' \) -exec gzip -9 -k {} +

# no shell and no other programs; it runs as an ordinary user
FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=server /out/fallout_server /fallout_server
COPY --from=site /site /site
COPY --from=server --chown=nonroot:nonroot /out/data /data
ENV FALLOUT_DATA=/data FALLOUT_WEB=/site FALLOUT_LISTEN=0.0.0.0:8420
VOLUME /data
EXPOSE 8420
HEALTHCHECK --interval=30s --timeout=5s --start-period=30s CMD ["/fallout_server", "health"]
ENTRYPOINT ["/fallout_server"]
