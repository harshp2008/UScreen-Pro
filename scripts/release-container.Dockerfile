# scripts/release-container.Dockerfile: the two machines a release is compiled on (scripts/build-release.sh).
#
#   portable      Ubuntu 22.04 (glibc 2.35): the daemon, the pen menu, the desktop app, the plain capture helper,
#                 and the packaging tools. What it builds runs on that and anything newer.
#   helper-vaapi  Ubuntu 24.04: the capture helper with its own H.264 encoder, which links libavcodec 60.

FROM node:22-bookworm-slim AS node

FROM ubuntu:24.04 AS helper-vaapi
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    build-essential pkg-config binutils libavcodec-dev libavutil-dev libva-dev libdrm-dev libx11-dev libxrandr-dev

FROM ubuntu:22.04 AS portable
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    build-essential pkg-config git curl ca-certificates file binutils fakeroot rpm \
    libssl-dev libudev-dev libdbus-1-dev libdrm-dev libx11-dev libxrandr-dev \
    libgtk-3-dev libgtk-4-dev libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev
COPY --from=node /usr/local/bin/node /usr/local/bin/node
COPY --from=node /usr/local/lib/node_modules /usr/local/lib/node_modules
RUN ln -s ../lib/node_modules/npm/bin/npm-cli.js /usr/local/bin/npm
ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo
RUN curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable \
    && chmod -R a+rwX /opt/rustup /opt/cargo
ENV PATH=/opt/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
