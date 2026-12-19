import { useEffect, useState } from "react";
import { Play, Plus, RotateCw, Square, Trash2, Zap } from "lucide-react";
import { api, bytes, duration, useData } from "../api";
import { formatDateTime, useI18n } from "../i18n";
import {
  Badge,
  Card,
  Code,
  Empty,
  ErrorBox,
  Field,
  Form,
  KV,
  Led,
  Modal,
  Notice,
  PageIntro,
  Refresh,
  Select,
  Input,
  useActions,
} from "../components";

interface ProxyNode {
  id: string;
  name: string;
  protocol: string;
  server: string;
  port: number;
  transport: string;
  security: string;
  sub?: string;
  browserFingerprint: boolean;
  nativeTLS: boolean;
  unsupported?: string;
  latency: number;
  edited?: boolean;
}
interface Rule {
  kind: string;
  values: string;
  outbound: string;
}

const udpProtocols = ["hysteria2", "hysteria", "tuic", "juicity", "wireguard"];

function NodeBadges({ node }: { node: ProxyNode }) {
  const { t } = useI18n();
  return (
    <div className="inline-actions wrap">
      {node.unsupported && <Badge tone="red">{t("unsupported")}</Badge>}
      {node.security === "reality" && <Badge tone="amber">REALITY</Badge>}
      {node.browserFingerprint && !node.nativeTLS && (
        <Badge tone="amber">
          {t("browser fingerprint: ~3x slower on this CPU")}
        </Badge>
      )}
      {node.nativeTLS && <Badge tone="green">{t("native TLS")}</Badge>}
      {node.protocol === "hysteria" && (
        <Badge tone="amber">{t("~25 Mbps on this CPU")}</Badge>
      )}
      {node.edited && <Badge>{t("edited")}</Badge>}
    </div>
  );
}

