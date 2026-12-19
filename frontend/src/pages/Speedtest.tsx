import type { CSSProperties } from "react";
import {
  ArrowDownLeft,
  ArrowUpRight,
  Check,
  Gauge,
  LoaderCircle,
  Timer,
} from "lucide-react";
import { bytes, useData, type Job } from "../api";
import { formatDateTime, useI18n } from "../i18n";
import { useJobDetails, useOperation } from "../jobs";
import {
  Badge,
  Card,
  Code,
  ErrorBox,
  KV,
  Loading,
  Notice,
  PageIntro,
  Refresh,
  useActions,
} from "../components";

interface SpeedtestData {
  status: string;
  job: string;
  error: string;
  result: {
    time: string;
    provider: string;
    latencyMS: number;
    downloadMbps: number;
    uploadMbps: number;
    downloadBytes: number;
    uploadBytes: number;
  } | null;
}

// These are completed phase measurements reported by the device, not animated
// estimates. Incomplete runs never replace the last successful result.
function measurement(output: string, name: string) {
  const match = output.match(new RegExp(`(?:^|\\n)${name}: ([\\d.]+)`));
  return match ? Number(match[1]) : undefined;
}

export default function Speedtest() {
  const { t } = useI18n();
  const { data, error, reload } = useData<SpeedtestData>("speedtest", 2000);
  const { act } = useActions();
  const operation = useOperation("speedtest.run");
  // /speedtest also identifies the active run after a browser refresh, before
  // the shared job metadata request has finished.
  const metadata: Job | undefined =
    operation.job ||
    (data?.job
      ? {
          id: data.job,
          label: "speedtest.run",
          status: data.status,
          started: "",
          output: "",
        }
      : undefined);
  const details = useJobDetails(metadata);
  const job = details.job;
  const running =
    operation.starting ||
    job?.status === "running" ||
    data?.status === "running";
  const failed =
    !running && (job?.status === "failed" || job?.status === "cancelled");
  const output = operation.starting ? "" : job?.output || "";
  const result = data?.result;
  const latency = measurement(output, "Latency");
  const download = measurement(output, "Download");
  const upload = measurement(output, "Upload");
  const stage = output.includes("Uploading…")
    ? 2
    : output.includes("Downloading…")
      ? 1
      : output.includes("Measuring HTTPS latency")
        ? 0
        : -1;
  const phaseLabels = [t("Latency"), t("Download"), t("Upload")];
  const heading = running
    ? stage < 0
      ? t("Waiting for the device")
      : t(
          stage === 0
            ? "Measuring latency"
            : stage === 1
              ? "Measuring download"
              : "Measuring upload",
        )
    : failed
      ? t("Test could not complete")
      : job?.status === "success"
        ? t("Test complete")
        : t("Ready when you are");
  return (
    <>
      <PageIntro
        title={t("Speed test")}
        description={t("Measure download, upload and latency from the stick.")}
      >
        <Refresh onClick={reload} />
      </PageIntro>
      <ErrorBox error={error || operation.error} />
      <Card
        title={t("Device internet speed")}
        subtitle={t("Cloudflare, default route, one HTTPS connection")}
        actions={
          <Badge
            tone={
              running
                ? "amber"
                : failed
                  ? "red"
                  : job?.status === "success"
                    ? "green"
                    : "neutral"
            }
          >
            {running
              ? t("Testing")
              : failed
                ? t("Failed")
                : job?.status === "success"
                  ? t("Completed")
                  : t("On demand")}
          </Badge>
        }
      >
        {!data && !error && <Loading />}
        <div className="speedtest-control">
          <div className={`speedtest-icon ${running ? "testing" : ""}`}>
            <Gauge size={32} />
          </div>
          <div className="speedtest-copy" role="status">
            <h3>{heading}</h3>
            <p>
              {running
                ? t(
                    "Results appear below. The test keeps running if you leave this page.",
                  )
                : failed
                  ? t("See the error below. Your last good result is kept.")
                  : t("Check download, upload and latency.")}
            </p>
          </div>
          <button
            className="primary"
            disabled={!data || running}
            onClick={() =>
              act(
                "speedtest.run",
                {},
                t(
                  "Run a speed test? It uses up to 35 MiB through Cloudflare on the default route. Mobile data charges may apply.",
                ),
              )
            }
          >
            {running ? (
              <LoaderCircle size={16} className="spin" />
            ) : (
              <Gauge size={16} />
            )}
            {running ? t("Test in progress…") : t("Start speed test")}
          </button>
        </div>
        <ol className="test-stages" aria-label={t("Speed test stages")}>
          {phaseLabels.map((label, index) => {
            const complete = [latency, download, upload][index] !== undefined;
            const active = running && stage === index;
            return (
              <li
                key={label}
                className={complete ? "complete" : active ? "active" : ""}
                aria-current={active ? "step" : undefined}
              >
                <span>
                  {complete ? (
                    <Check size={14} />
                  ) : active ? (
                    <LoaderCircle size={14} className="spin" />
                  ) : (
                    index + 1
                  )}
                </span>
                {label}
                <small>
                  {complete
                    ? t("Measured")
                    : active
                      ? t("Measuring…")
                      : failed
                        ? t("Not completed")
                        : t("Pending")}
                </small>
              </li>
            );
          })}
        </ol>
        <div className="speedtest-data-note">
          {t("Uses up to 35 MiB per test. May use mobile data.")}
        </div>
      </Card>
      <ErrorBox
        error={
          details.error
            ? t(
                "Cannot read live output: {error}. The test may still be running.",
                { error: details.error },
              )
            : ""
        }
      />
      {failed && (
        <Notice danger>
          {data?.error || t("The latest test did not complete.")}
        </Notice>
      )}
      <div className="result-caption">
        <span>
          {running
            ? t("Current test, completed phases")
            : t("Last successful result")}
        </span>
        <small>
          {running
            ? t("Updates after each phase")
            : result
              ? formatDateTime(result.time)
              : t("Run a test to see results")}
        </small>
      </div>
      <div className="metrics-grid speedtest-metrics">
        {[
          {
            label: t("Download"),
            value: running ? download : result?.downloadMbps,
            unit: "Mbps",
            detail: t("Single HTTPS connection"),
            icon: ArrowDownLeft,
            hue: "blue",
          },
          {
            label: t("Upload"),
            value: running ? upload : result?.uploadMbps,
            unit: "Mbps",
            detail: t("Streamed from the stick"),
            icon: ArrowUpRight,
            hue: "teal",
          },
          {
            label: t("Latency"),
            value: running ? latency : result?.latencyMS,
            unit: "ms",
            detail: t("Mean of 3 HTTPS round trips"),
            icon: Timer,
            hue: "amber",
          },
          {
            label: t("Payload transferred"),
            value:
              !running && result
                ? bytes(result.downloadBytes + result.uploadBytes)
                : undefined,
            unit: "",
            detail: running
              ? t("Total available after completion")
              : t("Excludes protocol overhead"),
            icon: Gauge,
            hue: "violet",
          },
        ].map((metric) => (
          <div
            className={`metric-card ${running && metric.value !== undefined ? "measured" : ""}`}
            key={metric.label}
            style={{ "--hue": `var(--hue-${metric.hue})` } as CSSProperties}
          >
            <div className="metric-label">
              {metric.label}
              <metric.icon size={16} />
            </div>
            <strong>
              {typeof metric.value === "number"
                ? metric.value.toFixed(metric.unit === "ms" ? 1 : 2)
                : metric.value || "—"}{" "}
              <span className="metric-unit">
                {metric.value !== undefined && metric.unit}
              </span>
            </strong>
            <p>{metric.detail}</p>
          </div>
        ))}
      </div>
      {job && (
        <details className="test-output" open={failed || undefined}>
          <summary>
            {failed
              ? t("Device error and test output")
              : t("Device test output")}
          </summary>
          <Code>
            {output ||
              t(
                "Waiting for the device. It may be queued behind another task.",
              )}
          </Code>
        </details>
      )}
      <Card
        title={running ? t("Previous successful result") : t("Test details")}
      >
        <KV
          rows={[
            [
              t("Completed"),
              result ? formatDateTime(result.time) : t("No test completed yet"),
            ],
            ...(running && result
              ? [
                  [
                    t("Previous speeds"),
                    t("{down} Mbps down · {up} Mbps up · {lat} ms", {
                      down: result.downloadMbps.toFixed(2),
                      up: result.uploadMbps.toFixed(2),
                      lat: result.latencyMS.toFixed(1),
                    }),
                  ] as [string, string],
                ]
              : []),
            [
              t("Provider"),
              result?.provider || "Cloudflare, speed.cloudflare.com",
            ],
            [
              t("Route"),
              t("System default (Wi-Fi, cellular, Ethernet or VPN)"),
            ],
            [
              t("Method"),
              t("Fixed size HTTPS download and upload, one connection"),
            ],
          ]}
        />
        <ul className="help-list muted">
          <li>
            {t(
              "Results are estimates, not an Ookla or carrier line speed test.",
            )}
          </li>
          <li>{t("Latency includes TLS setup on the first request.")}</li>
          <li>{t("Failed tests keep the previous good result.")}</li>
          <li>{t("Results are kept until the web service restarts.")}</li>
        </ul>
      </Card>
    </>
  );
}
