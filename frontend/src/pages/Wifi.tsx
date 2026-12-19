import { useState } from "react";
import {
  Check,
  LoaderCircle,
  LockKeyhole,
  Radio,
  Wifi as WifiIcon,
} from "lucide-react";
import { type Profile, useData } from "../api";
import { useI18n } from "../i18n";
import { JobStatus, useOperation } from "../jobs";
import {
  Badge,
  Card,
  Empty,
  ErrorBox,
  Form,
  Input,
  Loading,
  Notice,
  PageIntro,
  Refresh,
  Select,
  Tabs,
  useActions,
} from "../components";
import { ProfileEditor } from "./Network";

export default function Wifi() {
  const { lang, t } = useI18n();
  const { data, error, reload } = useData("network", 12000);
  const { act } = useActions();
  const scan = useOperation("wifi.scan");
  const [tab, setTab] = useState("Client"),
    [editing, setEditing] = useState<Profile | null>(null);
  const [client, setClient] = useState({
    ssid: "",
    password: "",
    interface: "wlan0",
    hidden: "no",
  });
  const [ap, setAP] = useState({
    ssid: "Openstick",
    password: "",
    interface: "wlan0",
    band: "bg",
    security: "wpa2",
  });
  const warning = t(
    "Changing Wi-Fi mode replaces the current connection and may cut internet access. Keep USB connected for recovery.",
  );
  return (
    <>
      <PageIntro
        title={t("Wi-Fi")}
        description={t("Join a Wi-Fi network or run a hotspot.")}
      >
        <Badge tone={data?.radio === "enabled" ? "green" : "neutral"}>
          {t("Radio {state}", { state: data?.radio || "…" })}
        </Badge>
        <Refresh onClick={reload} />
      </PageIntro>
      <ErrorBox error={error} />
      <Notice>
        {t(
          "The stick has one Wi-Fi radio. Switching between client and hotspot replaces the current connection and can cut internet access.",
        )}
        <ul className="help-list">
          <li>
            {data?.managementURL
              ? t("Keep a USB connection to {url} for recovery.", {
                  url: data.managementURL,
                })
              : t("Keep a USB connection for recovery.")}
          </li>
          <li>
            {t(
              "Connecting or starting a hotspot makes it preferred after reboot.",
            )}
          </li>
          <li>
            {t(
              "Disconnecting or stopping a profile turns off its autoconnect.",
            )}
          </li>
        </ul>
      </Notice>
      <Tabs
        value={tab}
        onChange={setTab}
        items={["Client", "Access point", "Saved networks"]}
      />
      {tab === "Client" && (
        <div className="grid two-one">
          <Card
            title={t("Nearby networks")}
            subtitle={t("Scan, then select one to join")}
            actions={
              <button
                disabled={scan.running || data?.radio === "disabled"}
                onClick={() => act("wifi.scan")}
              >
                {scan.running ? (
                  <LoaderCircle size={14} className="spin" />
                ) : (
                  <Radio size={14} />
                )}
                {scan.running ? t("Scanning…") : t("Scan networks")}
              </button>
            }
          >
            <ErrorBox error={scan.error} />
            {scan.job && (
              <JobStatus
                key={scan.job.id}
                job={scan.job}
                title={
                  scan.running
                    ? t("Looking for nearby networks")
                    : scan.job.status === "success"
                      ? t("Scan complete")
                      : t("Scan could not complete")
                }
                description={
                  scan.running
                    ? t("Results update here automatically.")
                    : scan.job.status === "success"
                      ? t("Select a network below to connect.")
                      : t(
                          "Showing cached networks. Check the output and try again.",
                        )
                }
              />
            )}
            {data?.radio === "disabled" && (
              <Notice>
                {t(
                  "Wi-Fi is off. Turn on the radio to scan for nearby networks.",
                )}
              </Notice>
            )}
            {!data ? (
              <Loading />
            ) : data.wifi?.length ? (
              <div className="wifi-list">
                {data.wifi.map((row: string[], index: number) => (
                  <button
                    key={index}
                    className={
                      client.ssid && client.ssid === row[1] ? "selected" : ""
                    }
                    aria-pressed={Boolean(
                      client.ssid && client.ssid === row[1],
                    )}
                    onClick={() =>
                      setClient((old) => ({ ...old, ssid: row[1] }))
                    }
                  >
                    <div className="wifi-signal">
                      <WifiIcon size={21} />
                    </div>
                    <span className="wifi-name">
                      <strong>{row[1] || t("Hidden network")}</strong>
                      <small>
                        {row[3] || t("Open")} ·{" "}
                        {t("Channel {ch}", { ch: row[4] })} · {row[5]}
                      </small>
                    </span>
                    {row[0] === "*" ? (
                      <Badge tone="green">{t("Connected")}</Badge>
                    ) : (
                      <span className="muted">{row[2]}%</span>
                    )}
                    {client.ssid && client.ssid === row[1] ? (
                      <Check size={16} />
                    ) : (
                      row[3] &&
                      row[3] !== "--" && (
                        <LockKeyhole size={14} className="muted" />
                      )
                    )}
                  </button>
                ))}
              </div>
            ) : (
              <Empty>
                {scan.running
                  ? t("Searching for networks…")
                  : scan.job?.status === "success"
                    ? t(
                        "No networks found. Scan again or enter a name manually.",
                      )
                    : t("Scan to find nearby networks.")}
              </Empty>
            )}
          </Card>
          <div className="stack">
            <Card
              title={t("Join a network")}
              subtitle={t("Saved as a NetworkManager profile")}
            >
              <Form
                submit={t("Connect to Wi-Fi")}
                onSubmit={() => act("wifi.connect", client, warning)}
              >
                <Input
                  label={t("Network name (SSID)")}
                  required
                  maxLength={32}
                  value={client.ssid}
                  onChange={(event) =>
                    setClient((old) => ({ ...old, ssid: event.target.value }))
                  }
                />
                <Input
                  label={t("Password")}
                  type="password"
                  value={client.password}
                  placeholder={t("Leave blank for open networks")}
                  onChange={(event) =>
                    setClient((old) => ({
                      ...old,
                      password: event.target.value,
                    }))
                  }
                />
                <Input
                  label={t("Interface")}
                  value={client.interface}
                  onChange={(event) =>
                    setClient((old) => ({
                      ...old,
                      interface: event.target.value,
                    }))
                  }
                />
                <Select
                  label={t("Hidden network")}
                  options={[
                    ["no", t("No, it broadcasts its name")],
                    ["yes", t("Yes, it is hidden")],
                  ]}
                  value={client.hidden}
                  onChange={(event) =>
                    setClient((old) => ({ ...old, hidden: event.target.value }))
                  }
                />
              </Form>
            </Card>
            <Card title={t("Radio control")}>
              <p className="muted">
                {t("Turning the radio off disconnects client and hotspot.")}
              </p>
              <button
                onClick={() =>
                  act(
                    "wifi.radio",
                    { state: data?.radio === "enabled" ? "off" : "on" },
                    warning,
                  )
                }
              >
                {data?.radio === "enabled"
                  ? t("Turn Wi-Fi off")
                  : t("Turn Wi-Fi on")}
              </button>
            </Card>
          </div>
        </div>
      )}
      {tab === "Access point" && (
        <div className="grid equal">
          <Card
            title={t("Start a hotspot")}
            subtitle={
              data?.hotspotBridge
                ? t("Shares the USB LAN gateway and DHCP/DNS")
                : t("NetworkManager provides DHCP, DNS and NAT")
            }
          >
            <ErrorBox error={data?.hotspotBridgeError} />
            {data?.hotspotBridge && (
              <Notice>
                {t("The hotspot joins LAN bridge {bridge}.", {
                  bridge: data.hotspotBridge,
                })}
                <ul className="help-list">
                  <li>
                    {lang === "zh-CN" ? (
                      <>
                        热点和 USB 客户端均可通过{" "}
                        <a href={data.managementURL}>{data.managementURL}</a>{" "}
                        访问本管理后台。
                      </>
                    ) : (
                      <>
                        Hotspot and USB clients can open{" "}
                        <a href={data.managementURL}>{data.managementURL}</a>.
                      </>
                    )}
                  </li>
                  <li>
                    {t(
                      "Wi-Fi client and cellular connections cannot reach the web interface.",
                    )}
                  </li>
                </ul>
              </Notice>
            )}
            <Form
              submit={t("Start hotspot")}
              onSubmit={() => act("wifi.hotspot", ap, warning)}
            >
              <Input
                label={t("Network name (SSID)")}
                required
                maxLength={32}
                value={ap.ssid}
                onChange={(event) =>
                  setAP((old) => ({ ...old, ssid: event.target.value }))
                }
              />
              <Select
                label={t("Security")}
                value={ap.security}
                options={[
                  ["wpa2", t("WPA2 Personal (AES), recommended")],
                  ["wpa-wpa2", t("WPA/WPA2 mixed, for very old devices")],
                  ["open", t("Open, no password")],
                ]}
                onChange={(event) =>
                  setAP((old) => ({ ...old, security: event.target.value }))
                }
                hint={t(
                  "WPA3 is not available: this Wi-Fi chip cannot protect management frames, which WPA3 requires.",
                )}
              />
              {ap.security !== "open" ? (
                <Input
                  label={t("Password")}
                  required
                  type="password"
                  minLength={8}
                  maxLength={63}
                  value={ap.password}
                  onChange={(event) =>
                    setAP((old) => ({ ...old, password: event.target.value }))
                  }
                  hint={t("8 to 63 characters.")}
                />
              ) : (
                <Notice danger>
                  {t(
                    "Anyone in range can join an open hotspot, use your mobile data and reach this web interface's sign-in page.",
                  )}
                </Notice>
              )}
              <Input
                label={t("Wireless interface")}
                value={ap.interface}
                onChange={(event) =>
                  setAP((old) => ({ ...old, interface: event.target.value }))
                }
              />
            </Form>
          </Card>
          <Card
            title={t("Existing AP profiles")}
            subtitle={
              data?.hotspotBridge
                ? t("Bridged profiles use the USB LAN subnet")
                : t("Set SSID, password, channel and subnet first")
            }
          >
            {data?.profiles
              ?.filter((profile: Profile) => profile.type.includes("wireless"))
              .map((profile: Profile) => (
                <div className="profile-row" key={profile.uuid}>
                  <div>
                    <strong>{profile.name}</strong>
                    <small>{profile.device || t("Inactive")}</small>
                  </div>
                  <div className="inline-actions">
                    <button onClick={() => setEditing(profile)}>
                      {t("Configure")}
                    </button>
                    <button
                      onClick={() =>
                        act(
                          profile.device ? "profile.down" : "profile.up",
                          { uuid: profile.uuid },
                          warning,
                        )
                      }
                    >
                      {profile.device ? t("Stop") : t("Activate")}
                    </button>
                  </div>
                </div>
              ))}
            <Notice>
              {t("Hotspot subnet depends on the profile.")}
              <ul className="help-list">
                <li>{t("The factory profile uses 192.168.4.1/24.")}</li>
                <li>
                  {t("A new hotspot may use NetworkManager’s 10.42.x.1.")}
                </li>
                <li>{t("Check Network, Interfaces after activation.")}</li>
                <li>
                  {t("Set ipv4.addresses on the profile to choose a subnet.")}
                </li>
              </ul>
            </Notice>
          </Card>
        </div>
      )}
      {tab === "Saved networks" && (
        <Card title={t("Saved wireless profiles")}>
          {data?.profiles
            ?.filter((profile: Profile) => profile.type.includes("wireless"))
            .map((profile: Profile) => (
              <div className="profile-row" key={profile.uuid}>
                <div>
                  <strong>{profile.name}</strong>
                  <small>{profile.uuid}</small>
                </div>
                <div className="inline-actions">
                  <Badge tone={profile.device ? "green" : "neutral"}>
                    {profile.device || t("Inactive")}
                  </Badge>
                  <button onClick={() => setEditing(profile)}>
                    {t("Edit profile")}
                  </button>
                  <button
                    onClick={() =>
                      act(
                        profile.device ? "profile.down" : "profile.up",
                        { uuid: profile.uuid },
                        warning,
                      )
                    }
                  >
                    {profile.device ? t("Disconnect") : t("Connect")}
                  </button>
                </div>
              </div>
            ))}
        </Card>
      )}
      {editing && (
        <ProfileEditor
          profile={editing}
          onClose={() => {
            setEditing(null);
            reload();
          }}
        />
      )}
    </>
  );
}
