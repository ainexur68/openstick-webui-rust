import { useState } from "react";
import { useData } from "../api";
import { useI18n } from "../i18n";
import {
  Card,
  Code,
  ErrorBox,
  Input,
  PageIntro,
  Refresh,
  Select,
  Tabs,
} from "../components";

export default function Logs() {
  const { t } = useI18n();
  const [tab, setTab] = useState("System journal"),
    [unit, setUnit] = useState(""),
    [priority, setPriority] = useState(""),
    [search, setSearch] = useState(""),
    [live, setLive] = useState(true);
  const path =
    tab === "Audit log"
      ? "audit"
      : `logs?lines=500&unit=${encodeURIComponent(unit)}&priority=${priority}&kernel=${tab === "Kernel" ? "1" : "0"}`;
  const { data, error, reload } = useData(path, live ? 5000 : 0);
  const output = (data?.output || "")
    .split("\n")
    .filter((line: string) => line.toLowerCase().includes(search.toLowerCase()))
    .join("\n");
  return (
    <>
      <PageIntro
        title={t("Logs")}
        description={t("System journal, kernel events and the audit log.")}
      >
        <button
          className={live ? "primary" : ""}
          onClick={() => setLive(!live)}
        >
          {live ? t("Live · 5s") : t("Paused")}
        </button>
        <Refresh onClick={reload} />
      </PageIntro>
      <Tabs
        value={tab}
        onChange={setTab}
        items={["System journal", "Kernel", "Audit log"]}
      />
      <ErrorBox error={error} />
      <Card>
        <div className="form-grid three">
          <Input
            label={t("Filter text")}
            value={search}
            onChange={(event) => setSearch(event.target.value)}
            placeholder={t("Search visible output…")}
          />
          {tab === "System journal" && (
            <Input
              label={t("Service (optional)")}
              placeholder="ModemManager.service"
              value={unit}
              onChange={(event) => setUnit(event.target.value)}
            />
          )}{" "}
          {tab !== "Audit log" && (
            <Select
              label={t("Minimum severity")}
              value={priority}
              options={[
                ["", t("All")],
                ["3", t("Error")],
                ["4", t("Warning")],
                ["6", t("Info")],
              ]}
              onChange={(event) => setPriority(event.target.value)}
            />
          )}
        </div>
        <ErrorBox error={data?.error} />
        <Code>{output || t("No matching entries.")}</Code>
      </Card>
    </>
  );
}
