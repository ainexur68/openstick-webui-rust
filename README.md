# openstick-webui-rust

A web console for OpenStick 4G USB sticks (Qualcomm MSM8916 dongles such as the UZ801 running Debian). It runs on the stick as one static Rust binary of about 4 MB, uses about 3 MB of RAM, and serves a React interface over HTTPS.

![Overview, dark theme](docs/screenshots/overview-dark.png)

This is my build of the console, tuned for my UZ801. The backend is written in Rust, and the repository also holds the kernel modules and setup notes I use on the stick.

## What it does

| Area | Pages |
|---|---|
| Overview | Live link path (clients, stick, uplink, tunnel), CPU, memory, storage, temperature and a throughput chart |
| Cellular and SIM | Signal graded from RSRP, RSRQ and SNR; APN and bearer details; SIM PIN and lock state; SMS inbox with reply and send; network mode; band selection; operator scan; USSD; AT commands; radio power; outgoing TTL |
| Connectivity | Wi-Fi hotspot (WPA2, WPA/WPA2 or open), NetworkManager profiles in plain language, interfaces, routes, DHCP leases, DNS, speed test |
| VPN and proxy | OpenConnect (AnyConnect and ocserv) with custom SNI, certificate pins and per profile routing; v2rayA core with share links, subscriptions and TPROXY for LAN clients; WireGuard |
| Device | Firewall rules, services, logs, files, packages, users, a web terminal, backups and system settings |

The interface has light and dark themes and a phone layout.

## Screenshots

| | |
|---|---|
| ![Cellular status](docs/screenshots/cellular-status.png) | ![Radio and bands](docs/screenshots/cellular-radio.png) |
| ![Outgoing TTL](docs/screenshots/cellular-ttl.png) | ![v2rayA](docs/screenshots/v2raya.png) |
| ![OpenConnect](docs/screenshots/openconnect.png) | ![Network interfaces](docs/screenshots/network.png) |
| ![Overview, light theme](docs/screenshots/overview-light.png) | ![Phone layout](docs/screenshots/mobile-overview.png) |

All screenshots use made up data.

## Requirements

* An MSM8916 stick running OpenStick Debian (tested on a UZ801 with Debian 13 and kernel 6.6).
* NetworkManager and ModemManager, as shipped by OpenStick.
* An SSH server that accepts password logins from 127.0.0.1. The console signs you in by checking your Debian user name and password against SSH on localhost, so password logins can stay disabled for the network.
* Optional, per page: `openconnect` and `vpnc-scripts`, `v2raya_core` plus the TPROXY modules in [`tproxy/`](tproxy/), `wireguard-tools`, `libqmi-utils` and `iw`.

## Install

1. Download `openstick-webui` from the [latest release](../../releases/latest) and check it against `SHA256SUMS`.
2. From a computer connected to the stick over USB:

   ```sh
   scripts/install.sh user@192.168.5.1 ./openstick-webui
   ```

   The script copies the binary to `/usr/local/bin`, installs the systemd unit, keeps the previous binary as `openstick-webui.prev` and starts the service. The account needs passwordless sudo, which is the OpenStick default.
3. Open https://192.168.5.1 and sign in with your Debian account. The first start creates a self signed certificate in `/var/lib/openstick-webui`.

To roll back, copy `/usr/local/bin/openstick-webui.prev` over `/usr/local/bin/openstick-webui` and restart the service.

## Build from source

You need Node.js 20 or newer, Rust 1.89 or newer and the `aarch64-unknown-linux-musl` target. The frontend is embedded in the binary, so build it first.

```sh
cd frontend && npm ci && npm run build && cd ..
rustup target add aarch64-unknown-linux-musl
cd rust && cargo test && cargo build --release --target aarch64-unknown-linux-musl
```

The binary is `rust/target/aarch64-unknown-linux-musl/release/openstick-webui`. If you have no musl cross linker, `cargo zigbuild` or `cross` work too.

## Options

```
--listen ADDR          HTTPS address (default :443)
--http-listen ADDR     HTTP redirect address, empty to disable (default :80)
--bind-interface IF    Serve only on this interface, for example br0
--state DIR            Private state directory (default /var/lib/openstick-webui)
--tls-cert FILE        PEM certificate instead of the self signed one
--tls-key FILE         PEM private key for --tls-cert
```

## Repository layout

| Path | Contents |
|---|---|
| `rust/` | The backend: HTTP and WebSocket server, sign in, every page's API and actions, with tests |
| `frontend/` | The React and TypeScript interface (Vite) |
| `deploy/` | The systemd unit, plus the OpenConnect unit and route script that the binary installs on demand |
| `scripts/install.sh` | Install or update over SSH |
| `tproxy/` | TPROXY and socket netfilter modules for the OpenStick 6.6 kernel, with build and install scripts |
| `docs/setup-guide.md` | How I set up my UZ801, and the problems I found along the way |

## Hardware notes

* The UZ801 Wi-Fi chip (WCN3620) supports 2.4 GHz only and has no BIP cipher, so WPA3 is not possible. The console offers WPA2, WPA/WPA2 and open.
* The stock 6.6 kernel has no TPROXY support. v2rayA needs the modules in [`tproxy/`](tproxy/).
* See the [setup guide](docs/setup-guide.md) for flashing problems, the attach APN, restarting the modem and choosing a TTL.

## Credits

The interface started from [ChokunPlayZ/openstick-webui](https://github.com/ChokunPlayZ/openstick-webui), and the Rust backend reproduces the API of that project's original Go service. Parts of the frontend are still that author's code. That project has no license, so those parts remain theirs. See [NOTICE](NOTICE).

## License

My changes and additions are under the [MIT License](LICENSE). This does not cover the upstream code described in [NOTICE](NOTICE).
