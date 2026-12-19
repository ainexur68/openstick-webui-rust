import {
  lazy,
  Suspense,
  useEffect,
  useState,
  type ComponentType,
  type CSSProperties,
} from "react";
import {
  Activity,
  ArrowRight,
  BatteryCharging,
  EthernetPort,
  FileCode2,
  Gauge,
  Globe2,
  LayoutDashboard,
  LoaderCircle,
  LogOut,
  Menu,
  Monitor,
  Moon,
  Network as NetworkIcon,
  Package,
  Radio,
  ScrollText,
  ServerCog,
  Settings2,
  Sun,
  Shield,
  TerminalSquare,
  Usb,
  Users as UsersIcon,
  Waypoints,
  Wifi,
  X,
} from "lucide-react";
import { saveTheme, storedTheme, type ThemeChoice } from "./theme";
import { formatTime, type Lang, useI18n } from "./i18n";
import { api, setCSRF, useData, type Job } from "./api";
import {
  JobProvider,
  OperationScope,
  jobStatus,
  jobTitle,
  useJobs,
} from "./jobs";
import {
  ActionProvider,
  Badge,
  Code,
  Empty,
  ErrorBox,
  Field,
  Input,
  Led,
  type LedTone,
  Loading,
  Modal,
  useActions,
} from "./components";
import Overview from "./pages/Overview";
import Cellular from "./pages/Cellular";
import WifiPage from "./pages/Wifi";
import Network from "./pages/Network";
import Wireguard from "./pages/Wireguard";
import Openconnect from "./pages/Openconnect";
import Firewall from "./pages/Firewall";
import Services from "./pages/Services";
import Logs from "./pages/Logs";
import Files from "./pages/Files";
import Packages from "./pages/Packages";
const Terminal = lazy(() => import("./pages/Terminal"));
import System from "./pages/System";
import Speedtest from "./pages/Speedtest";
import Users from "./pages/Users";
import BatteryDisplay from "./pages/BatteryDisplay";
import V2rayaPage from "./pages/V2raya";

// Old links used #proxy for the v2rayA page.
function currentPage() {
  const id = location.hash.slice(1) || "overview";
  if (id !== "proxy") return id;
  history.replaceState(null, "", "#v2raya");
  return "v2raya";
}

const navigation = [
  {
    group: "Workspace",
    items: [
      { id: "overview", label: "Overview", icon: LayoutDashboard, hue: "blue" },
    ],
  },
  {
    group: "Connectivity",
    items: [
      { id: "cellular", label: "Cellular & SIM", icon: Radio, hue: "green" },
      { id: "wifi", label: "Wi-Fi", icon: Wifi, hue: "teal" },
      { id: "network", label: "Network", icon: EthernetPort, hue: "blue" },
      { id: "speedtest", label: "Speed test", icon: Gauge, hue: "amber" },
      { id: "wireguard", label: "WireGuard", icon: Globe2, hue: "red" },
      {
        id: "openconnect",
        label: "OpenConnect",
        icon: NetworkIcon,
        hue: "violet",
      },
      { id: "v2raya", label: "v2rayA", icon: Waypoints, hue: "pink" },
      { id: "firewall", label: "Firewall", icon: Shield, hue: "orange" },
    ],
  },
  {
    group: "Device",
    items: [
      {
        id: "hardware",
        label: "Battery & display",
        icon: BatteryCharging,
        hue: "green",
      },
      { id: "services", label: "Services", icon: ServerCog, hue: "blue" },
      { id: "logs", label: "Logs", icon: ScrollText, hue: "amber" },
      { id: "files", label: "Files & config", icon: FileCode2, hue: "teal" },
      { id: "packages", label: "Packages", icon: Package, hue: "orange" },
      { id: "users", label: "User manager", icon: UsersIcon, hue: "violet" },
      {
        id: "terminal",
        label: "Web terminal",
        icon: TerminalSquare,
        hue: "pink",
      },
      { id: "system", label: "System", icon: Settings2, hue: "blue" },
    ],
  },
];
const pages: Record<string, ComponentType> = {
  hardware: BatteryDisplay,
  cellular: Cellular,
  wifi: WifiPage,
  network: Network,
  speedtest: Speedtest,
  wireguard: Wireguard,
  openconnect: Openconnect,
  v2raya: V2rayaPage,
  firewall: Firewall,
  services: Services,
  logs: Logs,
  files: Files,
  packages: Packages,
  system: System,
  users: Users,
};

