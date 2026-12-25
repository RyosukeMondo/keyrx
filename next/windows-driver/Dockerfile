# SPDX-License-Identifier: MIT OR AGPL-3.0-or-later
# The tools of build.sh and vm/sign.sh. Everything runs in it without network.
FROM debian:stable-slim
RUN apt-get update && apt-get install -y --no-install-recommends \
    clang clang-tools lld llvm openssl osslsigncode wine wine64 && rm -rf /var/lib/apt/lists/*
ENV LLVM=-19 WINEDEBUG=-all
