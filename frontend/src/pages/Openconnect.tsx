import { useState } from "react";
import { Plus } from "lucide-react";
import { bytes, duration, useData } from "../api";
import { formatDateTime, t, useI18n } from "../i18n";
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
  Notice,
  PageIntro,
  Refresh,
  Select,
  Tabs,
  useActions,
} from "../components";

const sections = ["Basic", "Authentication", "TLS & SNI", "Advanced"];
const protocols: [string, string][] = [
  ["anyconnect", "Cisco AnyConnect / ocserv"],
  ["nc", "Juniper Network Connect"],
  ["gp", "Palo Alto GlobalProtect"],
  ["pulse", "Pulse Connect Secure"],
  ["f5", "F5 BIG-IP"],
  ["fortinet", "Fortinet FortiGate"],
  ["array", "Array Networks"],
];
const onOff: [string, string][] = [
  ["false", "Off"],
  ["true", "On"],
];
const groupLabel: Record<string, string> = {
  anyconnect: "Auth group",
  nc: "Realm",
  gp: "Gateway",
  pulse: "Realm",
  f5: "Auth group",
  fortinet: "Realm",
  array: "Auth group",
};

type Form = Record<string, string>;
const emptyForm: Form = {
  name: "",
  server: "",
  protocol: "anyconnect",
  routeSelf: "false",
  username: "",
  password: "",
  authGroup: "",
  userGroup: "",
  tokenMode: "",
  tokenSecret: "",
  keyPassword: "",
  sni: "",
  resolve: "",
  serverCerts: "",
  noSystemTrust: "false",
  userAgent: "",
  os: "",
  versionString: "",
  localHostname: "",
  noDtls: "false",
  dtlsCiphers: "",
  baseMtu: "",
  mtu: "",
  forceDpd: "",
  forceTrojan: "",
  reconnectTimeout: "",
  noHttpKeepalive: "false",
  allowInsecureCrypto: "false",
  pfs: "false",
  extra: "",
};
const numberKeys = [
  "baseMtu",
  "mtu",
  "forceDpd",
  "forceTrojan",
  "reconnectTimeout",
];

function fromProfile(p: any): Form {
  const form: Form = { ...emptyForm };
  for (const key of Object.keys(emptyForm)) {
    const value = p[key];
    if (typeof value === "boolean") form[key] = String(value);
    else if (typeof value === "number") form[key] = value ? String(value) : "";
    else if (typeof value === "string") form[key] = value;
  }
  form.password = form.tokenSecret = form.keyPassword = "";
  return form;
}

function readBase64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result).split(",")[1] || "");
    reader.onerror = () => reject(new Error(t("Could not read the file")));
    reader.readAsDataURL(file);
  });
}

function tone(state: string) {
  return (
    { connected: "green", connecting: "amber", failed: "red" }[state] ||
    "neutral"
  );
}

