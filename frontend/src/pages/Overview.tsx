import { useEffect, useRef, useState, type CSSProperties } from "react";
import {
  Cpu,
  HardDrive,
  Laptop,
  MemoryStick,
  RadioTower,
  Thermometer,
  Usb,
  Waypoints,
  Wifi,
  type LucideIcon,
} from "lucide-react";
import { bytes, duration, useData, type Sample } from "../api";
import { useI18n } from "../i18n";
import {
  Card,
  ErrorBox,
  Led,
  Loading,
  PageIntro,
  Refresh,
  type LedTone,
} from "../components";

const WINDOW = 600;

// Axis scale in binary units so ticks land on readable numbers.
function rateScale(max: number) {
  const units = ["B/s", "KiB/s", "MiB/s", "GiB/s"];
  let k = 0;
  while (k < units.length - 1 && max / 1024 ** k >= 1000) k++;
  const scaled = Math.max(max / 1024 ** k, 1);
  const top = [1, 2, 5, 10, 20, 50, 100, 200, 500, 1000].find(
    (step) => step >= scaled,
  )!;
  return {
    top: top * 1024 ** k,
    label: (value: number) =>
      `${+(value / 1024 ** k).toFixed(2)} ${units[k]}`.replace(/^0 .*/, "0"),
  };
}

