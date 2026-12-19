import { useState } from "react";
import { Package, Search } from "lucide-react";
import { useData } from "../api";
import { useI18n } from "../i18n";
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
  const { t, tc } = useI18n();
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
        title={t("Packages")}
        description={t("Install and update Debian packages with APT.")}
      >
        <Refresh onClick={reload} />
        <button onClick={() => act("package.update")}>
          {t("Refresh APT index")}
        </button>
        <button
          onClick={() =>
            act(
              "package.upgrade",
              {},
              t(
                "Upgrade all installed packages? It can take several minutes and restart services. Existing configuration files are kept.",
              ),
            )
          }
        >
          {t("Upgrade system")}
        </button>
      </PageIntro>
      <ErrorBox error={error} />
      <Notice>
        {t("Do not unplug the stick while dpkg is running.")}
        <ul className="help-list">
          <li>{t("Package operations need internet on the stick.")}</li>
          <li>{t("RAM and eMMC storage are limited. Avoid large stacks.")}</li>
        </ul>
      </Notice>
      <Card title={t("Install software")} actions={<Package size={18} />}>
        <Form
          submit={t("Install packages")}
          onSubmit={() => act("package.install", { packages: names })}
        >
          <Input
            label={t("Package names (space-separated)")}
            placeholder="tcpdump traceroute nano"
            required
            value={names}
            onChange={(event) => setNames(event.target.value)}
          />
        </Form>
      </Card>
      <Card
        title={t("Installed packages")}
        subtitle={t("{count} installed", {
          count: data?.packages?.length || 0,
        })}
      >
        <div className="search-input">
          <Search size={16} />
          <input
            aria-label={t("Search packages")}
            placeholder={t("Filter packages…")}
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
                  <th>{t("Package")}</th>
                  <th>{t("Version")}</th>
                  <th>{tc("Action_col", "Action")}</th>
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
                            t(
                              "Remove {pkg} and any dependent packages? Review APT output carefully.",
                              { pkg: entry[0] },
                            ),
                          )
                        }
                      >
                        {t("Remove")}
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
