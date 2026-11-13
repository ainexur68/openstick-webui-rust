import { useState } from "react";
import {
  Check,
  LoaderCircle,
  LockKeyhole,
  Radio,
  Wifi as WifiIcon,
} from "lucide-react";
import { type Profile, useData } from "../api";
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
  const warning =
    "Changing Wi-Fi mode replaces the current connection and may cut internet access. Keep USB connected for recovery.";
  return (
    <>
      <PageIntro
        title="Wi-Fi"
        description="Join a Wi-Fi network or run a hotspot."
      >
        <Badge tone={data?.radio === "enabled" ? "green" : "neutral"}>
          Radio {data?.radio || "…"}
        </Badge>
        <Refresh onClick={reload} />
      </PageIntro>
      <ErrorBox error={error} />
      <Notice>
        The stick has one Wi-Fi radio. Switching between client and hotspot
        replaces the current connection and can cut internet access.
        <ul className="help-list">
          <li>
            Keep a USB connection
            {data?.managementURL ? ` to ${data.managementURL}` : ""} for
            recovery.
          </li>
          <li>
            Connecting or starting a hotspot makes it preferred after reboot.
          </li>
          <li>
            Disconnecting or stopping a profile turns off its autoconnect.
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
            title="Nearby networks"
            subtitle="Scan, then select one to join"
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
                {scan.running ? "Scanning…" : "Scan networks"}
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
                    ? "Looking for nearby networks"
                    : scan.job.status === "success"
                      ? "Scan complete"
                      : "Scan could not complete"
                }
                description={
                  scan.running
                    ? "Results update here automatically."
                    : scan.job.status === "success"
                      ? "Select a network below to connect."
                      : "Showing cached networks. Check the output and try again."
                }
              />
            )}
            {data?.radio === "disabled" && (
              <Notice>
                Wi-Fi is off. Turn on the radio to scan for nearby networks.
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
                      <strong>{row[1] || "Hidden network"}</strong>
                      <small>
                        {row[3] || "Open"} · Channel {row[4]} · {row[5]}
                      </small>
                    </span>
                    {row[0] === "*" ? (
                      <Badge tone="green">Connected</Badge>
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
                  ? "Searching for networks…"
                  : scan.job?.status === "success"
                    ? "No networks found. Scan again or enter a name manually."
                    : "Scan to find nearby networks."}
              </Empty>
            )}
          </Card>
          <div className="stack">
            <Card
              title="Join a network"
              subtitle="Saved as a NetworkManager profile"
            >
              <Form
                submit="Connect to Wi-Fi"
                onSubmit={() => act("wifi.connect", client, warning)}
              >
                <Input
                  label="Network name (SSID)"
                  required
                  maxLength={32}
                  value={client.ssid}
                  onChange={(event) =>
                    setClient((old) => ({ ...old, ssid: event.target.value }))
                  }
                />
                <Input
                  label="Password"
                  type="password"
                  value={client.password}
                  placeholder="Leave blank for open networks"
                  onChange={(event) =>
                    setClient((old) => ({
                      ...old,
                      password: event.target.value,
                    }))
                  }
                />
                <Input
                  label="Interface"
                  value={client.interface}
                  onChange={(event) =>
                    setClient((old) => ({
                      ...old,
                      interface: event.target.value,
                    }))
                  }
                />
                <Select
                  label="Hidden network"
                  options={[
                    ["no", "No, it broadcasts its name"],
                    ["yes", "Yes, it is hidden"],
                  ]}
                  value={client.hidden}
                  onChange={(event) =>
                    setClient((old) => ({ ...old, hidden: event.target.value }))
                  }
                />
              </Form>
            </Card>
            <Card title="Radio control">
              <p className="muted">
                Turning the radio off disconnects client and hotspot.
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
                Turn Wi-Fi {data?.radio === "enabled" ? "off" : "on"}
              </button>
            </Card>
          </div>
        </div>
      )}
      {tab === "Access point" && (
        <div className="grid equal">
          <Card
            title="Start a hotspot"
            subtitle={
              data?.hotspotBridge
                ? "Shares the USB LAN gateway and DHCP/DNS"
                : "NetworkManager provides DHCP, DNS and NAT"
            }
          >
            <ErrorBox error={data?.hotspotBridgeError} />
            {data?.hotspotBridge && (
              <Notice>
                The hotspot joins LAN bridge <code>{data.hotspotBridge}</code>.
                <ul className="help-list">
                  <li>
                    Hotspot and USB clients can open{" "}
                    <a href={data.managementURL}>{data.managementURL}</a>.
                  </li>
                  <li>
                    Wi-Fi client and cellular connections cannot reach the web
                    interface.
                  </li>
                </ul>
              </Notice>
            )}
            <Form
              submit="Start hotspot"
              onSubmit={() => act("wifi.hotspot", ap, warning)}
            >
              <Input
                label="Network name (SSID)"
                required
                maxLength={32}
                value={ap.ssid}
                onChange={(event) =>
                  setAP((old) => ({ ...old, ssid: event.target.value }))
                }
              />
              <Select
                label="Security"
                value={ap.security}
                options={[
                  ["wpa2", "WPA2 Personal (AES), recommended"],
                  ["wpa-wpa2", "WPA/WPA2 mixed, for very old devices"],
                  ["open", "Open, no password"],
                ]}
                onChange={(event) =>
                  setAP((old) => ({ ...old, security: event.target.value }))
                }
                hint="WPA3 is not available: this Wi-Fi chip cannot protect management frames, which WPA3 requires."
              />
              {ap.security !== "open" ? (
                <Input
                  label="Password"
                  required
                  type="password"
                  minLength={8}
                  maxLength={63}
                  value={ap.password}
                  onChange={(event) =>
                    setAP((old) => ({ ...old, password: event.target.value }))
                  }
                  hint="8 to 63 characters."
                />
              ) : (
                <Notice danger>
                  Anyone in range can join an open hotspot, use your mobile data and
                  reach this web interface's sign-in page.
                </Notice>
              )}
              <Input
                label="Wireless interface"
                value={ap.interface}
                onChange={(event) =>
                  setAP((old) => ({ ...old, interface: event.target.value }))
                }
              />
            </Form>
          </Card>
          <Card
            title="Existing AP profiles"
            subtitle={
              data?.hotspotBridge
                ? "Bridged profiles use the USB LAN subnet"
                : "Set SSID, password, channel and subnet first"
            }
          >
            {data?.profiles
              ?.filter((profile: Profile) => profile.type.includes("wireless"))
              .map((profile: Profile) => (
                <div className="profile-row" key={profile.uuid}>
                  <div>
                    <strong>{profile.name}</strong>
                    <small>{profile.device || "Inactive"}</small>
                  </div>
                  <div className="inline-actions">
                    <button onClick={() => setEditing(profile)}>
                      Configure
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
                      {profile.device ? "Stop" : "Activate"}
                    </button>
                  </div>
                </div>
              ))}
            <Notice>
              Hotspot subnet depends on the profile.
              <ul className="help-list">
                <li>The factory profile uses 192.168.4.1/24.</li>
                <li>A new hotspot may use NetworkManager’s 10.42.x.1.</li>
                <li>Check Network, Interfaces after activation.</li>
                <li>Set ipv4.addresses on the profile to choose a subnet.</li>
              </ul>
            </Notice>
          </Card>
        </div>
      )}
      {tab === "Saved networks" && (
        <Card title="Saved wireless profiles">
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
                    {profile.device || "Inactive"}
                  </Badge>
                  <button onClick={() => setEditing(profile)}>
                    Edit profile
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
                    {profile.device ? "Disconnect" : "Connect"}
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
