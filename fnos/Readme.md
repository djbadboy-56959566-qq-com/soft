# fnos — 飞牛 FnOS 应用源码

仓库：[djbadboy-56959566-qq-com/soft](https://github.com/djbadboy-56959566-qq-com/soft/tree/main/fnos)
分支：`main`（本文按 2026-12-09 的 main 分支整理，共 688 个条目）

`fnos/` 是 soft 仓库里放**飞牛 FnOS 应用**的目录：三个自研应用的源码、打包产物和共用的面板源码都在这里。每个应用同时出两种包：`.fpk`（装到飞牛 NAS）和 `.apk`（装到 OpenWrt 路由器），每种包三个架构：arm64、armv7、amd64 / x86_64。

## 目录一览

```
fnos/
├── fpk/                  # 飞牛应用包源码
│   ├── DjMihomo/         # 代理客户端（Mihomo 核心 + 控制台）
│   └── DjSingBox/        # 代理客户端（sing-box 核心 + 控制台）
├── djad/                 # Dj 净界（DNS 广告过滤）
├── src/                  # AnGe 面板源码（Vue 3 + TypeScript，供 DjMihomo 用）
├── scripts/              # 开发与维护脚本
├── public/               # 面板静态资源（图标、favicon）
├── index.html            # 面板入口
├── package.json          # 面板依赖与构建脚本
├── pnpm-lock.yaml
├── vite.config.ts
└── Readme.md             # 占位，内容待补
```

## DjMihomo — Mihomo 代理客户端

路径：`fnos/fpk/DjMihomo/`　当前版本：**v1.2.18.63**（2026-11-29）

飞牛 NAS 上的 Mihomo 代理客户端，带 Go 写的控制台和 AnGe 面板。手机、电脑把网关指到 NAS 就能走代理；订阅、节点、规则、防泄漏都在控制台里管。

| 部分 | 说明 |
| --- | --- |
| `app/console-go/` | 控制台源码（Go）：订阅管理、配置生成、防泄漏规则、连通性检测；控制台 `:9091`，核心控制器 `:9090` |
| `app/dashboard/` | 面板编译产物（AnGe，见下文 `src/`），控制台 `:9091` 的 `/panel/` 提供 |
| `app/config/config.yaml` | 默认配置模板 |
| `app/geodata/` | GeoIP / GeoSite 规则库（Country.mmdb、GeoIP.dat、GeoSite.dat、geoip.metadb） |
| `app/ui/` | 飞牛应用中心展示用的图标与配置 |
| `cmd/` | 飞牛安装 / 升级 / 卸载钩子（install_init、upgrade_init 等） |
| `config/` | 飞牛权限与资源声明（privilege、resource） |
| `manifest` | 应用元数据（版本、架构、入口） |
| `CHANGELOG.md` / `PROJECT_STATE.md` | 版本记录与当前状态 |

## DjSingBox — sing-box 代理客户端

路径：`fnos/fpk/DjSingBox/`　当前版本：**v0.1.4**（dist 里同时保留 v0.1.3 与 v0.1.4）

与 DjMihomo 同一套控制台思路，换成 sing-box 核心。结构与 DjMihomo 对应：`app/console-go/`（控制台源码，含 `data/` 下的 geoip-cn / geosite-cn 规则）、`app/ui/`、`cmd/`、`config/`、`manifest`，同样带 `CHANGELOG.md` 与 `PROJECT_STATE.md`。

## Dj 净界（DjJingjie）— DNS 广告过滤

路径：`fnos/djad/`　当前版本：**v1.0.9**

DNS 层面的广告与追踪过滤，带 WebDAV 相关功能。Go 源码在 `src/`（`main.go`、`dns.go`、`devices.go`、`rules.go`、`api.go`、`webdav.go`，含测试），飞牛包源码在 `fpk/DjJingjie/`，OpenWrt 安装脚本在 `openwrt/`（`install.sh`、`uninstall.sh`、`djingjie.init`），另有 `wrt/README.md`、`build.sh`、`build-apk.sh`、`prep-release.sh`。

发布产物在 `dist/`（3 个 `.fpk`）与 `dist-apk/`（3 个 `.apk`）。

## AnGe 面板源码

路径：`fnos/src/`（Vue 3 + TypeScript + Vite）

这是 DjMihomo 默认面板的源码，编译后放进 `fnos/fpk/DjMihomo/app/dashboard/`。主要模块：

- `api/` — 与核心控制器通信（含 WebSocket 实时流量 / 内存 / 连接 / 日志）
- `components/` — 概览、代理、规则、连接、日志、设置等组件
- `store/` / `views/` — 状态管理与页面
- `helper/` — 工具函数（含 `autoImportSettings.ts` 自动导入设置、`utils.ts`）
- `i18n/` — 英 / 俄 / 繁中 / 简中四种语言
- `scripts/fetch-mihomo.mjs` — 拉取 Mihomo 核心

## 打包与发布

- 每个应用出 6 个包：3 个 `.fpk`（arm64、armv7、amd64）+ 3 个 `.apk`（aarch64_cortex-a53、arm_cortex-a7_neon-vfpv4、x86_64）。
- 发布走仓库的 Release，保留规则：**每个应用只留最新 2 个版本**。
- 源码提交直接推 `main`；大文件（`.fpk` / `.apk`）不走 API，用浏览器逐个传到 Release 编辑页。

## 相关链接

- 仓库主页：https://github.com/djbadboy-56959566-qq-com/soft
- DjMihomo 最新 Release：https://github.com/djbadboy-56959566-qq-com/soft/releases/tag/v1.2.18.63
- Dj 净界 README：`fnos/djad/README.md`
