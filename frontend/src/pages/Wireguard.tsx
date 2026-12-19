import { useState } from "react";
import { KeyRound, Plus } from "lucide-react";
import { api, useData } from "../api";
import { useI18n } from "../i18n";
import {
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
  useActions,
} from "../components";

const template = `[Interface]
# Generate a key pair, then replace the private key below.
PrivateKey = REPLACE_WITH_PRIVATE_KEY
Address = 10.8.0.2/32
# DNS = 1.1.1.1

[Peer]
PublicKey = REPLACE_WITH_SERVER_PUBLIC_KEY
Endpoint = vpn.example.com:51820
AllowedIPs = 10.8.0.0/24
PersistentKeepalive = 25
`;

export default function Wireguard() {
  const { t } = useI18n();
  const { data, error, reload } = useData("wireguard", 10000);
  const { act, notify } = useActions();
  const [name, setName] = useState("wg0"),
    [config, setConfig] = useState(template),
    [keys, setKeys] = useState<{ private: string; public: string } | null>(
      null,
    );
  return (
    <>
      <PageIntro
        title="WireGuard"
        description={t("Manage WireGuard tunnels and keys.")}
      >
        <Refresh onClick={reload} />
        <button
          onClick={() => {
            setName("wg0");
            setConfig(template);
          }}
        >
          <Plus size={14} />
          {t("New tunnel")}
        </button>
      </PageIntro>
      <ErrorBox error={error} />
      <div className="grid one-two">
        <div className="stack">
          <Card
            title={t("Saved tunnels")}
            subtitle={t("Click a tunnel to edit")}
          >
            {data?.configs?.length ? (
              data.configs.map((tunnel: any) => (
                <div className="tunnel-item" key={tunnel.name}>
                  <button
                    className="text-button"
                    onClick={() => {
                      setName(tunnel.name);
                      setConfig(tunnel.config);
                    }}
                  >
                    {tunnel.name}
                  </button>
                  <div className="inline-actions wrap">
                    <button
                      onClick={() =>
                        act(
                          "wireguard.up",
                          { name: tunnel.name },
                          t(
                            "Bring up this tunnel? Default route AllowedIPs can change internet and management routing.",
                          ),
                        )
                      }
                    >
                      {t("Start")}
                    </button>
                    <button
                      onClick={() =>
                        act("wireguard.down", { name: tunnel.name })
                      }
                    >
                      {t("Stop")}
                    </button>
                    <button
                      onClick={() =>
                        act("wireguard.enable", { name: tunnel.name })
                      }
                    >
                      {t("Autostart on")}
                    </button>
                    <button
                      onClick={() =>
                        act("wireguard.disable", { name: tunnel.name })
                      }
                    >
                      {t("Autostart off")}
                    </button>
                    <button
                      className="danger-text"
                      onClick={() =>
                        act("wireguard.delete", { name: tunnel.name })
                      }
                    >
                      {t("Delete")}
                    </button>
                  </div>
                </div>
              ))
            ) : (
              <Empty>{t("No saved tunnels yet.")}</Empty>
            )}
          </Card>
          <Card
            title={t("Key generator")}
            subtitle={t("Generated on this stick")}
          >
            <button
              onClick={async () => {
                try {
                  const value = await api("wireguard/keys", {});
                  setKeys(value);
                  notify(t("Key pair generated. Nothing is saved yet."));
                } catch (error) {
                  notify((error as Error).message, true);
                }
              }}
            >
              <KeyRound size={15} />
              {t("Generate key pair")}
            </button>
            {keys && (
              <>
                <KV
                  rows={[
                    [
                      t("Public key"),
                      <span className="mono break-all">{keys.public}</span>,
                    ],
                  ]}
                />
                <Field label={t("Private key (keep secret)")}>
                  <input readOnly type="password" value={keys.private} />
                </Field>
                <button
                  onClick={() =>
                    setConfig((old) =>
                      old.replace(
                        /^PrivateKey\s*=.*$/m,
                        `PrivateKey = ${keys.private}`,
                      ),
                    )
                  }
                >
                  {t("Insert private key in editor")}
                </button>
              </>
            )}
          </Card>
        </div>
        <Card
          title={t("Tunnel configuration")}
          subtitle={t("wg-quick syntax, multiple peers allowed")}
        >
          <Notice>
            {t("The configuration contains private keys.")}
            <ul className="help-list">
              <li>{t("PostUp and PreDown hooks run as root.")}</li>
              <li>
                {t(
                  "Saving does not restart an active tunnel. Stop and start it.",
                )}
              </li>
              <li>{t("DNS= needs resolvconf.")}</li>
            </ul>
          </Notice>
          <Form
            onSubmit={() =>
              act(
                "wireguard.save",
                { name, config },
                t(
                  "Save this configuration? Hooks run as root when the tunnel starts, so use trusted files only.",
                ),
              )
            }
          >
            <Input
              label={t("Tunnel name")}
              value={name}
              maxLength={15}
              pattern="[a-zA-Z0-9_.-]+"
              required
              onChange={(event) => setName(event.target.value)}
            />
            <Field label={t("Configuration")}>
              <textarea
                className="editor"
                rows={20}
                value={config}
                onChange={(event) => setConfig(event.target.value)}
                spellCheck={false}
              />
            </Field>
          </Form>
        </Card>
      </div>
      <Card
        title={t("Live tunnel status")}
        subtitle={t("Handshakes, traffic, endpoints, allowed IPs")}
      >
        <ErrorBox error={data?.error} />
        <Code>{data?.status || t("No active WireGuard interfaces.")}</Code>
      </Card>
    </>
  );
}
