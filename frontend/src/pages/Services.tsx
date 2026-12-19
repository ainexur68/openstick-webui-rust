import { useState } from "react";
import { Search } from "lucide-react";
import { useData } from "../api";
import { useI18n } from "../i18n";
import { serviceActive, serviceEnabled } from "../labels";
import {
  Badge,
  Card,
  Code,
  ErrorBox,
  Loading,
  Modal,
  PageIntro,
  Refresh,
  useActions,
} from "../components";

export default function Services() {
  const { t, tc } = useI18n();
  const { data, error, reload } = useData("services", 10000);
  const { act } = useActions();
  const [search, setSearch] = useState(""),
    [filter, setFilter] = useState("all"),
    [logUnit, setLogUnit] = useState("");
  const logs = useData(
    `logs?unit=${encodeURIComponent(logUnit || "openstick-webui.service")}`,
    logUnit ? 5000 : 0,
  );
  const enabled = new Map<string, string>(
    (data?.unitFiles || "")
      .split("\n")
      .map((line: string) => line.trim().split(/\s+/))
      .filter((parts: string[]) => parts.length >= 2)
      .map((parts: string[]) => [parts[0], parts[1]]),
  );
  const units =
    data?.units?.filter(
      (unit: any) =>
        `${unit.name} ${unit.description}`
          .toLowerCase()
          .includes(search.toLowerCase()) &&
        (filter === "all" || unit.active === filter),
    ) || [];
  return (
    <>
      <PageIntro
        title={t("Services")}
        description={t("Start, stop and enable systemd services.")}
      >
        <Refresh onClick={reload} />
      </PageIntro>
      <ErrorBox error={error} />
      <Card
        title={t("System services")}
        subtitle={t("{count} services", { count: units.length })}
      >
        <div className="filter-bar">
          <div className="search-input">
            <Search size={16} />
            <input
              aria-label={t("Search services")}
              placeholder={t("Search services…")}
              value={search}
              onChange={(event) => setSearch(event.target.value)}
            />
          </div>
          <select
            aria-label={t("Filter service state")}
            value={filter}
            onChange={(event) => setFilter(event.target.value)}
          >
            <option value="all">{t("All states")}</option>
            <option value="active">{tc("Active_filter", "Active")}</option>
            <option value="failed">{tc("Failed_filter", "Failed")}</option>
            <option value="inactive">
              {tc("Inactive_filter", "Inactive")}
            </option>
          </select>
        </div>
        {!data ? (
          <Loading />
        ) : (
          <div className="table-wrap">
            <table>
              <thead>
                <tr>
                  <th>{t("Service")}</th>
                  <th>{t("State")}</th>
                  <th>{t("Startup")}</th>
                  <th>{t("Control")}</th>
                </tr>
              </thead>
              <tbody>
                {units.map((unit: any) => (
                  <tr key={unit.name}>
                    <td>
                      <strong>{unit.name}</strong>
                      <small>{unit.description}</small>
                    </td>
                    <td>
                      <Badge
                        tone={
                          unit.active === "active"
                            ? "green"
                            : unit.active === "failed"
                              ? "red"
                              : "neutral"
                        }
                      >
                        {serviceActive(unit.active)}
                      </Badge>
                    </td>
                    <td>{serviceEnabled(enabled.get(unit.name)) || "—"}</td>
                    <td>
                      <div className="inline-actions">
                        <button onClick={() => setLogUnit(unit.name)}>
                          {tc("Logs_btn", "Logs")}
                        </button>
                        <select
                          aria-label={t("Action for {unit}", {
                            unit: unit.name,
                          })}
                          value=""
                          onChange={(event) => {
                            if (event.target.value)
                              act(
                                "service",
                                { unit: unit.name, verb: event.target.value },
                                t(
                                  "{verb} {unit}? Changes to networking, SSH, DNS or the web interface can interrupt connectivity.",
                                  { verb: event.target.value, unit: unit.name },
                                ),
                              );
                          }}
                        >
                          <option value="">{t("Manage…")}</option>
                          {[
                            "start",
                            "stop",
                            "restart",
                            "enable",
                            "disable",
                            "unmask",
                            "mask",
                            "reset-failed",
                          ].map((verb) => (
                            <option key={verb} value={verb}>
                              {t(verb)}
                            </option>
                          ))}
                        </select>
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </Card>
      {logUnit && (
        <Modal
          wide
          title={t("{unit} · journal", { unit: logUnit })}
          onClose={() => setLogUnit("")}
        >
          <ErrorBox error={logs.error} />
          <Code>{logs.data?.output}</Code>
        </Modal>
      )}
    </>
  );
}
