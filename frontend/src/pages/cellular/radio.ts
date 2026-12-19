// Display helpers for ModemManager radio data.

import { getLang, t } from "../../i18n";

const lteBands: Record<number, string> = {
  1: "2100",
  2: "1900",
  3: "1800",
  4: "1700/2100",
  5: "850",
  7: "2600",
  8: "900",
  12: "700",
  13: "700",
  17: "700",
  18: "800",
  19: "800",
  20: "800",
  25: "1900",
  26: "850",
  28: "700",
  34: "2000 TDD",
  38: "2600 TDD",
  39: "1900 TDD",
  40: "2300 TDD",
  41: "2500 TDD",
  66: "1700/2100",
  71: "600",
};
const umtsBands: Record<number, [string, string]> = {
  1: ["I", "2100"],
  2: ["II", "1900"],
  4: ["IV", "1700/2100"],
  5: ["V", "850"],
  6: ["VI", "800"],
  8: ["VIII", "900"],
  9: ["IX", "1700"],
};

export type Band = {
  id: string;
  tech: "lte" | "3g" | "other";
  name: string;
  mhz: string;
  alias?: string;
};

export function band(id: string): Band {
  const lte = id.match(/^eutran-(\d+)$/);
  if (lte)
    return {
      id,
      tech: "lte",
      name: `B${lte[1]}`,
      mhz: lteBands[+lte[1]] || "",
    };
  const umts = id.match(/^utran-(\d+)$/);
  if (umts) {
    const [roman, mhz] = umtsBands[+umts[1]] || [umts[1], ""];
    return { id, tech: "3g", name: `B${umts[1]}`, mhz, alias: `Band ${roman}` };
  }
  return { id, tech: "other", name: id, mhz: "" };
}

export type Mode = { allowed: string[]; preferred: string; raw: string };

// "allowed: 3g, 4g; preferred: 4g" from mmcli.
export function parseMode(raw = ""): Mode {
  const allowed = raw.match(/allowed:\s*([^;]+)/)?.[1] || "";
  const preferred = raw.match(/preferred:\s*(\S+)/)?.[1] || "none";
  return {
    allowed: allowed
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean),
    preferred,
    raw,
  };
}

const upper = (m: string) => m.toUpperCase();
export function modeLabel(mode: Mode) {
  if (mode.allowed.length === 1)
    return t("{n} only", { n: upper(mode.allowed[0]) });
  const list =
    mode.allowed.length === 2
      ? t("{a} and {b}", {
          a: upper(mode.allowed[0]),
          b: upper(mode.allowed[1]),
        })
      : mode.allowed.map(upper).join(getLang() === "zh-CN" ? "、" : ", ");
  return mode.preferred !== "none"
    ? t("{list}, prefer {pref}", { list, pref: upper(mode.preferred) })
    : list;
}
export function modeHint(mode: Mode) {
  if (mode.allowed.length === 1)
    return t("Never leaves {tech}. No service where it is unavailable.", {
      tech: upper(mode.allowed[0]),
    });
  if (mode.preferred === "4g")
    return t("Stays on LTE when it can and falls back to 3G.");
  if (mode.preferred === "3g")
    return t("Prefers 3G even where LTE is available.");
  return t("The modem picks the technology.");
}

export const techLabel: Record<string, string> = {
  lte: "LTE",
  "5g": "5G",
  umts: "3G (UMTS)",
  gsm: "2G (GSM)",
  evdo: "EV-DO",
  cdma1x: "CDMA",
};

// Higher is better for every metric; thresholds are excellent, good, fair.
const grades: Record<
  string,
  { label: string; unit: string; steps: [number, number, number]; help: string }
> = {
  rsrp: {
    label: "RSRP",
    unit: "dBm",
    steps: [-80, -90, -100],
    help: "Signal power",
  },
  rsrq: {
    label: "RSRQ",
    unit: "dB",
    steps: [-10, -15, -20],
    help: "Signal quality",
  },
  snr: {
    label: "SNR",
    unit: "dB",
    steps: [20, 13, 0],
    help: "Signal to noise",
  },
  rssi: {
    label: "RSSI",
    unit: "dBm",
    steps: [-65, -75, -85],
    help: "Received power",
  },
  rscp: {
    label: "RSCP",
    unit: "dBm",
    steps: [-75, -85, -95],
    help: "Signal power",
  },
  ecio: {
    label: "Ec/Io",
    unit: "dB",
    steps: [-6, -10, -15],
    help: "Signal quality",
  },
};
export const gradeNames = ["", "Poor", "Fair", "Good", "Excellent"];
export const gradeLabel = (g: number) => t(gradeNames[g] || "");
export const gradeTone = (g: number) =>
  g >= 3 ? "ok" : g === 2 ? "warn" : "danger";

export type Metric = {
  key: string;
  label: string;
  help: string;
  unit: string;
  value: number;
  grade: number;
};

export function metrics(values: Record<string, number> = {}): Metric[] {
  return Object.keys(grades)
    .filter((key) => values[key] !== undefined)
    .map((key) => {
      const g = grades[key];
      const v = values[key];
      const grade =
        v >= g.steps[0] ? 4 : v >= g.steps[1] ? 3 : v >= g.steps[2] ? 2 : 1;
      return {
        key,
        label: g.label,
        help: t(g.help),
        unit: g.unit,
        value: v,
        grade,
      };
    });
}

// Overall link quality is the weakest of the metrics that decide throughput.
export function overall(list: Metric[]) {
  const deciding = list.filter((m) =>
    ["rsrp", "rsrq", "snr", "rscp", "ecio"].includes(m.key),
  );
  const pool = deciding.length ? deciding : list;
  return pool.length ? Math.min(...pool.map((m) => m.grade)) : 0;
}

export const mask = (value = "", keep = 4) =>
  value.length > keep ? `•••• ${value.slice(-keep)}` : value;
