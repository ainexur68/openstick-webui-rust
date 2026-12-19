import { useState } from "react";
import { useData } from "../api";
import { useI18n } from "../i18n";
import {
  Badge,
  Card,
  ErrorBox,
  Form,
  Input,
  KV,
  Loading,
  Modal,
  Notice,
  PageIntro,
  Refresh,
  Select,
  useActions,
} from "../components";

interface LinuxAccount {
  username: string;
  uid: number;
  name: string;
  home: string;
  shell: string;
  groups: string[];
  status: string;
  sudo: boolean;
  editable: boolean;
}
interface UsersData {
  users: LinuxAccount[];
  currentUser: string;
  statusError: string;
}

export default function Users() {
  const { t } = useI18n();
  const { data, error, reload } = useData<UsersData>("users", 10000);
  const { act } = useActions();
  const [showSystem, setShowSystem] = useState(false);
  const [editing, setEditing] = useState<string | null>(null);
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [sudo, setSudo] = useState("false");
  const selected = data?.users.find((user) => user.username === editing);
  const accounts =
    data?.users.filter(
      (user) => showSystem || user.editable || user.uid === 0,
    ) || [];
  return (
    <>
      <PageIntro
        title={t("User manager")}
        description={t(
          "Manage the Debian accounts used for Linux, SSH and this interface.",
        )}
      >
        <Refresh onClick={reload} />
      </PageIntro>
      <ErrorBox error={error} />
      <Notice>
        {t("Signing in here grants root level management.")}
        <ul className="help-list">
          <li>{t("Only UID 0 or sudo for /bin/sh accounts can sign in.")}</li>
          <li>
            {t("Joining the sudo group normally grants full administration.")}
          </li>
        </ul>
      </Notice>
      <Card
        title={t("Local accounts")}
        subtitle={t("Root and service accounts are protected")}
        actions={
          <button onClick={() => setShowSystem(!showSystem)}>
            {showSystem ? t("Hide system accounts") : t("Show system accounts")}
          </button>
        }
      >
        <ErrorBox
          error={
            data?.statusError
              ? t("Password status unavailable: {err}", {
                  err: data.statusError,
                })
              : ""
          }
        />
        {!data ? (
          <Loading />
        ) : (
          <div className="table-wrap">
            <table>
              <thead>
                <tr>
                  <th>{t("Account")}</th>
                  <th>{t("Password")}</th>
                  <th>{t("Privileges")}</th>
                  <th>{t("Groups")}</th>
                  <th>{t("Control")}</th>
                </tr>
              </thead>
              <tbody>
                {accounts.map((user) => (
                  <tr key={user.username}>
                    <td>
                      <strong>
                        {user.username}
                        {user.username === data.currentUser ? t(" (you)") : ""}
                      </strong>
                      <small>
                        UID {user.uid} · {user.shell}
                      </small>
                    </td>
                    <td>
                      <Badge
                        tone={
                          user.status === "P"
                            ? "green"
                            : user.status === "L"
                              ? "amber"
                              : "neutral"
                        }
                      >
                        {t(
                          (
                            {
                              P: "Password set",
                              L: "Password locked",
                              NP: "No password",
                            } as Record<string, string>
                          )[user.status] || "Unknown",
                        )}
                      </Badge>
                    </td>
                    <td>
                      {user.uid === 0
                        ? t("Root")
                        : user.sudo
                          ? t("Sudo group")
                          : t("Standard")}
                    </td>
                    <td>{user.groups.join(", ") || "—"}</td>
                    <td>
                      <button
                        disabled={!user.editable}
                        onClick={() => setEditing(user.username)}
                      >
                        {user.editable ? t("Manage") : t("Protected")}
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </Card>
      <Card
        title={t("Create Debian account")}
        subtitle={t(
          "Home directory and Bash login. Never overwrites accounts.",
        )}
      >
        <Form
          submit={t("Create account")}
          onSubmit={() => {
            act(
              "user.create",
              { user: username, password, sudo },
              t('Create Debian account "{user}"? {detail}', {
                user: username,
                detail:
                  sudo === "true"
                    ? t(
                        "Sudo members get full administration and can sign in here.",
                      )
                    : t("It gets Linux and SSH access only."),
              }),
            );
            setPassword("");
          }}
        >
          <div className="form-grid">
            <Input
              label={t("New username")}
              value={username}
              required
              maxLength={32}
              pattern="[a-z_][a-z0-9_-]{0,31}"
              autoComplete="off"
              onChange={(event) => setUsername(event.target.value)}
            />
            <Input
              label={t("Initial password")}
              type="password"
              value={password}
              required
              minLength={8}
              maxLength={512}
              autoComplete="new-password"
              onChange={(event) => setPassword(event.target.value)}
            />
            <Select
              label={t("Account privileges")}
              options={[
                ["false", t("Standard Linux / SSH account")],
                ["true", t("Administrator (sudo group)")],
              ]}
              value={sudo}
              onChange={(event) => setSudo(event.target.value)}
            />
          </div>
        </Form>
      </Card>
      {selected && (
        <AccountEditor
          key={selected.username}
          user={selected}
          own={selected.username === data?.currentUser}
          onClose={() => setEditing(null)}
        />
      )}
    </>
  );
}

function AccountEditor({
  user,
  own,
  onClose,
}: {
  user: LinuxAccount;
  own: boolean;
  onClose: () => void;
}) {
  const { t } = useI18n();
  const { act } = useActions();
  const [password, setPassword] = useState("");
  return (
    <Modal
      title={t("Manage {user}", { user: user.username })}
      onClose={onClose}
    >
      <KV
        rows={[
          [t("Home directory"), user.home],
          [t("Login shell"), user.shell],
          [t("Groups"), user.groups.join(", ")],
        ]}
      />
      <Notice>
        {t(
          "Password, lock, delete and sudo changes sign out all web sessions.",
        )}
        <ul className="help-list">
          <li>
            {t(
              "Locking the password does not disable SSH keys or end SSH sessions.",
            )}
          </li>
          <li>
            {t("Leaving the sudo group keeps custom sudoers permissions.")}
          </li>
        </ul>
      </Notice>
      {own && (
        <p className="muted">
          {t("You cannot lock, delete or remove sudo from your own account.")}
        </p>
      )}
      <Form
        submit={t("Set password")}
        onSubmit={() => {
          act(
            "user.password",
            { user: user.username, password },
            t(
              "Change the Debian password for {user}? It also changes SSH login and signs out all web sessions.",
              { user: user.username },
            ),
          );
          setPassword("");
        }}
      >
        <Input
          label={t("New account password")}
          type="password"
          required
          minLength={8}
          maxLength={512}
          value={password}
          autoComplete="new-password"
          onChange={(event) => setPassword(event.target.value)}
        />
      </Form>
      <h3 className="section-label">{t("Account access")}</h3>
      <div className="inline-actions wrap">
        <button
          disabled={own || user.status === "L"}
          onClick={() =>
            act(
              "user.lock",
              { user: user.username },
              t(
                "Lock the password for {user}? SSH keys and running sessions keep working. All web sessions are signed out.",
                { user: user.username },
              ),
            )
          }
        >
          {t("Lock password")}
        </button>
        <button
          disabled={user.status !== "L"}
          onClick={() =>
            act(
              "user.unlock",
              { user: user.username },
              t(
                "Unlock the password for {user}? It does not reset the password or clear expiry.",
                { user: user.username },
              ),
            )
          }
        >
          {t("Unlock password")}
        </button>
        <button
          disabled={own && user.sudo}
          onClick={() =>
            act(
              "user.sudo",
              { user: user.username, enabled: String(!user.sudo) },
              user.sudo
                ? t(
                    "Remove {user} from the sudo group? Custom sudoers permissions stay. All web sessions are signed out.",
                    { user: user.username },
                  )
                : t(
                    "Add {user} to the sudo group? This grants full root administration, SSH sudo and web sign in.",
                    { user: user.username },
                  ),
            )
          }
        >
          {user.sudo ? t("Remove sudo membership") : t("Grant sudo membership")}
        </button>
      </div>
      <h3 className="section-label">{t("Remove account")}</h3>
      <p className="muted">
        {t(
          "The home directory and files are kept. Deletion fails while the account has running processes.",
        )}
      </p>
      <button
        className="danger-text"
        disabled={own}
        onClick={() =>
          act(
            "user.delete",
            { user: user.username },
            t(
              "Delete Debian account {user}? Its home directory and files are kept. All web sessions are signed out.",
              { user: user.username },
            ),
          )
        }
      >
        {t("Delete account (keep files)")}
      </button>
    </Modal>
  );
}
