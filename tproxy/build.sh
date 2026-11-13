#!/bin/sh
# Rebuild the TPROXY/socket netfilter modules for the stick's kernel
# (postmarketOS linux-postmarketos-qcom-msm8916 6.6-r5, "6.6.0-msm8916 #6").
# Usage: tproxy/build.sh WORKDIR   (needs Docker; output in WORKDIR/modules)
set -e
W=$(realpath "${1:?workdir}"); HERE=$(dirname "$(realpath "$0")")
mkdir -p "$W"; cp "$HERE/device.config" "$HERE/nf_udp_lookup_compat.h" "$W/"
[ -f "$W/linux.tar.gz" ] || curl -fL -o "$W/linux.tar.gz" \
  https://github.com/msm8916-mainline/linux/archive/refs/tags/v6.6-msm8916.tar.gz
echo "5fbbdf333412667e0a0e38dcc7e83f640bd5a1e0b07e1c7786ff3e18f17b9cdec088936263d68986b3869ee305cfcecdf22970134ca8fb8d2a2769874a5a4676  $W/linux.tar.gz" | sha512sum -c -
docker run --rm -v "$W:/w" alpine:3.20 sh -euc '
apk add -q bash build-base bc bison flex perl openssl-dev elfutils-dev linux-headers \
  gcc-aarch64-none-elf binutils-aarch64-none-elf findutils diffutils >/dev/null
rm -rf /w/src && mkdir /w/src && tar xzf /w/linux.tar.gz -C /w/src --strip-components=1
cd /w/src && cp /w/device.config .config && cp /w/nf_udp_lookup_compat.h include/net/
export ARCH=arm64 CROSS_COMPILE=aarch64-none-elf- KBUILD_MODPOST_WARN=1 KBUILD_BUILD_VERSION=6
for o in NF_SOCKET_IPV4 NF_SOCKET_IPV6 NF_TPROXY_IPV4 NF_TPROXY_IPV6 NFT_TPROXY NFT_SOCKET \
         NETFILTER_XT_TARGET_TPROXY NETFILTER_XT_MATCH_SOCKET; do scripts/config -m $o; done
make -s olddefconfig && make -s modules_prepare
for f in net/ipv4/netfilter/nf_socket_ipv4.c net/ipv4/netfilter/nf_tproxy_ipv4.c \
         net/ipv6/netfilter/nf_socket_ipv6.c net/ipv6/netfilter/nf_tproxy_ipv6.c; do
  printf "#include <linux/module.h>\n#include <net/nf_udp_lookup_compat.h>\n" | cat - $f > $f.new && mv $f.new $f
done
make -s M=net/ipv4/netfilter nf_socket_ipv4.ko nf_tproxy_ipv4.ko
make -s M=net/ipv6/netfilter nf_socket_ipv6.ko nf_tproxy_ipv6.ko
make -s M=net/netfilter nft_tproxy.ko nft_socket.ko xt_TPROXY.ko xt_socket.ko
rm -rf /w/modules && mkdir /w/modules
cp net/ipv4/netfilter/nf_*_ipv4.ko net/ipv6/netfilter/nf_*_ipv6.ko net/netfilter/nft_tproxy.ko \
   net/netfilter/nft_socket.ko net/netfilter/xt_TPROXY.ko net/netfilter/xt_socket.ko /w/modules/
cd /w/modules && aarch64-none-elf-strip --strip-debug *.ko && sha256sum *.ko > SHA256SUMS
chmod -R a+rwX /w/modules'
