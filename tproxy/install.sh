#!/bin/sh
# Copy the modules to the stick and register them. Usage: tproxy/install.sh [user@host]
set -e
H=${1:-user@192.168.5.1}; D=$(dirname "$(realpath "$0")")/modules
cd "$D" && sha256sum -c --quiet SHA256SUMS && scp -q ./*.ko SHA256SUMS "$H:/tmp/"
ssh "$H" 'set -e; cd /tmp; sha256sum -c --quiet SHA256SUMS
  M=/lib/modules/$(uname -r)/updates/tproxy; sudo mkdir -p $M; sudo install -m644 nf_*.ko nft_*.ko xt_*.ko $M/
  sudo depmod -a; for m in nft_tproxy nft_socket xt_TPROXY xt_socket; do sudo modprobe $m; done; lsmod | grep -E "tproxy|socket"'