function ThroughputChart({ samples, now }: { samples: Sample[]; now: number }) {
  const { t } = useI18n();
  const box = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(720);
  useEffect(() => {
    const element = box.current;
    if (!element) return;
    const observer = new ResizeObserver(([entry]) =>
      setWidth(Math.round(entry.contentRect.width)),
    );
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  const height = width < 520 ? 280 : 300;
  const visible = samples.filter((sample) => sample.time >= now - WINDOW);
  const peak = Math.max(...visible.map((s) => Math.max(s.rx, s.tx)), 0);
  const idle = peak < 1;
  const scale = rateScale(idle ? 1024 : peak * 1.1);
  const labelChars = Math.max(
    ...[0, 1, 2, 3, 4].map((row) => scale.label((scale.top * row) / 4).length),
  );
  const left = Math.ceil(labelChars * 7.4) + 16,
    right = 8,
    top = 8,
    bottom = 28;
  const plotW = Math.max(width - left - right, 1),
    plotH = height - top - bottom;
  const x = (time: number) => left + ((time - (now - WINDOW)) / WINDOW) * plotW;
  const y = (value: number) => top + plotH - (value / scale.top) * plotH;
  const rows = [0, 1, 2, 3, 4];
  const ticks = width < 520 ? [10, 5, 0] : [10, 8, 6, 4, 2, 0];
  const line = visible.map((s) => `${x(s.time)},${y(s.rx)}`).join(" L ");
  const step = visible
    .map((s, i) =>
      i === 0 ? `M ${x(s.time)},${y(s.tx)}` : `H ${x(s.time)} V ${y(s.tx)}`,
    )
    .join(" ");
  return (
    <div ref={box} className="chart">
      <svg
        width={width}
        height={height}
        role="img"
        aria-label={t("Download and upload throughput, last 10 minutes")}
      >
        {rows.map((row) => {
          const value = (scale.top * row) / 4;
          return (
            <g key={row}>
              <line
                className="chart-grid-line"
                x1={left}
                x2={width - right}
                y1={y(value)}
                y2={y(value)}
              />
              <text
                className="chart-label"
                x={left - 8}
                y={y(value) + 4}
                textAnchor="end"
              >
                {scale.label(value)}
              </text>
            </g>
          );
        })}
        {ticks.map((minutes) => (
          <text
            className="chart-label"
            key={minutes}
            x={x(now - minutes * 60)}
            y={height - 6}
            textAnchor={
              minutes === 10 ? "start" : minutes === 0 ? "end" : "middle"
            }
          >
            {minutes ? t("-{minutes}m", { minutes }) : t("now")}
          </text>
        ))}
        {!idle && visible.length > 1 && (
          <>
            <path
              className="chart-area"
              d={`M ${x(visible[0].time)},${y(0)} L ${line} L ${x(visible[visible.length - 1].time)},${y(0)} Z`}
            />
            <path className="chart-up" d={step} />
            <path className="chart-down" d={`M ${line}`} />
          </>
        )}
        {idle && (
          <text
            className="chart-empty"
            x={left + plotW / 2}
            y={y(scale.top * 0.375) + 4}
            textAnchor="middle"
          >
            {t("No traffic in the last 10 minutes")}
          </text>
        )}
      </svg>
    </div>
  );
}

type Hop = {
  label: string;
  value: string;
  detail?: string;
  tone: LedTone;
  mono?: boolean;
  page: string;
  icon: LucideIcon;
  hue: string;
};
type HopState = Omit<Hop, "icon" | "hue">;
const hue = (name: string) =>
  ({ "--hue": `var(--hue-${name})` }) as CSSProperties;
type Wire = "flow" | "idle" | "down";

function HopButton({
  hop,
  navigate,
}: {
  hop: Hop;
  navigate: (page: string) => void;
}) {
  return (
    <button
      className="hop"
      style={hue(hop.hue)}
      onClick={() => navigate(hop.page)}
    >
      <span className="hop-label">
        <span className="chip small">
          <hop.icon size={14} />
        </span>
        {hop.label}
        <Led tone={hop.tone} />
      </span>
      <span className={`hop-value ${hop.mono ? "mono" : ""}`}>{hop.value}</span>
      {hop.detail && <small className="mono">{hop.detail}</small>}
    </button>
  );
}

export default function Overview({
  navigate,
}: {
  navigate: (page: string) => void;
}) {
  const { t } = useI18n();
  const { data, error, reload } = useData("status", 5000);
  const network = useData("network", 20000);
  const modem = useData("modem", 30000);
  const proxy = useData("v2raya", 30000);
  const vpn = useData("openconnect", 30000);
  if (!data?.system)
    return (
      <>
        <ErrorBox error={error} />
        <Loading />
      </>
    );
  const system = data.system,
    sample: Sample = system.sample,
    history: Sample[] = data.history || [];
  const disk = system.disk,
    diskUsed = 100 * (1 - disk.free / disk.total);
  const memUsed = sample.memory;
  const routes: any[] = network.data?.routes || [];
  const defaultRoute = routes
    .filter((route) => route.dst === "default")
    .sort((a, b) => (a.metric ?? 0) - (b.metric ?? 0))[0];
  const modemInfo = modem.data?.modems?.[0]?.data?.modem;
  const firstModem = modemInfo?.generic;
  const activeWifi = network.data?.wifi?.find(
    (row: string[]) => row[0] === "*",
  );
  const interfaces: any[] = network.data?.interfaces || [];
  const iface = (name: string) =>
    interfaces.find((item) => item.ifname === name);
  const usb = iface("usb0");
  const wlan = iface("wlan0");
  const usbUp = usb?.operstate === "UP";
  const hotspotUp = !!wlan && wlan.operstate === "UP" && !activeWifi;
  const hotspotClients = network.data?.neighbors
    ? new Set(
        network.data.neighbors
          .filter(
            (n: any) =>
              n.dev === "wlan0" &&
              n.lladdr &&
              !n.status?.includes?.("FAILED") &&
              !n.nud?.includes?.("FAILED"),
          )
          .map((n: any) => n.lladdr),
      ).size
    : undefined;
  const simMissing = firstModem?.["state-failed-reason"] === "sim-missing";
  const modemOnline = firstModem?.state === "connected";
  const proxyRunning = !!proxy.data?.status?.active;
  const proxyNode = proxy.data?.nodes?.find(
    (node: any) => node.id === proxy.data?.settings?.active,
  );
  const vpnStatus = vpn.data?.status;
  const vpnState = vpnStatus?.state;
  const traffic = sample.rx + sample.tx > 1024;
  const wifiUplink =
    !!activeWifi && (!defaultRoute || defaultRoute.dev === "wlan0");
  const operator = modemInfo?.["3gpp"]?.["operator-name"];
  const tech = firstModem?.["access-technologies"]?.[0];
  const quality = Number(firstModem?.["signal-quality"]?.value || 0);

  const stickUp = !!system.hostname;
  const uplink: HopState = wifiUplink
    ? {
        label: t("Uplink"),
        value: activeWifi[1],
        detail:
          Number(activeWifi[2]) > 0
            ? t("Wi-Fi client, {pct}%", { pct: activeWifi[2] })
            : t("Wi-Fi client"),
        tone: "ok",
        page: "wifi",
      }
    : defaultRoute && modemOnline
      ? {
          label: t("Uplink"),
          value: operator || t("Cellular"),
          detail: `${tech ? `${String(tech).toUpperCase()}, ` : ""}${quality}%`,
          tone: "ok",
          page: "cellular",
        }
      : defaultRoute
        ? {
            label: t("Uplink"),
            value: defaultRoute.dev,
            mono: true,
            tone: "ok",
            page: "network",
          }
        : {
            label: t("Uplink"),
            value: network.loading
              ? t("Checking")
              : simMissing
                ? t("No SIM")
                : t("No default route"),
            tone: network.loading ? "off" : "danger",
            page: modemOnline || !firstModem ? "network" : "cellular",
          };
  const uplinkUp = uplink.tone === "ok";
  const tunnel: HopState =
    vpnState === "connected" || vpnState === "connecting"
      ? {
          label: t("Tunnel"),
          value: vpnStatus.profile || "OpenConnect",
          detail: vpnState === "connecting" ? t("Connecting") : "OpenConnect",
          tone: vpnState === "connected" ? "ok" : "warn",
          page: "openconnect",
        }
      : proxyRunning
        ? {
            label: t("Tunnel"),
            value: proxyNode?.name || "v2rayA",
            detail: "v2rayA",
            tone: "ok",
            page: "v2raya",
          }
        : {
            label: t("Tunnel"),
            value: t("Direct"),
            tone: "off",
            page: "overview",
          };
  const tunnelActive = tunnel.tone !== "off";
  const clientsUp = usbUp || hotspotUp;
  const wires: Wire[] = [
    clientsUp && traffic ? "flow" : "idle",
    !uplinkUp ? "down" : traffic ? "flow" : "idle",
    tunnelActive ? (!uplinkUp ? "down" : traffic ? "flow" : "idle") : "idle",
  ];
  const usbIp = usb?.addr_info?.find(
    (addr: any) => addr.family === "inet",
  )?.local;
  const tiles: {
    title: string;
    value: string;
    detail: string;
    meter?: number;
    icon: LucideIcon;
    hue: string;
  }[] = [
    {
      title: "CPU",
      value: `${sample.cpu.toFixed(1)}%`,
      detail: t("Quad-core Snapdragon 410"),
      icon: Cpu,
      hue: "blue",
      meter: sample.cpu,
    },
    {
      title: t("Memory"),
      value: `${memUsed.toFixed(0)}%`,
      detail: `${bytes(system.memory.MemTotal - system.memory.MemAvailable)} / ${bytes(system.memory.MemTotal)}`,
      meter: memUsed,
      icon: MemoryStick,
      hue: "violet",
    },
    {
      title: t("Storage"),
      value: `${diskUsed.toFixed(0)}%`,
      detail: t("{size} available", { size: bytes(disk.available) }),
      meter: diskUsed,
      icon: HardDrive,
      hue: "teal",
    },
    {
      title: t("Temperature"),
      value: sample.temperature
        ? `${sample.temperature.toFixed(0)}°C`
        : t("Not reported"),
      detail: "SoC",
      icon: Thermometer,
      hue: "orange",
      // Shown on a 0 to 100 °C scale, so the 80 and 90 thresholds read as °C.
      meter: sample.temperature || undefined,
    },
  ];
  return (
    <>
      <PageIntro
        title={t("Overview")}
        description={t("Device status and live resource usage.")}
      >
        <Refresh
          onClick={() => {
            reload();
            network.reload();
            modem.reload();
            proxy.reload();
            vpn.reload();
          }}
        />
      </PageIntro>
      <ErrorBox error={error} />
      <ErrorBox error={network.error} />
      <ErrorBox error={modem.error} />
      <section className="device-bar">
        <span>{system.model || t("OpenStick Linux device")}</span>
        <span className="mono">
          {t("Kernel {version}", {
            version: system.kernel?.split("-")[0] || "",
          })}
        </span>
        <span>
          {t("Uptime")} <b className="mono">{duration(system.uptime)}</b>
        </span>
        <span className="mono">v{system.version}</span>
      </section>
      <section className="card path-card" aria-label={t("Link path")}>
        <div className="card-body">
          <div className="path">
            <div className="hop hop-group" style={hue("teal")}>
              <span className="hop-label">
                <span className="chip small">
                  <Laptop size={14} />
                </span>
                {t("Clients")}
              </span>
              <button className="hop-row" onClick={() => navigate("network")}>
                <Led tone={usbUp ? "ok" : "off"} />
                <span>USB</span>
                <small className="mono">
                  {usbUp ? usbIp || "usb0" : t("down")}
                </small>
              </button>
              <button className="hop-row" onClick={() => navigate("wifi")}>
                <Led tone={hotspotUp ? "ok" : "off"} />
                <span>{t("Hotspot")}</span>
                <small className="mono">
                  {hotspotUp
                    ? hotspotClients === undefined
                      ? "wlan0"
                      : t(
                          hotspotClients === 1
                            ? "{count} client"
                            : "{count} clients",
                          { count: hotspotClients },
                        )
                    : t("off")}
                </small>
              </button>
            </div>
            <span className={`wire ${wires[0]}`} />
            <HopButton
              navigate={navigate}
              hop={{
                label: "openstick",
                value: system.hostname,
                detail: t("Up {uptime}", { uptime: duration(system.uptime) }),
                tone: stickUp ? "ok" : "off",
                page: "system",
                icon: Usb,
                hue: "blue",
              }}
            />
            <span className={`wire ${wires[1]}`} />
            <HopButton
              navigate={navigate}
              hop={{
                ...uplink,
                icon: wifiUplink ? Wifi : RadioTower,
                hue: "green",
              }}
            />
            <span className={`wire ${wires[2]}`} />
            <HopButton
              navigate={navigate}
              hop={{ ...tunnel, icon: Waypoints, hue: "violet" }}
            />
          </div>
        </div>
      </section>
      <div className="metrics-grid">
        {tiles.map((tile) => (
          <div className="metric-card" key={tile.title} style={hue(tile.hue)}>
            <div className="metric-label">
              {tile.title}
              <span className="chip">
                <tile.icon size={16} />
              </span>
            </div>
            <strong>{tile.value}</strong>
            <p>{tile.detail}</p>
            {tile.meter !== undefined && (
              <div
                className={`meter ${tile.meter > 90 ? "danger" : tile.meter > 80 ? "warn" : ""}`}
                role="meter"
                aria-label={t("{title} used", { title: tile.title })}
                aria-valuenow={Math.round(tile.meter)}
                aria-valuemin={0}
                aria-valuemax={100}
              >
                <div style={{ width: `${Math.min(tile.meter, 100)}%` }} />
              </div>
            )}
          </div>
        ))}
      </div>
      <Card title={t("Throughput")} subtitle={t("Uplink, last 10 minutes")}>
        <div className="legend">
          <span>
            <i className="swatch down" /> {t("Download")}{" "}
            <strong className="mono">{bytes(sample.rx)}/s</strong>
          </span>
          <span>
            <i className="swatch up" /> {t("Upload")}{" "}
            <strong className="mono">{bytes(sample.tx)}/s</strong>
          </span>
        </div>
        <ThroughputChart samples={history} now={sample.time} />
      </Card>
    </>
  );
}
