#!/bin/sh
# Root in the container of smoke/Dockerfile: see ../app-smoke.sh.
set -eu
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq --no-install-recommends "/dist/keyrx-service_${VERSION}_amd64.deb" \
    "/dist/keyrx-app_${VERSION}_amd64.deb" >/tmp/apt.log 2>&1 || { tail -20 /tmp/apt.log; exit 1; }
useradd --create-home --uid "$HOST_UID" tester
# As an administrator sets the unit up, so that the wrapper of the window looks
# for the socket where the unit would have it.
mkdir -p /etc/keyrx /run/keyrx-tester
echo 'KEYRX_KEYBOARD="pretend"' >/etc/keyrx/tester.conf
chown tester /run/keyrx-tester
chmod 700 /run/keyrx-tester
exec su tester -c 'HOST=1 sh /scripts/user.sh'