export default function V2rayaPage() {
  const { t, tc } = useI18n();
  const { data, error, reload } = useData("v2raya", 6000);
  const { act, notify } = useActions();
  const [links, setLinks] = useState(""),
    [subName, setSubName] = useState(""),
    [subURL, setSubURL] = useState(""),
    [mode, setMode] = useState("rules"),
    [own, setOwn] = useState(false),
    [rules, setRules] = useState<Rule[]>([]),
    [editing, setEditing] = useState<{ node: ProxyNode; json: string } | null>(
      null,
    ),
    [loaded, setLoaded] = useState("");
  const settingsKey = data ? JSON.stringify(data.settings) : "";
  useEffect(() => {
    if (data && settingsKey !== loaded) {
      setMode(data.settings.mode);
      setOwn(!!data.settings.ownTraffic);
      setRules(data.settings.rules || []);
      setLoaded(settingsKey);
    }
  }, [data, settingsKey, loaded]);
  const nodes: ProxyNode[] = data?.nodes || [];
  const running = !!data?.status?.active;
  const active = nodes.find((n) => n.id === data?.settings?.active);
  const deviceClock = data?.clock
    ? formatDateTime(data.clock.device * 1000)
    : "";
  const skew = data?.clock
    ? Math.abs(data.clock.device - Math.floor(Date.now() / 1000))
    : 0;
  const blocked = (data?.openconnect?.length || 0) > 0;

  async function openEditor(node: ProxyNode) {
    try {
      const result = await api(`proxy/node?id=${node.id}`);
      setEditing({ node, json: JSON.stringify(result.outbound, null, 2) });
    } catch (e) {
      notify((e as Error).message, true);
    }
  }
  const rulesPayload = JSON.stringify(
    rules.filter((r) => r.values.trim() !== ""),
  );

  return (
    <>
      <PageIntro
        title="v2rayA"
        description={t(
          "Proxy LAN clients through share links or subscriptions using TPROXY.",
        )}
      >
        <Refresh onClick={reload} />
        {running ? (
          <>
            <button onClick={() => act("v2raya.restart")}>
              <RotateCw size={14} />
              {t("Restart")}
            </button>
            <button className="danger-text" onClick={() => act("v2raya.stop")}>
              <Square size={14} />
              {t("Stop")}
            </button>
          </>
        ) : (
          <button
            className="primary"
            disabled={!active || blocked}
            onClick={() =>
              act(
                "v2raya.start",
                {},
                t(
                  "Start the proxy? LAN clients are redirected through the selected node. Stopping restores direct internet.",
                ),
              )
            }
          >
            <Play size={14} />
            {t("Start")}
          </button>
        )}
      </PageIntro>
      <ErrorBox error={error} />
      {data && !data.coreInstalled && (
        <Notice danger>
          {t("v2raya_core is missing from /usr/local/bin/v2raya_core.")}
        </Notice>
      )}
      {blocked && (
        <Notice danger>
          {t(
            "OpenConnect is active ({list}). Stop it first. It cannot run with the proxy.",
            { list: data.openconnect.join(", ") },
          )}
        </Notice>
      )}
      {data && !data.clock.synchronized && skew > 30 && (
        <Notice>
          {t(
            "The device clock is not synchronized. A clock off by more than a few seconds breaks Shadowsocks 2022, VMess and TLS.",
          )}
          <ul className="help-list">
            <li>{t("The stick has no battery backed clock.")}</li>
            <li>{t("Device time: {time}", { time: deviceClock })}</li>
            {skew > 5 && (
              <li>
                {t("This browser differs by {diff}.", {
                  diff: duration(skew),
                })}
              </li>
            )}
          </ul>
          <button
            onClick={() =>
              act(
                "v2raya.setclock",
                { epoch: String(Math.floor(Date.now() / 1000)) },
                t("Set the device clock to {time}, this browser's time?", {
                  time: formatDateTime(Date.now()),
                }),
              )
            }
          >
            {t("Set device clock from this browser")}
          </button>
        </Notice>
      )}
      <div className="grid one-two">
        <div className="stack">
          <Card title={t("Status")} subtitle={t("Proxy state and active node")}>
            <KV
              rows={[
                [
                  t("State"),
                  <Badge tone={running ? "green" : "neutral"}>
                    {running ? t("running") : t("stopped")}
                  </Badge>,
                ],
                [t("Active node"), active ? active.name : t("None selected")],
                [
                  t("Mode"),
                  data?.settings?.mode === "global"
                    ? t("Proxy all")
                    : t("Rules (LAN and private always direct)"),
                ],
                [
                  t("Core memory"),
                  running && data.status.rssKiB
                    ? bytes(data.status.rssKiB * 1024)
                    : "",
                ],
                [
                  t("Uptime"),
                  running && data.status.uptime
                    ? duration(data.status.uptime)
                    : "",
                ],
                [
                  t("Proxied interfaces"),
                  data?.lan?.length ? data.lan.join(", ") : t("None detected"),
                ],
                [
                  t("Stick's own traffic"),
                  data?.settings?.ownTraffic ? t("Proxied") : t("Direct"),
                ],
              ]}
            />
            <div className="inline-actions wrap">
              {data?.status?.enabled ? (
                <button onClick={() => act("v2raya.disable")}>
                  {t("Autostart off")}
                </button>
              ) : (
                <button
                  disabled={blocked}
                  onClick={() =>
                    act(
                      "v2raya.enable",
                      {},
                      t(
                        "Start the proxy at boot? Only do this if the clock is reliable (LTE connected).",
                      ),
                    )
                  }
                >
                  {t("Autostart on")}
                </button>
              )}
              {data?.status?.enabled && (
                <Badge tone="green">{t("autostart on")}</Badge>
              )}
            </div>
          </Card>
          <Card
            title={t("Routing")}
            subtitle={t("LAN and private ranges are never proxied")}
          >
            <Select
              label={t("Mode")}
              value={mode}
              onChange={(e) => setMode(e.target.value)}
              options={[
                ["rules", t("Rules: custom rules, everything else proxied")],
                ["global", t("Proxy all: custom rules ignored")],
              ]}
            />
            <label className="check-row">
              <input
                type="checkbox"
                checked={own}
                onChange={(e) => setOwn(e.target.checked)}
              />{" "}
              {t("Also proxy the stick's own traffic")}
            </label>
            {mode === "rules" && (
              <>
                <div className="section-label">
                  {t("Custom rules (in order)")}
                </div>
                {rules.map((rule, index) => (
                  <div className="inline-actions wrap" key={index}>
                    <select
                      aria-label={t("Rule type")}
                      value={rule.kind}
                      onChange={(e) =>
                        setRules(
                          rules.map((r, i) =>
                            i === index ? { ...r, kind: e.target.value } : r,
                          ),
                        )
                      }
                    >
                      <option value="domain">{t("Domains")}</option>
                      <option value="ip">{t("IP / CIDR")}</option>
                    </select>
                    <input
                      aria-label={t("Rule entries")}
                      placeholder={
                        rule.kind === "domain"
                          ? "example.com full:a.b.com keyword:ads"
                          : "8.8.8.0/24 1.1.1.1"
                      }
                      value={rule.values}
                      onChange={(e) =>
                        setRules(
                          rules.map((r, i) =>
                            i === index ? { ...r, values: e.target.value } : r,
                          ),
                        )
                      }
                    />
                    <select
                      aria-label={t("Rule action")}
                      value={rule.outbound}
                      onChange={(e) =>
                        setRules(
                          rules.map((r, i) =>
                            i === index
                              ? { ...r, outbound: e.target.value }
                              : r,
                          ),
                        )
                      }
                    >
                      <option value="direct">{t("Direct")}</option>
                      <option value="proxy">{t("Proxy")}</option>
                      <option value="block">{t("Block")}</option>
                    </select>
                    <button
                      aria-label={t("Remove rule")}
                      onClick={() =>
                        setRules(rules.filter((_, i) => i !== index))
                      }
                    >
                      <Trash2 size={14} />
                    </button>
                  </div>
                ))}
                <button
                  onClick={() =>
                    setRules([
                      ...rules,
                      { kind: "domain", values: "", outbound: "direct" },
                    ])
                  }
                >
                  <Plus size={14} />
                  {t("Add rule")}
                </button>
              </>
            )}
            <div className="form-actions">
              <button
                className="primary"
                onClick={() =>
                  act(
                    "v2raya.settings",
                    {
                      mode,
                      ownTraffic: String(own),
                      rules: rulesPayload,
                    },
                    running
                      ? t("Save routing? The proxy restarts to apply it.")
                      : t("Save routing settings?"),
                  )
                }
              >
                {t("Save routing")}
              </button>
            </div>
            <p className="muted">
              {t(
                data?.geodata
                  ? "Geodata (geoip, geosite) is available."
                  : "Geodata (geoip, geosite) is not available.",
              )}{" "}
              <button
                disabled={!running}
                onClick={() =>
                  act(
                    "v2raya.geodata",
                    {},
                    t(
                      "Download geoip.dat and geosite.dat (about 20 MB) through the proxy?",
                    ),
                  )
                }
              >
                {t("Download geodata")}
              </button>{" "}
              {!running && t("Start the proxy first.")}
            </p>
          </Card>
        </div>
        <div className="stack">
          <Card
            title={t("Nodes")}
            subtitle={t("{count} nodes", { count: nodes.length })}
            actions={
              <button
                onClick={() =>
                  act("v2raya.test", {}, t("Test every TCP node?"))
                }
              >
                <Zap size={14} />
                {t("Test latency")}
              </button>
            }
          >
            {nodes.length === 0 ? (
              <Empty>
                {t("Paste share links or add a subscription below.")}
              </Empty>
            ) : (
              <div className="table-wrap">
                <table>
                  <thead>
                    <tr>
                      <th>{tc("Name_col", "Name")}</th>
                      <th>{t("Type")}</th>
                      <th>{tc("Latency_col", "Latency")}</th>
                      <th />
                    </tr>
                  </thead>
                  <tbody>
                    {nodes.map((node) => (
                      <tr key={node.id}>
                        <td>
                          <strong>
                            {node.id === data.settings.active && (
                              <Led tone="ok" />
                            )}
                            {node.name}
                          </strong>
                          <small>
                            {node.server}:{node.port}
                          </small>
                          <NodeBadges node={node} />
                          {node.unsupported && (
                            <small className="muted">{node.unsupported}</small>
                          )}
                        </td>
                        <td>
                          {node.protocol}
                          <small>
                            {node.transport}
                            {node.security !== "none" && ` + ${node.security}`}
                          </small>
                        </td>
                        <td>
                          {udpProtocols.includes(node.protocol) ||
                          node.transport === "kcp"
                            ? "UDP"
                            : node.latency > 0
                              ? `${node.latency} ms`
                              : node.latency < 0
                                ? t("failed")
                                : "-"}
                        </td>
                        <td>
                          <div className="inline-actions wrap">
                            <button
                              disabled={!!node.unsupported}
                              onClick={() =>
                                act("v2raya.node.select", { id: node.id })
                              }
                            >
                              {t("Use")}
                            </button>
                            <button
                              onClick={() =>
                                act("v2raya.test", { ids: node.id })
                              }
                            >
                              {t("Test")}
                            </button>
                            {node.browserFingerprint &&
                              node.security !== "reality" && (
                                <button
                                  onClick={() =>
                                    act("v2raya.node.native", {
                                      id: node.id,
                                      enabled: String(!node.nativeTLS),
                                    })
                                  }
                                >
                                  {node.nativeTLS
                                    ? t("Browser fingerprint")
                                    : t("Use native TLS")}
                                </button>
                              )}
                            <button onClick={() => openEditor(node)}>
                              {t("Edit JSON")}
                            </button>
                            <button
                              className="danger-text"
                              onClick={() =>
                                act("v2raya.node.delete", { id: node.id })
                              }
                            >
                              {t("Delete")}
                            </button>
                          </div>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
            <ul className="help-list muted">
              <li>{t("Hysteria2 is CPU bound here, about 25 Mbps.")}</li>
              <li>
                {t(
                  "Native TLS is about 3 times faster than a browser fingerprint.",
                )}
              </li>
            </ul>
          </Card>
          <Card
            title={t("Import")}
            subtitle="vmess, vless, ss, trojan, trojan-go, socks, http, hysteria2, tuic, juicity, anytls, wireguard"
          >
            <Form
              submit={t("Import links")}
              onSubmit={() => act("v2raya.import", { links })}
            >
              <Field label={t("Share links, one per line")}>
                <textarea
                  className="editor"
                  rows={5}
                  value={links}
                  onChange={(e) => setLinks(e.target.value)}
                  spellCheck={false}
                />
              </Field>
            </Form>
          </Card>
          <Card
            title={t("Subscriptions")}
            subtitle={t("Fetched by the stick over the internet")}
          >
            {data?.subs?.map((sub: any) => (
              <div className="tunnel-item" key={sub.id}>
                <div>
                  <strong>{sub.name}</strong>
                  <small className="muted">
                    {tc("{count} nodes_sub", "{count} nodes", {
                      count: sub.count,
                    })}
                    {sub.updated &&
                      !sub.updated.startsWith("0001") &&
                      t(", updated {time}", {
                        time: formatDateTime(sub.updated),
                      })}
                  </small>
                  {sub.error && <small className="muted">{sub.error}</small>}
                </div>
                <div className="inline-actions wrap">
                  <button
                    onClick={() => act("v2raya.sub.refresh", { id: sub.id })}
                  >
                    {t("Refresh")}
                  </button>
                  <button
                    className="danger-text"
                    onClick={() =>
                      act(
                        "v2raya.sub.delete",
                        { id: sub.id },
                        t("Delete this subscription and all its nodes?"),
                      )
                    }
                  >
                    {t("Delete with nodes")}
                  </button>
                </div>
              </div>
            ))}
            <Form
              submit={t("Add subscription")}
              onSubmit={() =>
                act("v2raya.sub.add", { name: subName, url: subURL })
              }
            >
              <Input
                label={tc("Name_col", "Name")}
                value={subName}
                onChange={(e) => setSubName(e.target.value)}
              />
              <Input
                label={t("URL (http, https or sub://)")}
                value={subURL}
                onChange={(e) => setSubURL(e.target.value)}
                required
              />
            </Form>
          </Card>
        </div>
      </div>
      <Card
        title={t("Core log")}
        subtitle={t("Last 100 lines of openstick-v2raya.service")}
      >
        <Code>{data?.logs}</Code>
      </Card>
      {editing && (
        <Modal
          wide
          title={t("Outbound JSON: {name}", { name: editing.node.name })}
          onClose={() => setEditing(null)}
        >
          <Notice>
            {t(
              "Raw v2raya_core outbound, validated before saving. The tag and socket mark are added for you.",
            )}
          </Notice>
          <Form
            submit={t("Validate and save")}
            onSubmit={() => {
              const json = editing.json;
              act("v2raya.node.edit", { id: editing.node.id, outbound: json });
              setEditing(null);
            }}
          >
            <Field label={t("Outbound")}>
              <textarea
                className="editor"
                rows={22}
                value={editing.json}
                spellCheck={false}
                onChange={(e) =>
                  setEditing({ ...editing, json: e.target.value })
                }
              />
            </Field>
          </Form>
        </Modal>
      )}
    </>
  );
}
