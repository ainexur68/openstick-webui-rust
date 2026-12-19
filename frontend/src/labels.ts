// Plain-language names for values that system tools report.

import { t } from "./i18n";

const pick = (map: Record<string, string>) => (value?: string) => {
  if (!value) return "";
  const label =
    map[value] ??
    value.charAt(0).toUpperCase() + value.slice(1).replaceAll("-", " ");
  return t(label);
};

export const connectionType = pick({
  "802-11-wireless": "Wi-Fi",
  wifi: "Wi-Fi",
  "802-3-ethernet": "Ethernet",
  ethernet: "Ethernet",
  gsm: "Mobile broadband",
  bridge: "Bridge",
  vlan: "VLAN",
  loopback: "Loopback",
  wireguard: "WireGuard",
  vpn: "VPN",
  tun: "Tunnel",
});

export const connectionTypes: [string, string][] = [
  ["ethernet", "Ethernet"],
  ["wifi", "Wi-Fi"],
  ["gsm", "Mobile broadband"],
  ["bridge", "Bridge"],
  ["vlan", "VLAN"],
];

// Point-to-point links such as wwan report UNKNOWN even while they carry traffic.
export function linkState(operstate?: string, hasAddress?: boolean) {
  if (operstate === "UP" || (operstate === "UNKNOWN" && hasAddress))
    return t("Up");
  if (operstate === "DOWN") return t("Down");
  if (operstate === "LOWERLAYERDOWN") return t("No carrier");
  return operstate === "UNKNOWN"
    ? t("Idle")
    : pick({})(operstate?.toLowerCase());
}

// The modem driver creates wwan0 to wwan7, but only wwan0 carries data here.
// Spare channels stay listed only while they are up or have an address.
export function inUse(iface: {
  ifname?: string;
  operstate?: string;
  addr_info?: unknown[];
}) {
  if (!/^wwan[1-9]/.test(iface.ifname || "")) return true;
  return iface.operstate === "UP" || !!iface.addr_info?.length;
}

export const neighborState = pick({
  REACHABLE: "Active",
  STALE: "Idle",
  DELAY: "Checking",
  PROBE: "Checking",
  FAILED: "Unreachable",
  INCOMPLETE: "Resolving",
  PERMANENT: "Static",
  NOARP: "Static",
});

export const serviceActive = pick({
  active: "Running",
  inactive: "Stopped",
  failed: "Failed",
  activating: "Starting",
  deactivating: "Stopping",
  reloading: "Reloading",
});

export const serviceEnabled = pick({
  enabled: "Starts at boot",
  disabled: "Manual",
  static: "Started by others",
  masked: "Blocked",
  indirect: "Started by others",
  generated: "Generated",
  "enabled-runtime": "Starts at boot (this boot only)",
  alias: "Alias",
});

export const unlockRequired = pick({
  none: "Nothing, SIM is unlocked",
  "sim-pin": "SIM PIN",
  "sim-puk": "SIM PUK (PIN blocked)",
  "sim-pin2": "Nothing for data (PIN2 guards fixed dialing only)",
  "sim-puk2": "PUK2 (fixed dialing only)",
  "ph-sim-pin": "Phone-to-SIM PIN",
  "ph-net-pin": "Network lock PIN",
});

export const simLock = pick({
  "fixed-dialing": "Fixed dialing",
  sim: "SIM PIN",
  "ph-sim": "Phone-to-SIM",
  "net-pers": "Network lock",
});

// "sim-pin (5)" entries from ModemManager.
export function retries(list: string[] = []): [string, string][] {
  const names: Record<string, string> = {
    "sim-pin": "SIM PIN",
    "sim-puk": "SIM PUK",
    "sim-pin2": "PIN2",
    "sim-puk2": "PUK2",
  };
  return list.flatMap((entry) => {
    const m = entry.match(/^(\S+)\s*\((\d+)\)/);
    return m
      ? [
          [
            t(names[m[1]] || m[1]),
            t("{count} attempts left", { count: m[2] }),
          ] as [string, string],
        ]
      : [];
  });
}

export const ipFamilies: [string, string][] = [
  ["ipv4", "IPv4"],
  ["ipv4v6", "IPv4 and IPv6"],
  ["ipv6", "IPv6"],
];
