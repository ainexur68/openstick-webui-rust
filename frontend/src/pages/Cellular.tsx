import { useState } from "react";
import { ShieldAlert } from "lucide-react";
import { type Profile, useData } from "../api";
import { useI18n } from "../i18n";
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
  const { t } = useI18n();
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
        title={t("Cellular & SIM")}
        description={t("Modem status, APN, SIM security and SMS.")}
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
          {t("No modem found. Check Services, ModemManager and the logs.")}
        </Empty>
      ) : (
        <>
          {generic["state-failed-reason"] === "sim-missing" && (
            <Notice danger>
              {t(
                "No SIM detected. Radio and SMS may fail until a SIM is installed and the modem is reinitialized.",
              )}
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
                title={t("Persistent mobile profiles")}
                subtitle={t("Recommended. NetworkManager handles routing.")}
              >
                {cellularProfiles.length ? (
                  cellularProfiles.map((profile: Profile) => (
                    <div className="profile-row" key={profile.uuid}>
                      <div>
                        <strong>{profile.name}</strong>
                        <small>{profile.device || t("Not connected")}</small>
                      </div>
                      <div className="inline-actions">
                        <button onClick={() => setEditing(profile)}>
                          {t("APN settings")}
                        </button>
                        <button
                          className="primary"
                          disabled={!simID}
                          onClick={() =>
                            act(
                              profile.device ? "profile.down" : "profile.up",
                              { uuid: profile.uuid },
                              t(
                                "Change the mobile data connection? Carrier charges may apply.",
                              ),
                            )
                          }
                        >
                          {profile.device ? t("Disconnect") : t("Connect")}
                        </button>
                      </div>
                    </div>
                  ))
                ) : (
                  <Empty>
                    {t(
                      "No mobile profile. Create a GSM connection in Network, Connections.",
                    )}
                  </Empty>
                )}
                <Notice>
                  {t("Using a manual APN?")}
                  <ul className="help-list">
                    <li>{t("Set gsm.auto-config to no on the profile.")}</li>
                    <li>
                      {t(
                        "APN settings cover APN, login, SIM PIN, roaming, IP family, DNS and route priority.",
                      )}
                    </li>
                  </ul>
                </Notice>
              </Card>
              <Card
                title={t("Low-level modem connection")}
                subtitle={t("Diagnostic only")}
              >
                <Form
                  submit={t("Create modem data bearer")}
                  onSubmit={(event) => {
                    const form = new FormData(event.currentTarget);
                    modemAct(
                      "modem.connect",
                      {
                        apn: String(form.get("apn")),
                        "ip-type": String(form.get("ip-type")),
                      },
                      t(
                        "Create a modem bearer? It gives no internet access on its own. Use a profile for that.",
                      ),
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
                    label={t("IP family")}
                    name="ip-type"
                    options={ipFamilies.map(([value, label]) => [
                      value,
                      t(label),
                    ])}
                  />
                </Form>
                <button onClick={() => modemAct("modem.disconnect")}>
                  {t("Disconnect all modem bearers")}
                </button>
              </Card>
            </div>
          )}
          {tab === "SIM security" && (
            <div className="grid equal">
              <Card
                title={t("PIN & PUK management")}
                actions={<ShieldAlert size={18} />}
              >
                <Notice danger>
                  {t("Wrong PIN or PUK attempts can permanently lock the SIM.")}
                  <ul className="help-list">
                    <li>
                      {t("Check the remaining retries under Lock status.")}
                    </li>
                    <li>{t("Never guess the PUK. Ask your carrier.")}</li>
                  </ul>
                </Notice>
                <Form
                  submit={t("Apply SIM operation")}
                  onSubmit={() =>
                    modemAct(
                      simAction,
                      { sim: simID, ...simForm },
                      t(
                        "Apply this SIM operation? Wrong attempts use up retries and can lock the SIM.",
                      ),
                    )
                  }
                >
                  <Select
                    label={t("Operation")}
                    value={simAction}
                    onChange={(event) => setSimAction(event.target.value)}
                    options={[
                      ["sim.pin", t("Unlock SIM with PIN")],
                      ["sim.enable-pin", t("Enable PIN lock")],
                      ["sim.disable-pin", t("Disable PIN lock")],
                      ["sim.change-pin", t("Change PIN")],
                      ["sim.puk", t("Unblock with PUK")],
                    ]}
                  />
                  <Input
                    label={
                      simAction === "sim.puk" ? t("New PIN") : t("Current PIN")
                    }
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
                      label={t("New PIN")}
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
              <Card title={t("Lock status")}>
                <KV
                  rows={[
                    [t("SIM ID"), simID || t("Not detected")],
                    [
                      t("Unlock needed"),
                      unlockRequired(generic["unlock-required"]),
                    ],
                    [
                      t("Active locks"),
                      gpp["enabled-locks"]?.map(simLock).join(", ") ||
                        t("None"),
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
