# DjMihomo — PROJECT_STATE.md

> 唯一基线。每次开发任务开始先读本文件, 以这里记录的当前状态为准。
> 对应总基线: `~/workspace/your_files/MUSE_GLOBAL_BASELINE.md` (第 0 节 7 条规则)。
> 源码仓库: `djbadboy-56959566-qq-com/soft`, 目录 `fnos/fpk/DjMihomo/` (FnOS) 与 `wrt/apk/DjMihomo/` (OpenWrt)。

## 1. 当前状态 (2026-11-29)

- **当前版本: v1.2.18.63** (进行中, 2026-11-29: 面板实时统计修复; 源码待推, Release 待发)。
- **控制台**: Go djconsole, `appVersion = "1.2.63"`, Mihomo 核心 v1.19.34。
- **默认面板: AnGe 面板** (控制台 `:9091` 的 `/panel/` 提供, 源自 `$DATA/ui/ange`)。
  - 面板入口 `assets/index-BVGBUWAB.js`, `.djversion = ange-v2.06-fresh-assets/index-BVGBUWAB.js`。
  - 面板实时统计已修: `createWebSocket` 直连核心 WebSocket (与 HTTP 直连后端一致); 打包后 bundle 里无 `controller-ws` / `targetBase` 残留。
  - 内置用户设置地址 (DEFAULT_SETTINGS_URL, 面板源码 `autoImportSettings.ts`)。
  - **自动导入默认开** (`config/auto-import-settings` 默认 `true`); 用户 GitHub 设置文件里 `auto-import-settings` 也是 `true`。
  - 实时面板与打开面板按钮都指向 `/panel/` (AnGe); 只有点「更新面板」才会换成官方 Zashboard。
- **NAS (oec-t)**: 数据 `/vol1/@appshare/DjMihomo`, 程序 `/vol1/@appcenter/DjMihomo`; 控制台 `:9091`, 核心控制器 `:9090`; 活动配置 `subscription:links`。
- **还原点**: v1.2.18.60 (用户 2026-11-27 17:42 立, NAS + 路由器 .apk 全功能正常); NAS 配置备份 `/vol1/@appshare/DjMihomo/config.yaml.bak-20261127-leakfix-base`。此后改动全叠在此点上, 不动已验证好的功能。
- **Release 保留规则**: 每程序最新 2 版。仓库现存 DjMihomo v1.2.18.61 与 v1.2.18.62; v1.2.18.60 的 Release 与 tag 已删 (2026-11-29)。`github-repo-cleaner-windows.zip` 保留。

## 2. 已验证的功能 (勿动, 改动后须复验)

- 防泄漏 v2: `generateRunningConfig` 里 `ensureLeakPreventionRules()` 在 rules 顶部注入 (STUN 关键字+端口、DoH 域名、DNS IP-CIDR 共 21 条口径); 目标动态取最终 MATCH 组 (NAS 是「漏网之鱼」, **绝不写死 GLOBAL**)。
- 跨订阅回落: 候选池本订阅 → 其他 profile 按名排序 → GLOBAL all 兜底, 去重保序取 3; 连通性优先 (前 6 个先测 GitHub 连通); 成功恢复 GLOBAL 原选择, 3 个都失败才直连; **绝不把 GLOBAL/节点选择设为 DIRECT**。
- 订阅自动更新对齐北京时间整点/半点; eooce 订阅必须走代理更新 (直连 403 是出口 IP 被封, 非链接过期)。
- 强制 DNS (fake-ip、dns.ipv6 false、nameserver 119.29.29.29+223.5.5.5)、TUN (tun0、mixed、dns-hijack any:53)、sniffer override-destination true (**不要再加 MSS 规则**)。
- PREFIXFIX tun-setup (NAS `/usr/local/bin/djmihomo-tun-setup.sh`, md5 `e17d0743…`): 与前缀无关的兜底规则 + 策略路由 `iif end0 lookup 100` + 日志; NAS 上没有 tun-setup 的 cron, 只开机 oneshot 跑一次。
- 控制台 UI: Nikki 风格 6 标签、OpenClash 主题、订阅原文框、导入保护、订阅列表操作按钮一排 (实色主题渐变胶囊, 不改配色)。
- 面板热部署: 传完必须把整个 `/vol1/@appshare/DjMihomo/ui/ange/` 目录 `chown -R DjMihomo:DjMihomo` + `chmod 644/755`, 再逐个 curl 测 `/panel/assets/` 下所有 JS 返回 200 才算完 (2026-11-29 教训: 只修个别文件权限会导致分包 404 白屏)。

## 3. 勿动区 (改动前必须单独确认)

