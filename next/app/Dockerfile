# Builds the window of keyrx and shows it on a screen without a monitor. Only
# for machines without WebKitGTK; see docs/rebuild/26-app.md.
FROM rust:1.95-trixie
RUN apt-get update && apt-get install -y --no-install-recommends \
    libwebkit2gtk-4.1-dev xvfb xauth xdotool imagemagick x11-apps dbus-x11 fonts-noto-cjk \
    && rm -rf /var/lib/apt/lists/* \
    && rustup component add clippy rustfmt
ENV HOME=/tmp CARGO_HOME=/work/target/app-docker/cargo CARGO_TARGET_DIR=/work/target/app-docker
WORKDIR /work/next/app/src-tauri
