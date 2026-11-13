import { useState } from "react";
import { Package, Search } from "lucide-react";
import { useData } from "../api";
import {
  Card,
  ErrorBox,
  Form,
  Input,
  Loading,
  Notice,
  PageIntro,
  Refresh,
  useActions,
} from "../components";

export default function Packages() {
  const { data, error, reload } = useData("packages");
  const { act } = useActions();
  const [search, setSearch] = useState(""),
    [names, setNames] = useState("");
  const packages =
    data?.packages?.filter((entry: string[]) => entry[0].includes(search)) ||
    [];
  return (
    <>
      <PageIntro
        title="Packages"
        description="Install and update Debian packages with APT."
      >
        <Refresh onClick={reload} />
        <button onClick={() => act("package.update")}>Refresh APT index</button>
        <button
          onClick={() =>
            act(
              "package.upgrade",
              {},
              "Upgrade all installed packages? It can take several minutes and restart services. Existing configuration files are kept.",
            )
          }
        >
          Upgrade system
        </button>
      </PageIntro>
      <ErrorBox error={error} />
      <Notice>
        Do not unplug the stick while dpkg is running.
        <ul className="help-list">
          <li>Package operations need internet on the stick.</li>
          <li>RAM and eMMC storage are limited. Avoid large stacks.</li>
        </ul>
      </Notice>
      <Card title="Install software" actions={<Package size={18} />}>
        <Form
          submit="Install packages"
          onSubmit={() => act("package.install", { packages: names })}
        >
          <Input
            label="Package names (space-separated)"
            placeholder="tcpdump traceroute nano"
            required
            value={names}
            onChange={(event) => setNames(event.target.value)}
          />
        </Form>
      </Card>
      <Card
        title="Installed packages"
        subtitle={`${data?.packages?.length || 0} installed`}
      >
        <div className="search-input">
          <Search size={16} />
          <input
            aria-label="Search packages"
            placeholder="Filter packages…"
            value={search}
            onChange={(event) => setSearch(event.target.value)}
          />
        </div>
        {!data ? (
          <Loading />
        ) : (
          <div className="table-wrap">
            <table>
              <thead>
                <tr>
                  <th>Package</th>
                  <th>Version</th>
                  <th>Action</th>
                </tr>
              </thead>
              <tbody>
                {packages.map((entry: string[]) => (
                  <tr key={entry[0]}>
                    <td className="mono">{entry[0]}</td>
                    <td>{entry[1]}</td>
                    <td>
                      <button
                        className="danger-text"
                        onClick={() =>
                          act(
                            "package.remove",
                            { packages: entry[0] },
                            `Remove ${entry[0]} and any dependent packages? Review APT output carefully.`,
                          )
                        }
                      >
                        Remove
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </Card>
    </>
  );
}
