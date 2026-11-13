#!/bin/sh
# Install or update openstick-webui-rust on a stick over SSH.
# Usage: scripts/install.sh [user@host] [path/to/openstick-webui]
# The account needs passwordless sudo (the OpenStick image default).
set -eu
HOST=${1:-user@192.168.5.1}
HERE=$(dirname "$(realpath "$0")")/..
BIN=${2:-$HERE/rust/target/aarch64-unknown-linux-musl/release/openstick-webui}
[ -f "$BIN" ] || { echo "binary not found: $BIN (build it or download a release)" >&2; exit 1; }

scp -q "$BIN" "$HERE/deploy/openstick-webui.service" "$HERE/README.md" "$HOST:/tmp/"
ssh "$HOST" 'set -e
  sudo -n install -d -m 700 /var/lib/openstick-webui
  sudo -n install -d -m 755 /usr/local/share/openstick-webui
  if [ -f /usr/local/bin/openstick-webui ]; then sudo -n cp -a /usr/local/bin/openstick-webui /usr/local/bin/openstick-webui.prev; fi
  sudo -n install -m 755 /tmp/openstick-webui /usr/local/bin/openstick-webui
  sudo -n install -m 644 /tmp/openstick-webui.service /etc/systemd/system/openstick-webui.service
  sudo -n install -m 644 /tmp/README.md /usr/local/share/openstick-webui/README.md
  rm -f /tmp/openstick-webui /tmp/openstick-webui.service /tmp/README.md
  sudo -n systemctl daemon-reload
  sudo -n systemctl enable openstick-webui >/dev/null
  sudo -n systemctl restart openstick-webui
  sleep 2; systemctl is-active openstick-webui'
echo "Open https://${HOST#*@} and sign in with your Debian account."
