// Plain-language labels for NetworkManager connection settings. The keys are
// sent to nmcli unchanged; only what the person sees is translated.

import { t } from "../i18n";

export type FieldKind = "text" | "select" | "toggle" | "secret" | "number";
export type FieldMeta = {
  label: string;
  hint?: string;
  kind?: FieldKind;
  options?: [string, string][];
  placeholder?: string;
};

const ipv4Methods: [string, string][] = [
  ["auto", "Automatic (DHCP)"],
  ["manual", "Manual (static address)"],
  ["shared", "Share this connection (DHCP server and NAT)"],
  ["link-local", "Link-local only"],
  ["disabled", "Off"],
];
const ipv6Methods: [string, string][] = [
  ["auto", "Automatic"],
  ["dhcp", "DHCPv6 only"],
  ["manual", "Manual (static address)"],
  ["shared", "Share this connection"],
  ["link-local", "Link-local only"],
  ["ignore", "Ignore (leave to the system)"],
  ["disabled", "Off"],
];

export const profileFields: Record<string, FieldMeta> = {
  "connection.id": { label: "Connection name" },
  "connection.interface-name": {
    label: "Interface",
    hint: "Network port this connection uses, such as usb0 or wlan0. Empty means any.",
  },
  "connection.autoconnect": { label: "Connect automatically", kind: "toggle" },
  "connection.autoconnect-priority": {
    label: "Autoconnect priority",
    kind: "number",
    hint: "Higher wins when several connections could start.",
  },

  "ipv4.method": {
    label: "IPv4 addressing",
    kind: "select",
    options: ipv4Methods,
  },
  "ipv4.addresses": {
    label: "IPv4 address",
    placeholder: "192.168.5.1/24",
    hint: "Address and prefix length. Separate several with commas.",
  },
  "ipv4.gateway": { label: "IPv4 gateway", placeholder: "192.168.5.254" },
  "ipv4.dns": { label: "IPv4 DNS servers", placeholder: "1.1.1.1, 9.9.9.9" },
  "ipv4.dns-search": {
    label: "DNS search domains",
    placeholder: "lan, home.arpa",
  },
  "ipv4.ignore-auto-dns": {
    label: "Use only the DNS servers above",
    kind: "toggle",
    hint: "Ignore DNS servers handed out by DHCP or the carrier.",
  },
  "ipv4.routes": {
    label: "Extra IPv4 routes",
    placeholder: "10.0.0.0/8 192.168.5.2 100",
    hint: "Destination, gateway and optional metric. Separate routes with commas.",
  },
  "ipv4.route-metric": {
    label: "IPv4 route priority",
    kind: "number",
    hint: "Lower is preferred. -1 uses the default.",
  },
  "ipv4.never-default": {
    label: "Never use as the default route",
    kind: "toggle",
    hint: "Only reach the networks on this link, not the internet.",
  },
  "ipv4.may-fail": {
    label: "Connection can succeed without IPv4",
    kind: "toggle",
  },
  "ipv4.dhcp-client-id": {
    label: "DHCP client ID",
    hint: "Leave empty unless your network needs one.",
  },

  "ipv6.method": {
    label: "IPv6 addressing",
    kind: "select",
    options: ipv6Methods,
  },
  "ipv6.addresses": { label: "IPv6 address", placeholder: "fd00::1/64" },
  "ipv6.gateway": { label: "IPv6 gateway" },
  "ipv6.dns": {
    label: "IPv6 DNS servers",
    placeholder: "2606:4700:4700::1111",
  },
  "ipv6.ignore-auto-dns": {
    label: "Use only the IPv6 DNS servers above",
    kind: "toggle",
  },
  "ipv6.routes": { label: "Extra IPv6 routes" },
  "ipv6.route-metric": {
    label: "IPv6 route priority",
    kind: "number",
    hint: "Lower is preferred.",
  },
  "ipv6.never-default": {
    label: "Never use as the IPv6 default route",
    kind: "toggle",
  },

  "802-11-wireless.ssid": { label: "Network name (SSID)" },
  "802-11-wireless.mode": {
    label: "Wi-Fi role",
    kind: "select",
    options: [
      ["infrastructure", "Join a network (client)"],
      ["ap", "Host a hotspot (access point)"],
      ["adhoc", "Ad-hoc"],
    ],
  },
  "802-11-wireless.band": {
    label: "Band",
    kind: "select",
    options: [
      ["", "Automatic"],
      ["bg", "2.4 GHz"],
    ],
    hint: "This stick's Wi-Fi chip supports 2.4 GHz only.",
  },
  "802-11-wireless.channel": {
    label: "Channel",
    kind: "number",
    hint: "0 picks a channel automatically. 1, 6 and 11 do not overlap on 2.4 GHz.",
  },
  "802-11-wireless.hidden": {
    label: "Hidden network",
    kind: "toggle",
    hint: "Hotspot: do not broadcast the name. Client: the network does not broadcast its name.",
  },
  "802-11-wireless.mtu": {
    label: "MTU",
    placeholder: "auto",
    hint: "Packet size limit. Leave on auto.",
  },
  "802-11-wireless.cloned-mac-address": {
    label: "MAC address",
    placeholder: "permanent",
    hint: "permanent, random, stable, or a fixed address like 02:11:22:33:44:55.",
  },
  "802-11-wireless-security.key-mgmt": {
    label: "Security",
    kind: "select",
    options: [["wpa-psk", "WPA2 Personal (password)"]],
    hint: "To change a hotspot to open or WPA/WPA2 mixed, start it again from Wi-Fi, Access point. WPA3 is not available on this chip.",
  },
  "802-11-wireless-security.psk": {
    label: "Wi-Fi password",
    kind: "secret",
    hint: "8 to 63 characters.",
  },

  "802-3-ethernet.mtu": { label: "MTU", placeholder: "auto" },
  "802-3-ethernet.cloned-mac-address": {
    label: "MAC address",
    placeholder: "permanent",
    hint: "permanent, random, stable, or a fixed address.",
  },

  "gsm.apn": {
    label: "APN",
    placeholder: "internet",
    hint: "Access point name from your carrier.",
  },
  "gsm.username": { label: "APN username", hint: "Most carriers need none." },
  "gsm.password": { label: "APN password", kind: "secret" },
  "gsm.auto-config": {
    label: "Pick the APN automatically",
    kind: "toggle",
    hint: "Uses the mobile broadband database instead of the APN above.",
  },
  "gsm.home-only": {
    label: "Never roam",
    kind: "toggle",
    hint: "Refuse to connect outside your home network.",
  },
  "gsm.pin": {
    label: "SIM PIN",
    kind: "secret",
    hint: "Only needed when the SIM has a PIN lock.",
  },
  "gsm.network-id": {
    label: "Lock to network",
    placeholder: "41302",
    hint: "MCC and MNC of one operator. Empty allows any.",
  },
  "gsm.number": {
    label: "Dial number",
    hint: "Legacy setting. Leave empty for LTE.",
  },
};

export function fieldMeta(key: string): FieldMeta {
  const meta = profileFields[key];
  if (!meta) return { label: key };
  return {
    ...meta,
    label: t(meta.label),
    hint: meta.hint ? t(meta.hint) : undefined,
    options: meta.options?.map(([value, text]) => [value, t(text)]),
  };
}
