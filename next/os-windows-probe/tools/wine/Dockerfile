FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends wine wine64 xvfb xdotool x11-apps imagemagick fonts-noto-cjk procps strace openbox python3 xauth && rm -rf /var/lib/apt/lists/*
RUN useradd -m probe
USER probe
ENV WINEPREFIX=/home/probe/.wine WINEDEBUG=-all LANG=C.UTF-8
RUN xvfb-run -a sh -c 'wineboot -i; wine reg add "HKCU\\Software\\Wine\\Fonts\\Replacements" /v "Yu Gothic UI" /d "Noto Sans CJK JP" /f; wineserver -w'
