import { useState } from "react";
import {
  Cpu,
  Eye,
  EyeOff,
  RadioTower,
  Signal,
  SmartphoneNfc,
} from "lucide-react";
import { Badge, Card, Empty, KV } from "../../components";
import { useI18n } from "../../i18n";
import {
  gradeLabel,
  gradeTone,
  mask,
  metrics,
  modeLabel,
  overall,
  parseMode,
  techLabel,
} from "./radio";

const mm = (v: unknown) => (typeof v === "string" && v !== "--" ? v : "");
const toneBadge = { ok: "green", warn: "amber", danger: "red" } as const;

function Secret({ value }: { value: string }) {
  const { t } = useI18n();
  const [shown, setShown] = useState(false);
  if (!value) return null;
  return (
    <span className="secret">
      <span className="mono">{shown ? value : mask(value)}</span>
      <button
        className="icon-button"
        aria-label={shown ? t("Hide") : t("Show")}
        onClick={() => setShown(!shown)}
      >
        {shown ? <EyeOff size={14} /> : <Eye size={14} />}
      </button>
    </span>
  );
}

const registration: Record<string, string> = {
  home: "Home network",
  roaming: "Roaming",
  searching: "Searching",
  registering: "Registering",
  denied: "Denied by network",
  idle: "Not registered",
};

