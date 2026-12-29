# Container image for the platform (host + bundled module packs + built web shell).
# Build from the repository root: docker build -f deploy/docker/Dockerfile -t rustarr:dev .
FROM node:22-bookworm-slim AS node

FROM rust:1-bookworm AS build
COPY --from=node /usr/local /usr/local
RUN npm install -g pnpm@10.20.0
WORKDIR /src
COPY . .
RUN pnpm install --frozen-lockfile && pnpm -C web run build
RUN cargo build --release -p pf-host \
 && cargo xtask pack --release --out /out/packs \
 && cp target/release/platform /out/platform

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates tzdata util-linux \
 && rm -rf /var/lib/apt/lists/*
COPY --from=build /out/platform /usr/local/bin/platform
COPY --from=build /out/packs /opt/platform/packs
COPY --from=build /src/web/shell/build /opt/platform/shell
COPY deploy/docker/entrypoint.sh /usr/local/bin/entrypoint.sh
ENV PF_DATA_DIR=/config \
    PF_BIND=0.0.0.0:8484 \
    PF_SHELL_DIR=/opt/platform/shell \
    PF_MODULE_SOURCE=file:///opt/platform/packs \
    PF_ALLOW_UNSIGNED=1 \
    PF_ENV=dev \
    PUID=99 PGID=100
EXPOSE 8484
VOLUME /config
ENTRYPOINT ["/usr/local/bin/entrypoint.sh"]
