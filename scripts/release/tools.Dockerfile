# The tools that build and look into packages, so nothing is installed on the
# machine. Used through tools.sh.
FROM debian:stable-slim@sha256:09afc6087a444deec19abd798c3329eb75ced50e45e37455e4fe638ef4bc84db
RUN apt-get update \
    && apt-get install -y --no-install-recommends nsis p7zip-full lintian appstream \
        desktop-file-utils \
    && rm -rf /var/lib/apt/lists/*
