const zhCN: Record<string, string> = {
  // Language & theme
  Language: "语言",
  "Switch language to {lang}": "切换语言为{lang}",
  Theme: "主题",
  Light: "浅色",
  Dark: "深色",
  "System theme": "跟随系统主题",
  "Light theme": "浅色主题",
  "Dark theme": "深色主题",

  // Auth & shell
  "Sign in": "登录",
  "Use your Debian username and password.":
    "使用您的 Debian 用户名和密码登录。",
  Username: "用户名",
  Password: "密码",
  "Sign out": "退出登录",
  "Open navigation": "打开导航",
  Device: "设备",
  "Device unreachable": "设备不可达",
  Activity: "活动记录",
  "Nothing has run yet. Saved settings and VPN connections appear here.":
    "暂无运行记录。保存的设置与 VPN 连接操作会显示在此处。",
  "Actions keep running after you close this. The last 40 are kept until the service restarts.":
    "关闭此窗口后操作仍会在后台继续运行。服务重启前会保留最近 40 条记录。",
  "No output yet.": "暂无输出。",

  // Navigation groups & items
  Workspace: "工作台",
  Overview: "概览",
  Connectivity: "网络连接",
  "Cellular & SIM": "蜂窝与 SIM",
  "Wi-Fi": "Wi-Fi",
  Network: "网络",
  "Speed test": "测速",
  WireGuard: "WireGuard",
  OpenConnect: "OpenConnect",
  v2rayA: "v2rayA",
  Firewall: "防火墙",
  "Device management": "设备管理",
  "Battery & display": "电池与屏幕",
  Services: "系统服务",
  Logs: "系统日志",
  "Files & config": "文件与配置",
  Packages: "软件包",
  "User manager": "用户管理",
  "Web terminal": "Web 终端",
  System: "系统设置",

  // Common components & actions
  "Configuration saved": "配置已保存",
  "Apply this change to the device?": "确定将此更改应用到设备吗？",
  "Dismiss notification": "关闭通知",
  "Confirm device change": "确认设备变更",
  Cancel: "取消",
  "Confirm change": "确认更改",
  "Reading device…": "正在读取设备…",
  Refresh: "刷新",
  "Not reported": "未上报",
  "Close dialog": "关闭弹窗",
  "Save changes": "保存更改",
  "No output.": "暂无输出。",
  "Request failed ({status})": "请求失败（{status}）",
  "Upload failed": "上传失败",

  // Jobs
  "This operation is already starting. Please wait.":
    "该操作正在启动中，请稍候。",
  "Wi-Fi scan": "Wi-Fi 扫描",
  "Wi-Fi connection": "Wi-Fi 连接",
  "Access point": "热点接入点",
  "Wi-Fi radio": "Wi-Fi 射频",
  "APT index refresh": "刷新 APT 索引",
  "System upgrade": "系统升级",
  "Package installation": "安装软件包",
  "Package removal": "卸载软件包",
  "Network diagnostic": "网络诊断",
  "In progress": "进行中",
  Completed: "已完成",
  Cancelled: "已取消",
  Failed: "失败",
  "Cannot update status: {error}. Operations may still be running.":
    "无法更新状态：{error}。操作可能仍在后台运行。",
  "Running. You can keep using this page.": "运行中，您可以继续使用此页面。",
  "Finished {time}": "完成于 {time}",
  "Hide output": "隐藏输出",
  "View output": "查看输出",
  "Dismiss operation": "关闭此操作记录",
  "Cannot read live output: {error}. It may still be running.":
    "无法读取实时输出：{error}。任务可能仍在运行。",
  "Waiting for the device. It may be queued behind another task.":
    "正在等待设备响应，可能正在排队等待其他任务。",
  "No output recorded.": "未记录输出。",
  "Cannot read live output: {error}. The test may still be running.":
    "无法读取实时输出：{error}。测速可能仍在运行。",

  // Action titles
  "profile.up": "启用连接配置",
  "profile.down": "断开连接配置",
  "profile.save": "保存连接配置",
  "profile.create": "新建连接配置",
  "profile.delete": "删除连接配置",
  "route.add": "添加临时路由",
  "route.delete": "删除临时路由",
  forwarding: "切换 IP 转发",
  "modem.enable": "启用调制解调器",
  "modem.disable": "停用调制解调器",
  "modem.reset": "重置调制解调器",
  "modem.connect": "创建数据承载",
  "modem.disconnect": "断开数据承载",
  "modem.modes": "切换网络制式",
  "modem.bands": "应用频段设置",
  "modem.scan": "搜索运营商网络",
  "modem.register": "选择运营商",
  "modem.ussd": "发送 USSD 指令",
  "modem.at": "执行 AT 指令",
  "modem.power": "设置射频电源",
  "sim.pin": "使用 PIN 解锁 SIM",
  "sim.enable-pin": "开启 PIN 锁",
  "sim.disable-pin": "关闭 PIN 锁",
  "sim.change-pin": "修改 PIN 码",
  "sim.puk": "使用 PUK 解锁 SIM",
  "sms.send": "发送短信",
  "sms.create": "创建并发送短信",
  "sms.delete": "删除短信",
  "ttl.save": "保存 TTL 设置",
  "wireguard.up": "启动 WireGuard 隧道",
  "wireguard.down": "停止 WireGuard 隧道",
  "wireguard.enable": "开启 WireGuard 自启",
  "wireguard.disable": "关闭 WireGuard 自启",
  "wireguard.save": "保存 WireGuard 配置",
  "wireguard.delete": "删除 WireGuard 隧道",
  "openconnect.up": "连接 OpenConnect",
  "openconnect.down": "断开 OpenConnect",
  "openconnect.enable": "开启 OpenConnect 自启",
  "openconnect.disable": "关闭 OpenConnect 自启",
  "openconnect.save": "保存 OpenConnect 配置",
  "openconnect.delete": "删除 OpenConnect 配置",
  "openconnect.setclock": "同步设备时钟",
  "v2raya.start": "启动 v2rayA",
  "v2raya.stop": "停止 v2rayA",
  "v2raya.restart": "重启 v2rayA",
  "v2raya.enable": "开启 v2rayA 自启",
  "v2raya.disable": "关闭 v2rayA 自启",
  "v2raya.settings": "保存路由规则",
  "v2raya.geodata": "下载 Geodata 数据",
  "v2raya.test": "测试节点延迟",
  "v2raya.node.select": "切换活动节点",
  "v2raya.node.native": "切换 TLS 实现",
  "v2raya.node.edit": "保存节点出站 JSON",
  "v2raya.node.delete": "删除代理节点",
  "v2raya.import": "导入分享链接",
  "v2raya.sub.add": "添加订阅",
  "v2raya.sub.refresh": "刷新订阅",
  "v2raya.sub.delete": "删除订阅及节点",
  "v2raya.setclock": "同步设备时钟",
  "firewall.save": "应用防火墙规则",
  "firewall.rollback": "恢复上次防火墙备份",
  "firewall.reset": "重置托管防火墙",
  "hardware.screen": "切换屏幕状态",
  "hardware.configure": "保存硬件设置",
  service: "管理系统服务",
  "file.delete": "删除文件或目录",
  "file.rename": "重命名项目",
  "file.mkdir": "新建文件夹",
  "user.create": "创建 Debian 账户",
  "user.password": "修改账户密码",
  "user.lock": "锁定账户密码",
  "user.unlock": "解锁账户密码",
  "user.sudo": "修改 sudo 权限",
  "user.delete": "删除 Debian 账户",
  "system.hostname": "修改主机名",
  "system.timezone": "设置时区",
  "system.ntp": "切换 NTP 同步",
  "system.reboot": "重启设备",
  "system.poweroff": "关闭设备",
  "system.linux-password": "修改 Linux 密码",
  "system.cron": "更新 Root 定时任务",
  "process.signal": "向进程发送信号",

  // Labels (labels.ts)
  Ethernet: "以太网",
  "Mobile broadband": "移动宽带",
  Bridge: "网桥",
  Loopback: "回环",
  Tunnel: "隧道",
  Up: "已启用",
  Down: "已断开",
  "No carrier": "无载波",
  Idle: "空闲",
  Active: "活跃",
  Checking: "检测中",
  Unreachable: "不可达",
  Resolving: "解析中",
  Static: "静态",
  Active_sim: "已激活",
  Running: "运行中",
  Stopped: "已停止",
  Starting: "启动中",
  Stopping: "停止中",
  Reloading: "重载中",
  "Starts at boot": "开机自启",
  Manual: "手动",
  "Started by others": "由其他服务拉起",
  Blocked: "已屏蔽",
  Generated: "自动生成",
  "Starts at boot (this boot only)": "开机自启（仅本次）",
  Alias: "别名",
  "Nothing, SIM is unlocked": "无需解锁，SIM 已就绪",
  "SIM PUK (PIN blocked)": "SIM PUK（PIN 已锁死）",
  "Nothing for data (PIN2 guards fixed dialing only)":
    "数据业务无需解锁（PIN2 仅用于固定拨号）",
  "PUK2 (fixed dialing only)": "PUK2（仅限固定拨号）",
  "Phone-to-SIM PIN": "机卡绑定 PIN",
  "Network lock PIN": "网络锁 PIN",
  "Fixed dialing": "固定拨号",
  "Phone-to-SIM": "机卡绑定",
  "Network lock": "网络锁",
  "{count} attempts left": "剩余 {count} 次尝试",
  "IPv4 and IPv6": "IPv4 和 IPv6",

  // Overview
  "Device status and live resource usage.": "设备状态与实时资源占用。",
  "OpenStick Linux device": "OpenStick Linux 设备",
  "Kernel {version}": "内核 {version}",
  Uptime: "运行时间",
  "Link path": "链路拓扑",
  Clients: "客户端",
  down: "未连接",
  Hotspot: "热点",
  "{count} client": "{count} 个客户端",
  "{count} clients": "{count} 个客户端",
  off: "关闭",
  "Up {uptime}": "已运行 {uptime}",
  Uplink: "上行链路",
  "Wi-Fi client": "Wi-Fi 客户端",
  "Wi-Fi client, {pct}%": "Wi-Fi 客户端，{pct}%",
  Cellular: "蜂窝网络",
  "No SIM": "无 SIM 卡",
  "No default route": "无默认路由",
  Tunnel_hop: "隧道",
  Connecting: "连接中",
  Direct: "直连",
  "Quad-core Snapdragon 410": "四核骁龙 410",
  Memory: "内存",
  Storage: "存储",
  "{size} available": "可用 {size}",
  Temperature: "温度",
  "{title} used": "{title}使用率",
  Throughput: "吞吐量",
  "Uplink, last 10 minutes": "上行链路，最近 10 分钟",
  Download: "下载",
  Upload: "上传",
  "Download and upload throughput, last 10 minutes":
    "最近 10 分钟下载与上传吞吐量",
  "-{minutes}m": "-{minutes}分",
  now: "现在",
  "No traffic in the last 10 minutes": "最近 10 分钟无流量",

  // Cellular
  "Modem status, APN, SIM security and SMS.":
    "调制解调器状态、APN、SIM 安全与短信。",
  "No modem found. Check Services, ModemManager and the logs.":
    "未检测到调制解调器。请检查系统服务、ModemManager 与系统日志。",
  "No SIM detected. Radio and SMS may fail until a SIM is installed and the modem is reinitialized.":
    "未检测到 SIM 卡。插入 SIM 卡并重新初始化调制解调器前，射频与短信功能可能不可用。",
  Status: "状态",
  "APN & connection": "APN 与连接",
  "SIM security": "SIM 安全",
  SMS: "短信",
  "Radio & advanced": "射频与高级",
  TTL: "TTL",
  "Persistent mobile profiles": "持久化移动网络配置",
  "Recommended. NetworkManager handles routing.":
    "推荐使用，由 NetworkManager 管理路由。",
  "Not connected": "未连接",
  "APN settings": "APN 设置",
  Disconnect: "断开连接",
  Connect: "连接",
  "Change the mobile data connection? Carrier charges may apply.":
    "确定变更移动数据连接吗？可能会产生运营商流量费用。",
  "No mobile profile. Create a GSM connection in Network, Connections.":
    "暂无移动网络配置。请在「网络 → 连接配置」中新建移动宽带（GSM）连接。",
  "Using a manual APN?": "需要手动指定 APN？",
  "Set gsm.auto-config to no on the profile.":
    "请在配置文件中关闭「自动选择 APN」（gsm.auto-config = no）。",
  "APN settings cover APN, login, SIM PIN, roaming, IP family, DNS and route priority.":
    "APN 设置涵盖 APN 名称、认证账号、SIM PIN、漫游限制、IP 协议栈、DNS 及路由优先级。",
  "Low-level modem connection": "底层调制解调器连接",
  "Diagnostic only": "仅用于诊断",
  "Create modem data bearer": "创建数据承载",
  "Create a modem bearer? It gives no internet access on its own. Use a profile for that.":
    "创建调制解调器数据承载？它本身不会配置系统路由与上网能力，正常上网请使用连接配置。",
  "IP family": "IP 协议族",
  "Disconnect all modem bearers": "断开所有数据承载",
  "PIN & PUK management": "PIN 与 PUK 管理",
  "Wrong PIN or PUK attempts can permanently lock the SIM.":
    "连续输入错误的 PIN 或 PUK 可能导致 SIM 卡永久锁死。",
  "Check the remaining retries under Lock status.":
    "请在「锁定状态」中查看剩余尝试次数。",
  "Never guess the PUK. Ask your carrier.":
    "切勿猜测 PUK 码，请联系运营商获取。",
  "Apply SIM operation": "执行 SIM 操作",
  "Apply this SIM operation? Wrong attempts use up retries and can lock the SIM.":
    "确定执行此 SIM 操作？错误输入会消耗尝试次数并可能锁卡。",
  Operation: "操作类型",
  "Unlock SIM with PIN": "使用 PIN 解锁 SIM",
  "Enable PIN lock": "开启 PIN 锁",
  "Disable PIN lock": "关闭 PIN 锁",
  "Change PIN": "修改 PIN 码",
  "Unblock with PUK": "使用 PUK 解锁",
  "New PIN": "新 PIN 码",
  "Current PIN": "当前 PIN 码",
  "Lock status": "锁定状态",
  "SIM ID": "SIM ID",
  "Not detected": "未检测到",
  "Unlock needed": "所需解锁",
  "Active locks": "已启用锁",
  None: "无",

  // Cellular -> radio.ts & StatusTab
  "{n} only": "仅 {n}",
  "{list}, prefer {pref}": "{list}，优先 {pref}",
  "{a} and {b}": "{a} 与 {b}",
  "Never leaves {tech}. No service where it is unavailable.":
    "锁定在 {tech}，无该网络覆盖时将无服务。",
  "Stays on LTE when it can and falls back to 3G.":
    "优先驻留 LTE，信号不可用时回落到 3G。",
  "Prefers 3G even where LTE is available.": "即使有 LTE 覆盖也优先使用 3G。",
  "The modem picks the technology.": "由调制解调器自动选择网络制式。",
  "Signal power": "信号强度",
  "Signal quality": "信号质量",
  "Signal to noise": "信噪比",
  "Received power": "接收功率",
  Poor: "较差",
  Fair: "一般",
  Good: "良好",
  Excellent: "极佳",
  Hide: "隐藏",
  Show: "显示",
  "Home network": "本地网络",
  Roaming: "漫游",
  Searching: "搜索中",
  Registering: "注册中",
  "Denied by network": "被网络拒绝",
  "Not registered": "未注册",
  Signal: "信号",
  "{tech}, updates every {rate} s": "{tech}，每 {rate} 秒更新",
  "Extended metrics": "扩展指标",
  "ModemManager reports {pct}% quality. The grade above uses RSRP, RSRQ and SNR, which decide real throughput.":
    "ModemManager 上报信号质量为 {pct}%。上方评级基于决定实际吞吐量的 RSRP、RSRQ 与 SNR 计算。",
  "The modem has not reported signal values yet.":
    "调制解调器尚未上报信号数据。",
  "Starting signal polling. Values appear within 10 seconds.":
    "正在启动信号轮询，数值将在 10 秒内显示。",
  Connection: "连接状态",
  "Mobile network": "移动网络",
  Registration: "注册状态",
  Technology: "接入技术",
  "Network mode": "网络模式",
  Data: "数据附着",
  Attached: "已附着",
  Detached: "未附着",
  "IP address": "IP 地址",
  "Carrier DNS": "运营商 DNS",
  "Attach APN": "附着 APN",
  "Set by the network for LTE registration. Data uses the APN above.":
    "由网络下发用于 LTE 注册的初始承载，实际数据业务使用上方的 APN。",
  "{apn} (network)": "{apn}（网络下发）",
  SIM: "SIM 卡",
  "Issued by {code}": "归属运营商代码 {code}",
  Inactive: "未激活",
  "Phone number": "本机号码",
  "Issuer code": "运营商代码",
  "PIN attempts left": "PIN 剩余次数",
  "{pin} PIN, {puk} PUK": "PIN {pin} 次，PUK {puk} 次",
  Type: "类型",
  "No SIM detected. Insert one to use mobile data.":
    "未检测到 SIM 卡，请插卡后使用移动数据。",
  Modem: "调制解调器",
  "Qualcomm MSM8916 integrated modem": "高通 MSM8916 集成调制解调器",
  Firmware: "固件版本",
  Power: "射频电源",
  "Bands available": "支持频段数",
  Enable: "启用",
  Disable: "停用",
  "Disable the modem? Mobile data stops.":
    "确定停用调制解调器吗？移动数据将中断。",
  Reset: "重置",
  "Reset the modem? The mobile connection drops for about a minute.":
    "确定重置调制解调器吗？移动网络连接将中断约一分钟。",

  // Cellular -> RadioTab
  "{title} bands": "{title} 频段",
  ", will be enabled": "，将被启用",
  ", will be disabled": "，将被禁用",
  "Which technologies the modem may use": "调制解调器允许使用的网络制式",
  Current: "当前",
  'Switch to "{mode}"? Mobile data drops for a few seconds while the modem re-registers.':
    "确定切换为「{mode}」吗？调制解调器重新注网期间移动数据会中断数秒。",
  "Apply mode": "应用网络模式",
  Bands: "频段选择",
  "{enabled} of {total} enabled": "已启用 {enabled} / {total} 个频段",
  Other: "其他",
  Enabled: "已启用",
  "Supported, off": "支持（未启用）",
  "Changed, not applied": "已修改，未应用",
  "The current mode allows LTE but no LTE band is selected.":
    "当前网络模式允许 LTE，但未勾选任何 LTE 频段。",
  "Apply these bands? Mobile data drops while the modem re-registers. A band set with no coverage leaves the stick offline until you change it back.":
    "确定应用频段设置吗？调制解调器重新注网期间移动数据会中断；若所选频段当地无覆盖，设备将处于离线状态直至改回。",
  "Apply bands": "应用频段",
  "Select all": "全选",
  "Deselect all": "全不选",
  "Undo changes": "撤销更改",
  Operator: "运营商",
  "Registered on {name} ({code})": "已注册到 {name} ({code})",
  Use: "使用",
  "Register on {name}? This locks the modem to that network until you return to automatic.":
    "确定手动注册到 {name} 吗？在恢复自动选网前，设备将锁定该运营商。",
  "Scanning. This takes up to two minutes.": "正在搜网，最多可能需要两分钟。",
  "Scan to list the networks in range.": "点击搜网以列出附近的可用运营商。",
  "Scan for networks? Mobile data can stop for up to two minutes.":
    "确定搜索周边运营商网络吗？搜网期间移动数据可能中断长达两分钟。",
  Scanning: "搜网中",
  "Scan networks": "搜索网络",
  "Return to automatic network selection?": "确定恢复自动选择运营商吗？",
  "Automatic selection": "自动选网",
  USSD: "USSD 指令",
  "Balance checks and carrier menus": "余额查询与运营商菜单",
  "Send USSD": "发送 USSD",
  Code: "指令代码",
  "AT command": "AT 指令",
  "Raw modem command. The reply appears in Activity":
    "原始调制解调器指令，返回结果会显示在「活动记录」中",
  Run: "执行",
  "Run this AT command? It can change saved modem state.":
    "确定执行此 AT 指令吗？它可能会修改调制解调器持久化状态。",
  Command: "指令",
  "Radio power": "射频电源",
  "Currently {state}": "当前状态：{state}",
  On: "开启",
  "Low power (flight mode)": "低功耗（飞行模式）",
  Off: "关闭",
  "Set the radio to {label}? Mobile data stops.":
    "确定将射频电源设为{label}吗？移动数据将会中断。",

  // Cellular -> SmsTab
  Incomplete: "未接收完整",
  Draft: "草稿",
  Sending: "发送中",
  Sent: "已发送",
  Inbox: "收件箱",
  "{count} on the SIM and modem": "SIM 卡与调制解调器共存储 {count} 条",
  "Messages stored on the SIM and modem": "存储在 SIM 卡与调制解调器中的短信",
  "To {number}": "发送至 {number}",
  "Unknown sender": "未知发件人",
  "No text content": "无正文内容",
  "Send this message to {number}? Carrier charges may apply.":
    "确定发送此短信给 {number} 吗？可能会产生运营商资费。",
  Send: "发送",
  Reply: "回复",
  "Delete message": "删除短信",
  "Delete this message from the SIM? This cannot be undone.":
    "确定从 SIM 卡中删除此短信吗？该操作不可撤销。",
  "No messages.": "暂无短信。",
  "New message": "新建短信",
  To: "收件人",
  Message: "短信内容",
  "{len} / {limit} characters, {parts} part":
    "{len} / {limit} 字符，共 {parts} 条",
  "{len} / {limit} characters, {parts} parts":
    "{len} / {limit} 字符，共 {parts} 条",

  // Cellular -> TtlTab
  "Phone or tablet": "手机或平板",
  "Windows computer": "Windows 电脑",
  "Choosing a value": "TTL 取值指南",
  "What the TTL tells the carrier about a device":
    "运营商如何通过 TTL 识别终端类型",
  "Every operating system starts its packets at a fixed TTL, and each router on the way lowers it by one. Carriers read it to guess what kind of device sent the traffic.":
    "每种操作系统发出的数据包都有固定的初始 TTL，每经过一跳路由器就会减 1。运营商常通过检测 TTL 来推测流量来源的设备类型。",
  "Starts at": "初始值",
  "Seen by carrier through the stick": "经随身 WiFi 到达运营商时",
  "Phone or tablet (Android, iPhone, iPad)":
    "手机或平板（Android、iPhone、iPad）",
  "Mac or Linux computer": "Mac 或 Linux 电脑",
  "The stick itself": "随身 WiFi 本机",
  "The carrier can read two things from this:": "运营商可从中判断两件事：",
  "Phone or computer.": "手机还是电脑。",
  "64 means a phone or tablet. 128 means a Windows computer. Mac and Linux computers also use 64, so TTL alone cannot tell them from a phone.":
    "64 通常代表手机或平板，128 代表 Windows 电脑。Mac 和 Linux 同样使用 64，因此单靠 TTL 无法与手机区分。",
  "Direct or shared.": "本机直连还是共享热点。",
  "One below the starting value (63 or 127) means the traffic passed through another device, which is how tethering is spotted.":
    "比初始值少 1（如 63 或 127）说明数据包经过了转发路由，这也是共享流量（热点/USB 共享）被识别的常见特征。",
  "Seen as a phone or tablet": "伪装为手机或平板",
  "Set 64. Every device behind the stick, Windows included, then leaves with exactly 64, the value of a phone's own traffic.":
    "将 TTL 设为 64 后，随身 WiFi 下游的所有设备（包括 Windows 电脑）发出的数据包到达运营商时都会恰好是 64，与手机直连一致。",
  "Keep the IPv6 hop limit option on. IPv6 shows the same pattern.":
    "保持开启「同时设置 IPv6 跳数限制」，IPv6 也有相同特征。",
  "Apply, then confirm on the stick. Every line should read ttl 64:":
    "应用设置后，可在设备上抓包验证，每一行应均显示 ttl 64：",
  "Seen as a computer": "伪装为电脑",
  "Set 128. All traffic then looks like it comes straight from a Windows computer.":
    "将 TTL 设为 128 后，所有流量看起来都像是直接来自 Windows 电脑。",
  "Why not 65": "为什么不设为 65",
  "Guides often say 65. That only applies to routers that change the TTL before forwarding, so one is subtracted afterwards. This setting applies the value last, so 65 would leave as 65, which no phone sends.":
    "常见教程常写 65，那是因为传统路由器在转发前修改 TTL，随后转发时还会再减 1。本功能在数据包出站（postrouting）的最后阶段重写 TTL，因此设 65 会直接以 65 发出，反而露出破绽。",
  "TTL is one signal among several. Carriers can also look at DNS lookups, such as Windows Update or desktop app domains, at browser user agents and at traffic patterns. A VPN hides those, but not its own volume. Check your plan's terms.":
    "TTL 只是众多检测特征之一。运营商还可能检查 DNS 请求（如 Windows Update 或桌面软件域名）、浏览器 UA 及流量模型。VPN 可隐藏部分特征但无法隐藏总流量，请留意您的套餐条款。",
  "Outgoing TTL": "出站 TTL 重写",
  "Rewrites the TTL of every packet that leaves through the mobile uplink":
    "重写经移动网络上行接口发出的所有数据包 TTL",
  "Active, TTL {ttl}": "已生效，TTL {ttl}",
  Apply: "应用",
  Applied: "已应用",
  "Set the TTL of all traffic leaving through wwan to {ttl}? It applies now and after every reboot.":
    "确定将经由 wwan 发出的所有流量 TTL 设为 {ttl} 吗？该设置立即生效并在重启后保留。",
  "Turn off the TTL rewrite? Traffic leaves with its normal TTL again.":
    "确定关闭 TTL 重写吗？流量将恢复使用原始 TTL。",
  "Rewrite the TTL on outgoing traffic": "重写所有出站流量的 TTL",
  "TTL value": "TTL 值",
  "64 looks like a phone or tablet, 128 like a Windows computer. Every packet leaves with exactly this value.":
    "64 对应手机或平板，128 对应 Windows 电脑。所有数据包将严格以此值发出。",
  "Also set the IPv6 hop limit": "同时设置 IPv6 跳数限制（Hop Limit）",
  "Applies to wwan0 to wwan7 only. LAN, hotspot and VPN interfaces are not changed.":
    "仅作用于 wwan0 至 wwan7，不会修改 LAN、热点与 VPN 接口上的 TTL。",
  "VPN traffic is covered too, because the tunnel itself leaves through wwan.":
    "VPN 流量同样受此规则保护，因为隧道外层报文也是通过 wwan 发出。",
  "Stored in its own nftables table, inet openstick_ttl, separate from your managed rules.":
    "规则保存在独立的 nftables 表 inet openstick_ttl 中，与防火墙托管规则互不干扰。",

  // Wi-Fi
  "Join a Wi-Fi network or run a hotspot.":
    "连接外部 Wi-Fi 网络或开启随身热点。",
  "Radio {state}": "射频 {state}",
  "Changing Wi-Fi mode replaces the current connection and may cut internet access. Keep USB connected for recovery.":
    "切换 Wi-Fi 模式会替换当前无线连接并可能中断网络，请保持 USB 连接以便随时恢复。",
  "The stick has one Wi-Fi radio. Switching between client and hotspot replaces the current connection and can cut internet access.":
    "本设备只有一个无线射频模块，在「客户端」和「热点」模式间切换会断开现有无线连接，并可能导致断网。",
  "Keep a USB connection for recovery.": "请保持 USB 连接以便恢复控制。",
  "Keep a USB connection to {url} for recovery.":
    "请保持 USB 连接（访问 {url}）以便随时恢复管理。",
  "Connecting or starting a hotspot makes it preferred after reboot.":
    "连接网络或开启热点后，该配置会在重启后优先自动启动。",
  "Disconnecting or stopping a profile turns off its autoconnect.":
    "断开连接或停止热点配置将关闭其自动连接（autoconnect）。",
  Client: "客户端",
  "Saved networks": "已保存网络",
  "Nearby networks": "附近网络",
  "Scan, then select one to join": "扫描后选择要连接的网络",
  "Scanning…": "扫描中…",
  "Looking for nearby networks": "正在搜索附近的无线网络",
  "Scan complete": "扫描完成",
  "Scan could not complete": "扫描未能完成",
  "Results update here automatically.": "扫描结果将自动刷新到此处。",
  "Select a network below to connect.": "请从下方列表选择一个网络进行连接。",
  "Showing cached networks. Check the output and try again.":
    "当前显示缓存列表。请查看输出信息后重试。",
  "Wi-Fi is off. Turn on the radio to scan for nearby networks.":
    "Wi-Fi 射频已关闭，请先开启射频再扫描附近网络。",
  "Hidden network": "隐藏网络",
  Open: "开放",
  "Channel {ch}": "信道 {ch}",
  Connected: "已连接",
  "Searching for networks…": "正在搜索网络…",
  "No networks found. Scan again or enter a name manually.":
    "未发现无线网络。请重试扫描或手动输入 SSID。",
  "Scan to find nearby networks.": "点击扫描以查找附近的无线网络。",
  "Join a network": "加入网络",
  "Saved as a NetworkManager profile": "将保存为 NetworkManager 连接配置",
  "Connect to Wi-Fi": "连接到 Wi-Fi",
  "Network name (SSID)": "网络名称（SSID）",
  "Leave blank for open networks": "开放网络请留空",
  Interface: "网络接口",
  "No, it broadcasts its name": "否（公开广播名称）",
  "Yes, it is hidden": "是（隐藏 SSID）",
  "Radio control": "射频开关",
  "Turning the radio off disconnects client and hotspot.":
    "关闭射频将同时断开 Wi-Fi 客户端和热点。",
  "Turn Wi-Fi off": "关闭 Wi-Fi",
  "Turn Wi-Fi on": "开启 Wi-Fi",
  "Start a hotspot": "开启热点",
  "Shares the USB LAN gateway and DHCP/DNS": "共享 USB LAN 网关与 DHCP/DNS",
  "NetworkManager provides DHCP, DNS and NAT":
    "由 NetworkManager 提供 DHCP、DNS 与 NAT",
  "The hotspot joins LAN bridge {bridge}.": "热点将加入 LAN 网桥 {bridge}。",
  "Hotspot and USB clients can open {url}.":
    "热点和 USB 客户端均可通过 {url} 访问本管理后台。",
  "Wi-Fi client and cellular connections cannot reach the web interface.":
    "外部 Wi-Fi 客户端与蜂窝网络均无法访问本管理后台。",
  "Start hotspot": "启动热点",
  Security: "加密方式",
  "WPA2 Personal (AES), recommended": "WPA2 个人版（AES），推荐",
  "WPA/WPA2 mixed, for very old devices": "WPA/WPA2 混合模式，兼容老旧设备",
  "Open, no password": "开放网络（无密码）",
  "WPA3 is not available: this Wi-Fi chip cannot protect management frames, which WPA3 requires.":
    "无法使用 WPA3：该无线芯片不支持 WPA3 所需的管理帧保护（PMF）。",
  "8 to 63 characters.": "长度需为 8 到 63 个字符。",
  "Anyone in range can join an open hotspot, use your mobile data and reach this web interface's sign-in page.":
    "范围内的任何人都可连接开放热点，消耗您的移动流量并访问此管理后台登录页。",
  "Wireless interface": "无线接口",
  "Existing AP profiles": "已有热点配置",
  "Bridged profiles use the USB LAN subnet": "桥接配置共用 USB LAN 网段",
  "Set SSID, password, channel and subnet first":
    "请先核对 SSID、密码、信道及网段",
  Configure: "配置",
  Stop: "停止",
  Activate: "启用",
  "Hotspot subnet depends on the profile.": "热点网段取决于所使用的配置文件。",
  "The factory profile uses 192.168.4.1/24.":
    "出厂默认配置使用 192.168.4.1/24。",
  "A new hotspot may use NetworkManager’s 10.42.x.1.":
    "新建热点可能使用 NetworkManager 默认的 10.42.x.1 网段。",
  "Check Network, Interfaces after activation.":
    "启用后请在「网络 → 网络接口」中查看实际分配地址。",
  "Set ipv4.addresses on the profile to choose a subnet.":
    "可在配置中修改 ipv4.addresses 以自定义网段。",
  "Saved wireless profiles": "已保存的无线配置",
  "Edit profile": "编辑配置",

  // Network & profileFields
  "Connections, interfaces, routes, DHCP and DNS.":
    "连接配置、网络接口、路由表、DHCP 与 DNS。",
  Connections: "连接配置",
  Interfaces: "网络接口",
  Routing: "路由",
  "Clients & DNS": "客户端与 DNS",
  "Edit connection · {name}": "编辑连接 · {name}",
  "Changing the USB address or current uplink can disconnect this page.":
    "修改 USB 地址或当前上行链路可能会导致本页面断开连接。",
  "Only edited fields are saved.": "仅保存已修改的字段。",
  "Reconnect the profile to apply changes.": "保存后需重新连接配置方可生效。",
  "Secrets are never shown. Leave them blank to keep them.":
    "密码与密钥不会回显，留空即保留原值。",
  "Save these connection settings? They survive reboots. Reconnect the profile to apply them.":
    "确定保存这些连接设置吗？它们在重启后依然有效，需重新连接该配置以应用更改。",
  "Leave blank to keep the saved one": "留空以保留已保存的值",
  "Connection profiles": "连接配置文件",
  "Managed by NetworkManager": "由 NetworkManager 管理",
  "New connection": "新建连接",
  Autoconnect: "自动连接",
  Disabled: "已禁用",
  Actions: "操作",
  Edit: "编辑",
  "Delete profile": "删除配置",
  "Disconnect {name}?": "确定断开 {name} 吗？",
  "Activate {name}?": "确定启用 {name} 吗？",
  "This can end your current connection.": "这可能会中断您当前的连接。",
  "It stays disconnected after reboot.": "重启后也将保持断开状态。",
  "It is preferred after reboot.": "重启后将优先自动连接。",
  "Use USB for Wi-Fi changes.": "修改 Wi-Fi 时建议通过 USB 连接操作。",
  "Permanently delete {name}?": "确定永久删除 {name} 吗？",
  Received: "已接收",
  Transmitted: "已发送",
  "Changing the default route or forwarding can cut your access.":
    "修改默认路由或 IP 转发可能导致管理连接中断。",
  "Live route changes are lost on reboot.": "临时添加的路由在重启后会丢失。",
  "For persistent routes, edit ipv4.routes or ipv6.routes on a connection.":
    "如需持久化路由，请编辑连接配置的 ipv4.routes 或 ipv6.routes。",
  "Routing table": "路由表",
  "IPv4, all tables": "IPv4（全部路由表）",
  Destination: "目标网络",
  Gateway: "网关",
  Metric: "跃点数",
  Table: "路由表",
  "On-link": "直连链路",
  "Delete route": "删除路由",
  "Delete this live route? Deleting the management route can disconnect this page.":
    "确定删除此临时路由吗？删除管理路由可能导致本页面失联。",
  "IPv6 routes": "IPv6 路由",
  Via: "下一跳",
  Priority: "优先级",
  "Default route": "默认路由",
  "Add live route": "添加临时路由",
  "Add route": "添加路由",
  "Destination network": "目标网络",
  "Via (gateway)": "下一跳（网关）",
  "Priority (lower wins)": "优先级（越小越优先）",
  "Address family": "地址族",
  "IP forwarding": "IP 转发",
  "Current IPv4 state:": "当前 IPv4 转发状态：",
  "Shared profiles handle their own NAT.": "共享模式配置会自动处理 NAT。",
  "Change IP forwarding? Turning it off can break tethering and VPN routing.":
    "确定修改 IP 转发状态吗？关闭它可能会中断共享上网与 VPN 路由。",
  "Disable forwarding": "关闭转发",
  "Enable forwarding": "开启转发",
  "DHCP leases": "DHCP 租约",
  "From NetworkManager and dnsmasq": "来自 NetworkManager 与 dnsmasq",
  "No DHCP leases found.": "暂无 DHCP 租约记录。",
  "Devices seen on the network": "网络邻接设备（ARP/NDP）",
  Address: "地址",
  "Hardware address": "MAC 地址",
  State: "状态",
  "DNS resolver": "DNS 解析器",
  "Set DNS per connection": "按连接配置 DNS",
  'To use your own DNS servers, edit a connection and set "IPv4 DNS servers" and "Use only the DNS servers above".':
    "如需使用自定义 DNS，请编辑对应连接配置并设置「IPv4 DNS 服务器」与「仅使用上述 DNS 服务器」。",
  "Shared profiles already provide DHCP, DNS and NAT.":
    "共享模式配置已内置提供 DHCP、DNS 与 NAT 服务。",
  "A second global dnsmasq can conflict on port 53.":
    "额外启用全局 dnsmasq 可能会与 53 端口冲突。",
  "Edit connection DNS": "去编辑连接 DNS",
  "New connection profile": "新建连接配置",
  Name: "名称",
  "Parent interface": "父接口",
  "VLAN ID": "VLAN ID",

  // profileFields.ts
  "Automatic (DHCP)": "自动获取（DHCP）",
  "Manual (static address)": "手动设置（静态地址）",
  "Share this connection (DHCP server and NAT)":
    "共享此连接（DHCP 服务端与 NAT）",
  "Link-local only": "仅链路本地",
  Automatic: "自动",
  "DHCPv6 only": "仅 DHCPv6",
  "Share this connection": "共享此连接",
  "Ignore (leave to the system)": "忽略（交由系统处理）",
  "Connection name": "连接名称",
  "Network port this connection uses, such as usb0 or wlan0. Empty means any.":
    "该连接绑定的网络接口，例如 usb0 或 wlan0；留空表示任意接口。",
  "Connect automatically": "开机自动连接",
  "Autoconnect priority": "自动连接优先级",
  "Higher wins when several connections could start.":
    "当多个连接都可启动时，数值越大越优先。",
  "IPv4 addressing": "IPv4 分配方式",
  "IPv4 address": "IPv4 地址",
  "Address and prefix length. Separate several with commas.":
    "IP 地址与前缀长度，多个地址用逗号分隔。",
  "IPv4 gateway": "IPv4 网关",
  "IPv4 DNS servers": "IPv4 DNS 服务器",
  "DNS search domains": "DNS 搜索域",
  "Use only the DNS servers above": "仅使用上述 DNS 服务器",
  "Ignore DNS servers handed out by DHCP or the carrier.":
    "忽略由 DHCP 或运营商下发的 DNS 服务器。",
  "Extra IPv4 routes": "额外 IPv4 路由",
  "Destination, gateway and optional metric. Separate routes with commas.":
    "目标网段、网关及可选跃点数，多条路由用逗号分隔。",
  "IPv4 route priority": "IPv4 路由优先级",
  "Lower is preferred. -1 uses the default.":
    "数值越小越优先，-1 表示使用默认值。",
  "Never use as the default route": "绝不作为默认路由",
  "Only reach the networks on this link, not the internet.":
    "仅用于访问该链路上的直连网络，不承担互联网出口路由。",
  "Connection can succeed without IPv4": "允许在无 IPv4 时连接成功",
  "DHCP client ID": "DHCP 客户端 ID",
  "Leave empty unless your network needs one.":
    "除非网络明确要求，否则留空即可。",
  "IPv6 addressing": "IPv6 分配方式",
  "IPv6 address": "IPv6 地址",
  "IPv6 gateway": "IPv6 网关",
  "IPv6 DNS servers": "IPv6 DNS 服务器",
  "Use only the IPv6 DNS servers above": "仅使用上述 IPv6 DNS 服务器",
  "Extra IPv6 routes": "额外 IPv6 路由",
  "IPv6 route priority": "IPv6 路由优先级",
  "Lower is preferred.": "数值越小越优先。",
  "Never use as the IPv6 default route": "绝不作为 IPv6 默认路由",
  "Wi-Fi role": "Wi-Fi 角色",
  "Join a network (client)": "加入无线网络（客户端）",
  "Host a hotspot (access point)": "开启无线热点（AP）",
  "Ad-hoc": "自组网（Ad-hoc）",
  Band: "频段",
  "2.4 GHz": "2.4 GHz",
  "This stick's Wi-Fi chip supports 2.4 GHz only.":
    "本设备的无线芯片仅支持 2.4 GHz 频段。",
  Channel: "信道",
  "0 picks a channel automatically. 1, 6 and 11 do not overlap on 2.4 GHz.":
    "0 为自动选择信道；在 2.4 GHz 频段中，1、6、11 互不重叠。",
  "Hotspot: do not broadcast the name. Client: the network does not broadcast its name.":
    "热点模式：不广播 SSID；客户端模式：连接不广播名称的隐藏网络。",
  "Packet size limit. Leave on auto.": "数据包最大传输单元，建议保留 auto。",
  "MAC address": "MAC 地址",
  "permanent, random, stable, or a fixed address like 02:11:22:33:44:55.":
    "可填 permanent、random、stable，或固定地址如 02:11:22:33:44:55。",
  "WPA2 Personal (password)": "WPA2 个人版（密码）",
  "To change a hotspot to open or WPA/WPA2 mixed, start it again from Wi-Fi, Access point. WPA3 is not available on this chip.":
    "如需将热点改为开放或 WPA/WPA2 混合模式，请在「Wi-Fi → 热点接入点」中重新启动；本芯片不支持 WPA3。",
  "Wi-Fi password": "Wi-Fi 密码",
  "permanent, random, stable, or a fixed address.":
    "可填 permanent、random、stable，或指定固定 MAC 地址。",
  "Access point name from your carrier.": "由您的运营商提供的接入点名称。",
  "APN username": "APN 用户名",
  "Most carriers need none.": "大多数运营商无需填写。",
  "APN password": "APN 密码",
  "Pick the APN automatically": "自动选择 APN",
  "Uses the mobile broadband database instead of the APN above.":
    "使用移动宽带内置数据库而非上方填写的 APN。",
  "Never roam": "禁止漫游",
  "Refuse to connect outside your home network.": "在非归属地网络下拒绝连接。",
  "SIM PIN": "SIM PIN",
  "Only needed when the SIM has a PIN lock.":
    "仅在 SIM 卡启用了 PIN 锁时需要填写。",
  "Lock to network": "锁定运营商网络",
  "MCC and MNC of one operator. Empty allows any.":
    "填写单个运营商的 MCC 与 MNC 编码，留空表示不限制。",
  "Dial number": "拨号号码",
  "Legacy setting. Leave empty for LTE.": "传统配置项，LTE 网络下请留空。",

  // Speedtest
  "Measure download, upload and latency from the stick.":
    "直接从随身 WiFi 测试下载、上传速率与网络延迟。",
  "Device internet speed": "设备互联网速率",
  "Cloudflare, default route, one HTTPS connection":
    "Cloudflare 节点，走默认路由，单 HTTPS 连接",
  Testing: "测速中",
  "On demand": "按需触发",
  "Waiting for the device": "正在等待设备",
  "Measuring latency": "正在测量延迟",
  "Measuring download": "正在测量下载速率",
  "Measuring upload": "正在测量上传速率",
  "Test could not complete": "测速未能完成",
  "Test complete": "测速完成",
  "Ready when you are": "准备就绪",
  "Results appear below. The test keeps running if you leave this page.":
    "结果将显示在下方，离开本页后测速仍会在后台继续。",
  "See the error below. Your last good result is kept.":
    "请查看下方错误信息，上次成功的测速结果已保留。",
  "Check download, upload and latency.": "检测下载速率、上传速率与网络延迟。",
  "Run a speed test? It uses up to 35 MiB through Cloudflare on the default route. Mobile data charges may apply.":
    "确定开始测速吗？将通过默认路由连接 Cloudflare 消耗最多约 35 MiB 流量，可能会产生移动数据费用。",
  "Test in progress…": "测速进行中…",
  "Start speed test": "开始测速",
  "Speed test stages": "测速阶段",
  Latency: "延迟",
  Measured: "已测量",
  "Measuring…": "测量中…",
  "Not completed": "未完成",
  Pending: "等待中",
  "Uses up to 35 MiB per test. May use mobile data.":
    "每次测速最多消耗约 35 MiB 流量，可能使用移动数据。",
  "The latest test did not complete.": "最近一次测速未能完成。",
  "Current test, completed phases": "本次测速（已完成阶段）",
  "Last successful result": "上次成功结果",
  "Updates after each phase": "每个阶段完成后更新",
  "Run a test to see results": "运行测速以查看结果",
  "Single HTTPS connection": "单 HTTPS 连接",
  "Streamed from the stick": "从设备端直接上行推流",
  "Mean of 3 HTTPS round trips": "3 次 HTTPS 往返平均延迟",
  "Payload transferred": "传输数据量",
  "Total available after completion": "完成后显示总传输量",
  "Excludes protocol overhead": "不含协议开销",
  "Device error and test output": "设备错误与测速输出",
  "Device test output": "设备测速输出",
  "Previous successful result": "上次成功结果",
  "Test details": "测速详情",
  "No test completed yet": "尚未完成过测速",
  "Previous speeds": "上次测速结果",
  "{down} Mbps down · {up} Mbps up · {lat} ms":
    "下载 {down} Mbps · 上传 {up} Mbps · 延迟 {lat} ms",
  Provider: "测速节点",
  Route: "路由路径",
  "System default (Wi-Fi, cellular, Ethernet or VPN)":
    "系统默认路由（Wi-Fi、蜂窝、以太网或 VPN）",
  Method: "测试方法",
  "Fixed size HTTPS download and upload, one connection":
    "固定大小单连接 HTTPS 下载与上传",
  "Results are estimates, not an Ookla or carrier line speed test.":
    "测试结果仅为估算值，不等同于 Ookla 或运营商专线测速。",
  "Latency includes TLS setup on the first request.":
    "延迟包含首次请求时的 TLS 握手耗时。",
  "Failed tests keep the previous good result.":
    "测速失败时将保留上一次的成功结果。",
  "Results are kept until the web service restarts.":
    "结果仅保留至 Web 服务重启。",

  // WireGuard
  "Manage WireGuard tunnels and keys.": "管理 WireGuard 隧道与密钥对。",
  "New tunnel": "新建隧道",
  "Saved tunnels": "已保存隧道",
  "Click a tunnel to edit": "点击隧道名称即可编辑",
  "Bring up this tunnel? Default route AllowedIPs can change internet and management routing.":
    "确定启动此隧道吗？若配置了默认路由 AllowedIPs，可能会改变上网与管理访问路由。",
  Start: "启动",
  "Autostart on": "开启自启",
  "Autostart off": "关闭自启",
  Delete: "删除",
  "No saved tunnels yet.": "暂无已保存隧道。",
  "Key generator": "密钥生成器",
  "Generated on this stick": "在设备本地生成",
  "Key pair generated. Nothing is saved yet.": "已生成密钥对，尚未保存。",
  "Generate key pair": "生成密钥对",
  "Public key": "公钥",
  "Private key (keep secret)": "私钥（请妥善保密）",
  "Insert private key in editor": "填入上方配置编辑器",
  "Tunnel configuration": "隧道配置",
  "wg-quick syntax, multiple peers allowed": "wg-quick 语法，支持多个 Peer",
  "The configuration contains private keys.": "配置内容包含敏感私钥信息。",
  "PostUp and PreDown hooks run as root.":
    "PostUp 与 PreDown 钩子脚本将以 root 权限运行。",
  "Saving does not restart an active tunnel. Stop and start it.":
    "保存不会自动重启已运行的隧道，请手动停止后再启动。",
  "DNS= needs resolvconf.": "使用 DNS= 指令需要系统安装 resolvconf。",
  "Save this configuration? Hooks run as root when the tunnel starts, so use trusted files only.":
    "确定保存此配置吗？隧道启动时钩子脚本将以 root 权限运行，请仅使用可信配置。",
  "Tunnel name": "隧道名称",
  Configuration: "配置内容",
  "Live tunnel status": "实时隧道状态",
  "Handshakes, traffic, endpoints, allowed IPs":
    "握手状态、流量统计、对端节点与允许网段",
  "No active WireGuard interfaces.": "当前没有活动的 WireGuard 接口。",

  // OpenConnect
  "Connect the stick, or its clients only, to an AnyConnect compatible VPN.":
    "将设备整机或仅下游客户端连接到兼容 AnyConnect 的 VPN。",
  "New profile": "新建配置",
  "openconnect or vpnc-scripts is missing. Install it from Packages or run {hint}.":
    "缺少 openconnect 或 vpnc-scripts，请在「软件包」中安装或运行 {hint}。",
  "v2rayA is running. Stop it before connecting. They cannot run together.":
    "v2rayA 正在运行，请先停止后再连接 OpenConnect，二者不能同时运行。",
  "The device clock is not synchronized, so TLS certificate checks can fail.":
    "设备时钟未同步，TLS 证书校验可能会失败。",
  "The stick has no battery backed clock.":
    "本设备没有带电池的实时时钟（RTC）。",
  "Device time: {time}": "设备时间：{time}",
  "This browser: {time}": "浏览器时间：{time}",
  "Set the device clock to this browser's time?":
    "确定将设备时钟同步为当前浏览器的时间吗？",
  "Set device clock from this browser": "同步浏览器时间到设备",
  "One profile at a time": "同时仅支持运行一个配置",
  "Not connected.": "未连接。",
  Profile: "配置名称",
  Server: "服务器",
  "Tunnel address": "隧道地址",
  Transport: "传输方式",
  "DTLS (UDP)": "DTLS（UDP）",
  "TLS only (TCP)": "仅 TLS（TCP）",
  "Stick and LAN clients": "设备本机及 LAN 客户端",
  "LAN clients only ({lan})": "仅 LAN 客户端（{lan}）",
  none: "无",
  "VPN DNS": "VPN DNS",
  Traffic: "流量统计",
  "{rx} in, {tx} out": "入站 {rx}，出站 {tx}",
  Detail: "详情",
  Profiles: "配置列表",
  "LAN interfaces: {list}": "LAN 接口：{list}",
  " · autostart": " · 自启",
  "Connect? All traffic from the stick and its clients uses the VPN. This can cut your access if you reach the web interface over a routed network.":
    "确定连接吗？设备本机和下游客户端的所有流量都将走 VPN，如果您正通过非直连网络访问管理页，可能会中断连接。",
  "Connect? USB and hotspot clients use the VPN. The stick itself does not.":
    "确定连接吗？USB 与热点客户端流量将走 VPN，设备本机流量保持直连。",
  "Connect this profile at boot? Only one profile can autostart, and not while the proxy is enabled.":
    "确定开启此配置的开机自启吗？同时只能有一个配置自启，且不能与代理同时开启。",
  Editing: "编辑中",
  "No profiles yet.": "暂无配置。",
  "Edit {name}": "编辑 {name}",
  "Maps to openconnect options": "对应 openconnect 启动参数",
  Basic: "基础设置",
  Authentication: "身份认证",
  "TLS & SNI": "TLS 与 SNI",
  Advanced: "高级设置",
  "Profile name": "配置名称",
  "Profiles cannot be renamed. Create a new profile to use another name.":
    "配置暂不支持重命名，如需更换名称请新建配置。",
  Protocol: "协议类型",
  "Host name or URL of the VPN gateway.": "VPN 网关的主机名或完整 URL。",
  "Routing scope": "路由范围",
  "USB and hotspot clients only": "仅 USB 与热点客户端",
  "Clients and the stick's own traffic": "客户端以及设备本机流量",
  "The tunnel becomes the default route and DNS for the stick and its clients.":
    "隧道将成为设备本机与下游客户端的默认出口路由与 DNS。",
  "Only USB and hotspot clients use the VPN, with the VPN DNS. The stick keeps its own connection.":
    "仅 USB 与热点客户端使用 VPN 及其 DNS，设备本机维持原有直连。",
  "A password is stored. Leave blank to keep it.":
    "已保存密码，留空即保留原密码。",
  "Stored on the stick. Never shown again.": "保存在设备上，不会再次明文显示。",
  "Remove the stored password on save": "保存时清除已保存的密码",
  "Chosen on the server login form.": "对应服务端登录表单中的组别选择。",
  "User group (URL path)": "用户组（URL 路径）",
  "Initial request path (--usergroup).": "初始请求路径（--usergroup）。",
  "One time password": "一次性动态口令（OTP）",
  "TOTP (authenticator app)": "TOTP（动态令牌应用）",
  "HOTP (counter)": "HOTP（计数器）",
  "Token secret": "令牌密钥",
  "A secret is stored. Leave blank to keep it.":
    "已保存令牌密钥，留空即保留原值。",
  "Base32, or sha1:base32:SECRET.": "Base32 字符串，或 sha1:base32:SECRET。",
  "Client certificate": "客户端证书",
  "Client private key": "客户端私钥",
  "A file is stored. Choose another to replace it.":
    "已保存文件，重新选择文件即可替换。",
  "PEM, DER or PKCS#12 (up to 48 KB).":
    "支持 PEM、DER 或 PKCS#12 格式（最大 48 KB）。",
  "File is larger than 48 KB": "文件大小不能超过 48 KB",
  "Could not read the file": "无法读取该文件",
  "Remove the stored file on save": "保存时移除已保存的文件",
  "Key passphrase": "私钥口令",
  "A passphrase is stored. Leave blank to keep it. No '#'.":
    "已保存私钥口令，留空即保留原值（不可包含 '#'）。",
  "For encrypted keys or PKCS#12. No '#'.":
    "用于加密私钥或 PKCS#12 文件（不可包含 '#'）。",
  "Remove the stored passphrase on save": "保存时清除已保存的私钥口令",
  "TLS SNI host name": "TLS SNI 主机名",
  "Sent as the TLS server name (--sni). Useful behind a CDN or fronting host.":
    "作为 TLS 握手时的 Server Name 发送（--sni），适用于 CDN 或域名伪装场景。",
  "Resolve host to IP": "强制域名解析",
  "HOST:IP. Skips DNS for that host (--resolve).":
    "格式 HOST:IP，跳过该主机的 DNS 查询（--resolve）。",
  "Pinned server certificates": "固定服务端证书指纹",
  "One per line: pin-sha256:BASE64, or sha256:HEX or sha1:HEX of the public key (--servercert). A pinned certificate needs no trusted CA.":
    "每行一条：pin-sha256:BASE64，或公钥的 sha256:HEX / sha1:HEX（--servercert）。固定证书后无需受信任 CA。",
  "CA certificate": "CA 根证书",
  "Ignore system CAs": "忽略系统 CA 证书库",
  "Trust only the CA file above.": "仅信任上方上传的 CA 证书文件。",
  "Disable DTLS": "禁用 DTLS",
  "TLS over TCP only. Slower on lossy links, works where UDP is blocked.":
    "仅使用基于 TCP 的 TLS。丢包环境下较慢，但在 UDP 被封锁时可用。",
  "Require perfect forward secrecy": "要求前向保密（PFS）",
  "DTLS cipher list": "DTLS 加密套件列表",
  "Leave empty to negotiate": "留空以自动协商",
  "OpenSSL style list (--dtls-ciphers).":
    "OpenSSL 风格套件列表（--dtls-ciphers）。",
  "This CPU has no AES instructions.": "本设备 CPU 不支持 AES 硬件指令集。",
  "ChaCha20-Poly1305 is about three times faster here.":
    "在此设备上 ChaCha20-Poly1305 吞吐量约为 AES 的三倍。",
  "Leave the list empty to negotiate, usually ChaCha20.":
    "通常留空自动协商即可（一般会优先协商 ChaCha20）。",
  "Base MTU": "基础 MTU",
  "Path MTU to the server.": "到服务端的路径 MTU。",
  MTU: "MTU",
  "Legacy servers only.": "仅限老旧服务端使用。",
  "Dead peer detection": "存活检测间隔（DPD）",
  "Seconds.": "单位：秒。",
  "Reconnect timeout": "重连超时",
  "Trojan interval": "Trojan 间隔",
  "Minimum seconds between CSD runs.": "两次 CSD 运行之间的最小间隔秒数。",
  "No HTTP keep-alive": "禁用 HTTP Keep-Alive",
  "Allow 3DES and RC4": "允许 3DES 与 RC4",
  "Only for very old servers.": "仅用于兼容极其老旧的服务端。",
  "User agent": "User-Agent",
  "Version string": "版本号字符串",
  "Reported OS": "上报系统类型",
  Default: "默认",
  "Local host name": "本地主机名",
  "Extra options": "额外命令行参数",
  "One long option per line, such as no-proxy or queue-len=64. Options that run programs, read files or change privileges are refused.":
    "每行一个长参数，如 no-proxy 或 queue-len=64。出于安全限制，会拒绝执行外部程序、读取文件或提权的参数。",
  "Save this profile? Credentials are stored root-only on the stick. A running connection keeps old settings until you reconnect.":
    "确定保存此配置吗？凭据仅 root 可读；当前正在运行的连接在重新连接前仍使用旧配置。",
  Log: "日志",
  "Last 100 lines of {name}": "{name} 最近 100 行日志",
  "the profile": "当前配置",
  "Auth group": "认证组",
  Realm: "域（Realm）",
  Group: "分组",

  // v2rayA
  "Proxy LAN clients through share links or subscriptions using TPROXY.":
    "通过分享链接或订阅使用 TPROXY 为下游 LAN 客户端提供透明代理。",
  Restart: "重启",
  "Start the proxy? LAN clients are redirected through the selected node. Stopping restores direct internet.":
    "确定启动代理吗？LAN 客户端流量将被重定向至所选节点，停止后恢复直连。",
  "v2raya_core is missing from /usr/local/bin/v2raya_core.":
    "未在 /usr/local/bin/v2raya_core 找到 v2raya_core。",
  "OpenConnect is active ({list}). Stop it first. It cannot run with the proxy.":
    "OpenConnect 正在运行（{list}），请先停止后再启动代理，二者不能共存。",
  "The device clock is not synchronized. A clock off by more than a few seconds breaks Shadowsocks 2022, VMess and TLS.":
    "设备时钟未同步。时间误差超过数秒会导致 Shadowsocks 2022、VMess 和 TLS 握手失败。",
  "This browser differs by {diff}.": "与当前浏览器时间相差 {diff}。",
  "Set the device clock to {time}, this browser's time?":
    "确定将设备时钟同步为当前浏览器时间（{time}）吗？",
  "Proxy state and active node": "代理状态与当前节点",
  running: "运行中",
  stopped: "已停止",
  "Active node": "当前节点",
  "None selected": "未选择",
  Mode: "运行模式",
  "Proxy all": "全局代理",
  "Rules (LAN and private always direct)": "规则分流（LAN 与内网地址始终直连）",
  "Core memory": "核心内存占用",
  "Proxied interfaces": "代理接口",
  "None detected": "未检测到",
  "Stick's own traffic": "设备本机流量",
  Proxied: "走代理",
  "Start the proxy at boot? Only do this if the clock is reliable (LTE connected).":
    "确定开启代理开机自启吗？请仅在设备时钟可自动校准（例如已连接蜂窝网络）时开启。",
  "autostart on": "自启已开启",
  "LAN and private ranges are never proxied": "LAN 与保留内网网段永不走代理",
  "Rules: custom rules, everything else proxied":
    "规则模式：按自定义规则分流，其余流量走代理",
  "Proxy all: custom rules ignored": "全局模式：忽略自定义规则，全部走代理",
  "Also proxy the stick's own traffic": "同时代理随身 WiFi 本机流量",
  "Custom rules (in order)": "自定义分流规则（按顺序匹配）",
  "Rule type": "规则类型",
  Domains: "域名",
  "IP / CIDR": "IP / CIDR",
  "Rule entries": "规则内容",
  "Rule action": "动作",
  Proxy: "代理",
  Block: "拦截",
  "Remove rule": "删除规则",
  "Add rule": "添加规则",
  "Save routing? The proxy restarts to apply it.":
    "确定保存路由设置吗？代理服务将重启以应用更改。",
  "Save routing settings?": "确定保存路由设置吗？",
  "Save routing": "保存路由设置",
  "Geodata (geoip, geosite) is available.": "Geodata（geoip、geosite）已就绪。",
  "Geodata (geoip, geosite) is not available.":
    "Geodata（geoip、geosite）尚未下载。",
  "Download geoip.dat and geosite.dat (about 20 MB) through the proxy?":
    "确定通过代理下载 geoip.dat 和 geosite.dat（约 20 MB）吗？",
  "Download geodata": "下载 Geodata",
  "Start the proxy first.": "请先启动代理。",
  Nodes: "节点列表",
  "{count} nodes": "共 {count} 个节点",
  "Test every TCP node?": "确定测试所有 TCP 节点的延迟吗？",
  "Test latency": "批量测速",
  "Paste share links or add a subscription below.":
    "请在下方粘贴分享链接或添加订阅。",
  Name_col: "名称",
  Latency_col: "延迟",
  unsupported: "不支持",
  "browser fingerprint: ~3x slower on this CPU":
    "浏览器指纹：在此 CPU 上约慢 3 倍",
  "native TLS": "原生 TLS",
  "~25 Mbps on this CPU": "在此 CPU 上限约 25 Mbps",
  edited: "已自定义",
  failed: "超时",
  Test: "测速",
  "Browser fingerprint": "切回浏览器指纹",
  "Use native TLS": "使用原生 TLS",
  "Edit JSON": "编辑 JSON",
  "Hysteria2 is CPU bound here, about 25 Mbps.":
    "在此设备 CPU 上 Hysteria2 吞吐上限约为 25 Mbps。",
  "Native TLS is about 3 times faster than a browser fingerprint.":
    "使用 Go 原生 TLS 性能约为模拟浏览器指纹的 3 倍。",
  Import: "导入节点",
  "Import links": "导入链接",
  "Share links, one per line": "分享链接（每行一条）",
  Subscriptions: "订阅管理",
  "Fetched by the stick over the internet": "由设备直接联网拉取更新",
  "{count} nodes_sub": "{count} 个节点",
  ", updated {time}": "，更新于 {time}",
  "Delete this subscription and all its nodes?":
    "确定删除此订阅及其包含的所有节点吗？",
  "Delete with nodes": "删除订阅及节点",
  "Add subscription": "添加订阅",
  "URL (http, https or sub://)": "订阅地址（http、https 或 sub://）",
  "Core log": "核心日志",
  "Last 100 lines of openstick-v2raya.service":
    "openstick-v2raya.service 最近 100 行日志",
  "Outbound JSON: {name}": "出站 JSON：{name}",
  "Raw v2raya_core outbound, validated before saving. The tag and socket mark are added for you.":
    "原始 v2raya_core outbound JSON，保存前会校验格式；tag 与 socket mark 会自动补充。",
  "Validate and save": "校验并保存",
  Outbound: "Outbound 配置",

  // Firewall
  "Edit the OpenStick nftables rules.":
    "编辑 OpenStick 的 nftables 防火墙规则。",
  "Do not block SSH (22) or the web interface (80 and 443) on your management interface.":
    "切勿在管理接口上拦截 SSH（22）或 Web 管理端口（80、443）。",
  "Changes apply immediately and there is no automatic rollback.":
    "规则保存后立即生效，且无自动回滚机制。",
  "Keep an SSH session open while you edit.":
    "编辑规则期间请保持一个 SSH 会话在线。",
  "Existing connections may stay allowed.":
    "已建立的连接在规则变更后可能继续保持放行。",
  "Managed rules": "托管规则",
  "Complete ruleset": "完整规则集",
  "Complete kernel ruleset": "内核完整规则集",
  "Includes NetworkManager NAT and forwarding":
    "包含 NetworkManager 创建的 NAT 与转发规则",
  "Rule builder": "规则生成器",
  "Adds to the editor, does not apply": "仅追加到右侧编辑器，不会立即应用",
  "Add to editor": "添加到编辑器",
  Action: "动作",
  "Block silently (drop)": "静默丢弃（drop）",
  "Block and tell the sender (reject)": "拒绝并通知发送方（reject）",
  "Allow (accept)": "允许通过（accept）",
  "Destination port": "目标端口",
  "Source IP / CIDR (optional)": "源 IP / 网段（可选）",
  "Input interface (optional)": "入站接口（可选）",
  "Port must be between 1 and 65535": "端口号必须在 1 到 65535 之间",
  "Use an IPv4/IPv6 address or subnet for source":
    "源地址请填写合法的 IPv4/IPv6 地址或 CIDR 网段",
  "Invalid interface": "无效的网络接口名称",
  "Insert the rule manually: {stmt}": "请手动插入此规则：{stmt}",
  "Rule added to editor. Review and apply to activate it.":
    "规则已添加到编辑器，请核对后点击应用以生效。",
  Recovery: "规则恢复",
  "Restore and apply the last saved firewall backup?":
    "确定恢复并应用上一次保存的防火墙备份规则吗？",
  "Restore previous rules": "恢复上次规则",
  "Reset the OpenStick table to accept by default? Other tables are not changed.":
    "确定将 OpenStick 托管防火墙表重置为默认放行吗？其他系统表不受影响。",
  "Reset managed firewall": "重置托管防火墙",
  "Persistent managed rules": "持久化托管规则",
  "Table inet openstick_webui, validated first":
    "表 inet openstick_webui，应用前会先校验语法",
  "Validate & apply rules": "校验并应用规则",
  "Apply these rules now and keep them after reboot? Wrong rules can lock you out. The previous copy is kept for manual rollback.":
    "确定立即应用这些规则并写入开机配置吗？错误规则可能导致您无法访问设备。系统已备份上一份规则供手动回滚。",
  "nftables configuration": "nftables 配置",
  "For DNAT or masquerading, add nat or forward chains here.":
    "如需配置 DNAT 或地址伪装，可在此处添加 nat 或 forward 链。",
  "Global rules live in the web terminal and /etc/nftables.conf.":
    "全局系统规则可在 Web 终端中查看 /etc/nftables.conf。",
  "An accept in one table does not override a drop in another.":
    "注意：一张表中的 accept 不会覆盖另一张表中的 drop。",

  // Battery & Display
  "Battery readings, screen sleep and side-button macros.":
    "电池读数、屏幕休眠设置及侧键宏动作。",
  "Change the LCD screen state? Linux and Wi-Fi keep running.":
    "确定切换 LCD 屏幕状态吗？Linux 系统与 Wi-Fi 均会继续运行。",
  Battery: "电池",
  "MF800H, Li-ion, 3.8 V nominal": "MF800H 锂电池，标称电压 3.8 V",
  "Battery telemetry is unavailable on this device.":
    "当前设备不支持或未检测到电池遥测信息。",
  "Battery health": "电池健康度",
  Unknown: "未知",
  "Design capacity": "设计容量",
  "Design energy": "设计能量",
  "Cell maximum (label)": "电芯最高电压（铭牌）",
  "Kernel-reported status": "内核上报状态",
  "Uncalibrated estimate": "未校准估算电量",
  Unavailable: "不可用",
  "{pct}% (not validated)": "{pct}%（未校准）",
  "Charging is not managed by OpenStick.": "OpenStick 不直接接管充电管理。",
  "Voltage is the reliable reading.": "电压读数是较为可靠的指标。",
  "The percentage estimate is uncalibrated.": "电量百分比估算未经校准。",
  "Kernel status does not prove charge direction.":
    "内核上报状态并不代表实际充放电电流方向。",
  "No charger registers are written and no charge limit is set.":
    "系统未写入任何充电 IC 寄存器，也未限制充电电流/电压。",
  Display: "显示屏",
  "128 × 128 GC9107": "128 × 128 GC9107 彩屏",
  Screen: "屏幕状态",
  Awake: "亮屏",
  Sleeping: "休眠",
  "Status page": "当前状态页",
  "Sleep countdown": "休眠倒计时",
  "Off / already asleep": "已关闭 / 已休眠",
  "{sec} seconds": "{sec} 秒",
  Daemon: "守护进程",
  Wake: "唤醒",
  Sleep: "息屏",
  "Next page": "下一页",
  "Sleep turns off the LCD and backlight. Linux keeps running.":
    "息屏仅关闭 LCD 与背光，Linux 系统仍在正常运行。",
  "Opening this page does not wake the screen.":
    "打开本管理页面不会自动唤醒设备屏幕。",
  "Pages: overview, ISP, transfers, clients, Wi-Fi QR, network, battery.":
    "状态页依次为：概览、运营商、流量统计、客户端、Wi-Fi 二维码、网络、电池。",
  "Screen sleep & button macros": "息屏超时与按键宏",
  "Saved on the device": "保存于设备本地",
  "Save hardware settings": "保存硬件设置",
  "Save the screen timeout and button macros?":
    "确定保存屏幕超时时间与侧键宏配置吗？",
  "Screen timeout (seconds, 0 = never)": "自动息屏超时（秒，0 表示永不息屏）",
  "Single-click macro": "单击侧键动作",
  "Double-click macro": "双击侧键动作",
  "Double-click window (milliseconds)": "双击判定时间窗（毫秒）",
  "Wake / sleep screen": "唤醒 / 息屏切换",
  "Wake screen": "唤醒屏幕",
  "Sleep screen": "关闭屏幕",
  "Next status page": "切换下一状态页",
  "Previous status page": "切换上一状态页",
  "Do nothing": "无动作",
  "Custom root-owned script": "自定义 root 脚本",
  "Button gestures:": "按键手势说明：",
  "A single click waits for the double-click window.":
    "单击会等待双击时间窗结束后触发。",
  "A double click does not also run the single-click macro.":
    "双击不会重复触发单击宏。",
  "Long holds do not run macros.": "长按不会触发宏动作。",
  "Hold about 1.2 seconds, then release to open the power-off prompt.":
    "长按约 1.2 秒后松开可打开关机确认提示。",
  "In the prompt, double-click to confirm or single-click to cancel. It cancels after 10 seconds.":
    "在关机提示界面：双击确认关机，单击取消；10 秒无操作自动取消。",
  "The hardware forced long-hold action is unchanged.":
    "硬件级的强制长按断电功能不受影响。",
  "Custom macros run as root.": "自定义宏脚本将以 root 身份运行。",
  "Create {a} and {b}.": "请创建 {a} 与 {b}。",
  "Create them over SSH or the file editor, owned by root, mode 0700.":
    "请通过 SSH 或文件编辑器创建，属主须为 root，权限设为 0700。",
  "Each runs alone, without shell interpolation, with a 10 second limit.":
    "脚本独立直接执行（不经过 shell 解析），单次执行限时 10 秒。",
  "Side-button diagnostics": "侧键诊断",
  "Power key": "电源按键",
  "Last gesture": "最近手势",
  "None yet": "暂无记录",
  "Single-clicks": "单击次数",
  "Double-clicks": "双击次数",
  "Custom macro": "自定义宏状态",
  "Counters reset when the device daemon restarts.":
    "计数在设备守护进程重启后清零。",

  // Services
  "Start, stop and enable systemd services.":
    "启停与配置 systemd 系统服务开机自启。",
  "System services": "系统服务",
  "{count} services": "共 {count} 个服务",
  "Search services": "搜索服务",
  "Search services…": "搜索服务…",
  "Filter service state": "按服务状态筛选",
  "All states": "全部状态",
  Active_filter: "运行中",
  Failed_filter: "已失败",
  Inactive_filter: "未运行",
  Service: "服务名",
  Startup: "启动方式",
  Control: "控制",
  Logs_btn: "日志",
  "Action for {unit}": "对 {unit} 执行操作",
  "{verb} {unit}? Changes to networking, SSH, DNS or the web interface can interrupt connectivity.":
    "确定对 {unit} 执行「{verb}」操作吗？修改网络、SSH、DNS 或 Web 管理服务可能会中断当前连接。",
  "Manage…": "操作…",
  start: "启动 (start)",
  stop: "停止 (stop)",
  restart: "重启 (restart)",
  enable: "开机自启 (enable)",
  disable: "禁用自启 (disable)",
  unmask: "取消屏蔽 (unmask)",
  mask: "屏蔽 (mask)",
  "reset-failed": "重置失败状态 (reset-failed)",
  "{unit} · journal": "{unit} · 服务日志",

  // Logs
  "System journal, kernel events and the audit log.":
    "查看系统 journald 日志、内核事件与操作审计日志。",
  "Live · 5s": "实时 · 5秒",
  Paused: "已暂停",
  "System journal": "系统日志",
  Kernel: "内核日志",
  "Audit log": "审计日志",
  "Filter text": "过滤关键字",
  "Search visible output…": "在当前输出中筛选…",
  "Service (optional)": "服务名（可选）",
  "Minimum severity": "最低日志级别",
  All: "全部",
  Error: "错误 (Error)",
  Warning: "警告 (Warning)",
  Info: "信息 (Info)",
  "No matching entries.": "暂无匹配日志。",

  // Files
  "Files & configuration": "文件与配置",
  "Browse, edit, upload and download files on the stick.":
    "浏览、在线编辑、上传与下载设备上的文件。",
  "New file": "新建文件",
  "New folder": "新建文件夹",
  "Parent directory": "上级目录",
  "Directory path": "目录路径",
  Go: "前往",
  Size: "大小",
  Permissions: "权限",
  Modified: "修改时间",
  "Edit file": "编辑文件",
  "Download file": "下载文件",
  Rename: "重命名",
  "Delete file or empty directory": "删除文件或空目录",
  "Delete {path}? This cannot be undone. Directories must be empty.":
    "确定删除 {path} 吗？该操作不可撤销，且目录必须为空。",
  "Upload limit is 16 MiB. Use scp for larger files.":
    "网页上传限制为 16 MiB，更大文件请使用 scp 传输。",
  "File uploaded": "文件已上传",
  "Wrong system configuration can block networking or boot.":
    "错误修改系统配置文件可能导致网络中断或无法启动。",
  "The previous file is saved as .webui.bak.":
    "原文件会自动备份为 .webui.bak。",
  "Changes are not reloaded automatically.": "保存后不会自动重载对应服务。",
  "File contents": "文件内容",
  Close: "关闭",
  "Save system file": "保存系统文件",
  "Replace {path}? An existing file is backed up first.":
    "确定替换 {path} 吗？若原文件存在，系统会先进行备份。",
  "File saved. Reload the service to apply it.":
    "文件已保存，请重载相关服务以使其生效。",
  "Save file": "保存文件",
  "Rename item": "重命名项目",
  "New file_title": "新建文件",
  "New folder_title": "新建文件夹",
  "Use a filename without slashes": "文件名不能包含斜杠",
  Continue: "继续",

  // Packages
  "Install and update Debian packages with APT.":
    "使用 APT 安装、更新与卸载 Debian 软件包。",
  "Refresh APT index": "刷新 APT 索引",
  "Upgrade all installed packages? It can take several minutes and restart services. Existing configuration files are kept.":
    "确定升级所有已安装软件包吗？此操作可能耗时数分钟并重启部分服务，现有配置文件会被保留。",
  "Upgrade system": "升级系统",
  "Do not unplug the stick while dpkg is running.":
    "dpkg 运行期间切勿拔出设备。",
  "Package operations need internet on the stick.":
    "软件包操作需要设备本身能够连接互联网。",
  "RAM and eMMC storage are limited. Avoid large stacks.":
    "设备内存与 eMMC 空间有限，请勿安装体积过大的软件套件。",
  "Install software": "安装软件",
  "Install packages": "安装软件包",
  "Package names (space-separated)": "软件包名（以空格分隔）",
  "Installed packages": "已安装软件包",
  "{count} installed": "已安装 {count} 个",
  "Search packages": "搜索软件包",
  "Filter packages…": "筛选软件包…",
  Package: "软件包",
  Version: "版本",
  Action_col: "操作",
  "Remove {pkg} and any dependent packages? Review APT output carefully.":
    "确定卸载 {pkg} 及其依赖包吗？请仔细确认 APT 输出信息。",
  Remove: "卸载",

  // Users
  "Manage the Debian accounts used for Linux, SSH and this interface.":
    "管理用于 Linux 登录、SSH 与本 Web 管理台的 Debian 账户。",
  "Signing in here grants root level management.":
    "登录本控制台即拥有系统级（root）管理权限。",
  "Only UID 0 or sudo for /bin/sh accounts can sign in.":
    "仅 UID 为 0 或拥有 /bin/sh sudo 权限的账户可登录此控制台。",
  "Joining the sudo group normally grants full administration.":
    "加入 sudo 用户组通常即授予完整系统管理权限。",
  "Local accounts": "本地账户",
  "Root and service accounts are protected": "root 及系统服务账户受保护",
  "Hide system accounts": "隐藏系统账户",
  "Show system accounts": "显示系统账户",
  "Password status unavailable: {err}": "无法获取密码状态：{err}",
  Account: "账户",
  " (you)": "（当前）",
  Privileges: "权限",
  Groups: "用户组",
  "Password set": "已设密码",
  "Password locked": "密码已锁定",
  "No password": "无密码",
  Root: "Root 管理员",
  "Sudo group": "Sudo 管理员",
  Standard: "普通用户",
  Manage: "管理",
  Protected: "受保护",
  "Create Debian account": "创建 Debian 账户",
  "Home directory and Bash login. Never overwrites accounts.":
    "将创建主目录并配置 Bash 登录，不会覆盖已有账户。",
  "Create account": "创建账户",
  'Create Debian account "{user}"? {detail}':
    "确定创建 Debian 账户「{user}」吗？{detail}",
  "Sudo members get full administration and can sign in here.":
    "sudo 组成员将拥有完整管理权限并可登录本控制台。",
  "It gets Linux and SSH access only.":
    "该账户仅获得普通 Linux 与 SSH 访问权限。",
  "New username": "新用户名",
  "Initial password": "初始密码",
  "Account privileges": "账户权限",
  "Standard Linux / SSH account": "普通 Linux / SSH 账户",
  "Administrator (sudo group)": "管理员（sudo 组）",
  "Manage {user}": "管理 {user}",
  "Home directory": "主目录",
  "Login shell": "登录 Shell",
  "Password, lock, delete and sudo changes sign out all web sessions.":
    "修改密码、锁定、删除账户或调整 sudo 权限将使所有 Web 会话退出登录。",
  "Locking the password does not disable SSH keys or end SSH sessions.":
    "锁定密码不会禁用已配置的 SSH 公钥，也不会中断当前 SSH 会话。",
  "Leaving the sudo group keeps custom sudoers permissions.":
    "移出 sudo 组不会清除自定义的 sudoers 独立授权。",
  "You cannot lock, delete or remove sudo from your own account.":
    "您不能锁定、删除当前登录账户或移除自身的 sudo 权限。",
  "Set password": "设置密码",
  "Change the Debian password for {user}? It also changes SSH login and signs out all web sessions.":
    "确定修改 {user} 的 Debian 密码吗？这将同步影响 SSH 登录并注销所有 Web 会话。",
  "New account password": "新账户密码",
  "Account access": "账户访问控制",
  "Lock password": "锁定密码",
  "Lock the password for {user}? SSH keys and running sessions keep working. All web sessions are signed out.":
    "确定锁定 {user} 的密码吗？SSH 密钥与运行中会话不受影响，所有 Web 会话将被注销。",
  "Unlock password": "解锁密码",
  "Unlock the password for {user}? It does not reset the password or clear expiry.":
    "确定解锁 {user} 的密码吗？不会重置密码或清除过期状态。",
  "Remove sudo membership": "移除 sudo 权限",
  "Grant sudo membership": "授予 sudo 权限",
  "Remove {user} from the sudo group? Custom sudoers permissions stay. All web sessions are signed out.":
    "确定将 {user} 移出 sudo 组吗？自定义 sudoers 规则仍保留，所有 Web 会话将被注销。",
  "Add {user} to the sudo group? This grants full root administration, SSH sudo and web sign in.":
    "确定将 {user} 加入 sudo 组吗？这将授予完整 root 管理权限、SSH sudo 以及 Web 控制台登录权限。",
  "Remove account": "删除账户",
  "The home directory and files are kept. Deletion fails while the account has running processes.":
    "主目录与文件会被保留。若该账户仍有进程在运行，删除将会失败。",
  "Delete Debian account {user}? Its home directory and files are kept. All web sessions are signed out.":
    "确定删除 Debian 账户 {user} 吗？其主目录与文件将被保留，所有 Web 会话将被注销。",
  "Delete account (keep files)": "删除账户（保留文件）",

  // Terminal
  "A shell on the stick as your signed-in Debian account.":
    "以当前登录的 Debian 账户身份打开设备交互式 Shell。",
  "Connected · {user}": "已连接 · {user}",
  Disconnected: "未连接",
  Reconnect: "重新连接",
  "{user}@openstick · login shell": "{user}@openstick · 登录 Shell",
  "\r\n\x1b[33mSession closed. Click Reconnect to start a new shell.\x1b[0m":
    "\r\n\x1b[33m会话已关闭，点击「重新连接」启动新的终端。\x1b[0m",
  "\r\nUnable to connect. Check that you are signed in.":
    "\r\n无法连接，请确认您已正常登录。",

  // System
  "Device settings, security, backups and diagnostics.":
    "设备常规设置、安全、备份存储与网络诊断。",
  General: "常规",
  "Sign in & security": "登录与安全",
  "Backups & storage": "备份与存储",
  Diagnostics: "网络诊断",
  "Device identity": "设备标识",
  Hostname: "主机名",
  "Time & synchronization": "时间与同步",
  "Set timezone": "设置时区",
  "IANA timezone": "IANA 时区",
  "Enable NTP": "开启 NTP",
  "Disable NTP": "关闭 NTP",
  "Power controls": "电源控制",
  "Reboot interrupts all connections.": "重启会中断所有当前连接。",
  "After shutdown, unplug and replug the stick to start it.":
    "关机后需重新插拔随身 WiFi 才能再次开机。",
  "Reboot the stick now? All connections and services will be interrupted.":
    "确定立即重启设备吗？所有连接与服务都将暂时中断。",
  "Reboot device": "重启设备",
  "Shut down the stick? You must unplug and replug it to start it again.":
    "确定关闭设备电源吗？关机后需重新插拔设备才能再次启动。",
  "Shut down": "关机",
  Capabilities: "系统能力检测",
  "Tools found on this device": "设备上已检测到的命令行工具",
  Installed: "已安装",
  Absent: "未安装",
  "Debian account authentication": "Debian 账户认证",
  "One login for Debian, SSH and the web interface":
    "Debian 系统、SSH 与本 Web 界面共用同一套账户",
  "This interface has root level access.": "本控制台拥有系统 root 级访问权限。",
  "Keep it on trusted management networks.": "请仅在可信管理网络中使用。",
  "The certificate is self-signed. Verify its SHA-256 fingerprint over SSH before trusting the browser warning.":
    "HTTPS 使用自签名证书，在浏览器放行警告前建议通过 SSH 核对其 SHA-256 指纹。",
  "Port 80 redirects to HTTPS on port 443.":
    "80 端口会自动重定向至 443 端口的 HTTPS。",
  "Local Debian OpenSSH / PAM": "本地 Debian OpenSSH / PAM",
  "Password database": "密码数据库",
  "Debian system accounts only": "仅使用 Debian 系统账户",
  "Required privileges": "所需权限",
  "UID 0 or sudo permission for /bin/sh": "UID 0 或具有 /bin/sh 的 sudo 权限",
  "Session lifetime": "会话有效期",
  "30 days": "30 天",
  "Passwords are checked through sshd on 127.0.0.1:22.":
    "登录密码通过本机 127.0.0.1:22 的 sshd 进行校验。",
  "Keep ssh.service running with password authentication and PAM on.":
    "请保持 SSH 服务开启密码认证与 PAM 验证。",
  "No separate password is stored and /etc/shadow is not copied.":
    "本程序不单独存储密码，也不会读取或复制 /etc/shadow。",
  "Locked, expired and SSH-denied accounts cannot sign in.":
    "被锁定、已过期或被禁止 SSH 登录的账户无法登录本界面。",
  "Linux account password": "修改 Linux 账户密码",
  "Used by Debian, SSH and the web interface":
    "同时用于 Debian 系统、SSH 与本 Web 界面",
  "This changes the real Debian account password.":
    "此操作会直接修改真实的 Debian 系统账户密码。",
  "All web sessions end after success.":
    "修改成功后所有 Web 会话将失效并需重新登录。",
  "Use the new password for SSH and the next sign in.":
    "后续请使用新密码登录 SSH 与本管理界面。",
  "Keep a recovery path before you change it.":
    "修改密码前请确认保留可用的恢复手段。",
  "Change Linux password": "修改 Linux 密码",
  "Linux username": "Linux 用户名",
  "New password": "新密码",
  "Manage accounts in the ": "更多账户管理请前往「",
  ".": "」。",
  "Configuration backup": "配置备份",
  "Network, VPN, firewall and system settings":
    "包含网络、VPN、防火墙与系统设置",
  "Archives contain Wi-Fi passwords and WireGuard private keys.":
    "备份归档中包含 Wi-Fi 密码与 WireGuard 私钥等敏感信息。",
  "Store them securely.": "请妥善保管备份文件。",
  "This is not a full eMMC image. Firmware flashing stays in the separate installer.":
    "此备份并非完整 eMMC 镜像，固件刷写请使用专用刷机工具。",
  "Download backup": "下载配置备份",
  "Restore archive": "恢复备份归档",
  "Restore configuration": "恢复系统配置",
  "Restore this archive? It replaces the matching configuration files. Old files are kept with a .pre-restore suffix. Restored settings are not active until you reload the services or reboot.":
    "确定恢复此备份归档吗？它将替换对应的配置文件（原文件会保留为 .pre-restore 后缀），重载相关服务或重启设备后生效。",
  "Radio calibration backup": "射频校准分区备份",
  "Read-only partition downloads": "只读分区镜像下载",
  "Keep these private. They may contain your IMEI and radio calibration.":
    "请严格保密这些文件，其中包含 IMEI 及射频校准参数。",
  "Needs the partition under /dev/disk/by-partlabel. Read-only.":
    "需 /dev/disk/by-partlabel 下存在对应分区，仅只读读取。",
  "Storage & mounts": "存储与挂载",
  "Block devices": "块设备",
  Kind: "类型",
  "File system": "文件系统",
  "Mounted at": "挂载点",
  Disk: "磁盘",
  Partition: "分区",
  Loop: "回环设备",
  ROM: "只读存储",
  ", read-only": "（只读）",
  "Run diagnostic": "运行诊断",
  Tool: "诊断工具",
  "Ping (4 packets)": "Ping（4 个数据包）",
  "DNS lookup": "DNS 解析查询",
  "Traceroute (if installed)": "路由追踪（需已安装 traceroute）",
  "Host or IP address": "主机名或 IP 地址",
  "Invalid settings can block boot or network access.":
    "错误的配置可能会导致设备无法启动或网络失联。",
  "Take a configuration backup first.": "建议修改前先导出配置备份。",
  "Keep an SSH session open for recovery.":
    "建议保留一个 SSH 会话以便随时恢复。",
  "System configuration editor": "系统配置文件编辑器",
  "Saved files are not applied automatically": "保存文件后不会自动生效",
  "Root crontab": "Root 定时任务",
  "Jobs run as root": "任务将以 root 权限定时执行",
  "Install crontab": "保存定时任务",
  "Scheduled jobs": "计划任务配置",
  "Processes & listeners": "进程与端口监听",
  "Send signal": "发送信号",
  "Send SIG{signal} to process {pid}? Killing system processes can break connectivity.":
    "确定向进程 {pid} 发送 SIG{signal} 信号吗？终止系统关键进程可能导致网络中断。",
  PID: "PID",
  "Stop gracefully (TERM)": "优雅终止（TERM）",
  "Reload (HUP)": "重载配置（HUP）",
  "Force stop (KILL)": "强制终止（KILL）",
  "Listening sockets": "监听端口",
};

export default zhCN;
