import { useState } from "react";
import { Cpu, Eye, EyeOff, RadioTower, Signal, SmartphoneNfc } from "lucide-react";
import { Badge, Card, Empty, KV } from "../../components";
import {
  gradeNames,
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
  const [shown, setShown] = useState(false);
  if (!value) return null;
  return (
    <span className="secret">
      <span className="mono">{shown ? value : mask(value)}</span>
      <button
        className="icon-button"
        aria-label={shown ? "Hide" : "Show"}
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
  modemAct: (action: string, params?: Record<string, string>, warning?: string) => void;
}) {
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
  const data = bearers.find((b) => b.connected === "yes" && b.type !== "default-attach") || bearers[0];
  const attachAPN = mm(gpp.eps?.["initial-bearer"]?.settings?.apn);
  const owns = generic["own-numbers"];
  const ownNumber = mm(Array.isArray(owns) ? owns[0] : owns);
  const vendor = /^\d?$/.test(mm(generic.manufacturer)) ? "" : mm(generic.manufacturer);
  return (
    <div className="grid equal">
      <Card
        title="Signal"
        subtitle={
          signal.tech
            ? `${techLabel[signal.tech] || signal.tech}, updates every ${signal.rate || 10} s`
            : "Extended metrics"
        }
        actions={
          grade ? (
            <Badge tone={toneBadge[gradeTone(grade)]}>{gradeNames[grade]}</Badge>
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
                <span className={`bars ${gradeTone(m.grade)}`} aria-label={gradeNames[m.grade]}>
                  {[1, 2, 3, 4].map((step) => (
                    <i key={step} className={step <= m.grade ? "on" : ""} />
                  ))}
                </span>
              </div>
            ))}
            <p className="muted signal-note">
              ModemManager reports {generic["signal-quality"]?.value ?? "?"}% quality. The
              grade above uses RSRP, RSRQ and SNR, which decide real throughput.
            </p>
          </div>
        ) : (
          <Empty>
            {signal.rate
              ? "The modem has not reported signal values yet."
              : "Starting signal polling. Values appear within 10 seconds."}
          </Empty>
        )}
      </Card>
      <Card
        title="Connection"
        subtitle={mm(gpp["operator-name"]) || "Mobile network"}
        actions={
          <Badge tone={generic.state === "connected" ? "green" : generic.state === "failed" ? "red" : "amber"}>
            {generic.state || "unknown"}
          </Badge>
        }
      >
        <KV
          rows={[
            ["Network", [mm(gpp["operator-name"]), mm(gpp["operator-code"])].filter(Boolean).join(" · ")],
            ["Registration", registration[gpp["registration-state"]] || mm(gpp["registration-state"])],
            ["Technology", techLabel[tech] || tech.toUpperCase()],
            ["Network mode", mode.allowed.length ? modeLabel(mode) : ""],
            ["Data", mm(gpp["packet-service-state"]) === "attached" ? "Attached" : "Detached"],
            ["APN", data?.apn || ""],
            ["IP address", data?.ipv4 || data?.ipv6 || ""],
            ["Carrier DNS", data?.dns || ""],
            ...(attachAPN && attachAPN !== data?.apn
              ? ([["Attach APN", <span title="Set by the network for LTE registration. Data uses the APN above.">{attachAPN} (network)</span>]] as [string, React.ReactNode][])
              : []),
          ].filter(([, value]) => value) as [string, React.ReactNode][]}
        />
      </Card>
      <Card
        title="SIM"
        subtitle={mm(sim["operator-name"]) || (sim["operator-code"] ? `Issued by ${sim["operator-code"]}` : "")}
        actions={
          entry.sim ? (
            <Badge tone={sim.active === "yes" ? "green" : "amber"}>
              {sim.active === "yes" ? "Active" : "Inactive"}
            </Badge>
          ) : undefined
        }
      >
        {entry.sim ? (
          <KV
            rows={[
              ["Phone number", ownNumber],
              ["Issuer code", mm(sim["operator-code"])],
              ["ICCID", <Secret value={mm(sim.iccid)} />],
              ["IMSI", <Secret value={mm(sim.imsi)} />],
              [
                "PIN attempts left",
                retry("sim-pin") ? `${retry("sim-pin")} PIN, ${retry("sim-puk") ?? "?"} PUK` : "",
              ],
              ["Type", mm(sim["sim-type"]) || mm(sim["esim-status"])],
            ].filter(([, value]) => value) as [string, React.ReactNode][]}
          />
        ) : (
          <Empty>No SIM detected. Insert one to use mobile data.</Empty>
        )}
      </Card>
      <Card
        title="Modem"
        subtitle={vendor ? `${vendor} ${mm(generic.model)}` : "Qualcomm MSM8916 integrated modem"}
        actions={<Cpu size={18} className="muted" />}
      >
        <KV
          rows={[
            ["Firmware", mm(generic.revision)],
            ["IMEI", <Secret value={mm(gpp.imei)} />],
            ["Power", mm(generic["power-state"])],
            ["Bands available", String((generic["supported-bands"] || []).length || "")],
          ].filter(([, value]) => value) as [string, React.ReactNode][]}
        />
        <div className="inline-actions wrap">
          <button onClick={() => modemAct("modem.enable")}>
            <RadioTower size={14} />
            Enable
          </button>
          <button onClick={() => modemAct("modem.disable", {}, "Disable the modem? Mobile data stops.")}>
            <SmartphoneNfc size={14} />
            Disable
          </button>
          <button
            onClick={() =>
              modemAct("modem.reset", {}, "Reset the modem? The mobile connection drops for about a minute.")
            }
          >
            <Signal size={14} />
            Reset
          </button>
        </div>
      </Card>
    </div>
  );
}
