# TPROXY modules for the OpenStick 6.6 kernel

The OpenStick kernel (postmarketOS `linux-postmarketos-qcom-msm8916` 6.6, `6.6.0-msm8916 #6`) is built without `NF_TPROXY_*`, `NFT_TPROXY`, `NFT_SOCKET`, `XT_TARGET_TPROXY` and `XT_MATCH_SOCKET`. Transparent proxying (v2rayA for LAN clients) needs them. The kernel has no module signing, no MODVERSIONS, no LTO and no RANDSTRUCT, so modules built from the same source and config load cleanly.

`modules/` holds the eight prebuilt modules and their `SHA256SUMS`.

## Install

```sh
tproxy/install.sh user@192.168.5.1
```

This copies the modules to `/lib/modules/$(uname -r)/updates/tproxy/`, runs `depmod -a` and loads them. After a reboot, nftables loads them on first use of `tproxy` or `socket`. The kernel log shows the harmless "loading out-of-tree module taints kernel".

## Rebuild

```sh
tproxy/build.sh WORKDIR
```

This needs Docker. It downloads the `msm8916-mainline/linux` tag `v6.6-msm8916` (checked by sha512), applies the stick's own config (`device.config`, taken from `/proc/config.gz`) with only those eight options switched to modules, and cross compiles in `alpine:3.20`. A clean rebuild is byte identical to `modules/SHA256SUMS`.

## Why the compat header

The first load failed with `Unknown symbol udp4_lib_lookup` and `udp6_lib_lookup`. The kernel only exports those wrappers when TPROXY or socket support is built in. `nf_udp_lookup_compat.h` gives the four `nf_*` modules a private copy of the small wrapper around `__udp4_lib_lookup` and `__udp6_lib_lookup`, which are always exported.

If the kernel is ever replaced, rebuild the modules for it. They only match this exact build.
