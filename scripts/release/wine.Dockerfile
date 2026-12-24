# Wine, to try the Windows files on Linux. Not Windows: see wine-check.sh.
FROM debian:stable-slim@sha256:09afc6087a444deec19abd798c3329eb75ced50e45e37455e4fe638ef4bc84db
RUN dpkg --add-architecture i386 \
    && apt-get update \
    && apt-get install -y --no-install-recommends wine wine64 wine32:i386 \
    && rm -rf /var/lib/apt/lists/*
