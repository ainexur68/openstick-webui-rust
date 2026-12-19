import { useState } from "react";
import { Pencil, Plus, Trash2 } from "lucide-react";
import { api, bytes, encode, type Profile, useData } from "../api";
import { useI18n } from "../i18n";
import {
  connectionType,
  connectionTypes,
  inUse,
  linkState,
  neighborState,
} from "../labels";
import {
  Badge,
  Card,
  Code,
  Empty,
  ErrorBox,
  Field,
  Form,
  Input,
  KV,
  Loading,
  Modal,
  Notice,
  PageIntro,
  Refresh,
  Select,
  Tabs,
  useActions,
} from "../components";
import { fieldMeta } from "./profileFields";

const propertyGroups: Record<string, string[]> = {
  Connection: [
    "connection.id",
    "connection.interface-name",
    "connection.autoconnect",
    "connection.autoconnect-priority",
  ],
  IPv4: [
    "ipv4.method",
    "ipv4.addresses",
    "ipv4.gateway",
    "ipv4.dns",
    "ipv4.dns-search",
    "ipv4.ignore-auto-dns",
    "ipv4.routes",
    "ipv4.route-metric",
    "ipv4.never-default",
    "ipv4.may-fail",
    "ipv4.dhcp-client-id",
  ],
  IPv6: [
    "ipv6.method",
    "ipv6.addresses",
    "ipv6.gateway",
    "ipv6.dns",
    "ipv6.ignore-auto-dns",
    "ipv6.routes",
    "ipv6.route-metric",
    "ipv6.never-default",
  ],
  "Wi-Fi": [
    "802-11-wireless.ssid",
    "802-11-wireless.mode",
    "802-11-wireless.band",
    "802-11-wireless.channel",
    "802-11-wireless.hidden",
    "802-11-wireless.mtu",
    "802-11-wireless.cloned-mac-address",
    "802-11-wireless-security.key-mgmt",
    "802-11-wireless-security.psk",
  ],
  Ethernet: ["802-3-ethernet.mtu", "802-3-ethernet.cloned-mac-address"],
  Cellular: [
    "gsm.apn",
    "gsm.username",
    "gsm.password",
    "gsm.auto-config",
    "gsm.home-only",
    "gsm.pin",
    "gsm.network-id",
    "gsm.number",
  ],
};

