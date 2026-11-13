import { useState } from "react";
import {
  ShieldAlert,
} from "lucide-react";
import { type Profile, useData } from "../api";
import { ipFamilies, retries, simLock, unlockRequired } from "../labels";
import {
  Card,
  Empty,
  ErrorBox,
  Form,
  Input,
  KV,
  Loading,
  Notice,
  PageIntro,
  Refresh,
  Select,
  Tabs,
  useActions,
} from "../components";
import { ProfileEditor } from "./Network";
import RadioTab from "./cellular/RadioTab";
import SmsTab from "./cellular/SmsTab";
import StatusTab from "./cellular/StatusTab";
import TtlTab from "./cellular/TtlTab";

export default function Cellular() {
  const { data, error, reload } = useData("modem", 15000);
  const network = useData("network");
  const { act } = useActions();
  const [tab, setTab] = useState("Status"),
    [editing, setEditing] = useState<Profile | null>(null);
  const [simForm, setSimForm] = useState({ pin: "", "new-pin": "", puk: "" }),
    [simAction, setSimAction] = useState("sim.pin");
  const entry = data?.modems?.[0],
    modem = entry?.data?.modem,
    generic = modem?.generic || {},
    gpp = modem?.["3gpp"] || {};
  const id = entry?.path?.split("/").pop() || "0";
  const simID =
    generic.sim && generic.sim !== "--" ? generic.sim.split("/").pop() : "";
  const cellularProfiles =
    network.data?.profiles?.filter(
      (profile: Profile) => profile.type === "gsm",
    ) || [];
  function modemAct(
    action: string,
    params: Record<string, string> = {},
    warning?: string,
    onDone?: () => void,
  ) {
    act(action, { modem: id, ...params }, warning, onDone);
  }
  return (
    <>
      <PageIntro
        title="Cellular & SIM"
        description="Modem status, APN, SIM security and SMS."
      >
        <Refresh
          onClick={() => {
            reload();
            network.reload();
          }}
        />
      </PageIntro>
      <ErrorBox error={error} />
      {!data ? (
        <Loading />
      ) : !entry ? (
        <Empty>
          No modem found. Check Services, ModemManager and the logs.
        </Empty>
      ) : (
        <>
          {generic["state-failed-reason"] === "sim-missing" && (
            <Notice danger>
              No SIM detected. Radio and SMS may fail until a SIM is installed
              and the modem is reinitialized.
            </Notice>
          )}
          <Tabs
            value={tab}
            onChange={setTab}
            items={[
              "Status",
              "APN & connection",
              "SIM security",
              "SMS",
              "Radio & advanced",
              "TTL",
            ]}
          />
          {tab === "Status" && <StatusTab entry={entry} modemAct={modemAct} />}
          {tab === "APN & connection" && (
            <div className="grid equal">
              <Card
                title="Persistent mobile profiles"
                subtitle="Recommended. NetworkManager handles routing."
              >
                {cellularProfiles.length ? (
                  cellularProfiles.map((profile: Profile) => (
                    <div className="profile-row" key={profile.uuid}>
                      <div>
                        <strong>{profile.name}</strong>
                        <small>{profile.device || "Not connected"}</small>
                      </div>
                      <div className="inline-actions">
                        <button onClick={() => setEditing(profile)}>
                          APN settings
                        </button>
                        <button
                          className="primary"
                          disabled={!simID}
                          onClick={() =>
                            act(
                              profile.device ? "profile.down" : "profile.up",
                              { uuid: profile.uuid },
                              "Change the mobile data connection? Carrier charges may apply.",
                            )
                          }
                        >
                          {profile.device ? "Disconnect" : "Connect"}
                        </button>
                      </div>
                    </div>
                  ))
                ) : (
                  <Empty>
                    No mobile profile. Create a GSM connection in Network,
                    Connections.
                  </Empty>
                )}
                <Notice>
                  Using a manual APN?
                  <ul className="help-list">
                    <li>Set gsm.auto-config to no on the profile.</li>
                    <li>
                      APN settings cover APN, login, SIM PIN, roaming, IP
                      family, DNS and route priority.
                    </li>
                  </ul>
                </Notice>
              </Card>
              <Card
                title="Low-level modem connection"
                subtitle="Diagnostic only"
              >
                <Form
                  submit="Create modem data bearer"
                  onSubmit={(event) => {
                    const form = new FormData(event.currentTarget);
                    modemAct(
                      "modem.connect",
                      {
                        apn: String(form.get("apn")),
                        "ip-type": String(form.get("ip-type")),
                      },
                      "Create a modem bearer? It gives no internet access on its own. Use a profile for that.",
                    );
                  }}
                >
                  <Input
                    label="APN"
                    name="apn"
                    defaultValue="internet"
                    required
                  />
                  <Select
                    label="IP family"
                    name="ip-type"
                    options={ipFamilies}
                  />
                </Form>
                <button onClick={() => modemAct("modem.disconnect")}>
                  Disconnect all modem bearers
                </button>
              </Card>
            </div>
          )}
          {tab === "SIM security" && (
            <div className="grid equal">
              <Card
                title="PIN & PUK management"
                actions={<ShieldAlert size={18} />}
              >
                <Notice danger>
                  Wrong PIN or PUK attempts can permanently lock the SIM.
                  <ul className="help-list">
                    <li>Check the remaining retries under Lock status.</li>
                    <li>Never guess the PUK. Ask your carrier.</li>
                  </ul>
                </Notice>
                <Form
                  submit="Apply SIM operation"
                  onSubmit={() =>
                    modemAct(
                      simAction,
                      { sim: simID, ...simForm },
                      "Apply this SIM operation? Wrong attempts use up retries and can lock the SIM.",
                    )
                  }
                >
                  <Select
                    label="Operation"
                    value={simAction}
                    onChange={(event) => setSimAction(event.target.value)}
                    options={[
                      ["sim.pin", "Unlock SIM with PIN"],
                      ["sim.enable-pin", "Enable PIN lock"],
                      ["sim.disable-pin", "Disable PIN lock"],
                      ["sim.change-pin", "Change PIN"],
                      ["sim.puk", "Unblock with PUK"],
                    ]}
                  />
                  <Input
                    label={simAction === "sim.puk" ? "New PIN" : "Current PIN"}
                    type="password"
                    required
                    minLength={4}
                    maxLength={8}
                    pattern="[0-9]+"
                    value={simForm.pin}
                    onChange={(event) =>
                      setSimForm((old) => ({ ...old, pin: event.target.value }))
                    }
                  />
                  {simAction === "sim.change-pin" && (
                    <Input
                      label="New PIN"
                      type="password"
                      required
                      minLength={4}
                      maxLength={8}
                      pattern="[0-9]+"
                      value={simForm["new-pin"]}
                      onChange={(event) =>
                        setSimForm((old) => ({
                          ...old,
                          "new-pin": event.target.value,
                        }))
                      }
                    />
                  )}{" "}
                  {simAction === "sim.puk" && (
                    <Input
                      label="PUK"
                      type="password"
                      required
                      minLength={8}
                      maxLength={8}
                      pattern="[0-9]+"
                      value={simForm.puk}
                      onChange={(event) =>
                        setSimForm((old) => ({
                          ...old,
                          puk: event.target.value,
                        }))
                      }
                    />
                  )}
                </Form>
              </Card>
              <Card title="Lock status">
                <KV
                  rows={[
                    ["SIM ID", simID || "Not detected"],
                    ["Unlock needed", unlockRequired(generic["unlock-required"])],
                    [
                      "Active locks",
                      gpp["enabled-locks"]?.map(simLock).join(", ") || "None",
                    ],
                    ...retries(generic["unlock-retries"]),
                  ]}
                />
              </Card>
            </div>
          )}
          {tab === "SMS" && (
            <SmsTab messages={entry.messages || []} modemAct={modemAct} />
          )}
          {tab === "TTL" && <TtlTab />}
          {tab === "Radio & advanced" && (
            <RadioTab generic={generic} gpp={gpp} modemAct={modemAct} />
          )}
        </>
      )}
      {editing && (
        <ProfileEditor
          profile={editing}
          onClose={() => {
            setEditing(null);
            network.reload();
          }}
        />
      )}
    </>
  );
}
