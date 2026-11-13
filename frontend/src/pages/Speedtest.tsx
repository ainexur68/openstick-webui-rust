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
  const phaseLabels = ["Latency", "Download", "Upload"];
  const heading = running
    ? stage < 0
      ? "Waiting for the device"
      : `Measuring ${phaseLabels[stage].toLowerCase()}`
    : failed
      ? "Test could not complete"
      : job?.status === "success"
        ? "Test complete"
        : "Ready when you are";
  return (
    <>
      <PageIntro
        title="Speed test"
        description="Measure download, upload and latency from the stick."
      >
        <Refresh onClick={reload} />
      </PageIntro>
      <ErrorBox error={error || operation.error} />
      <Card
        title="Device internet speed"
        subtitle="Cloudflare, default route, one HTTPS connection"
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
              ? "Testing"
              : failed
                ? "Failed"
                : job?.status === "success"
                  ? "Completed"
                  : "On demand"}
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
                ? "Results appear below. The test keeps running if you leave this page."
                : failed
                  ? "See the error below. Your last good result is kept."
                  : "Check download, upload and latency."}
            </p>
          </div>
          <button
            className="primary"
            disabled={!data || running}
            onClick={() =>
              act(
                "speedtest.run",
                {},
                "Run a speed test? It uses up to 35 MiB through Cloudflare on the default route. Mobile data charges may apply.",
              )
            }
          >
            {running ? (
              <LoaderCircle size={16} className="spin" />
            ) : (
              <Gauge size={16} />
            )}
            {running ? "Test in progress…" : "Start speed test"}
          </button>
        </div>
        <ol className="test-stages" aria-label="Speed test stages">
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
                    ? "Measured"
                    : active
                      ? "Measuring…"
                      : failed
                        ? "Not completed"
                        : "Pending"}
                </small>
              </li>
            );
          })}
        </ol>
        <div className="speedtest-data-note">
          Uses up to 35 MiB per test. May use mobile data.
        </div>
      </Card>
      <ErrorBox
        error={
          details.error
            ? `Cannot read live output: ${details.error}. The test may still be running.`
            : ""
        }
      />
      {failed && (
        <Notice danger>
          {data?.error || "The latest test did not complete."}
        </Notice>
      )}
      <div className="result-caption">
        <span>
          {running
            ? "Current test, completed phases"
            : "Last successful result"}
        </span>
        <small>
          {running
            ? "Updates after each phase"
            : result
              ? new Date(result.time).toLocaleString()
              : "Run a test to see results"}
        </small>
      </div>
      <div className="metrics-grid speedtest-metrics">
        {[
          {
            label: "Download",
            value: running ? download : result?.downloadMbps,
            unit: "Mbps",
            detail: "Single HTTPS connection",
            icon: ArrowDownLeft,
            hue: "blue",
          },
          {
            label: "Upload",
            value: running ? upload : result?.uploadMbps,
            unit: "Mbps",
            detail: "Streamed from the stick",
            icon: ArrowUpRight,
            hue: "teal",
          },
          {
            label: "Latency",
            value: running ? latency : result?.latencyMS,
            unit: "ms",
            detail: "Mean of 3 HTTPS round trips",
            icon: Timer,
            hue: "amber",
          },
          {
            label: "Payload transferred",
            value:
              !running && result
                ? bytes(result.downloadBytes + result.uploadBytes)
                : undefined,
            unit: "",
            detail: running
              ? "Total available after completion"
              : "Excludes protocol overhead",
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
            {failed ? "Device error and test output" : "Device test output"}
          </summary>
          <Code>
            {output ||
              "Waiting for the device. It may be queued behind another task."}
          </Code>
        </details>
      )}
      <Card title={running ? "Previous successful result" : "Test details"}>
        <KV
          rows={[
            [
              "Completed",
              result
                ? new Date(result.time).toLocaleString()
                : "No test completed yet",
            ],
            ...(running && result
              ? [
                  [
                    "Previous speeds",
                    `${result.downloadMbps.toFixed(2)} Mbps down · ${result.uploadMbps.toFixed(2)} Mbps up · ${result.latencyMS.toFixed(1)} ms`,
                  ] as [string, string],
                ]
              : []),
            [
              "Provider",
              result?.provider || "Cloudflare, speed.cloudflare.com",
            ],
            ["Route", "System default (Wi-Fi, cellular, Ethernet or VPN)"],
            ["Method", "Fixed size HTTPS download and upload, one connection"],
          ]}
        />
        <ul className="help-list muted">
          <li>
            Results are estimates, not an Ookla or carrier line speed test.
          </li>
          <li>Latency includes TLS setup on the first request.</li>
          <li>Failed tests keep the previous good result.</li>
          <li>Results are kept until the web service restarts.</li>
        </ul>
      </Card>
    </>
  );
}
