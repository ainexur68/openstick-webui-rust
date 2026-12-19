import { test, expect, type Page } from "@playwright/test";

async function mockConsole(page: Page, authenticated = true) {
  await page.route("**/api/**", async (route) => {
    const path = new URL(route.request().url()).pathname.slice(5);
    let json: unknown = {};
    switch (path) {
      case "session":
        json = authenticated
          ? { authenticated: true, csrf: "test-csrf", username: "k" }
          : { authenticated: false, csrf: "test-csrf", username: "" };
        break;
      case "status":
        json = {
          system: {
            hostname: "openstick",
            model: "Handsome Openstick",
            kernel: "5.15.0-handsomekernel+",
            uptime: 3720,
            version: "1.0.0",
            disk: {
              total: 3300000000,
              free: 2100000000,
              available: 2100000000,
            },
            memory: { MemTotal: 400000000, MemAvailable: 260000000 },
            sample: {
              time: Math.floor(Date.now() / 1000),
              cpu: 12.5,
              memory: 35,
              rx: 1024,
              tx: 512,
              temperature: 41,
            },
          },
          history: [],
        };
        break;
      case "network":
        json = {
          radio: "enabled",
          wifi: [["*", "Redmi_3A92", "85", "WPA2", "6", "2.4 GHz"]],
          profiles: [
            {
              name: "usb-lan",
              uuid: "11111111-2222-3333-4444-555555555555",
              type: "802-3-ethernet",
              device: "usb0",
              autoconnect: "yes",
            },
          ],
          interfaces: [
            {
              ifindex: 1,
              ifname: "wlan0",
              operstate: "UP",
              mtu: 1500,
              addr_info: [
                { family: "inet", local: "192.168.31.185", prefixlen: 24 },
              ],
              stats64: { rx: { bytes: 102400 }, tx: { bytes: 51200 } },
            },
          ],
          routes: [
            {
              dst: "default",
              gateway: "192.168.31.1",
              dev: "wlan0",
              metric: 600,
            },
          ],
          routes6: [],
          leases: [],
          neighbors: [],
          forwarding: "1",
          dns: "nameserver 192.168.31.1",
        };
        break;
      case "modem":
        json = {
          modems: [
            {
              path: "/org/freedesktop/ModemManager1/Modem/0",
              data: {
                modem: {
                  generic: {
                    state: "failed",
                    "state-failed-reason": "sim-missing",
                    "power-state": "on",
                    "supported-modes": ["allowed: 3g, 4g; preferred: 4g"],
                    "current-modes": "allowed: 3g, 4g; preferred: 4g",
                    "supported-bands": ["eutran-1", "eutran-3"],
                    "current-bands": ["eutran-1"],
                  },
                  "3gpp": {},
                },
              },
            },
          ],
        };
        break;
      case "ttl":
        json = { ttl: { enabled: true, ttl: 64, ipv6: true }, active: true };
        break;
      case "v2raya":
        json = {
          coreInstalled: true,
          status: { active: false, enabled: false },
          settings: { active: "", mode: "rules", ownTraffic: false, rules: [] },
          nodes: [],
          subs: [],
          openconnect: [],
          lan: ["usb0"],
          clock: { synchronized: true, device: Math.floor(Date.now() / 1000) },
          geodata: false,
          logs: "",
        };
        break;
      case "openconnect":
        json = {
          installed: true,
          status: { state: "inactive" },
          profiles: [],
          lanFound: ["usb0"],
          v2rayaActive: false,
          clock: { ntpSynced: true, deviceTime: Math.floor(Date.now() / 1000) },
          logs: [],
        };
        break;
      case "speedtest":
        json = { status: "idle", job: "", error: "", result: null };
        break;
      case "jobs":
        json = [];
        break;
      case "system":
        json = {
          hostname: "openstick",
          time: "Timezone=Asia/Shanghai",
          capabilities: { nft: true, wg: false },
          cron: "no crontab for root",
        };
        break;
      case "storage":
        json = {
          df: "/dev/mmcblk0p14 3.3G 1.1G 2.1G 33% /",
          disks: { blockdevices: [] },
        };
        break;
      case "processes":
        json = { output: "1 init", connections: "" };
        break;
      case "firewall":
        json = { managed: "", ruleset: "" };
        break;
      case "services":
        json = {
          units: [
            {
              name: "openstick-webui.service",
              active: "active",
              description: "OpenStick WebUI",
            },
          ],
          unitFiles: "openstick-webui.service enabled",
        };
        break;
    }
    await route.fulfill({ json });
  });
}

