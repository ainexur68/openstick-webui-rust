import { useEffect, useState } from "react";
import {
  Badge,
  Card,
  Code,
  Empty,
  Form,
  Input,
  Notice,
} from "../../components";
import { useI18n } from "../../i18n";
import { useJobDetails, useOperation } from "../../jobs";
import { band, modeHint, modeLabel, parseMode, type Band } from "./radio";

type Act = (
  action: string,
  params?: Record<string, string>,
  warning?: string,
) => void;

// "41302 - OPERATOR (lte, current)" lines from `mmcli --3gpp-scan`.
function parseScan(output = "") {
  const found = new Map<
    string,
    { code: string; name: string; tech: string; status: string }
  >();
  for (const m of output.matchAll(
    /(\d{5,6})\s*-\s*([^()\n]+?)\s*\(([^,()]+),\s*([a-z-]+)\)/g,
  )) {
    const key = `${m[1]}-${m[3]}`;
    found.set(key, {
      code: m[1],
      name: m[2].trim(),
      tech: m[3].trim(),
      status: m[4],
    });
  }
  return [...found.values()];
}

function BandGroup({
  title,
  bands,
  picked,
  current,
  toggle,
}: {
  title: string;
  bands: Band[];
  picked: Set<string>;
  current: Set<string>;
  toggle: (id: string) => void;
}) {
  const { t } = useI18n();
  if (!bands.length) return null;
  return (
    <div
      className="band-group"
      role="group"
      aria-label={t("{title} bands", { title })}
    >
      <span className="band-title">{title}</span>
      <div className="band-chips">
        {bands.map((b) => {
          const on = picked.has(b.id);
          const pending = on !== current.has(b.id);
          return (
            <button
              key={b.id}
              type="button"
              className={`band-chip ${on ? "on" : ""} ${pending ? "pending" : ""}`}
              aria-pressed={on}
              title={`${b.alias ? `${b.name} (UMTS ${b.alias})` : b.name}${b.mhz ? `, ${b.mhz.replace(" TDD", "")} MHz${b.mhz.endsWith("TDD") ? " TDD" : ""}` : ""}${pending ? (on ? t(", will be enabled") : t(", will be disabled")) : ""}`}
              onClick={() => toggle(b.id)}
            >
              <strong>{b.name}</strong>
              {b.mhz && (
                <small>
                  {b.mhz.replace(" TDD", "")}
                  {b.mhz.endsWith("TDD") ? " TDD" : ""}
                </small>
              )}
            </button>
          );
        })}
      </div>
    </div>
  );
}