export function ProfileEditor({
  profile,
  onClose,
}: {
  profile: Profile;
  onClose: () => void;
}) {
  const { t } = useI18n();
  const { data, error } = useData<Record<string, string>>(
    `profile?uuid=${encode(profile.uuid)}`,
  );
  const [changes, setChanges] = useState<Record<string, string>>({});
  const { act } = useActions();
  const groups = [
    "Connection",
    "IPv4",
    "IPv6",
    ...(profile.type.includes("wireless") ? ["Wi-Fi"] : []),
    ...(profile.type === "gsm" ? ["Cellular"] : []),
    ...(profile.type.includes("ethernet") ? ["Ethernet"] : []),
  ];
  const [tab, setTab] = useState(groups[0]);
  return (
    <Modal
      wide
      title={t("Edit connection · {name}", { name: profile.name })}
      onClose={onClose}
    >
      <ErrorBox error={error} />
      <Notice>
        {t(
          "Changing the USB address or current uplink can disconnect this page.",
        )}
        <ul className="help-list">
          <li>{t("Only edited fields are saved.")}</li>
          <li>{t("Reconnect the profile to apply changes.")}</li>
          <li>
            {t("Secrets are never shown. Leave them blank to keep them.")}
          </li>
        </ul>
      </Notice>
      <Tabs value={tab} onChange={setTab} items={groups} />
      {data ? (
        <Form
          onSubmit={() =>
            act(
              "profile.save",
              { uuid: profile.uuid, ...changes },
              t(
                "Save these connection settings? They survive reboots. Reconnect the profile to apply them.",
              ),
            )
          }
        >
          <div className="form-grid">
            {propertyGroups[tab].map((property) => {
              const meta = fieldMeta(property);
              const saved = data[property] === "--" ? "" : data[property] || "";
              const value = changes[property] ?? saved;
              const update = (value: string) =>
                setChanges((old) => ({ ...old, [property]: value }));
              if (meta.kind === "toggle")
                return (
                  <Field key={property} label={meta.label} hint={meta.hint}>
                    <label className="check-row">
                      <input
                        type="checkbox"
                        checked={value === "yes"}
                        onChange={(event) =>
                          update(event.target.checked ? "yes" : "no")
                        }
                      />
                      {value === "yes" ? t("On") : t("Off")}
                    </label>
                  </Field>
                );
              if (meta.kind === "select" && meta.options) {
                const known = meta.options.some(([v]) => v === value);
                return (
                  <Select
                    key={property}
                    label={meta.label}
                    hint={meta.hint}
                    value={value}
                    onChange={(event) => update(event.target.value)}
                    options={
                      known ? meta.options : [[value, value], ...meta.options]
                    }
                  />
                );
              }
              const secret = meta.kind === "secret";
              return (
                <Input
                  key={property}
                  label={meta.label}
                  hint={meta.hint}
                  type={
                    secret
                      ? "password"
                      : meta.kind === "number"
                        ? "number"
                        : "text"
                  }
                  value={secret && !(property in changes) ? "" : value}
                  placeholder={
                    secret
                      ? t("Leave blank to keep the saved one")
                      : meta.placeholder
                  }
                  onChange={(event) => update(event.target.value)}
                />
              );
            })}
          </div>
        </Form>
      ) : (
        <Loading />
      )}
    </Modal>
  );
}

