# A system with systemd as process 1, for boot-smoke.sh. No udevd runs in it: a
# container shares the devices of the computer, and they are left alone.
ARG BASE=ubuntu:22.04
FROM ${BASE}
RUN apt-get update && apt-get install -y --no-install-recommends \
    systemd systemd-sysv udev dbus python3 \
    && systemctl mask systemd-udevd.service systemd-udevd-kernel.socket \
        systemd-udevd-control.socket systemd-udev-trigger.service \
        systemd-modules-load.service getty.target console-getty.service
ENV container=docker
STOPSIGNAL SIGRTMIN+3
CMD ["/sbin/init"]
