# A desktop without a monitor for app-smoke.sh. It has nothing of the build: the
# .deb files have to bring what the window needs.
FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends \
    xvfb xauth xdotool x11-utils imagemagick dbus-x11 fonts-noto-cjk