export default function Network() {
  const { t, tc } = useI18n();
  const { data, error, reload } = useData("network", 15000);
  const { act } = useActions();
  const [tab, setTab] = useState("Connections"),
    [editing, setEditing] = useState<Profile | null>(null),
    [creating, setCreating] = useState(false);
  const [route, setRoute] = useState({
    destination: "",
    gateway: "",
    interface: "usb0",
    metric: "",
    ipv6: "no",
  });
  const [connection, setConnection] = useState({
    name: "",
    type: "ethernet",
    interface: "usb1",
    ssid: "",
    apn: "internet",
    vlan: "100",
    parent: "usb0",
  });
  return (
    <>
      <PageIntro
        title={t("Network")}
        description={t("Connections, interfaces, routes, DHCP and DNS.")}
      >
        <Refresh onClick={reload} />
      </PageIntro>
      <ErrorBox error={error} />
      <Tabs
        value={tab}
        onChange={setTab}
        items={["Connections", "Interfaces", "Routing", "Clients & DNS"]}
      />
      {!data ? (
        <Loading />
      ) : (
        <>
          {tab === "Connections" && (
            <Card
              title={t("Connection profiles")}
              subtitle={t("Managed by NetworkManager")}
              actions={
                <button className="primary" onClick={() => setCreating(true)}>
                  <Plus size={14} />
                  {t("New connection")}
                </button>
              }
            >
              <div className="table-wrap">
                <table>
                  <thead>
                    <tr>
                      <th>{t("Connection")}</th>
                      <th>{t("Type")}</th>
                      <th>{t("Interface")}</th>
                      <th>{t("Autoconnect")}</th>
                      <th>{t("Actions")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {data.profiles?.map((profile: Profile) => (
                      <tr key={profile.uuid}>
                        <td>
                          <strong>{profile.name}</strong>
                          <small>{profile.uuid}</small>
                        </td>
                        <td>{connectionType(profile.type)}</td>
                        <td>{profile.device || "—"}</td>
                        <td>
                          <Badge
                            tone={
                              profile.autoconnect === "yes"
                                ? "green"
                                : "neutral"
                            }
                          >
                            {profile.autoconnect}
                          </Badge>
                        </td>
                        <td>
                          <div className="inline-actions">
                            <button
                              title={t("Edit profile")}
                              onClick={() => setEditing(profile)}
                            >
                              <Pencil size={13} />
                              {t("Edit")}
                            </button>
                            <button
                              onClick={() => {
                                const parts = [
                                  t(
                                    profile.device
                                      ? "Disconnect {name}?"
                                      : "Activate {name}?",
                                    { name: profile.name },
                                  ),
                                  t("This can end your current connection."),
                                  ...(profile.type.includes("wireless")
                                    ? [
                                        t(
                                          profile.device
                                            ? "It stays disconnected after reboot."
                                            : "It is preferred after reboot.",
                                        ),
                                      ]
                                    : []),
                                  t("Use USB for Wi-Fi changes."),
                                ];
                                act(
                                  profile.device
                                    ? "profile.down"
                                    : "profile.up",
                                  { uuid: profile.uuid },
                                  parts.join(" "),
                                );
                              }}
                            >
                              {profile.device ? t("Disconnect") : t("Connect")}
                            </button>
                            <button
                              className="icon-button danger-text"
                              title={t("Delete profile")}
                              onClick={() =>
                                act(
                                  "profile.delete",
                                  { uuid: profile.uuid },
                                  t("Permanently delete {name}?", {
                                    name: profile.name,
                                  }),
                                )
                              }
                            >
                              <Trash2 size={15} />
                            </button>
                          </div>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </Card>
          )}
          {tab === "Interfaces" && (
            <div className="grid equal">
              {data.interfaces?.filter(inUse).map((iface: any) => (
                <Card
                  key={iface.ifindex}
                  title={iface.ifname}
                  subtitle={iface.address}
                  actions={
                    <Badge
                      tone={
                        linkState(
                          iface.operstate,
                          !!iface.addr_info?.length,
                        ) === t("Up")
                          ? "green"
                          : "neutral"
                      }
                    >
                      {linkState(iface.operstate, !!iface.addr_info?.length)}
                    </Badge>
                  }
                >
                  <KV
                    rows={[
                      [
                        "IPv4",
                        iface.addr_info
                          ?.filter((address: any) => address.family === "inet")
                          .map(
                            (address: any) =>
                              `${address.local}/${address.prefixlen}`,
                          )
                          .join(", "),
                      ],
                      [
                        "IPv6",
                        iface.addr_info
                          ?.filter((address: any) => address.family === "inet6")
                          .map(
                            (address: any) =>
                              `${address.local}/${address.prefixlen}`,
                          )
                          .join(", "),
                      ],
                      ["MTU", iface.mtu],
                      [t("Received"), bytes(iface.stats64?.rx?.bytes)],
                      [t("Transmitted"), bytes(iface.stats64?.tx?.bytes)],
                    ]}
                  />
                </Card>
              ))}
            </div>
          )}
          {tab === "Routing" && (
            <>
              <Notice>
                {t(
                  "Changing the default route or forwarding can cut your access.",
                )}
                <ul className="help-list">
                  <li>{t("Live route changes are lost on reboot.")}</li>
                  <li>
                    {t(
                      "For persistent routes, edit ipv4.routes or ipv6.routes on a connection.",
                    )}
                  </li>
                </ul>
              </Notice>
              <div className="grid two-one">
                <Card
                  title={t("Routing table")}
                  subtitle={t("IPv4, all tables")}
                >
                  <div className="table-wrap">
                    <table>
                      <thead>
                        <tr>
                          <th>{t("Destination")}</th>
                          <th>{t("Gateway")}</th>
                          <th>{t("Device")}</th>
                          <th>{t("Metric")}</th>
                          <th>{t("Table")}</th>
                          <th />
                        </tr>
                      </thead>
                      <tbody>
                        {data.routes?.map((entry: any, index: number) => (
                          <tr key={index}>
                            <td>{entry.dst || "default"}</td>
                            <td>{entry.gateway || t("On-link")}</td>
                            <td>{entry.dev}</td>
                            <td>{entry.metric ?? "—"}</td>
                            <td>{entry.table || "main"}</td>
                            <td>
                              {!entry.table && (
                                <button
                                  className="icon-button danger-text"
                                  title={t("Delete route")}
                                  onClick={() =>
                                    act(
                                      "route.delete",
                                      {
                                        destination: entry.dst || "default",
                                        gateway: entry.gateway || "",
                                        interface: entry.dev,
                                        metric: String(entry.metric || ""),
                                      },
                                      t(
                                        "Delete this live route? Deleting the management route can disconnect this page.",
                                      ),
                                    )
                                  }
                                >
                                  <Trash2 size={14} />
                                </button>
                              )}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                  <h3 className="section-label">{t("IPv6 routes")}</h3>
                  <div className="table-wrap">
                    <table>
                      <thead>
                        <tr>
                          <th>{t("Destination")}</th>
                          <th>{t("Via")}</th>
                          <th>{t("Interface")}</th>
                          <th>{t("Priority")}</th>
                        </tr>
                      </thead>
                      <tbody>
                        {(data.routes6 || []).map((r: any, i: number) => (
                          <tr key={i}>
                            <td className="mono">
                              {r.dst === "default" ? t("Default route") : r.dst}
                            </td>
                            <td className="mono">{r.gateway || t("Direct")}</td>
                            <td>{r.dev}</td>
                            <td>{r.metric ?? ""}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                </Card>
                <div className="stack">
                  <Card title={t("Add live route")}>
                    <Form
                      submit={t("Add route")}
                      onSubmit={() => act("route.add", route)}
                    >
                      {Object.entries(route)
                        .filter(([key]) => key !== "ipv6")
                        .map(([key, value]) => (
                          <Input
                            key={key}
                            label={
                              {
                                destination: t("Destination network"),
                                gateway: t("Via (gateway)"),
                                interface: t("Interface"),
                                metric: t("Priority (lower wins)"),
                              }[key] || key
                            }
                            value={value}
                            required={
                              key === "destination" || key === "interface"
                            }
                            onChange={(event) =>
                              setRoute((old) => ({
                                ...old,
                                [key]: event.target.value,
                              }))
                            }
                          />
                        ))}
                      <Select
                        label={t("Address family")}
                        options={[
                          ["no", "IPv4"],
                          ["yes", "IPv6"],
                        ]}
                        value={route.ipv6}
                        onChange={(event) =>
                          setRoute((old) => ({
                            ...old,
                            ipv6: event.target.value,
                          }))
                        }
                      />
                    </Form>
                  </Card>
                  <Card title={t("IP forwarding")}>
                    <p className="muted">
                      {t("Current IPv4 state:")}{" "}
                      <strong>
                        {data.forwarding === "1" ? t("Enabled") : t("Disabled")}
                      </strong>
                      . {t("Shared profiles handle their own NAT.")}
                    </p>
                    <button
                      onClick={() =>
                        act(
                          "forwarding",
                          { value: data.forwarding === "1" ? "0" : "1" },
                          t(
                            "Change IP forwarding? Turning it off can break tethering and VPN routing.",
                          ),
                        )
                      }
                    >
                      {data.forwarding === "1"
                        ? t("Disable forwarding")
                        : t("Enable forwarding")}
                    </button>
                  </Card>
                </div>
              </div>
            </>
          )}
          {tab === "Clients & DNS" && (
            <div className="grid equal">
              <Card
                title={t("DHCP leases")}
                subtitle={t("From NetworkManager and dnsmasq")}
              >
                {data.leases?.length ? (
                  <div className="table-wrap">
                    <table>
                      <thead>
                        <tr>
                          <th>{t("Client")}</th>
                          <th>{t("IP address")}</th>
                          <th>MAC</th>
                        </tr>
                      </thead>
                      <tbody>
                        {data.leases.map((lease: any, index: number) => (
                          <tr key={index}>
                            <td>{lease.hostname}</td>
                            <td>{lease.ip}</td>
                            <td className="mono">{lease.mac}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                ) : (
                  <Empty>{t("No DHCP leases found.")}</Empty>
                )}
                <h3 className="section-label">
                  {t("Devices seen on the network")}
                </h3>
                <div className="table-wrap">
                  <table>
                    <thead>
                      <tr>
                        <th>{t("Address")}</th>
                        <th>{t("Hardware address")}</th>
                        <th>{t("Interface")}</th>
                        <th>{t("State")}</th>
                      </tr>
                    </thead>
                    <tbody>
                      {(data.neighbors || [])
                        .filter((n: any) => n.lladdr)
                        .map((n: any, i: number) => (
                          <tr key={i}>
                            <td className="mono">{n.dst}</td>
                            <td className="mono">{n.lladdr}</td>
                            <td>{n.dev}</td>
                            <td>{neighborState(n.state?.[0])}</td>
                          </tr>
                        ))}
                    </tbody>
                  </table>
                </div>
              </Card>
              <Card
                title={t("DNS resolver")}
                subtitle={t("Set DNS per connection")}
              >
                <Code>{data.dns}</Code>
                <Notice>
                  {t(
                    'To use your own DNS servers, edit a connection and set "IPv4 DNS servers" and "Use only the DNS servers above".',
                  )}
                  <ul className="help-list">
                    <li>
                      {t("Shared profiles already provide DHCP, DNS and NAT.")}
                    </li>
                    <li>
                      {t("A second global dnsmasq can conflict on port 53.")}
                    </li>
                  </ul>
                </Notice>
                <button onClick={() => setTab("Connections")}>
                  {t("Edit connection DNS")}
                  <Pencil size={14} />
                </button>
              </Card>
            </div>
          )}
        </>
      )}
      {editing && (
        <ProfileEditor
          profile={editing}
          onClose={() => {
            setEditing(null);
            reload();
          }}
        />
      )}{" "}
      {creating && (
        <Modal
          title={t("New connection profile")}
          onClose={() => setCreating(false)}
        >
          <Form onSubmit={() => act("profile.create", connection)}>
            <Input
              label={tc("Name_col", "Name")}
              value={connection.name}
              required
              onChange={(event) =>
                setConnection((old) => ({ ...old, name: event.target.value }))
              }
            />
            <Select
              label={t("Type")}
              value={connection.type}
              options={connectionTypes.map(([value, label]) => [
                value,
                t(label),
              ])}
              onChange={(event) =>
                setConnection((old) => ({ ...old, type: event.target.value }))
              }
            />
            <Input
              label={t("Interface")}
              value={connection.interface}
              required
              onChange={(event) =>
                setConnection((old) => ({
                  ...old,
                  interface: event.target.value,
                }))
              }
            />
            {connection.type === "wifi" && (
              <Input
                label="SSID"
                value={connection.ssid}
                onChange={(event) =>
                  setConnection((old) => ({ ...old, ssid: event.target.value }))
                }
              />
            )}{" "}
            {connection.type === "gsm" && (
              <Input
                label="APN"
                value={connection.apn}
                onChange={(event) =>
                  setConnection((old) => ({ ...old, apn: event.target.value }))
                }
              />
            )}{" "}
            {connection.type === "vlan" && (
              <>
                <Input
                  label={t("Parent interface")}
                  value={connection.parent}
                  onChange={(event) =>
                    setConnection((old) => ({
                      ...old,
                      parent: event.target.value,
                    }))
                  }
                />
                <Input
                  label={t("VLAN ID")}
                  value={connection.vlan}
                  onChange={(event) =>
                    setConnection((old) => ({
                      ...old,
                      vlan: event.target.value,
                    }))
                  }
                />
              </>
            )}
          </Form>
        </Modal>
      )}
    </>
  );
}
