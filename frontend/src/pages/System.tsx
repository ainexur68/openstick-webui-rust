import { useRef, useState } from "react";
import { Download, HardDrive, Power, RotateCw, Upload } from "lucide-react";
import { api, bytes, upload, useData } from "../api";

type Disk = { name: string; size?: number | string; type?: string; fstype?: string; label?: string; ro?: boolean; mountpoints?: (string | null)[]; children?: Disk[] };
function flattenDisks(list: Disk[] = [], depth = 0): (Disk & { depth: number })[] {
  return list.flatMap((d) => [{ ...d, depth }, ...flattenDisks(d.children, depth + 1)]);
}
import {
  Badge,
  Card,
  Code,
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
import { TextEditor } from "./Files";

const configurationFiles = [
  "/etc/hosts",
  "/etc/ssh/sshd_config",
  "/etc/NetworkManager/NetworkManager.conf",
  "/etc/dnsmasq.conf",
  "/etc/hostapd/hostapd.conf",
  "/etc/nftables.conf",
  "/etc/sysctl.conf",
  "/etc/fstab",
  "/etc/apt/sources.list.d/debian.sources",
  "/etc/default/locale",
  "/etc/systemd/system/openstick-webui.service",
];

export default function System() {
  const { data, error, reload } = useData("system");
  const storage = useData("storage");
  const { act, notify, confirm } = useActions();
  const [tab, setTab] = useState("General"),
    [hostname, setHostname] = useState(""),
    [timezone, setTimezone] = useState<string | null>(null),
    [cron, setCron] = useState<string | null>(null);
  const [linuxUser, setLinuxUser] = useState("user"),
    [linuxPassword, setLinuxPassword] = useState("");
  const [editing, setEditing] = useState<{
      path: string;
      content: string;
    } | null>(null),
    [diagnostic, setDiagnostic] = useState({ type: "ping", host: "1.1.1.1" });
  const restoreInput = useRef<HTMLInputElement>(null);
  const currentTimezone =
    String(data?.time || "").match(/^Timezone=(.+)$/m)?.[1] || "";
  const timezoneValue = timezone ?? currentTimezone;
  return (
    <>
      <PageIntro
        title="System"
        description="Device settings, security, backups and diagnostics."
      >
        <Refresh
          onClick={() => {
            reload();
            storage.reload();
          }}
        />
      </PageIntro>
      <ErrorBox error={error} />
      <Tabs
        value={tab}
        onChange={setTab}
        items={[
          "General",
          "Sign in & security",
          "Backups & storage",
          "Diagnostics",
          "Advanced",
        ]}
      />
      {tab === "General" && (
        <div className="grid equal">
          <div className="stack">
            <Card title="Device identity">
              <Form onSubmit={() => act("system.hostname", { hostname })}>
                <Input
                  label="Hostname"
                  value={hostname}
                  placeholder={data?.hostname || "openstick-debian"}
                  required
                  onChange={(event) => setHostname(event.target.value)}
                />
              </Form>
            </Card>
            <Card title="Time & synchronization">
              <Code>{data?.time}</Code>
              <Form
                submit="Set timezone"
                onSubmit={() =>
                  act("system.timezone", { timezone: timezoneValue })
                }
              >
                <Input
                  label="IANA timezone"
                  value={timezoneValue}
                  required
                  onChange={(event) => setTimezone(event.target.value)}
                />
              </Form>
              <div className="inline-actions">
                <button onClick={() => act("system.ntp", { enabled: "true" })}>
                  Enable NTP
                </button>
                <button onClick={() => act("system.ntp", { enabled: "false" })}>
                  Disable NTP
                </button>
              </div>
            </Card>
          </div>
          <div className="stack">
            <Card title="Power controls">
              <Notice>
                Reboot interrupts all connections.
                <ul className="help-list">
                  <li>
                    After shutdown, unplug and replug the stick to start it.
                  </li>
                </ul>
              </Notice>
              <div className="inline-actions">
                <button
                  onClick={() =>
                    act(
                      "system.reboot",
                      {},
                      "Reboot the stick now? All connections and services will be interrupted.",
                    )
                  }
                >
                  <RotateCw size={15} />
                  Reboot device
                </button>
                <button
                  className="danger-text"
                  onClick={() =>
                    act(
                      "system.poweroff",
                      {},
                      "Shut down the stick? You must unplug and replug it to start it again.",
                    )
                  }
                >
                  <Power size={15} />
                  Shut down
                </button>
              </div>
            </Card>
            <Card title="Capabilities" subtitle="Tools found on this device">
              <div className="capability-grid">
                {Object.entries(data?.capabilities || {}).map(
                  ([name, supported]) => (
                    <div key={name}>
                      <span className="mono">{name}</span>
                      <Badge tone={supported ? "green" : "neutral"}>
                        {supported ? "Installed" : "Absent"}
                      </Badge>
                    </div>
                  ),
                )}
              </div>
            </Card>
          </div>
        </div>
      )}
      {tab === "Sign in & security" && (
        <div className="grid equal">
          <Card
            title="Debian account authentication"
            subtitle="One login for Debian, SSH and the web interface"
          >
            <Notice>
              This interface has root level access.
              <ul className="help-list">
                <li>Keep it on trusted management networks.</li>
                <li>
                  The certificate is self-signed. Verify its SHA-256 fingerprint
                  over SSH before trusting the browser warning.
                </li>
                <li>Port 80 redirects to HTTPS on port 443.</li>
              </ul>
            </Notice>
            <KV
              rows={[
                ["Authentication", "Local Debian OpenSSH / PAM"],
                ["Password database", "Debian system accounts only"],
                ["Required privileges", "UID 0 or sudo permission for /bin/sh"],
                ["Session lifetime", "30 days"],
              ]}
            />
            <Notice>
              Passwords are checked through sshd on 127.0.0.1:22.
              <ul className="help-list">
                <li>
                  Keep ssh.service running with password authentication and PAM
                  on.
                </li>
                <li>
                  No separate password is stored and /etc/shadow is not copied.
                </li>
                <li>Locked, expired and SSH-denied accounts cannot sign in.</li>
              </ul>
            </Notice>
          </Card>
          <Card
            title="Linux account password"
            subtitle="Used by Debian, SSH and the web interface"
          >
            <Notice>
              This changes the real Debian account password.
              <ul className="help-list">
                <li>All web sessions end after success.</li>
                <li>Use the new password for SSH and the next sign in.</li>
                <li>Keep a recovery path before you change it.</li>
              </ul>
            </Notice>
            <Form
              submit="Change Linux password"
              onSubmit={() =>
                act("system.linux-password", {
                  user: linuxUser,
                  password: linuxPassword,
                })
              }
            >
              <Input
                label="Linux username"
                required
                value={linuxUser}
                onChange={(event) => setLinuxUser(event.target.value)}
              />
              <Input
                label="New password"
                type="password"
                required
                minLength={8}
                value={linuxPassword}
                onChange={(event) => setLinuxPassword(event.target.value)}
              />
            </Form>
            <p className="muted">
              Manage accounts in the <a href="#users">User manager</a>.
            </p>
          </Card>
        </div>
      )}
      {tab === "Backups & storage" && (
        <>
          <div className="grid equal">
            <Card
              title="Configuration backup"
              subtitle="Network, VPN, firewall and system settings"
            >
              <Notice danger>
                Archives contain Wi-Fi passwords and WireGuard private keys.
                <ul className="help-list">
                  <li>Store them securely.</li>
                  <li>
                    This is not a full eMMC image. Firmware flashing stays in
                    the separate installer.
                  </li>
                </ul>
              </Notice>
              <div className="inline-actions">
                <a className="button primary" href="/api/backup">
                  <Download size={15} />
                  Download backup
                </a>
                <button onClick={() => restoreInput.current?.click()}>
                  <Upload size={15} />
                  Restore archive
                </button>
              </div>
              <input
                type="file"
                accept=".gz,.tgz"
                ref={restoreInput}
                className="hidden"
                onChange={(event) => {
                  const file = event.target.files?.[0];
                  if (!file) return;
                  confirm(
                    "Restore configuration",
                    "Restore this archive? It replaces the matching configuration files. Old files are kept with a .pre-restore suffix. Restored settings are not active until you reload the services or reboot.",
                    async () => {
                      const result = await upload("restore?confirm=yes", file);
                      notify(result.message);
                    },
                  );
                  event.target.value = "";
                }}
              />
            </Card>
            <Card
              title="Radio calibration backup"
              subtitle="Read-only partition downloads"
            >
              <p className="muted">
                Keep these private. They may contain your IMEI and radio
                calibration.
              </p>
              <div className="inline-actions wrap">
                {["modemst1", "modemst2", "fsg", "fsc", "persist", "sec"].map(
                  (name) => (
                    <a
                      key={name}
                      className="button"
                      href={`/api/calibration?partition=${name}`}
                    >
                      <Download size={13} />
                      {name}
                    </a>
                  ),
                )}
              </div>
              <small className="muted">
                Needs the partition under /dev/disk/by-partlabel. Read-only.
              </small>
            </Card>
          </div>
          <Card title="Storage & mounts" actions={<HardDrive size={18} />}>
            <Code>{storage.data?.df}</Code>
            <h3 className="section-label">Block devices</h3>
            <div className="table-wrap">
              <table>
                <thead>
                  <tr>
                    <th>Device</th>
                    <th>Size</th>
                    <th>Kind</th>
                    <th>File system</th>
                    <th>Mounted at</th>
                  </tr>
                </thead>
                <tbody>
                  {flattenDisks(storage.data?.disks?.blockdevices).map((d) => (
                    <tr key={d.name}>
                      <td className="mono" style={{ paddingLeft: 12 + d.depth * 16 }}>
                        {d.name}
                        {d.label && <small className="muted"> {d.label}</small>}
                      </td>
                      <td>{d.size ? bytes(Number(d.size)) : ""}</td>
                      <td>{{ disk: "Disk", part: "Partition", loop: "Loop", rom: "ROM" }[d.type as string] || d.type}{d.ro ? ", read-only" : ""}</td>
                      <td>{d.fstype || ""}</td>
                      <td className="mono">{(d.mountpoints || []).filter(Boolean).join(", ")}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </Card>
        </>
      )}
      {tab === "Diagnostics" && (
        <div className="grid equal">
          <Card title="Network diagnostic">
            <Form
              submit="Run diagnostic"
              onSubmit={() => act("diagnostic", diagnostic)}
            >
              <Select
                label="Tool"
                options={[
                  ["ping", "Ping (4 packets)"],
                  ["dns", "DNS lookup"],
                  ["trace", "Traceroute (if installed)"],
                ]}
                value={diagnostic.type}
                onChange={(event) =>
                  setDiagnostic((old) => ({ ...old, type: event.target.value }))
                }
              />
              <Input
                label="Host or IP address"
                required
                value={diagnostic.host}
                onChange={(event) =>
                  setDiagnostic((old) => ({ ...old, host: event.target.value }))
                }
              />
            </Form>
          </Card>
          <ProcessPanel />
        </div>
      )}
      {tab === "Advanced" && (
        <>
          <Notice danger>
            Invalid settings can block boot or network access.
            <ul className="help-list">
              <li>Take a configuration backup first.</li>
              <li>Keep an SSH session open for recovery.</li>
            </ul>
          </Notice>
          <div className="grid equal">
            <Card
              title="System configuration editor"
              subtitle="Saved files are not applied automatically"
            >
              <div className="config-links">
                {configurationFiles.map((path) => (
                  <button
                    key={path}
                    onClick={async () => {
                      try {
                        setEditing(
                          await api(`file?path=${encodeURIComponent(path)}`),
                        );
                      } catch (error) {
                        notify((error as Error).message, true);
                      }
                    }}
                  >
                    <span className="mono">{path}</span>
                  </button>
                ))}
              </div>
            </Card>
            <Card title="Root crontab" subtitle="Jobs run as root">
              <Form
                submit="Install crontab"
                onSubmit={() =>
                  act("system.cron", {
                    config:
                      cron ??
                      (data?.cron?.startsWith("no crontab")
                        ? ""
                        : data?.cron || ""),
                  })
                }
              >
                <Field label="Scheduled jobs">
                  <textarea
                    className="editor"
                    rows={14}
                    value={
                      cron ??
                      (data?.cron?.startsWith("no crontab")
                        ? ""
                        : data?.cron || "")
                    }
                    onChange={(event) => setCron(event.target.value)}
                    placeholder="0 4 * * * /usr/local/bin/my-task"
                  />
                </Field>
              </Form>
            </Card>
          </div>
        </>
      )}
      {editing && (
        <TextEditor
          path={editing.path}
          initial={editing.content}
          onClose={() => setEditing(null)}
        />
      )}
    </>
  );
}

function ProcessPanel() {
  const { data, error, reload } = useData("processes", 10000);
  const { act } = useActions();
  const [pid, setPID] = useState(""),
    [signal, setSignal] = useState("TERM");
  return (
    <Card title="Processes & listeners" actions={<Refresh onClick={reload} />}>
      <ErrorBox error={error} />
      <Form
        submit="Send signal"
        onSubmit={() =>
          act(
            "process.signal",
            { pid, signal },
            `Send SIG${signal} to process ${pid}? Killing system processes can break connectivity.`,
          )
        }
      >
        <div className="form-grid">
          <Input
            label="PID"
            type="number"
            min={2}
            required
            value={pid}
            onChange={(event) => setPID(event.target.value)}
          />
          <Select
            label="Signal"
            value={signal}
            options={[
              ["TERM", "Stop gracefully (TERM)"],
              ["HUP", "Reload (HUP)"],
              ["KILL", "Force stop (KILL)"],
            ]}
            onChange={(event) => setSignal(event.target.value)}
          />
        </div>
      </Form>
      <Code>{data?.output}</Code>
      <h3 className="section-label">Listening sockets</h3>
      <Code>{data?.connections}</Code>
    </Card>
  );
}
