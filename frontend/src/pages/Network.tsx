import { useState } from "react";
import { Pencil, Plus, Trash2 } from "lucide-react";
import { api, bytes, encode, type Profile, useData } from "../api";
import { connectionType, connectionTypes, inUse, linkState, neighborState } from "../labels";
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
    <Modal wide title={`Edit connection · ${profile.name}`} onClose={onClose}>
      <ErrorBox error={error} />
      <Notice>
        Changing the USB address or current uplink can disconnect this page.
        <ul className="help-list">
          <li>Only edited fields are saved.</li>
          <li>Reconnect the profile to apply changes.</li>
          <li>Secrets are never shown. Leave them blank to keep them.</li>
        </ul>
      </Notice>
      <Tabs value={tab} onChange={setTab} items={groups} />
      {data ? (
        <Form
          onSubmit={() =>
            act(
              "profile.save",
              { uuid: profile.uuid, ...changes },
              "Save these connection settings? They survive reboots. Reconnect the profile to apply them.",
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
                        onChange={(event) => update(event.target.checked ? "yes" : "no")}
                      />
                      {value === "yes" ? "On" : "Off"}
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
                    options={known ? meta.options : [[value, value], ...meta.options]}
                  />
                );
              }
              const secret = meta.kind === "secret";
              return (
                <Input
                  key={property}
                  label={meta.label}
                  hint={meta.hint}
                  type={secret ? "password" : meta.kind === "number" ? "number" : "text"}
                  value={secret && !(property in changes) ? "" : value}
                  placeholder={secret ? "Leave blank to keep the saved one" : meta.placeholder}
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
        title="Network"
        description="Connections, interfaces, routes, DHCP and DNS."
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
              title="Connection profiles"
              subtitle="Managed by NetworkManager"
              actions={
                <button className="primary" onClick={() => setCreating(true)}>
                  <Plus size={14} />
                  New connection
                </button>
              }
            >
              <div className="table-wrap">
                <table>
                  <thead>
                    <tr>
                      <th>Connection</th>
                      <th>Type</th>
                      <th>Interface</th>
                      <th>Autoconnect</th>
                      <th>Actions</th>
                    </tr>
                  </thead>
                  <tbody>
                    {data.profiles?.map((profile: Profile) => (
                      <tr key={profile.uuid}>
                        <td>
                          <strong>{profile.name}</strong>
                          <small>{profile.uuid}</small>
                        </td>
                        <td>
                          {connectionType(profile.type)}
                        </td>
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
                              title="Edit profile"
                              onClick={() => setEditing(profile)}
                            >
                              <Pencil size={13} />
                              Edit
                            </button>
                            <button
                              onClick={() =>
                                act(
                                  profile.device
                                    ? "profile.down"
                                    : "profile.up",
                                  { uuid: profile.uuid },
                                  `${profile.device ? "Disconnect" : "Activate"} ${profile.name}? This can end your current connection. ${profile.type.includes("wireless") ? (profile.device ? "It stays disconnected after reboot. " : "It is preferred after reboot. ") : ""}Use USB for Wi-Fi changes.`,
                                )
                              }
                            >
                              {profile.device ? "Disconnect" : "Connect"}
                            </button>
                            <button
                              className="icon-button danger-text"
                              title="Delete profile"
                              onClick={() =>
                                act(
                                  "profile.delete",
                                  { uuid: profile.uuid },
                                  `Permanently delete ${profile.name}?`,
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
                        linkState(iface.operstate, !!iface.addr_info?.length) === "Up"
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
                      ["Received", bytes(iface.stats64?.rx?.bytes)],
                      ["Transmitted", bytes(iface.stats64?.tx?.bytes)],
                    ]}
                  />
                </Card>
              ))}
            </div>
          )}
          {tab === "Routing" && (
            <>
              <Notice>
                Changing the default route or forwarding can cut your access.
                <ul className="help-list">
                  <li>Live route changes are lost on reboot.</li>
                  <li>
                    For persistent routes, edit ipv4.routes or ipv6.routes on a
                    connection.
                  </li>
                </ul>
              </Notice>
              <div className="grid two-one">
                <Card title="Routing table" subtitle="IPv4, all tables">
                  <div className="table-wrap">
                    <table>
                      <thead>
                        <tr>
                          <th>Destination</th>
                          <th>Gateway</th>
                          <th>Device</th>
                          <th>Metric</th>
                          <th>Table</th>
                          <th />
                        </tr>
                      </thead>
                      <tbody>
                        {data.routes?.map((entry: any, index: number) => (
                          <tr key={index}>
                            <td>{entry.dst || "default"}</td>
                            <td>{entry.gateway || "On-link"}</td>
                            <td>{entry.dev}</td>
                            <td>{entry.metric ?? "—"}</td>
                            <td>{entry.table || "main"}</td>
                            <td>
                              {!entry.table && (
                                <button
                                  className="icon-button danger-text"
                                  title="Delete route"
                                  onClick={() =>
                                    act(
                                      "route.delete",
                                      {
                                        destination: entry.dst || "default",
                                        gateway: entry.gateway || "",
                                        interface: entry.dev,
                                        metric: String(entry.metric || ""),
                                      },
                                      "Delete this live route? Deleting the management route can disconnect this page.",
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
                  <h3 className="section-label">IPv6 routes</h3>
                  <div className="table-wrap">
                    <table>
                      <thead>
                        <tr>
                          <th>Destination</th>
                          <th>Via</th>
                          <th>Interface</th>
                          <th>Priority</th>
                        </tr>
                      </thead>
                      <tbody>
                        {(data.routes6 || []).map((r: any, i: number) => (
                          <tr key={i}>
                            <td className="mono">{r.dst === "default" ? "Default route" : r.dst}</td>
                            <td className="mono">{r.gateway || "Direct"}</td>
                            <td>{r.dev}</td>
                            <td>{r.metric ?? ""}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                </Card>
                <div className="stack">
                  <Card title="Add live route">
                    <Form
                      submit="Add route"
                      onSubmit={() => act("route.add", route)}
                    >
                      {Object.entries(route)
                        .filter(([key]) => key !== "ipv6")
                        .map(([key, value]) => (
                          <Input
                            key={key}
                            label={
                              {
                                destination: "Destination network",
                                gateway: "Via (gateway)",
                                interface: "Interface",
                                metric: "Priority (lower wins)",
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
                        label="Address family"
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
                  <Card title="IP forwarding">
                    <p className="muted">
                      Current IPv4 state:{" "}
                      <strong>
                        {data.forwarding === "1" ? "Enabled" : "Disabled"}
                      </strong>
                      . Shared profiles handle their own NAT.
                    </p>
                    <button
                      onClick={() =>
                        act(
                          "forwarding",
                          { value: data.forwarding === "1" ? "0" : "1" },
                          "Change IP forwarding? Turning it off can break tethering and VPN routing.",
                        )
                      }
                    >
                      {data.forwarding === "1" ? "Disable" : "Enable"}{" "}
                      forwarding
                    </button>
                  </Card>
                </div>
              </div>
            </>
          )}
          {tab === "Clients & DNS" && (
            <div className="grid equal">
              <Card
                title="DHCP leases"
                subtitle="From NetworkManager and dnsmasq"
              >
                {data.leases?.length ? (
                  <div className="table-wrap">
                    <table>
                      <thead>
                        <tr>
                          <th>Client</th>
                          <th>IP address</th>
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
                  <Empty>No DHCP leases found.</Empty>
                )}
                <h3 className="section-label">Devices seen on the network</h3>
                <div className="table-wrap">
                  <table>
                    <thead>
                      <tr>
                        <th>Address</th>
                        <th>Hardware address</th>
                        <th>Interface</th>
                        <th>State</th>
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
              <Card title="DNS resolver" subtitle="Set DNS per connection">
                <Code>{data.dns}</Code>
                <Notice>
                  To use your own DNS servers, edit a connection and set "IPv4
                  DNS servers" and "Use only the DNS servers above".
                  <ul className="help-list">
                    <li>Shared profiles already provide DHCP, DNS and NAT.</li>
                    <li>A second global dnsmasq can conflict on port 53.</li>
                  </ul>
                </Notice>
                <button onClick={() => setTab("Connections")}>
                  Edit connection DNS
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
          title="New connection profile"
          onClose={() => setCreating(false)}
        >
          <Form onSubmit={() => act("profile.create", connection)}>
            <Input
              label="Name"
              value={connection.name}
              required
              onChange={(event) =>
                setConnection((old) => ({ ...old, name: event.target.value }))
              }
            />
            <Select
              label="Type"
              value={connection.type}
              options={connectionTypes}
              onChange={(event) =>
                setConnection((old) => ({ ...old, type: event.target.value }))
              }
            />
            <Input
              label="Interface"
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
                  label="Parent interface"
                  value={connection.parent}
                  onChange={(event) =>
                    setConnection((old) => ({
                      ...old,
                      parent: event.target.value,
                    }))
                  }
                />
                <Input
                  label="VLAN ID"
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
