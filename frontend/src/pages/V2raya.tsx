import { useEffect, useState } from "react";
import { Play, Plus, RotateCw, Square, Trash2, Zap } from "lucide-react";
import { api, bytes, duration, useData } from "../api";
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
  return (
    <div className="inline-actions wrap">
      {node.unsupported && <Badge tone="red">unsupported</Badge>}
      {node.security === "reality" && <Badge tone="amber">REALITY</Badge>}
      {node.browserFingerprint && !node.nativeTLS && (
        <Badge tone="amber">browser fingerprint: ~3x slower on this CPU</Badge>
      )}
      {node.nativeTLS && <Badge tone="green">native TLS</Badge>}
      {node.protocol === "hysteria" && (
        <Badge tone="amber">~25 Mbps on this CPU</Badge>
      )}
      {node.edited && <Badge>edited</Badge>}
    </div>
  );
}

export default function V2rayaPage() {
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
    ? new Date(data.clock.device * 1000).toLocaleString()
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
        description="Proxy LAN clients through share links or subscriptions using TPROXY."
      >
        <Refresh onClick={reload} />
        {running ? (
          <>
            <button onClick={() => act("v2raya.restart")}>
              <RotateCw size={14} />
              Restart
            </button>
            <button className="danger-text" onClick={() => act("v2raya.stop")}>
              <Square size={14} />
              Stop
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
                "Start the proxy? LAN clients are redirected through the selected node. Stopping restores direct internet.",
              )
            }
          >
            <Play size={14} />
            Start
          </button>
        )}
      </PageIntro>
      <ErrorBox error={error} />
      {data && !data.coreInstalled && (
        <Notice danger>
          v2raya_core is missing from /usr/local/bin/v2raya_core.
        </Notice>
      )}
      {blocked && (
        <Notice danger>
          OpenConnect is active ({data.openconnect.join(", ")}). Stop it first.
          It cannot run with the proxy.
        </Notice>
      )}
      {data && !data.clock.synchronized && skew > 30 && (
        <Notice>
          The device clock is not synchronized. A clock off by more than a few
          seconds breaks Shadowsocks 2022, VMess and TLS.
          <ul className="help-list">
            <li>The stick has no battery backed clock.</li>
            <li>Device time: {deviceClock}</li>
            {skew > 5 && <li>This browser differs by {duration(skew)}.</li>}
          </ul>
          <button
            onClick={() =>
              act(
                "v2raya.setclock",
                { epoch: String(Math.floor(Date.now() / 1000)) },
                `Set the device clock to ${new Date().toLocaleString()}, this browser's time?`,
              )
            }
          >
            Set device clock from this browser
          </button>
        </Notice>
      )}
      <div className="grid one-two">
        <div className="stack">
          <Card title="Status" subtitle="Proxy state and active node">
            <KV
              rows={[
                [
                  "State",
                  <Badge tone={running ? "green" : "neutral"}>
                    {running ? "running" : "stopped"}
                  </Badge>,
                ],
                ["Active node", active ? active.name : "None selected"],
                [
                  "Mode",
                  data?.settings?.mode === "global"
                    ? "Proxy all"
                    : "Rules (LAN and private always direct)",
                ],
                [
                  "Core memory",
                  running && data.status.rssKiB
                    ? bytes(data.status.rssKiB * 1024)
                    : "",
                ],
                [
                  "Uptime",
                  running && data.status.uptime
                    ? duration(data.status.uptime)
                    : "",
                ],
                [
                  "Proxied interfaces",
                  data?.lan?.length ? data.lan.join(", ") : "None detected",
                ],
                [
                  "Stick's own traffic",
                  data?.settings?.ownTraffic ? "Proxied" : "Direct",
                ],
              ]}
            />
            <div className="inline-actions wrap">
              {data?.status?.enabled ? (
                <button onClick={() => act("v2raya.disable")}>
                  Autostart off
                </button>
              ) : (
                <button
                  disabled={blocked}
                  onClick={() =>
                    act(
                      "v2raya.enable",
                      {},
                      "Start the proxy at boot? Only do this if the clock is reliable (LTE connected).",
                    )
                  }
                >
                  Autostart on
                </button>
              )}
              {data?.status?.enabled && (
                <Badge tone="green">autostart on</Badge>
              )}
            </div>
          </Card>
          <Card
            title="Routing"
            subtitle="LAN and private ranges are never proxied"
          >
            <Select
              label="Mode"
              value={mode}
              onChange={(e) => setMode(e.target.value)}
              options={[
                ["rules", "Rules: custom rules, everything else proxied"],
                ["global", "Proxy all: custom rules ignored"],
              ]}
            />
            <label className="check-row">
              <input
                type="checkbox"
                checked={own}
                onChange={(e) => setOwn(e.target.checked)}
              />{" "}
              Also proxy the stick's own traffic
            </label>
            {mode === "rules" && (
              <>
                <div className="section-label">Custom rules (in order)</div>
                {rules.map((rule, index) => (
                  <div className="inline-actions wrap" key={index}>
                    <select
                      aria-label="Rule type"
                      value={rule.kind}
                      onChange={(e) =>
                        setRules(
                          rules.map((r, i) =>
                            i === index ? { ...r, kind: e.target.value } : r,
                          ),
                        )
                      }
                    >
                      <option value="domain">Domains</option>
                      <option value="ip">IP / CIDR</option>
                    </select>
                    <input
                      aria-label="Rule entries"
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
                      aria-label="Rule action"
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
                      <option value="direct">Direct</option>
                      <option value="proxy">Proxy</option>
                      <option value="block">Block</option>
                    </select>
                    <button
                      aria-label="Remove rule"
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
                  Add rule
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
                      ? "Save routing? The proxy restarts to apply it."
                      : "Save routing settings?",
                  )
                }
              >
                Save routing
              </button>
            </div>
            <p className="muted">
              Geodata (geoip, geosite) is {data?.geodata ? "" : "not "}
              available.{" "}
              <button
                disabled={!running}
                onClick={() =>
                  act(
                    "v2raya.geodata",
                    {},
                    "Download geoip.dat and geosite.dat (about 20 MB) through the proxy?",
                  )
                }
              >
                Download geodata
              </button>{" "}
              {!running && "Start the proxy first."}
            </p>
          </Card>
        </div>
        <div className="stack">
          <Card
            title="Nodes"
            subtitle={`${nodes.length} nodes`}
            actions={
              <button
                onClick={() => act("v2raya.test", {}, "Test every TCP node?")}
              >
                <Zap size={14} />
                Test latency
              </button>
            }
          >
            {nodes.length === 0 ? (
              <Empty>Paste share links or add a subscription below.</Empty>
            ) : (
              <div className="table-wrap">
                <table>
                  <thead>
                    <tr>
                      <th>Name</th>
                      <th>Type</th>
                      <th>Latency</th>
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
                                ? "failed"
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
                              Use
                            </button>
                            <button
                              onClick={() =>
                                act("v2raya.test", { ids: node.id })
                              }
                            >
                              Test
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
                                    ? "Browser fingerprint"
                                    : "Use native TLS"}
                                </button>
                              )}
                            <button onClick={() => openEditor(node)}>
                              Edit JSON
                            </button>
                            <button
                              className="danger-text"
                              onClick={() =>
                                act("v2raya.node.delete", { id: node.id })
                              }
                            >
                              Delete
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
              <li>Hysteria2 is CPU bound here, about 25 Mbps.</li>
              <li>
                Native TLS is about 3 times faster than a browser fingerprint.
              </li>
            </ul>
          </Card>
          <Card
            title="Import"
            subtitle="vmess, vless, ss, trojan, trojan-go, socks, http, hysteria2, tuic, juicity, anytls, wireguard"
          >
            <Form
              submit="Import links"
              onSubmit={() => act("v2raya.import", { links })}
            >
              <Field label="Share links, one per line">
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
            title="Subscriptions"
            subtitle="Fetched by the stick over the internet"
          >
            {data?.subs?.map((sub: any) => (
              <div className="tunnel-item" key={sub.id}>
                <div>
                  <strong>{sub.name}</strong>
                  <small className="muted">
                    {sub.count} nodes
                    {sub.updated &&
                      !sub.updated.startsWith("0001") &&
                      `, updated ${new Date(sub.updated).toLocaleString()}`}
                  </small>
                  {sub.error && <small className="muted">{sub.error}</small>}
                </div>
                <div className="inline-actions wrap">
                  <button
                    onClick={() => act("v2raya.sub.refresh", { id: sub.id })}
                  >
                    Refresh
                  </button>
                  <button
                    className="danger-text"
                    onClick={() =>
                      act(
                        "v2raya.sub.delete",
                        { id: sub.id },
                        "Delete this subscription and all its nodes?",
                      )
                    }
                  >
                    Delete with nodes
                  </button>
                </div>
              </div>
            ))}
            <Form
              submit="Add subscription"
              onSubmit={() =>
                act("v2raya.sub.add", { name: subName, url: subURL })
              }
            >
              <Input
                label="Name"
                value={subName}
                onChange={(e) => setSubName(e.target.value)}
              />
              <Input
                label="URL (http, https or sub://)"
                value={subURL}
                onChange={(e) => setSubURL(e.target.value)}
                required
              />
            </Form>
          </Card>
        </div>
      </div>
      <Card
        title="Core log"
        subtitle="Last 100 lines of openstick-v2raya.service"
      >
        <Code>{data?.logs}</Code>
      </Card>
      {editing && (
        <Modal
          wide
          title={`Outbound JSON: ${editing.node.name}`}
          onClose={() => setEditing(null)}
        >
          <Notice>
            Raw v2raya_core outbound, validated before saving. The tag and
            socket mark are added for you.
          </Notice>
          <Form
            submit="Validate and save"
            onSubmit={() => {
              const json = editing.json;
              act("v2raya.node.edit", { id: editing.node.id, outbound: json });
              setEditing(null);
            }}
          >
            <Field label="Outbound">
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
