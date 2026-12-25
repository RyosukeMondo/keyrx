# Where everything for Linux is built, so the programs ask for no newer glibc
# than Ubuntu 22.04 has, on any machine, and webkit2gtk and Node.js are not
# installed on it. Used through container.sh.
FROM ubuntu:22.04@sha256:f8094bc50f643efc04935a4bc01e4050c7e117cfaefc6653c8215aa876f7762f
ARG RUST_VERSION
ARG CARGO_XWIN_VERSION
ARG WASM_PACK_VERSION
ARG NODE_VERSION
ARG NODE_SHA256
ARG PNPM_VERSION
ENV DEBIAN_FRONTEND=noninteractive RUSTUP_HOME=/opt/rustup \
    PATH=/opt/cargo/bin:/opt/node/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
RUN apt-get update \
    && apt-get install -y --no-install-recommends build-essential ca-certificates curl \
        xz-utils python3 dpkg-dev pkg-config file clang lld llvm \
        libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev \
        libxdo-dev libssl-dev \
    && rm -rf /var/lib/apt/lists/*
# cargo-xwin calls these by their plain names.
RUN for t in clang-cl lld-link llvm-lib llvm-rc; do \
        f=$(ls /usr/lib/llvm-*/bin/$t 2>/dev/null | head -1); \
        [ -z "$f" ] || ln -sf "$f" /usr/local/bin/$t; \
    done
RUN curl --proto '=https' -sSfLo /tmp/node.tar.xz \
        "https://nodejs.org/dist/v$NODE_VERSION/node-v$NODE_VERSION-linux-x64.tar.xz" \
    && echo "$NODE_SHA256  /tmp/node.tar.xz" | sha256sum -c - \
    && mkdir /opt/node && tar -xJf /tmp/node.tar.xz -C /opt/node --strip-components=1 \
    && rm /tmp/node.tar.xz && npm install -g "pnpm@$PNPM_VERSION"
RUN export CARGO_HOME=/opt/cargo \
    && curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
        | sh -s -- -y --profile minimal --default-toolchain "$RUST_VERSION" \
    && rustup target add x86_64-pc-windows-msvc wasm32-unknown-unknown \
    && cargo install --locked cargo-xwin --version "$CARGO_XWIN_VERSION" \
    && cargo install --locked wasm-pack --version "$WASM_PACK_VERSION" \
    && rm -rf /opt/cargo/registry \
    && chmod -R a+rX /opt/rustup /opt/cargo
