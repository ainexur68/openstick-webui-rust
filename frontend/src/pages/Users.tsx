import { useState } from "react";
import { useData } from "../api";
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
        title="User manager"
        description="Manage the Debian accounts used for Linux, SSH and this interface."
      >
        <Refresh onClick={reload} />
      </PageIntro>
      <ErrorBox error={error} />
      <Notice>
        Signing in here grants root level management.
        <ul className="help-list">
          <li>Only UID 0 or sudo for /bin/sh accounts can sign in.</li>
          <li>Joining the sudo group normally grants full administration.</li>
        </ul>
      </Notice>
      <Card
        title="Local accounts"
        subtitle="Root and service accounts are protected"
        actions={
          <button onClick={() => setShowSystem(!showSystem)}>
            {showSystem ? "Hide system accounts" : "Show system accounts"}
          </button>
        }
      >
        <ErrorBox
          error={
            data?.statusError
              ? `Password status unavailable: ${data.statusError}`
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
                  <th>Account</th>
                  <th>Password</th>
                  <th>Privileges</th>
                  <th>Groups</th>
                  <th>Control</th>
                </tr>
              </thead>
              <tbody>
                {accounts.map((user) => (
                  <tr key={user.username}>
                    <td>
                      <strong>
                        {user.username}
                        {user.username === data.currentUser ? " (you)" : ""}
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
                        {(
                          {
                            P: "Password set",
                            L: "Password locked",
                            NP: "No password",
                          } as Record<string, string>
                        )[user.status] || "Unknown"}
                      </Badge>
                    </td>
                    <td>
                      {user.uid === 0
                        ? "Root"
                        : user.sudo
                          ? "Sudo group"
                          : "Standard"}
                    </td>
                    <td>{user.groups.join(", ") || "—"}</td>
                    <td>
                      <button
                        disabled={!user.editable}
                        onClick={() => setEditing(user.username)}
                      >
                        {user.editable ? "Manage" : "Protected"}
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
        title="Create Debian account"
        subtitle="Home directory and Bash login. Never overwrites accounts."
      >
        <Form
          submit="Create account"
          onSubmit={() => {
            act(
              "user.create",
              { user: username, password, sudo },
              `Create Debian account “${username}”? ${sudo === "true" ? "Sudo members get full administration and can sign in here." : "It gets Linux and SSH access only."}`,
            );
            setPassword("");
          }}
        >
          <div className="form-grid">
            <Input
              label="New username"
              value={username}
              required
              maxLength={32}
              pattern="[a-z_][a-z0-9_-]{0,31}"
              autoComplete="off"
              onChange={(event) => setUsername(event.target.value)}
            />
            <Input
              label="Initial password"
              type="password"
              value={password}
              required
              minLength={8}
              maxLength={512}
              autoComplete="new-password"
              onChange={(event) => setPassword(event.target.value)}
            />
            <Select
              label="Account privileges"
              options={[
                ["false", "Standard Linux / SSH account"],
                ["true", "Administrator (sudo group)"],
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
  const { act } = useActions();
  const [password, setPassword] = useState("");
  return (
    <Modal title={`Manage ${user.username}`} onClose={onClose}>
      <KV
        rows={[
          ["Home directory", user.home],
          ["Login shell", user.shell],
          ["Groups", user.groups.join(", ")],
        ]}
      />
      <Notice>
        Password, lock, delete and sudo changes sign out all web sessions.
        <ul className="help-list">
          <li>
            Locking the password does not disable SSH keys or end SSH sessions.
          </li>
          <li>Leaving the sudo group keeps custom sudoers permissions.</li>
        </ul>
      </Notice>
      {own && (
        <p className="muted">
          You cannot lock, delete or remove sudo from your own account.
        </p>
      )}
      <Form
        submit="Set password"
        onSubmit={() => {
          act(
            "user.password",
            { user: user.username, password },
            `Change the Debian password for ${user.username}? It also changes SSH login and signs out all web sessions.`,
          );
          setPassword("");
        }}
      >
        <Input
          label="New account password"
          type="password"
          required
          minLength={8}
          maxLength={512}
          value={password}
          autoComplete="new-password"
          onChange={(event) => setPassword(event.target.value)}
        />
      </Form>
      <h3 className="section-label">Account access</h3>
      <div className="inline-actions wrap">
        <button
          disabled={own || user.status === "L"}
          onClick={() =>
            act(
              "user.lock",
              { user: user.username },
              `Lock the password for ${user.username}? SSH keys and running sessions keep working. All web sessions are signed out.`,
            )
          }
        >
          Lock password
        </button>
        <button
          disabled={user.status !== "L"}
          onClick={() =>
            act(
              "user.unlock",
              { user: user.username },
              `Unlock the password for ${user.username}? It does not reset the password or clear expiry.`,
            )
          }
        >
          Unlock password
        </button>
        <button
          disabled={own && user.sudo}
          onClick={() =>
            act(
              "user.sudo",
              { user: user.username, enabled: String(!user.sudo) },
              user.sudo
                ? `Remove ${user.username} from the sudo group? Custom sudoers permissions stay. All web sessions are signed out.`
                : `Add ${user.username} to the sudo group? This grants full root administration, SSH sudo and web sign in.`,
            )
          }
        >
          {user.sudo ? "Remove sudo membership" : "Grant sudo membership"}
        </button>
      </div>
      <h3 className="section-label">Remove account</h3>
      <p className="muted">
        The home directory and files are kept. Deletion fails while the account
        has running processes.
      </p>
      <button
        className="danger-text"
        disabled={own}
        onClick={() =>
          act(
            "user.delete",
            { user: user.username },
            `Delete Debian account ${user.username}? Its home directory and files are kept. All web sessions are signed out.`,
          )
        }
      >
        Delete account (keep files)
      </button>
    </Modal>
  );
}