export default function RadioTab({
  generic,
  gpp,
  modemAct,
}: {
  generic: any;
  gpp: any;
  modemAct: Act;
}) {
  const { t } = useI18n();
  const supportedModes: string[] = generic["supported-modes"] || [];
  const currentMode = generic["current-modes"] || "";
  const supportedBands: string[] = generic["supported-bands"] || [];
  const currentBands: string[] = generic["current-bands"] || [];
  const [mode, setMode] = useState(currentMode);
  const [picked, setPicked] = useState(new Set(currentBands));
  const [ussd, setUSSD] = useState("");
  const [at, setAT] = useState("AT+CSQ");
  // Follow the device after an apply or a refresh.
  useEffect(() => setMode(currentMode), [currentMode]);
  const currentKey = currentBands.join("|");
  useEffect(() => setPicked(new Set(currentBands)), [currentKey]);

  const scanOp = useOperation("modem.scan");
  const { job: scanJob } = useJobDetails(scanOp.job);
  const networks = parseScan(scanJob?.output);

  const all = supportedBands.map(band);
  const current = new Set(currentBands);
  const changedBands =
    picked.size !== currentBands.length ||
    currentBands.some((id) => !picked.has(id));
  const toggle = (id: string) =>
    setPicked((old) => {
      const next = new Set(old);
      next.has(id) ? next.delete(id) : next.add(id);
      return next;
    });
  const chosen = parseMode(mode);
  const noLteBand =
    chosen.allowed.includes("4g") &&
    !all.some((b) => b.tech === "lte" && picked.has(b.id));

  return (
    <div className="grid equal">
      <Card
        title={t("Network mode")}
        subtitle={t("Which technologies the modem may use")}
      >
        <div
          className="choice-list"
          role="radiogroup"
          aria-label={t("Network mode")}
        >
          {supportedModes.map((raw) => {
            const m = parseMode(raw);
            return (
              <label key={raw} className={`choice ${mode === raw ? "on" : ""}`}>
                <input
                  type="radio"
                  name="mode"
                  checked={mode === raw}
                  onChange={() => setMode(raw)}
                />
                <span>
                  <strong>
                    {modeLabel(m)}
                    {raw === currentMode && (
                      <Badge tone="green">{t("Current")}</Badge>
                    )}
                  </strong>
                  <small className="muted">{modeHint(m)}</small>
                </span>
              </label>
            );
          })}
        </div>
        <div className="inline-actions">
          <button
            className="primary"
            disabled={mode === currentMode}
            onClick={() =>
              modemAct(
                "modem.modes",
                {
                  allowed: chosen.allowed.join("|"),
                  preferred: chosen.preferred,
                },
                t(
                  'Switch to "{mode}"? Mobile data drops for a few seconds while the modem re-registers.',
                  { mode: modeLabel(chosen) },
                ),
              )
            }
          >
            {t("Apply mode")}
          </button>
        </div>
      </Card>
      <Card
        title={t("Bands")}
        subtitle={t("{enabled} of {total} enabled", {
          enabled: currentBands.length,
          total: supportedBands.length,
        })}
      >
        {(["lte", "3g", "other"] as const).map((tech) => (
          <BandGroup
            key={tech}
            title={{ lte: "LTE", "3g": "3G", other: t("Other") }[tech]}
            bands={all.filter((b) => b.tech === tech)}
            picked={picked}
            current={current}
            toggle={toggle}
          />
        ))}
        <div className="band-legend" aria-hidden="true">
          <span>
            <i className="band-chip on" /> {t("Enabled")}
          </span>
          <span>
            <i className="band-chip" /> {t("Supported, off")}
          </span>
          <span>
            <i className="band-chip pending" /> {t("Changed, not applied")}
          </span>
        </div>
        {noLteBand && (
          <Notice>
            {t("The current mode allows LTE but no LTE band is selected.")}
          </Notice>
        )}
        <div className="inline-actions wrap">
          <button
            className="primary"
            disabled={!changedBands || picked.size === 0}
            onClick={() =>
              modemAct(
                "modem.bands",
                {
                  bands: supportedBands
                    .filter((id) => picked.has(id))
                    .join("|"),
                },
                t(
                  "Apply these bands? Mobile data drops while the modem re-registers. A band set with no coverage leaves the stick offline until you change it back.",
                ),
              )
            }
          >
            {t("Apply bands")}
          </button>
          <button onClick={() => setPicked(new Set(supportedBands))}>
            {t("Select all")}
          </button>
          <button onClick={() => setPicked(new Set())}>
            {t("Deselect all")}
          </button>
          {changedBands && (
            <button onClick={() => setPicked(new Set(currentBands))}>
              {t("Undo changes")}
            </button>
          )}
        </div>
      </Card>
      <Card
        title={t("Operator")}
        subtitle={
          gpp["operator-name"]
            ? t("Registered on {name} ({code})", {
                name: gpp["operator-name"],
                code: gpp["operator-code"] || "",
              })
            : t("Not registered")
        }
      >
        {networks.length ? (
          <div className="operator-list">
            {networks.map((n) => (
              <div className="operator" key={`${n.code}-${n.tech}`}>
                <span>
                  <strong>{n.name}</strong>
                  <small className="muted mono">
                    {n.code} · {n.tech.toUpperCase()}
                  </small>
                </span>
                <Badge
                  tone={
                    n.status === "current"
                      ? "green"
                      : n.status === "forbidden"
                        ? "red"
                        : "neutral"
                  }
                >
                  {n.status}
                </Badge>
                <button
                  disabled={n.status === "current" || n.status === "forbidden"}
                  onClick={() =>
                    modemAct(
                      "modem.register",
                      { operator: n.code },
                      t(
                        "Register on {name}? This locks the modem to that network until you return to automatic.",
                        { name: n.name },
                      ),
                    )
                  }
                >
                  {t("Use")}
                </button>
              </div>
            ))}
          </div>
        ) : scanOp.running ? (
          <Empty>{t("Scanning. This takes up to two minutes.")}</Empty>
        ) : (
          <Empty>{t("Scan to list the networks in range.")}</Empty>
        )}
        <div className="inline-actions wrap">
          <button
            disabled={scanOp.running}
            onClick={() =>
              modemAct(
                "modem.scan",
                {},
                t(
                  "Scan for networks? Mobile data can stop for up to two minutes.",
                ),
              )
            }
          >
            {scanOp.running ? t("Scanning") : t("Scan networks")}
          </button>
          <button
            onClick={() =>
              modemAct(
                "modem.register",
                { operator: "" },
                t("Return to automatic network selection?"),
              )
            }
          >
            {t("Automatic selection")}
          </button>
        </div>
      </Card>
      <div className="stack">
        <Card title="USSD" subtitle={t("Balance checks and carrier menus")}>
          <Form
            submit={t("Send USSD")}
            onSubmit={() => modemAct("modem.ussd", { command: ussd })}
          >
            <Input
              label={t("Code")}
              placeholder="*123#"
              value={ussd}
              onChange={(e) => setUSSD(e.target.value)}
            />
          </Form>
        </Card>
        <Card
          title={t("AT command")}
          subtitle={t("Raw modem command. The reply appears in Activity")}
        >
          <Form
            submit={t("Run")}
            onSubmit={() =>
              modemAct(
                "modem.at",
                { command: at },
                t("Run this AT command? It can change saved modem state."),
              )
            }
          >
            <Input
              label={t("Command")}
              value={at}
              onChange={(e) => setAT(e.target.value)}
            />
          </Form>
        </Card>
        <Card
          title={t("Radio power")}
          subtitle={t("Currently {state}", {
            state: generic["power-state"] || "unknown",
          })}
        >
          <div className="inline-actions wrap">
            {[
              ["on", t("On")],
              ["low", t("Low power (flight mode)")],
              ["off", t("Off")],
            ].map(([state, label]) => (
              <button
                key={state}
                disabled={generic["power-state"] === state}
                onClick={() =>
                  modemAct(
                    "modem.power",
                    { state },
                    state === "on"
                      ? ""
                      : t("Set the radio to {label}? Mobile data stops.", {
                          label: label.toLowerCase(),
                        }),
                  )
                }
              >
                {label}
              </button>
            ))}
          </div>
        </Card>
      </div>
      {scanJob?.status === "failed" && <Code>{scanJob.output}</Code>}
    </div>
  );
}
