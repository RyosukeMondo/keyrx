# Builds the Tauri app (next/app) for Linux and, through cargo-xwin, for Windows,
# with webkit2gtk in the image instead of on the machine. Ubuntu 22.04: the
# oldest system with webkit2gtk 4.1, so the program runs there and later.
FROM ubuntu:22.04
ARG RUST_VERSION
ARG CARGO_XWIN_VERSION
ENV DEBIAN_FRONTEND=noninteractive RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo \
    PATH=/opt/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
RUN apt-get update \
    && apt-get install -y --no-install-recommends build-essential ca-certificates curl \
        pkg-config file clang lld llvm libwebkit2gtk-4.1-dev libgtk-3-dev \
        libayatana-appindicator3-dev librsvg2-dev libxdo-dev libssl-dev \
    && rm -rf /var/lib/apt/lists/*
# cargo-xwin calls these by their plain names.
RUN for t in clang-cl lld-link llvm-lib llvm-rc; do \
        f=$(ls /usr/lib/llvm-*/bin/$t 2>/dev/null | head -1); \
        [ -z "$f" ] || ln -sf "$f" /usr/local/bin/$t; \
    done
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
    | sh -s -- -y --profile minimal --default-toolchain "$RUST_VERSION" \
    && rustup target add x86_64-pc-windows-msvc \
    && cargo install --locked cargo-xwin --version "$CARGO_XWIN_VERSION" \
    && chmod -R a+rX /opt/rustup /opt/cargo
