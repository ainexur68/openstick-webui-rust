import { useState } from "react";
import { Battery, Monitor, Moon, Sun } from "lucide-react";
import { useData } from "../api";
import { useI18n } from "../i18n";
import {
  Badge,
  Card,
  ErrorBox,
  Form,
  Input,
  KV,
  Notice,
  PageIntro,
  Refresh,
  Select,
  useActions,
} from "../components";

interface DeviceConfig {
  screen_sleep_seconds: number;
  double_click_ms: number;
  single_click: string;
  double_click: string;
}
interface Hardware {
  battery: {
    available: boolean;
    voltage_v: number | null;
    health: string;
    reported_status: string;
    uncalibrated_capacity_percent: number | null;
    design_capacity_mah: number | null;
    design_energy_wh: number | null;
    design_max_voltage_v: number | null;
  };
  device: {
    available: boolean;
    error: string;
    state: {
      config: DeviceConfig;
      awake: boolean;
      page: string;
      sleep_in_seconds: number | null;
      button_available: boolean;
      button_error: string;
      input_device: string;
      last_gesture: string;
      clicks: { single_click: number; double_click: number };
      macro_running: boolean;
      last_macro_error: string;
    } | null;
  };
}
const macros: [string, string][] = [
  ["display.toggle", "Wake / sleep screen"],
  ["display.wake", "Wake screen"],
  ["display.sleep", "Sleep screen"],
  ["display.next_page", "Next status page"],
  ["display.previous_page", "Previous status page"],
  ["none", "Do nothing"],
  ["hook", "Custom root-owned script"],
];