export default function StatusTab({
  entry,
  modemAct,
}: {
  entry: any;
  modemAct: (
    action: string,
    params?: Record<string, string>,
    warning?: string,
  ) => void;
}) {
  const { t, tc } = useI18n();
  const modem = entry.data?.modem || {};
  const generic = modem.generic || {};
  const gpp = modem["3gpp"] || {};
  const sim = entry.sim?.sim?.properties || {};
  const signal = entry.signal || {};
  const list = metrics(signal.values);
  const grade = overall(list);
  const tech = (generic["access-technologies"] || [])[0] || "";
  const mode = parseMode(generic["current-modes"]);
  const retries: string[] = generic["unlock-retries"] || [];
  const retry = (name: string) =>
    retries.find((r) => r.startsWith(`${name} `))?.match(/\((\d+)\)/)?.[1];
  // The data session runs on a "default" bearer; the initial EPS bearer is
  // only the LTE attach context the network picks.
  const bearers: Record<string, string>[] = entry.bearers || [];
  const data =
    bearers.find((b) => b.connected === "yes" && b.type !== "default-attach") ||
    bearers[0];
  const attachAPN = mm(gpp.eps?.["initial-bearer"]?.settings?.apn);
  const owns = generic["own-numbers"];
  const ownNumber = mm(Array.isArray(owns) ? owns[0] : owns);
  const vendor = /^\d?$/.test(mm(generic.manufacturer))
    ? ""
    : mm(generic.manufacturer);
  return (
    <div className="grid equal">
      <Card
        title={t("Signal")}
        subtitle={
          signal.tech
            ? t("{tech}, updates every {rate} s", {
                tech: techLabel[signal.tech] || signal.tech,
                rate: signal.rate || 10,
              })
            : t("Extended metrics")
        }
        actions={
          grade ? (
            <Badge tone={toneBadge[gradeTone(grade)]}>
              {gradeLabel(grade)}
            </Badge>
          ) : undefined
        }
      >
        {list.length ? (
          <div className="signal-list">
            {list.map((m) => (
              <div className="signal-row" key={m.key}>
                <div>
                  <strong>{m.label}</strong>
                  <small className="muted">{m.help}</small>
                </div>
                <span className="mono signal-value">
                  {m.value.toFixed(m.value % 1 ? 1 : 0)} {m.unit}
                </span>
                <span
                  className={`bars ${gradeTone(m.grade)}`}
                  aria-label={gradeLabel(m.grade)}
                >
                  {[1, 2, 3, 4].map((step) => (
                    <i key={step} className={step <= m.grade ? "on" : ""} />
                  ))}
                </span>
              </div>
            ))}
            <p className="muted signal-note">
              {t(
                "ModemManager reports {pct}% quality. The grade above uses RSRP, RSRQ and SNR, which decide real throughput.",
                { pct: generic["signal-quality"]?.value ?? "?" },
              )}
            </p>
          </div>
        ) : (
          <Empty>
            {signal.rate
              ? t("The modem has not reported signal values yet.")
              : t("Starting signal polling. Values appear within 10 seconds.")}
          </Empty>
        )}
      </Card>
      <Card
        title={t("Connection")}
        subtitle={mm(gpp["operator-name"]) || t("Mobile network")}
        actions={
          <Badge
            tone={
              generic.state === "connected"
                ? "green"
                : generic.state === "failed"
                  ? "red"
                  : "amber"
            }
          >
            {generic.state || "unknown"}
          </Badge>
        }
      >
        <KV
          rows={
            [
              [
                t("Network"),
                [mm(gpp["operator-name"]), mm(gpp["operator-code"])]
                  .filter(Boolean)
                  .join(" · "),
              ],
              [
                t("Registration"),
                registration[gpp["registration-state"]]
                  ? t(registration[gpp["registration-state"]])
                  : mm(gpp["registration-state"]),
              ],
              [t("Technology"), techLabel[tech] || tech.toUpperCase()],
              [t("Network mode"), mode.allowed.length ? modeLabel(mode) : ""],
              [
                t("Data"),
                mm(gpp["packet-service-state"]) === "attached"
                  ? t("Attached")
                  : t("Detached"),
              ],
              ["APN", data?.apn || ""],
              [t("IP address"), data?.ipv4 || data?.ipv6 || ""],
              [t("Carrier DNS"), data?.dns || ""],
              ...(attachAPN && attachAPN !== data?.apn
                ? ([
                    [
                      t("Attach APN"),
                      <span
                        title={t(
                          "Set by the network for LTE registration. Data uses the APN above.",
                        )}
                      >
                        {t("{apn} (network)", { apn: attachAPN })}
                      </span>,
                    ],
                  ] as [string, React.ReactNode][])
                : []),
            ].filter(([, value]) => value) as [string, React.ReactNode][]
          }
        />
      </Card>
      <Card
        title={t("SIM")}
        subtitle={
          mm(sim["operator-name"]) ||
          (sim["operator-code"]
            ? t("Issued by {code}", { code: sim["operator-code"] })
            : "")
        }
        actions={
          entry.sim ? (
            <Badge tone={sim.active === "yes" ? "green" : "amber"}>
              {sim.active === "yes"
                ? tc("Active_sim", "Active")
                : t("Inactive")}
            </Badge>
          ) : undefined
        }
      >
        {entry.sim ? (
          <KV
            rows={
              [
                [t("Phone number"), ownNumber],
                [t("Issuer code"), mm(sim["operator-code"])],
                ["ICCID", <Secret value={mm(sim.iccid)} />],
                ["IMSI", <Secret value={mm(sim.imsi)} />],
                [
                  t("PIN attempts left"),
                  retry("sim-pin")
                    ? t("{pin} PIN, {puk} PUK", {
                        pin: retry("sim-pin") || "?",
                        puk: retry("sim-puk") ?? "?",
                      })
                    : "",
                ],
                [t("Type"), mm(sim["sim-type"]) || mm(sim["esim-status"])],
              ].filter(([, value]) => value) as [string, React.ReactNode][]
            }
          />
        ) : (
          <Empty>{t("No SIM detected. Insert one to use mobile data.")}</Empty>
        )}
      </Card>
      <Card
        title={t("Modem")}
        subtitle={
          vendor
            ? `${vendor} ${mm(generic.model)}`
            : t("Qualcomm MSM8916 integrated modem")
        }
        actions={<Cpu size={18} className="muted" />}
      >
        <KV
          rows={
            [
              [t("Firmware"), mm(generic.revision)],
              ["IMEI", <Secret value={mm(gpp.imei)} />],
              [t("Power"), mm(generic["power-state"])],
              [
                t("Bands available"),
                String((generic["supported-bands"] || []).length || ""),
              ],
            ].filter(([, value]) => value) as [string, React.ReactNode][]
          }
        />
        <div className="inline-actions wrap">
          <button onClick={() => modemAct("modem.enable")}>
            <RadioTower size={14} />
            {t("Enable")}
          </button>
          <button
            onClick={() =>
              modemAct(
                "modem.disable",
                {},
                t("Disable the modem? Mobile data stops."),
              )
            }
          >
            <SmartphoneNfc size={14} />
            {t("Disable")}
          </button>
          <button
            onClick={() =>
              modemAct(
                "modem.reset",
                {},
                t(
                  "Reset the modem? The mobile connection drops for about a minute.",
                ),
              )
            }
          >
            <Signal size={14} />
            {t("Reset")}
          </button>
        </div>
      </Card>
    </div>
  );
}