function Login({ onLogin }: { onLogin: (username: string) => void }) {
  const { t } = useI18n();
  const [username, setUsername] = useState(""),
    [password, setPassword] = useState(""),
    [error, setError] = useState(""),
    [busy, setBusy] = useState(false);
  return (
    <div className="login-page">
      <div className="login-decoration" />
      <form
        className="login-card"
        onSubmit={async (event) => {
          event.preventDefault();
          setBusy(true);
          setError("");
          try {
            const result = await api("login", { username, password });
            setCSRF(result.csrf);
            onLogin(result.username);
          } catch (error) {
            setError((error as Error).message);
          } finally {
            setBusy(false);
          }
        }}
      >
        <div className="login-header">
          <Brand />
          <LangSwitch />
        </div>
        <h1>{t("Sign in")}</h1>
        <p className="muted">{t("Use your Debian username and password.")}</p>
        <ErrorBox error={error} />
        <Input
          label={t("Username")}
          autoComplete="username"
          value={username}
          onChange={(event) => setUsername(event.target.value)}
          required
        />
        <Input
          label={t("Password")}
          type="password"
          autoComplete="current-password"
          value={password}
          onChange={(event) => setPassword(event.target.value)}
          required
        />
        <button className="primary login-submit" disabled={busy}>
          {busy ? (
            <LoaderCircle size={17} className="spin" />
          ) : (
            <>
              {t("Sign in")}
              <ArrowRight size={17} />
            </>
          )}
        </button>
      </form>
    </div>
  );
}

const langOptions: { value: Lang; label: string; name: string }[] = [
  { value: "en", label: "EN", name: "English" },
  { value: "zh-CN", label: "简中", name: "简体中文" },
];

function LangSwitch() {
  const { lang, setLang, t } = useI18n();
  return (
    <div className="lang-switch" role="group" aria-label={t("Language")}>
      {langOptions.map(({ value, label, name }) => (
        <button
          key={value}
          type="button"
          className={lang === value ? "active" : ""}
          aria-label={t("Switch language to {lang}", { lang: name })}
          aria-pressed={lang === value}
          title={name}
          onClick={() => setLang(value)}
        >
          {label}
        </button>
      ))}
    </div>
  );
}

const themeOptions = [
  { value: "system", label: "System", icon: Monitor },
  { value: "light", label: "Light", icon: Sun },
  { value: "dark", label: "Dark", icon: Moon },
] as const;

function ThemeSwitch() {
  const { t } = useI18n();
  const [choice, setChoice] = useState<ThemeChoice>(storedTheme);
  return (
    <div className="theme-switch" role="group" aria-label={t("Theme")}>
      {themeOptions.map(({ value, label, icon: Icon }) => (
        <button
          key={value}
          className={choice === value ? "active" : ""}
          aria-label={t(`${label} theme`)}
          aria-pressed={choice === value}
          title={t(`${label} theme`)}
          onClick={() => {
            setChoice(value);
            saveTheme(value);
          }}
        >
          <Icon size={14} />
        </button>
      ))}
    </div>
  );
}

function Brand({ host, tone }: { host?: string; tone?: LedTone }) {
  return (
    <div className="brand">
      <span className="brand-icon">
        <Usb size={18} />
      </span>
      <div>
        openstick
        {host && (
          <span>
            <Led tone={tone || "off"} />
            {host}
          </span>
        )}
      </div>
    </div>
  );
}

export default function App() {
  const [username, setUsername] = useState("user");
  const [authenticated, setAuthenticated] = useState<boolean | null>(null),
    [jobsOpen, setJobsOpen] = useState(false);
  useEffect(() => {
    api("session")
      .then((session) => {
        setCSRF(session.csrf);
        setUsername(session.username || "user");
        setAuthenticated(session.authenticated);
      })
      .catch(() => setAuthenticated(false));
    const expire = () => {
      setAuthenticated(false);
      setCSRF("");
    };
    window.addEventListener("session-expired", expire);
    return () => window.removeEventListener("session-expired", expire);
  }, []);
  if (authenticated === null)
    return (
      <div className="boot-loading">
        <Loading />
      </div>
    );
  if (!authenticated)
    return (
      <Login
        onLogin={(name) => {
          setUsername(name);
          setAuthenticated(true);
        }}
      />
    );
  return (
    <JobProvider>
      <ActionProvider onOpenJobs={() => setJobsOpen(true)}>
        <Console
          username={username}
          onLogout={() => setAuthenticated(false)}
          onJobs={() => setJobsOpen(true)}
        />
        {jobsOpen && <Jobs onClose={() => setJobsOpen(false)} />}
      </ActionProvider>
    </JobProvider>
  );
}