export default function Openconnect() {
  const { t } = useI18n();
  const [form, setForm] = useState<Form>(emptyForm),
    [section, setSection] = useState(sections[0]),
    [uploads, setUploads] = useState<Record<string, string>>({}),
    [clear, setClear] = useState<string[]>([]),
    [fileKey, setFileKey] = useState(0),
    [editing, setEditing] = useState("");
  const query = /^[A-Za-z0-9_.-]{1,15}$/.test(form.name)
    ? `openconnect?profile=${encodeURIComponent(form.name)}`
    : "openconnect";
  const { data, error, reload } = useData(query, 5000);
  const { act, notify } = useActions();
  const set = (key: string, value: string) =>
    setForm((old) => ({ ...old, [key]: value }));
  const current = data?.profiles?.find((p: any) => p.name === form.name);
  const status = data?.status;
  const busyProfile = status?.state !== "inactive" ? status?.profile : "";
  const text = (key: string, label: string, extra: object = {}) => (
    <Input
      label={label}
      value={form[key]}
      onChange={(event) => set(key, event.target.value)}
      {...extra}
    />
  );
  const flag = (key: string, label: string, hint?: string) => (
    <Field label={label} hint={hint}>
      <select
        aria-label={label}
        value={form[key]}
        onChange={(event) => set(key, event.target.value)}
      >
        {onOff.map(([value, name]) => (
          <option key={value} value={value}>
            {t(name)}
          </option>
        ))}
      </select>
    </Field>
  );
  const number = (key: string, label: string, hint: string) => (
    <Input
      label={label}
      hint={hint}
      type="number"
      min={0}
      value={form[key]}
      onChange={(event) => set(key, event.target.value)}
    />
  );
  const upload = (key: string, label: string, stored: boolean, id: string) => (
    <Field
      label={label}
      hint={
        stored
          ? t("A file is stored. Choose another to replace it.")
          : t("PEM, DER or PKCS#12 (up to 48 KB).")
      }
    >
      <input
        key={`${fileKey}-${key}`}
        type="file"
        aria-label={label}
        onChange={async (event) => {
          const file = event.target.files?.[0];
          if (!file) return;
          if (file.size > 48000) {
            notify(t("File is larger than 48 KB"), true);
            return;
          }
          try {
            const data = await readBase64(file);
            setUploads((old) => ({ ...old, [key]: data }));
            setClear((old) => old.filter((item) => item !== id));
          } catch (error) {
            notify((error as Error).message, true);
          }
        }}
      />
      {stored && (
        <label className="check-row muted">
          <input
            type="checkbox"
            checked={clear.includes(id)}
            onChange={(event) =>
              setClear((old) =>
                event.target.checked
                  ? [...old, id]
                  : old.filter((item) => item !== id),
              )
            }
          />{" "}
          {t("Remove the stored file on save")}
        </label>
      )}
    </Field>
  );
  const clearBox = (id: string, label: string, stored: boolean) =>
    stored && (
      <label className="check-row muted">
        <input
          type="checkbox"
          checked={clear.includes(id)}
          onChange={(event) =>
            setClear((old) =>
              event.target.checked
                ? [...old, id]
                : old.filter((item) => item !== id),
            )
          }
        />{" "}
        {label}
      </label>
    );
  function startNew() {
    setForm(emptyForm);
    setEditing("");
    setUploads({});
    setClear([]);
    setFileKey((n) => n + 1);
    setSection(sections[0]);
  }
  function edit(profile: any) {
    setForm(fromProfile(profile));
    setEditing(profile.name);
    setUploads({});
    setClear([]);
    setFileKey((n) => n + 1);
  }
  function save() {
    const params: Record<string, string> = { ...form, ...uploads };
    for (const key of numberKeys) params[key] = form[key].trim();
    params.clear = clear.join(",");
    act(
      "openconnect.save",
      params,
      t(
        "Save this profile? Credentials are stored root-only on the stick. A running connection keeps old settings until you reconnect.",
      ),
      startNew,
    );
    setUploads({});
    setFileKey((n) => n + 1);
  }
  const p = form.protocol;
  const clock = data?.clock;
  const browserTime = Math.floor(Date.now() / 1000);
  const skew = clock ? Math.abs(browserTime - clock.deviceTime) : 0;
  return (
    <>
      <PageIntro
        title="OpenConnect"
        description={t(
          "Connect the stick, or its clients only, to an AnyConnect compatible VPN.",
        )}
      >
        <Refresh onClick={reload} />
        <button onClick={startNew}>
          <Plus size={14} />
          {t("New profile")}
        </button>
      </PageIntro>
      <ErrorBox error={error} />
      {data && !data.installed && (
        <Notice danger>
          {t(
            "openconnect or vpnc-scripts is missing. Install it from Packages or run {hint}.",
            { hint: data.installHint },
          )}
        </Notice>
      )}
      {data?.v2rayaActive && (
        <Notice danger>
          {t(
            "v2rayA is running. Stop it before connecting. They cannot run together.",
          )}
        </Notice>
      )}
      {clock && !clock.ntpSynced && skew > 30 && (
        <Notice danger={skew > 3600}>
          {t(
            "The device clock is not synchronized, so TLS certificate checks can fail.",
          )}
          <ul className="help-list">
            <li>{t("The stick has no battery backed clock.")}</li>
            <li>
              {t("Device time: {time}", {
                time: formatDateTime(clock.deviceTime * 1000),
              })}
            </li>
            <li>
              {t("This browser: {time}", {
                time: formatDateTime(browserTime * 1000),
              })}
            </li>
          </ul>
          <button
            onClick={() =>
              act(
                "openconnect.setclock",
                { epoch: String(Math.floor(Date.now() / 1000)) },
                t("Set the device clock to this browser's time?"),
              )
            }
          >
            {t("Set device clock from this browser")}
          </button>
        </Notice>
      )}
      <div className="grid one-two">
        <div className="stack">
          <Card
            title={t("Connection")}
            subtitle={t("One profile at a time")}
            actions={
              <Badge tone={tone(status?.state)}>
                {status?.state || "inactive"}
              </Badge>
            }
          >
            {status?.state === "inactive" || !status ? (
              <Empty>{t("Not connected.")}</Empty>
            ) : (
              <KV
                rows={[
                  [t("Profile"), status.profile],
                  [t("Server"), status.server],
                  [t("Tunnel address"), status.ip],
                  [
                    t("Transport"),
                    status.transport &&
                      (status.transport === "DTLS"
                        ? t("DTLS (UDP)")
                        : status.transport === "TLS"
                          ? t("TLS only (TCP)")
                          : status.transport),
                  ],
                  [
                    t("Routing"),
                    status.scope === "self"
                      ? t("Stick and LAN clients")
                      : status.scope === "lan"
                        ? t("LAN clients only ({lan})", {
                            lan: status.lan?.join(", ") || t("none"),
                          })
                        : "",
                  ],
                  [t("VPN DNS"), status.dns?.join(", ")],
                  [
                    t("Uptime"),
                    status.state === "connected" ? duration(status.uptime) : "",
                  ],
                  [
                    t("Traffic"),
                    status.state === "connected"
                      ? t("{rx} in, {tx} out", {
                          rx: bytes(status.rx),
                          tx: bytes(status.tx),
                        })
                      : "",
                  ],
                  ...(status.detail
                    ? [[t("Detail"), status.detail] as [string, string]]
                    : []),
                ]}
              />
            )}
          </Card>
          <Card
            title={t("Profiles")}
            actions={
              data?.lanFound?.length ? (
                <small className="muted">
                  {t("LAN interfaces: {list}", {
                    list: data.lanFound.join(", "),
                  })}
                </small>
              ) : undefined
            }
          >
            {data?.profiles?.length ? (
              data.profiles.map((profile: any) => (
                <div className="tunnel-item" key={profile.name}>
                  <strong>{profile.name}</strong>
                  <small className="muted" style={{ display: "block" }}>
                    {profile.server}
                    {profile.enabled ? t(" · autostart") : ""}
                  </small>
                  <div className="inline-actions wrap">
                    {busyProfile === profile.name ? (
                      <button
                        onClick={() =>
                          act("openconnect.down", { name: profile.name })
                        }
                      >
                        {t("Disconnect")}
                      </button>
                    ) : (
                      <button
                        disabled={!!busyProfile || data.v2rayaActive}
                        onClick={() =>
                          act(
                            "openconnect.up",
                            { name: profile.name },
                            profile.routeSelf
                              ? t(
                                  "Connect? All traffic from the stick and its clients uses the VPN. This can cut your access if you reach the web interface over a routed network.",
                                )
                              : t(
                                  "Connect? USB and hotspot clients use the VPN. The stick itself does not.",
                                ),
                          )
                        }
                      >
                        {t("Connect")}
                      </button>
                    )}
                    <button
                      onClick={() =>
                        act(
                          profile.enabled
                            ? "openconnect.disable"
                            : "openconnect.enable",
                          { name: profile.name },
                          profile.enabled
                            ? ""
                            : t(
                                "Connect this profile at boot? Only one profile can autostart, and not while the proxy is enabled.",
                              ),
                        )
                      }
                    >
                      {profile.enabled ? t("Autostart off") : t("Autostart on")}
                    </button>
                    <button onClick={() => edit(profile)}>
                      {editing === profile.name ? t("Editing") : t("Edit")}
                    </button>
                    <button
                      className="danger-text"
                      onClick={() =>
                        act("openconnect.delete", { name: profile.name })
                      }
                    >
                      {t("Delete")}
                    </button>
                  </div>
                </div>
              ))
            ) : (
              <Empty>{t("No profiles yet.")}</Empty>
            )}
          </Card>
        </div>
        <Card
          title={
            editing ? t("Edit {name}", { name: editing }) : t("New profile")
          }
          subtitle={t("Maps to openconnect options")}
          actions={
            editing ? (
              <button className="text-button" onClick={startNew}>
                {t("Cancel")}
              </button>
            ) : undefined
          }
        >
          <Tabs value={section} onChange={setSection} items={sections} />
          <Form onSubmit={save}>
            {section === "Basic" && (
              <>
                <div className="form-grid">
                  <Input
                    label={t("Profile name")}
                    value={form.name}
                    maxLength={15}
                    pattern="[a-zA-Z0-9_.-]+"
                    required
                    readOnly={!!editing}
                    hint={
                      editing
                        ? t(
                            "Profiles cannot be renamed. Create a new profile to use another name.",
                          )
                        : undefined
                    }
                    onChange={(event) => set("name", event.target.value)}
                  />
                  <Select
                    label={t("Protocol")}
                    value={form.protocol}
                    options={protocols}
                    onChange={(event) => set("protocol", event.target.value)}
                  />
                </div>
                {text("server", t("Server"), {
                  required: true,
                  placeholder:
                    "vpn.example.com or https://vpn.example.com:8443",
                  hint: t("Host name or URL of the VPN gateway."),
                })}
                <Select
                  label={t("Routing scope")}
                  value={form.routeSelf}
                  options={[
                    ["false", t("USB and hotspot clients only")],
                    ["true", t("Clients and the stick's own traffic")],
                  ]}
                  onChange={(event) => set("routeSelf", event.target.value)}
                />
                <small className="muted">
                  {form.routeSelf === "true"
                    ? t(
                        "The tunnel becomes the default route and DNS for the stick and its clients.",
                      )
                    : t(
                        "Only USB and hotspot clients use the VPN, with the VPN DNS. The stick keeps its own connection.",
                      )}
                </small>
              </>
            )}
            {section === "Authentication" && (
              <>
                <div className="form-grid">
                  {text("username", t("Username"))}
                  <Field
                    label={t("Password")}
                    hint={
                      current?.hasPassword
                        ? t("A password is stored. Leave blank to keep it.")
                        : t("Stored on the stick. Never shown again.")
                    }
                  >
                    <input
                      aria-label={t("Password")}
                      type="password"
                      autoComplete="new-password"
                      value={form.password}
                      onChange={(event) => set("password", event.target.value)}
                    />
                    {clearBox(
                      "password",
                      t("Remove the stored password on save"),
                      !!current?.hasPassword,
                    )}
                  </Field>
                </div>
                <div className="form-grid">
                  {text("authGroup", t(groupLabel[p] || "Group"), {
                    hint: t("Chosen on the server login form."),
                  })}
                  {p === "anyconnect" &&
                    text("userGroup", t("User group (URL path)"), {
                      hint: t("Initial request path (--usergroup)."),
                    })}
                </div>
                <div className="form-grid">
                  <Select
                    label={t("One time password")}
                    value={form.tokenMode}
                    options={[
                      ["", t("None")],
                      ["totp", t("TOTP (authenticator app)")],
                      ["hotp", t("HOTP (counter)")],
                    ]}
                    onChange={(event) => set("tokenMode", event.target.value)}
                  />
                  {form.tokenMode && (
                    <Field
                      label={t("Token secret")}
                      hint={
                        current?.hasTokenSecret
                          ? t("A secret is stored. Leave blank to keep it.")
                          : t("Base32, or sha1:base32:SECRET.")
                      }
                    >
                      <input
                        aria-label={t("Token secret")}
                        type="password"
                        autoComplete="new-password"
                        value={form.tokenSecret}
                        onChange={(event) =>
                          set("tokenSecret", event.target.value)
                        }
                      />
                    </Field>
                  )}
                </div>
                <div className="form-grid">
                  {upload(
                    "certData",
                    t("Client certificate"),
                    !!current?.hasCert,
                    "cert",
                  )}
                  {upload(
                    "keyData",
                    t("Client private key"),
                    !!current?.hasKey,
                    "key",
                  )}
                </div>
                {(current?.hasCert || uploads.certData) && (
                  <Field
                    label={t("Key passphrase")}
                    hint={
                      current?.hasKeyPassword
                        ? t(
                            "A passphrase is stored. Leave blank to keep it. No '#'.",
                          )
                        : t("For encrypted keys or PKCS#12. No '#'.")
                    }
                  >
                    <input
                      aria-label={t("Key passphrase")}
                      type="password"
                      autoComplete="new-password"
                      value={form.keyPassword}
                      onChange={(event) =>
                        set("keyPassword", event.target.value)
                      }
                    />
                    {clearBox(
                      "keyPassword",
                      t("Remove the stored passphrase on save"),
                      !!current?.hasKeyPassword,
                    )}
                  </Field>
                )}
              </>
            )}
            {section === "TLS & SNI" && (
              <>
                {text("sni", t("TLS SNI host name"), {
                  placeholder: "front.example.com",
                  hint: t(
                    "Sent as the TLS server name (--sni). Useful behind a CDN or fronting host.",
                  ),
                })}
                {text("resolve", t("Resolve host to IP"), {
                  placeholder: "vpn.example.com:203.0.113.10",
                  hint: t("HOST:IP. Skips DNS for that host (--resolve)."),
                })}
                <Field
                  label={t("Pinned server certificates")}
                  hint={t(
                    "One per line: pin-sha256:BASE64, or sha256:HEX or sha1:HEX of the public key (--servercert). A pinned certificate needs no trusted CA.",
                  )}
                >
                  <textarea
                    className="editor"
                    rows={3}
                    spellCheck={false}
                    value={form.serverCerts}
                    onChange={(event) => set("serverCerts", event.target.value)}
                  />
                </Field>
                <div className="form-grid">
                  {upload(
                    "caData",
                    t("CA certificate"),
                    !!current?.hasCa,
                    "ca",
                  )}
                  {flag(
                    "noSystemTrust",
                    t("Ignore system CAs"),
                    t("Trust only the CA file above."),
                  )}
                </div>
              </>
            )}
            {section === "Advanced" && (
              <>
                <div className="form-grid">
                  {flag(
                    "noDtls",
                    t("Disable DTLS"),
                    t(
                      "TLS over TCP only. Slower on lossy links, works where UDP is blocked.",
                    ),
                  )}
                  {flag("pfs", t("Require perfect forward secrecy"))}
                </div>
                {form.noDtls !== "true" && (
                  <>
                    {text("dtlsCiphers", t("DTLS cipher list"), {
                      placeholder: t("Leave empty to negotiate"),
                      hint: t("OpenSSL style list (--dtls-ciphers)."),
                    })}
                    <ul className="help-list muted">
                      <li>{t("This CPU has no AES instructions.")}</li>
                      <li>
                        {t(
                          "ChaCha20-Poly1305 is about three times faster here.",
                        )}
                      </li>
                      <li>
                        {t(
                          "Leave the list empty to negotiate, usually ChaCha20.",
                        )}
                      </li>
                    </ul>
                  </>
                )}
                <div className="form-grid three">
                  {number(
                    "baseMtu",
                    t("Base MTU"),
                    t("Path MTU to the server."),
                  )}
                  {number("mtu", t("MTU"), t("Legacy servers only."))}
                  {number("forceDpd", t("Dead peer detection"), t("Seconds."))}
                </div>
                <div className="form-grid three">
                  {number(
                    "reconnectTimeout",
                    t("Reconnect timeout"),
                    t("Seconds."),
                  )}
                  {(p === "anyconnect" || p === "gp") &&
                    number(
                      "forceTrojan",
                      t("Trojan interval"),
                      t("Minimum seconds between CSD runs."),
                    )}
                  {flag("noHttpKeepalive", t("No HTTP keep-alive"))}
                </div>
                {flag(
                  "allowInsecureCrypto",
                  t("Allow 3DES and RC4"),
                  t("Only for very old servers."),
                )}
                <div className="form-grid">
                  {text("userAgent", t("User agent"))}
                  {text("versionString", t("Version string"))}
                  <Select
                    label={t("Reported OS")}
                    value={form.os}
                    options={[
                      ["", t("Default")],
                      "linux",
                      "linux-64",
                      "win",
                      "mac-intel",
                      "android",
                      "apple-ios",
                    ]}
                    onChange={(event) => set("os", event.target.value)}
                  />
                  {text("localHostname", t("Local host name"))}
                </div>
                <Field
                  label={t("Extra options")}
                  hint={t(
                    "One long option per line, such as no-proxy or queue-len=64. Options that run programs, read files or change privileges are refused.",
                  )}
                >
                  <textarea
                    className="editor"
                    rows={3}
                    spellCheck={false}
                    value={form.extra}
                    onChange={(event) => set("extra", event.target.value)}
                  />
                </Field>
              </>
            )}
          </Form>
        </Card>
      </div>
      <Card
        title={t("Log")}
        subtitle={t("Last 100 lines of {name}", {
          name: form.name || status?.profile || t("the profile"),
        })}
      >
        <Code>{data?.logs?.join("\n")}</Code>
      </Card>
    </>
  );
}
