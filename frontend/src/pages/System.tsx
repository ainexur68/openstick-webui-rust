import { useRef, useState } from "react";
import { Download, HardDrive, Power, RotateCw, Upload } from "lucide-react";
import { api, bytes, upload, useData } from "../api";
import { useI18n } from "../i18n";

type Disk = {
  name: string;
  size?: number | string;
  type?: string;
  fstype?: string;
  label?: string;
  ro?: boolean;
  mountpoints?: (string | null)[];
  children?: Disk[];
};
function flattenDisks(
  list: Disk[] = [],
  depth = 0,
): (Disk & { depth: number })[] {
  return list.flatMap((d) => [
    { ...d, depth },
    ...flattenDisks(d.children, depth + 1),
  ]);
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
  const { lang, t } = useI18n();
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
        title={t("System")}
        description={t("Device settings, security, backups and diagnostics.")}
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
            <Card title={t("Device identity")}>
              <Form onSubmit={() => act("system.hostname", { hostname })}>
                <Input
                  label={t("Hostname")}
                  value={hostname}
                  placeholder={data?.hostname || "openstick-debian"}
                  required
                  onChange={(event) => setHostname(event.target.value)}
                />
              </Form>
            </Card>
            <Card title={t("Time & synchronization")}>
              <Code>{data?.time}</Code>
              <Form
                submit={t("Set timezone")}
                onSubmit={() =>
                  act("system.timezone", { timezone: timezoneValue })
                }
              >
                <Input
                  label={t("IANA timezone")}
                  value={timezoneValue}
                  required
                  onChange={(event) => setTimezone(event.target.value)}
                />
              </Form>
              <div className="inline-actions">
                <button onClick={() => act("system.ntp", { enabled: "true" })}>
                  {t("Enable NTP")}
                </button>
                <button onClick={() => act("system.ntp", { enabled: "false" })}>
                  {t("Disable NTP")}
                </button>
              </div>
            </Card>
          </div>
          <div className="stack">
            <Card title={t("Power controls")}>
              <Notice>
                {t("Reboot interrupts all connections.")}
                <ul className="help-list">
                  <li>
                    {t(
                      "After shutdown, unplug and replug the stick to start it.",
                    )}
                  </li>
                </ul>
              </Notice>
              <div className="inline-actions">
                <button
                  onClick={() =>
                    act(
                      "system.reboot",
                      {},
                      t(
                        "Reboot the stick now? All connections and services will be interrupted.",
                      ),
                    )
                  }
                >
                  <RotateCw size={15} />
                  {t("Reboot device")}
                </button>
                <button
                  className="danger-text"
                  onClick={() =>
                    act(
                      "system.poweroff",
                      {},
                      t(
                        "Shut down the stick? You must unplug and replug it to start it again.",
                      ),
                    )
                  }
                >
                  <Power size={15} />
                  {t("Shut down")}
                </button>
              </div>
            </Card>
            <Card
              title={t("Capabilities")}
              subtitle={t("Tools found on this device")}
            >
              <div className="capability-grid">
                {Object.entries(data?.capabilities || {}).map(
                  ([name, supported]) => (
                    <div key={name}>
                      <span className="mono">{name}</span>
                      <Badge tone={supported ? "green" : "neutral"}>
                        {supported ? t("Installed") : t("Absent")}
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
            title={t("Debian account authentication")}
            subtitle={t("One login for Debian, SSH and the web interface")}
          >
            <Notice>
              {t("This interface has root level access.")}
              <ul className="help-list">
                <li>{t("Keep it on trusted management networks.")}</li>
                <li>
                  {t(
                    "The certificate is self-signed. Verify its SHA-256 fingerprint over SSH before trusting the browser warning.",
                  )}
                </li>
                <li>{t("Port 80 redirects to HTTPS on port 443.")}</li>
              </ul>
            </Notice>
            <KV
              rows={[
                [t("Authentication"), t("Local Debian OpenSSH / PAM")],
                [t("Password database"), t("Debian system accounts only")],
                [
                  t("Required privileges"),
                  t("UID 0 or sudo permission for /bin/sh"),
                ],
                [t("Session lifetime"), t("30 days")],
              ]}
            />
            <Notice>
              {t("Passwords are checked through sshd on 127.0.0.1:22.")}
              <ul className="help-list">
                <li>
                  {t(
                    "Keep ssh.service running with password authentication and PAM on.",
                  )}
                </li>
                <li>
                  {t(
                    "No separate password is stored and /etc/shadow is not copied.",
                  )}
                </li>
                <li>
                  {t("Locked, expired and SSH-denied accounts cannot sign in.")}
                </li>
              </ul>
            </Notice>
          </Card>
          <Card
            title={t("Linux account password")}
            subtitle={t("Used by Debian, SSH and the web interface")}
          >
            <Notice>
              {t("This changes the real Debian account password.")}
              <ul className="help-list">
                <li>{t("All web sessions end after success.")}</li>
                <li>
                  {t("Use the new password for SSH and the next sign in.")}
                </li>
                <li>{t("Keep a recovery path before you change it.")}</li>
              </ul>
            </Notice>
            <Form
              submit={t("Change Linux password")}
              onSubmit={() =>
                act("system.linux-password", {
                  user: linuxUser,
                  password: linuxPassword,
                })
              }
            >
              <Input
                label={t("Linux username")}
                required
                value={linuxUser}
                onChange={(event) => setLinuxUser(event.target.value)}
              />
              <Input
                label={t("New password")}
                type="password"
                required
                minLength={8}
                value={linuxPassword}
                onChange={(event) => setLinuxPassword(event.target.value)}
              />
            </Form>
            <p className="muted">
              {lang === "zh-CN" ? (
                <>
                  前往「<a href="#users">用户管理</a>」管理更多账户。
                </>
              ) : (
                <>
                  Manage accounts in the <a href="#users">User manager</a>.
                </>
              )}
            </p>
          </Card>
        </div>
      )}
      {tab === "Backups & storage" && (
        <>
          <div className="grid equal">
            <Card
              title={t("Configuration backup")}
              subtitle={t("Network, VPN, firewall and system settings")}
            >
              <Notice danger>
                {t(
                  "Archives contain Wi-Fi passwords and WireGuard private keys.",
                )}
                <ul className="help-list">
                  <li>{t("Store them securely.")}</li>
                  <li>
                    {t(
                      "This is not a full eMMC image. Firmware flashing stays in the separate installer.",
                    )}
                  </li>
                </ul>
              </Notice>
              <div className="inline-actions">
                <a className="button primary" href="/api/backup">
                  <Download size={15} />
                  {t("Download backup")}
                </a>
                <button onClick={() => restoreInput.current?.click()}>
                  <Upload size={15} />
                  {t("Restore archive")}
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
                    t("Restore configuration"),
                    t(
                      "Restore this archive? It replaces the matching configuration files. Old files are kept with a .pre-restore suffix. Restored settings are not active until you reload the services or reboot.",
                    ),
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
              title={t("Radio calibration backup")}
              subtitle={t("Read-only partition downloads")}
            >
              <p className="muted">
                {t(
                  "Keep these private. They may contain your IMEI and radio calibration.",
                )}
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
                {t(
                  "Needs the partition under /dev/disk/by-partlabel. Read-only.",
                )}
              </small>
            </Card>
          </div>
          <Card title={t("Storage & mounts")} actions={<HardDrive size={18} />}>
            <Code>{storage.data?.df}</Code>
            <h3 className="section-label">{t("Block devices")}</h3>
            <div className="table-wrap">
              <table>
                <thead>
                  <tr>
                    <th>{t("Device")}</th>
                    <th>{t("Size")}</th>
                    <th>{t("Kind")}</th>
                    <th>{t("File system")}</th>
                    <th>{t("Mounted at")}</th>
                  </tr>
                </thead>
                <tbody>
                  {flattenDisks(storage.data?.disks?.blockdevices).map((d) => (
                    <tr key={d.name}>
                      <td
                        className="mono"
                        style={{ paddingLeft: 12 + d.depth * 16 }}
                      >
                        {d.name}
                        {d.label && <small className="muted"> {d.label}</small>}
                      </td>
                      <td>{d.size ? bytes(Number(d.size)) : ""}</td>
                      <td>
                        {t(
                          {
                            disk: "Disk",
                            part: "Partition",
                            loop: "Loop",
                            rom: "ROM",
                          }[d.type as string] ||
                            d.type ||
                            "",
                        )}
                        {d.ro ? t(", read-only") : ""}
                      </td>
                      <td>{d.fstype || ""}</td>
                      <td className="mono">
                        {(d.mountpoints || []).filter(Boolean).join(", ")}
                      </td>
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
          <Card title={t("Network diagnostic")}>
            <Form
              submit={t("Run diagnostic")}
              onSubmit={() => act("diagnostic", diagnostic)}
            >
              <Select
                label={t("Tool")}
                options={[
                  ["ping", t("Ping (4 packets)")],
                  ["dns", t("DNS lookup")],
                  ["trace", t("Traceroute (if installed)")],
                ]}
                value={diagnostic.type}
                onChange={(event) =>
                  setDiagnostic((old) => ({ ...old, type: event.target.value }))
                }
              />
              <Input
                label={t("Host or IP address")}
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
            {t("Invalid settings can block boot or network access.")}
            <ul className="help-list">
              <li>{t("Take a configuration backup first.")}</li>
              <li>{t("Keep an SSH session open for recovery.")}</li>
            </ul>
          </Notice>
          <div className="grid equal">
            <Card
              title={t("System configuration editor")}
              subtitle={t("Saved files are not applied automatically")}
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
            <Card title={t("Root crontab")} subtitle={t("Jobs run as root")}>
              <Form
                submit={t("Install crontab")}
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
                <Field label={t("Scheduled jobs")}>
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
  const { t } = useI18n();
  const { data, error, reload } = useData("processes", 10000);
  const { act } = useActions();
  const [pid, setPID] = useState(""),
    [signal, setSignal] = useState("TERM");
  return (
    <Card
      title={t("Processes & listeners")}
      actions={<Refresh onClick={reload} />}
    >
      <ErrorBox error={error} />
      <Form
        submit={t("Send signal")}
        onSubmit={() =>
          act(
            "process.signal",
            { pid, signal },
            t(
              "Send SIG{signal} to process {pid}? Killing system processes can break connectivity.",
              { signal, pid },
            ),
          )
        }
      >
        <div className="form-grid">
          <Input
            label={t("PID")}
            type="number"
            min={2}
            required
            value={pid}
            onChange={(event) => setPID(event.target.value)}
          />
          <Select
            label={t("Signal")}
            value={signal}
            options={[
              ["TERM", t("Stop gracefully (TERM)")],
              ["HUP", t("Reload (HUP)")],
              ["KILL", t("Force stop (KILL)")],
            ]}
            onChange={(event) => setSignal(event.target.value)}
          />
        </div>
      </Form>
      <Code>{data?.output}</Code>
      <h3 className="section-label">{t("Listening sockets")}</h3>
      <Code>{data?.connections}</Code>
    </Card>
  );
}