test("login page defaults to English, switches to Simplified Chinese and persists", async ({
  page,
}) => {
  await mockConsole(page, false);
  await page.goto("/");
  await expect(
    page.getByRole("heading", { name: "Sign in", exact: true }),
  ).toBeVisible();
  await expect(page.locator("html")).toHaveAttribute("lang", "en");

  await page
    .getByRole("button", { name: "Switch language to 简体中文", exact: true })
    .click();
  await expect(
    page.getByRole("heading", { name: "登录", exact: true }),
  ).toBeVisible();
  await expect(
    page.getByText("使用您的 Debian 用户名和密码登录。"),
  ).toBeVisible();
  await expect(page.locator("html")).toHaveAttribute("lang", "zh-CN");

  await page.reload();
  await expect(
    page.getByRole("heading", { name: "登录", exact: true }),
  ).toBeVisible();
});

test("auto-detects zh-CN browser locale and translates console pages cleanly", async ({
  browser,
}) => {
  const context = await browser.newContext({ locale: "zh-CN" });
  const page = await context.newPage();
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await mockConsole(page, true);

  await page.goto("/");
  await expect(page.locator("html")).toHaveAttribute("lang", "zh-CN");
  await expect(
    page.getByRole("heading", { name: "概览", exact: true }),
  ).toBeVisible();
  await expect(page.getByText("四核骁龙 410")).toBeVisible();
  await expect(page.getByText("最近 10 分钟无流量")).toBeVisible();

  await page.locator("nav").getByRole("button", { name: "蜂窝与 SIM" }).click();
  await page.getByRole("button", { name: "TTL", exact: true }).click();
  await expect(page.getByText("出站 TTL 重写")).toBeVisible();
  await expect(page.getByText("TTL 取值指南")).toBeVisible();

  // Live toggle to English preserves the active page and tab.
  await page
    .getByRole("button", { name: "切换语言为English", exact: true })
    .click();
  await expect(page.getByText("Outgoing TTL")).toBeVisible();
  await expect(page.getByText("Choosing a value")).toBeVisible();
  await expect(page.locator("html")).toHaveAttribute("lang", "en");

  // Switch back to Simplified Chinese and verify key pages + mobile layout.
  await page
    .getByRole("button", { name: "Switch language to 简体中文", exact: true })
    .click();
  for (const [hash, text] of [
    ["#wifi", "连接外部 Wi-Fi 网络或开启随身热点。"],
    ["#network", "连接配置、网络接口、路由表、DHCP 与 DNS。"],
    ["#speedtest", "直接从随身 WiFi 测试下载、上传速率与网络延迟。"],
    [
      "#v2raya",
      "通过分享链接或订阅使用 TPROXY 为下游 LAN 客户端提供透明代理。",
    ],
    ["#openconnect", "将设备整机或仅下游客户端连接到兼容 AnyConnect 的 VPN。"],
    ["#firewall", "编辑 OpenStick 的 nftables 防火墙规则。"],
    ["#services", "启停与配置 systemd 系统服务开机自启。"],
    ["#system", "设备常规设置、安全、备份存储与网络诊断。"],
  ] as const) {
    await page.goto(`/${hash}`);
    await expect(page.getByText(text)).toBeVisible();
  }

  await page.setViewportSize({ width: 390, height: 844 });
  for (const hash of [
    "#overview",
    "#cellular",
    "#wifi",
    "#speedtest",
    "#system",
  ]) {
    await page.goto(`/${hash}`);
    expect(
      await page.evaluate(
        () => document.documentElement.scrollWidth <= innerWidth,
      ),
    ).toBe(true);
  }

  expect(errors).toEqual([]);
  await context.close();
});