export default function BatteryDisplay() {
  const { t } = useI18n();
  const { data, error, reload } = useData<Hardware>("hardware", 3000);
  const [draft, setDraft] = useState<DeviceConfig | null>(null);
  const { act } = useActions();
  const battery = data?.battery;
  const device = data?.device;
  const state = device?.state;
  const config = draft ?? state?.config;
  const update = (values: Partial<DeviceConfig>) => {
    if (config) setDraft({ ...config, ...values });
  };
  const screenAction = (operation: string) =>
    act(
      "hardware.screen",
      { operation },
      t("Change the LCD screen state? Linux and Wi-Fi keep running."),
    );
  const macroOptions: [string, string][] = macros.map(([v, l]) => [v, t(l)]);
  return (
    <>
      <PageIntro
        title={t("Battery & display")}
        description={t(
          "Battery readings, screen sleep and side-button macros.",
        )}
      >
        <Refresh onClick={reload} />
      </PageIntro>
      <ErrorBox error={error} />
      <div className="grid equal">
        <div className="stack">
          <Card
            title={t("Battery")}
            subtitle={t("MF800H, Li-ion, 3.8 V nominal")}
            actions={<Battery size={20} />}
          >
            {!battery?.available ? (
              <Notice>
                {t("Battery telemetry is unavailable on this device.")}
              </Notice>
            ) : (
              <>
                <div className="hardware-voltage">
                  {battery.voltage_v?.toFixed(2) ?? "—"}
                  <small> V</small>
                </div>
                <KV
                  rows={[
                    [t("Battery health"), battery.health || t("Unknown")],
                    [
                      t("Design capacity"),
                      battery.design_capacity_mah == null
                        ? "—"
                        : `${battery.design_capacity_mah} mAh`,
                    ],
                    [
                      t("Design energy"),
                      battery.design_energy_wh == null
                        ? "—"
                        : `${battery.design_energy_wh.toFixed(2)} Wh`,
                    ],
                    [
                      t("Cell maximum (label)"),
                      battery.design_max_voltage_v == null
                        ? "—"
                        : `${battery.design_max_voltage_v.toFixed(2)} V`,
                    ],
                    [
                      t("Kernel-reported status"),
                      battery.reported_status || t("Unknown"),
                    ],
                    [
                      t("Uncalibrated estimate"),
                      battery.uncalibrated_capacity_percent == null
                        ? t("Unavailable")
                        : t("{pct}% (not validated)", {
                            pct: battery.uncalibrated_capacity_percent,
                          }),
                    ],
                  ]}
                />
                <Notice>
                  {t("Charging is not managed by OpenStick.")}
                  <ul className="help-list">
                    <li>{t("Voltage is the reliable reading.")}</li>
                    <li>{t("The percentage estimate is uncalibrated.")}</li>
                    <li>
                      {t("Kernel status does not prove charge direction.")}
                    </li>
                    <li>
                      {t(
                        "No charger registers are written and no charge limit is set.",
                      )}
                    </li>
                  </ul>
                </Notice>
              </>
            )}
          </Card>
          <Card
            title={t("Display")}
            subtitle={t("128 × 128 GC9107")}
            actions={<Monitor size={20} />}
          >
            <ErrorBox error={device?.error} />
            {state && (
              <KV
                rows={[
                  [
                    t("Screen"),
                    <Badge tone={state.awake ? "green" : "neutral"}>
                      {state.awake ? t("Awake") : t("Sleeping")}
                    </Badge>,
                  ],
                  [t("Status page"), state.page],
                  [
                    t("Sleep countdown"),
                    state.sleep_in_seconds == null
                      ? t("Off / already asleep")
                      : t("{sec} seconds", { sec: state.sleep_in_seconds }),
                  ],
                  [t("Daemon"), "openstick-device.service"],
                ]}
              />
            )}
            <div className="inline-actions">
              <button
                disabled={!device?.available}
                onClick={() => screenAction("wake")}
              >
                <Sun size={15} />
                {t("Wake")}
              </button>
              <button
                disabled={!device?.available}
                onClick={() => screenAction("sleep")}
              >
                <Moon size={15} />
                {t("Sleep")}
              </button>
              <button
                disabled={!device?.available}
                onClick={() => screenAction("next_page")}
              >
                {t("Next page")}
              </button>
            </div>
            <ul className="help-list muted">
              <li>
                {t(
                  "Sleep turns off the LCD and backlight. Linux keeps running.",
                )}
              </li>
              <li>{t("Opening this page does not wake the screen.")}</li>
              <li>
                {t(
                  "Pages: overview, ISP, transfers, clients, Wi-Fi QR, network, battery.",
                )}
              </li>
            </ul>
          </Card>
        </div>
        <div className="stack">
          <Card
            title={t("Screen sleep & button macros")}
            subtitle={t("Saved on the device")}
          >
            {config && (
              <Form
                submit={t("Save hardware settings")}
                onSubmit={() =>
                  act(
                    "hardware.configure",
                    {
                      screen_sleep_seconds: String(config.screen_sleep_seconds),
                      double_click_ms: String(config.double_click_ms),
                      single_click: config.single_click,
                      double_click: config.double_click,
                    },
                    t("Save the screen timeout and button macros?"),
                  )
                }
              >
                <Input
                  label={t("Screen timeout (seconds, 0 = never)")}
                  type="number"
                  min={0}
                  max={86400}
                  required
                  value={config.screen_sleep_seconds}
                  onChange={(e) =>
                    update({ screen_sleep_seconds: Number(e.target.value) })
                  }
                />
                <Select
                  label={t("Single-click macro")}
                  options={macroOptions}
                  value={config.single_click}
                  onChange={(e) => update({ single_click: e.target.value })}
                />
                <Select
                  label={t("Double-click macro")}
                  options={macroOptions}
                  value={config.double_click}
                  onChange={(e) => update({ double_click: e.target.value })}
                />
                <Input
                  label={t("Double-click window (milliseconds)")}
                  type="number"
                  min={200}
                  max={800}
                  required
                  value={config.double_click_ms}
                  onChange={(e) =>
                    update({ double_click_ms: Number(e.target.value) })
                  }
                />
              </Form>
            )}
            <p className="muted">{t("Button gestures:")}</p>
            <ul className="help-list muted">
              <li>{t("A single click waits for the double-click window.")}</li>
              <li>
                {t("A double click does not also run the single-click macro.")}
              </li>
              <li>{t("Long holds do not run macros.")}</li>
              <li>
                {t(
                  "Hold about 1.2 seconds, then release to open the power-off prompt.",
                )}
              </li>
              <li>
                {t(
                  "In the prompt, double-click to confirm or single-click to cancel. It cancels after 10 seconds.",
                )}
              </li>
              <li>{t("The hardware forced long-hold action is unchanged.")}</li>
            </ul>
            <Notice>
              {t("Custom macros run as root.")}
              <ul className="help-list">
                <li>
                  {t("Create {a} and {b}.", {
                    a: "/etc/openstick-device/macros/single-click",
                    b: "/etc/openstick-device/macros/double-click",
                  })}
                </li>
                <li>
                  {t(
                    "Create them over SSH or the file editor, owned by root, mode 0700.",
                  )}
                </li>
                <li>
                  {t(
                    "Each runs alone, without shell interpolation, with a 10 second limit.",
                  )}
                </li>
              </ul>
            </Notice>
          </Card>
          <Card title={t("Side-button diagnostics")}>
            <ErrorBox error={state?.button_error || state?.last_macro_error} />
            <KV
              rows={[
                [
                  t("Power key"),
                  state?.button_available
                    ? state.input_device
                    : t("Unavailable"),
                ],
                [
                  t("Last gesture"),
                  state?.last_gesture.replaceAll("_", " ") || t("None yet"),
                ],
                [t("Single-clicks"), state?.clicks.single_click ?? "—"],
                [t("Double-clicks"), state?.clicks.double_click ?? "—"],
                [
                  t("Custom macro"),
                  state?.macro_running ? t("Running") : t("Idle"),
                ],
              ]}
            />
            <p className="muted">
              {t("Counters reset when the device daemon restarts.")}
            </p>
          </Card>
        </div>
      </div>
    </>
  );
}