- `fnos/src/helper/utils.ts`: 有一处未提交修改, **绝不能提交**。
- 订阅完整 URL (含 token/UUID): **绝不复述**。
- `app/bin/djconsole`: 构建产物, 打包时按架构替换, 不入库。
- NAS 上: 不用 `pkill -f <路径模式>` (会杀自己的 SSH 会话, 按 pgrep -x 精确 PID 杀); 不删 Mihomo auto-route 规则; 不 flush 防火墙表; 没确认 Dj净界监听前不重加 53→5354 REDIRECT。
- 手机 DNS: 保持 223.5.5.5 / 8.8.8.8, **不要提议指 192.168.2.90**, 也不要提议关 IPv6 当修复。
- 用户规则: 打包前先贴预览给他看; 交付前先测, 确认后才发布; NAS 的活自己 SSH 做, 不给他上传-运行步骤; 路由器操作由他 SSH 做, **绝不能要路由器 root 密码**。

## 4. 已知悬置

- 手机 DNS 仍全电信未查清 (实时连接里没看到走代理的 DoH)。
- WebRTC 仍列手机自身 f720 IPv6 host candidate (网络侧无解)。
- 路由器两件待确认: LuCI 服务菜单 DjMihomo 是否出现、resolv.conf DNS 是否已改。
- 仓库 `fnos/fpk/DjMihomo/dist/` 与 `dist-apk/` 的二进制只在本地提交 `e8c9254` 没推上去 (git push 认证不通、API 拒 45MB 大文件), 等用户从自己电脑推。
- CF 双栈脚本另有一个重复的 GitHub Actions 工作流还在跑, 用户未决定去留。

## 5. 下一版待做 (用户 2026-11-29 定, 在线可更新时一起加, 现在不打包)

- **default 双线路 + 代码内置订阅入口**: `default.yaml` 代码里直接加两个东西, 不走控制台 UI 输入框。
  - 双线路: 国内直连组 + 国外代理组 (国内域名/IP 走 DIRECT, 其余走 PROXY); 订阅字段默认空, 没填或拉不到节点时国外组自动 fallback 到 DIRECT, 不断网。
  - 订阅入口: 直接写在 `default.yaml` 代码里的一个字段, 存订阅链接地址。控制台读 `default.yaml` 时看到该字段就去拉取, 按常用格式自动解析 (Clash/Mihomo YAML、Base64 订阅、明文节点链接、单个节点链接), 节点填进国外代理组。
  - 不硬编码任何订阅地址, 别人拿到包自己往 `default.yaml` 里填自己的订阅链接。
- **面板实时统计修复** (进行中, v1.2.18.63): 实时流量、内存、连接数全 0——原因已实锤: 核心本身正常, 面板走 `ws://<面板源头>/api/controller-ws/...` 取实时数据, 而 djconsole 里根本没有 `/api/controller-ws` 路由, 实测握手 404, 面板一直重试, 刷新也没用; 只有直接调核心普通接口的页面 (版本、代理列表) 正常。这是**回归**: .55 (2026-11-26) 曾用直连控制器方案修好过 (用户当天确认图一显示 103 MiB), 之后某次重打包 (.60/.61/.62) 里丢了。修法: 面板源码 `src/api/index.ts` 的 `createWebSocket` 改成与 HTTP 一致的逻辑——`shouldUseServerProxy` 为真才走 `/api/controller-ws/` 中继, 为假直连核心 WebSocket (`ws://<后端>/traffic|memory|connections|logs`); 本地 `utils.ts` 的 `shouldUseServerProxy` 早已改成恒 `false`, 打包后 bundle 里无 `controller-ws` / `targetBase` 残留。NAS 已热部署验证: /panel/ 新入口、核心 /traffic 与 /memory WebSocket 握手 101 成功。用户 2026-11-29 17:16 下令先修打开面板与实时面板两处统计, 再打包发布。
- (用户还在想其他要修和要加的功能, 等他列出来再补进这里。)

## 6. 关键路径

- 源码 (本地工作树): `~/workspace/djmihomo-fpk/DjMihomo/`; 克隆 (提交用): `~/workspace/djmihomo-fpk/build/soft`。
- 面板源码: `~/workspace/ange-build/src/` (上游 liandu2024/AnGe-ClashBoard, 改代码前先读其 AGENTS.md; 本机用 `./node_modules/.bin/vite build`)。
- 控制台源码: `app/console-go/` (go:embed 的 `ui/` 是控制台自己的 UI, `dashboard/` 是 AnGe 面板不嵌二进制)。
- OpenWrt: staging `~/workspace/djmihomo-openwrt/staging/<arch>/djmihomo/`, 打包 `~/workspace/djmihomo-openwrt/mkapk.sh`, 签名私钥 `~/workspace/djmihomo-openwrt/keys/djmihomo-sign.key` (600, 仅本地, 永不推仓库、永不打印)。
- 构建产物放 `~/workspace` 不放 `/tmp` (`/tmp` 只有约 512M, 打包用工作区 TMPDIR)。
- GitHub 发布: Release 先用 API 建 (POST releases, 自动建 tag), 大文件资产走浏览器逐个上传 (一次 1 个, uploads.github.com API 返回 401)。
