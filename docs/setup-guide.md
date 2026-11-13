# Setting up a UZ801 with OpenStick Debian

These are my notes from turning a UZ801 4G USB dongle (MSM8916, 512 MB RAM, 4 GB eMMC) into a Debian router with this console. Several things went wrong on the way. Each section below says what happened and what fixed it, so the next person can skip the dead ends.

## 1. Flashing

I used the [OpenStick 1 click installer](https://github.com/Basistiy/openstick-installer) (release v0.0.4) and [bkerler/edl](https://github.com/bkerler/edl).

1. Enable ADB on the stock firmware: open `http://192.168.100.1/usbdebug.html`.
2. Back up every partition first. `modemst1`, `modemst2`, `fsg`, `fsc`, `persist` and `sec` hold the IMEI and radio calibration. Keep the backup off the computer as well.
3. Allow your user to reach the stick in EDL mode with a udev rule for USB ID `05c6:9008`.
4. Run the installer and choose UZ801.

### Problem: the installer reported success but nothing was written

The installer printed its success message and the stick rebooted straight into stock Android. Two independent causes:

* **The image is bigger than some sticks.** The v0.0.4 `full_emmc.bin` is 3,909,091,328 bytes, but 4 GB eMMC chips vary. Mine has 3,875,536,896 bytes, so the rootfs partition ran past the end of the disk.
* **edl reports success when the write is refused.** In `firehose.py`, `cmd_program` skips the data loop when the device rejects the command and still returns success. See bkerler/edl issue 809. Never trust edl's "Wrote" message. Read every write back and compare hashes.

The release rootfs is also an unclean snapshot: its primary group descriptor table is all zeros and the real copy is only in the journal. The kernel replays the journal at mount, but `e2fsck` on a computer aborts before replaying it. `e2fsck -E journal_only`, backup superblocks, `debugfs journal_run` and `resize2fs` all failed. What worked was replaying the journal by hand: get the block map with `debugfs -c -R "logdump -a"`, copy each committed block to its home location, then `e2fsck -fy` and `resize2fs` to fit the disk. After that, rebuild the image with the original first 348,194 sectors (GPT, calibration, bootloaders, boot) plus the shrunk rootfs.

### Problem: a permanently write protected region

On mine, flashing stalled at 98.5% and the kernel later logged write errors near the end of the disk. A non destructive probe (read a sector, write the same bytes back with `O_DIRECT`, then bisect) found that writes fail for sectors 7,438,336 to 7,446,527: 8192 sectors, exactly 4 MiB and 4 MiB aligned. Reads still work.

`mmc-utils` confirmed it:

```
mmc writeprotect user get /dev/mmcblk0
  Write Protect Groups 908-908 (Blocks 7438336-7446527) Permanent Write Protection
```

The chip identifies as `XINYH` with manufacturer ID `0x90` (SK Hynix) and a 2013 date, so it is probably a relabelled, recycled part. Permanent write protection cannot be cleared, but it cannot grow either, so fencing it off once is a lasting fix:

1. Shrink the filesystem so rootfs ends before the locked group (mine now ends at sector 7,438,329).
2. Add a placeholder partition over the locked group (I named it `emmc_perm_wp`) so nothing ever allocates it.
3. Check which files had been written into that range during first boot. On mine it was the Wi-Fi calibration file `/usr/lib/firmware/WCNSS_qcom_wlan_nv.bin`, which read back as zeros. Restore it from the release image.

**Never grow rootfs or write a full disk image to a stick like this.** Writes into the locked group fail or hang EDL.

## 2. First boot clean up

* **dnsmasq fails at every boot.** The image installs the full `dnsmasq` package, but NetworkManager runs its own instances from `dnsmasq-base`. Run `sudo apt-mark manual dnsmasq-base`, then purge `dnsmasq`.
* **SSH.** Turn off password logins for the network, but leave them on for localhost, because the console signs in through SSH on 127.0.0.1. Put this in `/etc/ssh/sshd_config.d/10-local-password-only.conf`:

  ```
  PasswordAuthentication no
  Match Address 127.0.0.1,::1
      PasswordAuthentication yes
  ```

* **Default route.** If the computer you plug the stick into should keep its own internet connection, set the stick's USB connection on the computer to `ipv4.never-default yes`.

## 3. Modem

The modem runs firmware from 2015 and talks QMI. ModemManager handles most of it, but a few things need `qmicli` (`sudo apt install libqmi-utils`).

### The attach APN

The data APN in the NetworkManager profile is not the APN used when the modem attaches to LTE. The attach APN lives in modem profile 3 (`qdp_profile`). ModemManager cannot change it on this firmware (it fails with "invalid-parameter-length"), but qmicli can:

```sh
sudo qmicli -p -d /dev/wwan0qmi0 --wds-get-profile-list=3gpp
sudo qmicli -p -d /dev/wwan0qmi0 --wds-modify-profile="3gpp,3,apn=internet"
```

It applies at the next attach. The network may still override it.

### Restarting the modem

`mmcli --reset` and `qmicli --dms-set-operating-mode=reset` both leave this firmware in QMI mode `offline` with no service, and it refuses to go back online. Restart the modem processor instead. LTE returns in about 15 seconds:

```sh
echo stop  | sudo tee /sys/class/remoteproc/remoteproc1/state
echo start | sudo tee /sys/class/remoteproc/remoteproc1/state
```

`remoteproc1` is the modem (`4080000.remoteproc`) and `remoteproc0` is the Wi-Fi core. Check the names in `/sys/class/remoteproc/*/name` first.

## 4. Outgoing TTL

Carriers can guess what sent a packet from its TTL: phones and Linux start at 64, Windows at 128, and every router on the way subtracts one. Traffic shared through the stick arrives one lower than a phone's own traffic. The console's Cellular, TTL tab rewrites the TTL (and the IPv6 hop limit) on wwan interfaces after forwarding, so set the value you want the carrier to see: 64 to look like a phone or tablet.

The stick has no tcpdump. To check it, add a counter that runs after the rewrite and send pings with unusual TTLs:

```sh
sudo nft add table inet ttlcheck
sudo nft add chain inet ttlcheck post '{ type filter hook postrouting priority 200; }'
sudo nft add rule inet ttlcheck post oifname "wwan*" ip ttl 64 counter
sudo nft add rule inet ttlcheck post oifname "wwan*" ip ttl != 64 counter
ping -c3 -t 20 1.1.1.1; ping -c3 -t 200 1.1.1.1
sudo nft list chain inet ttlcheck post   # every packet should be in the first counter
sudo nft delete table inet ttlcheck
```

## 5. Transparent proxy (v2rayA)

The OpenStick 6.6 kernel has no TPROXY support, so I built the missing netfilter modules out of tree. See [`tproxy/README.md`](../tproxy/README.md). With them loaded, the v2rayA page can proxy USB and hotspot clients. Share links without a browser fingerprint use Go's native TLS, which is about three times faster on this CPU.

## 6. OpenConnect with a custom SNI

OpenConnect 9.10 and newer can send a different TLS SNI (`--sni`), which the OpenConnect page supports. Two things to know:

* **The certificate name will not match the SNI**, so the connection fails with "certificate does not match SNI". Pin the server key instead (`pin-sha256:...` in the profile). The pin is the hash of the key, so on the server set `reuse_key = True` in the certbot renewal config, or the pin breaks at the next renewal.
* **DTLS never carries the SNI.** OpenConnect starts its DTLS session with GnuTLS extensions turned off, and the DTLS session resumes a key agreed inside the TLS connection, so the UDP handshake has no server name at all. I confirmed this with a capture on the server. If your aim is for every packet to sit inside the connection that carries the SNI, turn on "Disable DTLS" in the profile's Advanced section. It is slower on lossy links.

## 7. Wi-Fi

The WCN3620 chip supports 2.4 GHz only and has no BIP cipher, so WPA3 is impossible. Use WPA2. Channels 1, 6 and 11 do not overlap.
