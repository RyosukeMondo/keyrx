# Desktops without a screen, for tests/in_front.rs. Built and used by
# scripts/uinput-tests.sh in_front.
FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends \
      dbus foot fonts-dejavu-core kwin-wayland mutter openbox sway xauth xdotool xterm xvfb \
    && rm -rf /var/lib/apt/lists/*
# KWin wants a right that containers do not have (cap_sys_nice). A copy of the
# file has none.
RUN cp /usr/bin/kwin_wayland /tmp/kwin && mv /tmp/kwin /usr/bin/kwin_wayland