function Console({
  username,
  onLogout,
  onJobs,
}: {
  username: string;
  onLogout: () => void;
  onJobs: () => void;
}) {
  const { t } = useI18n();
  const [page, setPage] = useState(currentPage),
    [mobileOpen, setMobileOpen] = useState(false);
  const status = useData("status", 15000);
  const proxy = useData("v2raya", 30000);
  const vpn = useData("openconnect", 30000);
  const { notify } = useActions();
  const { jobs } = useJobs();
  const runningJobs = jobs.filter((job) => job.status === "running").length;
  function navigate(target: string) {
    setPage(target);
    location.hash = target;
    setMobileOpen(false);
    window.scrollTo(0, 0);
  }
  useEffect(() => {
    const handler = () => setPage(currentPage());
    window.addEventListener("hashchange", handler);
    return () => window.removeEventListener("hashchange", handler);
  }, []);
  const running: Record<string, boolean> = {
    v2raya: !!proxy.data?.status?.active,
    openconnect: vpn.data?.status?.state === "connected",
  };
  const title = t(
      navigation
        .flatMap((group) => group.items)
        .find((item) => item.id === page)?.label || "Overview",
    ),
    Page = pages[page];
  return (
    <div className="app-shell">
      {mobileOpen && (
        <div className="sidebar-scrim" onClick={() => setMobileOpen(false)} />
      )}
      <aside className={`sidebar ${mobileOpen ? "open" : ""}`}>
        <Brand
          host={status.data?.system?.hostname || "openstick"}
          tone={status.error ? "danger" : status.data ? "ok" : "off"}
        />
        <nav>
          {navigation.map((group) => (
            <div className="nav-group" key={group.group}>
              <div className="nav-label">{t(group.group)}</div>
              {group.items.map((item) => (
                <button
                  key={item.id}
                  className={page === item.id ? "active" : ""}
                  style={{ "--hue": `var(--hue-${item.hue})` } as CSSProperties}
                  onClick={() => navigate(item.id)}
                >
                  <item.icon size={17} />
                  <span>{t(item.label)}</span>
                  {running[item.id] && <Led tone="ok" />}
                  {item.id === "terminal" && (
                    <span className="nav-shortcut" aria-hidden="true">
                      &gt;_
                    </span>
                  )}
                </button>
              ))}
            </div>
          ))}
        </nav>
        <div className="sidebar-bottom">
          <button
            className="logout-button"
            onClick={async () => {
              try {
                await api("logout", {});
                onLogout();
              } catch (error) {
                notify((error as Error).message, true);
              }
            }}
          >
            <small>{username}</small>
            <span>{t("Sign out")}</span>
            <LogOut size={16} />
          </button>
        </div>
      </aside>
      <div className="main-shell">
        <header className="topbar">
          <div className="breadcrumb">
            <button
              className="icon-button mobile-menu"
              aria-label={t("Open navigation")}
              onClick={() => setMobileOpen(true)}
            >
              <Menu size={20} />
            </button>
            <span>{t("Device")}</span>
            <span className="slash">/</span>
            <strong>{title}</strong>
          </div>
          <div className="topbar-actions">
            {status.error && (
              <Badge tone="red">{t("Device unreachable")}</Badge>
            )}
            <button className="activity-button" onClick={onJobs}>
              {runningJobs ? (
                <LoaderCircle size={16} className="spin" />
              ) : (
                <Activity size={16} />
              )}
              <span>{t("Activity")}</span>
              {runningJobs > 0 && (
                <span className="activity-count">{runningJobs}</span>
              )}
            </button>
            <LangSwitch />
            <ThemeSwitch />
            <span className="avatar">{username[0]?.toUpperCase()}</span>
          </div>
        </header>
        <main>
          <OperationScope.Provider key={page} value={page}>
            <Suspense fallback={<Loading />}>
              {page === "terminal" ? (
                <Terminal username={username} />
              ) : Page ? (
                <Page />
              ) : (
                <Overview navigate={navigate} />
              )}
            </Suspense>
          </OperationScope.Provider>
        </main>
      </div>
    </div>
  );
}

function Jobs({ onClose }: { onClose: () => void }) {
  const { t } = useI18n();
  const [selected, setSelected] = useState("");
  const { data, error } = useData<Job[]>(
    `jobs?selected=${encodeURIComponent(selected)}`,
    1500,
  );
  const current = data?.find((job) => job.id === selected) || data?.[0];
  return (
    <Modal wide title={t("Activity")} onClose={onClose}>
      <ErrorBox error={error} />
      {data && !data.length ? (
        <Empty>
          {t(
            "Nothing has run yet. Saved settings and VPN connections appear here.",
          )}
        </Empty>
      ) : (
        <>
          <p className="muted">
            {t(
              "Actions keep running after you close this. The last 40 are kept until the service restarts.",
            )}
          </p>
          <div className="jobs-layout">
            <div className="jobs-list">
              {data?.map((job) => (
                <button
                  className={current?.id === job.id ? "selected" : ""}
                  key={job.id}
                  onClick={() => setSelected(job.id)}
                >
                  <span>{jobTitle(job.label)}</span>
                  <Badge
                    tone={
                      job.status === "success"
                        ? "green"
                        : job.status === "running"
                          ? "amber"
                          : "red"
                    }
                  >
                    {jobStatus(job)}
                  </Badge>
                  <small>{formatTime(job.started)}</small>
                </button>
              ))}
            </div>
            <Code>{current?.output || t("No output yet.")}</Code>
          </div>
        </>
      )}
    </Modal>
  );
}
