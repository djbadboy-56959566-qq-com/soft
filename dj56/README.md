# 物流站点账本 · Rust 移动端

Tauri 2（Rust 内核 + 原生 HTML/CSS/JS 前端）重写的移动端，替代旧 Expo/React Native 版。
数据格式、WebDAV 目录与文件名与旧版完全兼容（`ledger-YYYY-MM.json`、`shared-settings.json`、
默认目录 `logistics_station_ledger`、备份 `backup/`），旧版同步到坚果云的数据可直接拉取。

## 结构
- `core/` — 纯 Rust 核心逻辑（模型、公式、存储、WebDAV、同步、备份），`cargo test` 可独立跑
- `src-tauri/` — Tauri 应用壳与命令层（全部命令串行加锁）
- `ui/` — 前端（无框架，浏览器打开 `ui/index.html` 有模拟数据可预览）

## 工具链
- Rust：`~/workspace/rust-toolchain/`（rustup，含 aarch64/x86_64 Android targets）
- Android：`~/workspace/android-toolchain/`（JDK 17、SDK 35、NDK 27）
- 环境脚本：`./env.sh`（source 后可用 cargo / cargo tauri）

## 构建
```bash
source ./env.sh
cd core && cargo test          # 核心逻辑测试
cd .. && cargo tauri android init --ci   # 首次生成 Android 工程（已生成可跳过）
cargo tauri android build --apk --target x86_64   # ApkStart 测试包
cargo tauri android build --apk --target aarch64  # 手机包
```
产物在 `src-tauri/gen/android/app/build/outputs/apk/` 下。
测试包用 debug 签名；正式签名需在 `src-tauri/gen/android/app/build.gradle.kts`
配置 release signingConfig 后重新构建（签名文件不要进仓库、不要发聊天）。
debug 签名已固定为 `~/workspace/android-toolchain/dj56-debug.keystore`
（证书 SHA256 `1377a3d2…d99b5e`，标准 debug 口令），gen 工程的
signingConfigs.debug 已指向它，后续本地构建签名一致、可覆盖升级；
重跑 `cargo tauri android init` 后需重新钉。GitHub Actions 构建需把该
keystore 的 base64 存为仓库 secret `DJ56_DEBUG_KEYSTORE_B64` 并在流水线
env 传入，build.sh 才会用同一把钥匙，否则 CI 包签名每次都变。

注意：本机 SDK 只有 35、Java 直连下载易超时，`src-tauri/gen/android/` 已手动降级
（compile/targetSdk 35、AGP 8.8.2、Kotlin 2.0.21、Gradle 8.13 本地 zip、
`android.useAndroidX=true`、release 用 debug 签名）。重跑 `cargo tauri android init`
会覆盖这些改动，需按上面清单重新打补丁；构建前先 `unset http_proxy https_proxy`
（env.sh 的本地镜像转发靠 init.d 脚本，不走代理变量）。

## 口径说明
计算公式暂时沿用旧移动端口径，集中在 `core/src/calc.rs`，待用户定版后统一修改。

## dj56v v0.1.01（2026-12-17 五页定版重写）
- 公式定版（core/src/calc.rs 与 ui/app.src.js 镜像一致）：每车利润 = 到站收入
  + 发站现付 − 送货 − 赔偿 − 车运价 − 临时加价（tempSurcharge，旧数据默认 0）；
  发站比例全局 fazhanRate + 年度/年度+线路覆盖，亏损同比例分担；水分到站超
  初计记 0 不抵扣。数据格式与旧版兼容，P0 同步修复保留。
- WebDAV 目录默认 `56`（旧 `logistics_station_ledger` 同步前自动迁移）；
  备份/云端快照 `56-YYYYMMDD-HHMM.zip`（上海时间，含账本+设置、不含密码，
  快照保留最近 5 份）；终端编号 dj56v01… 云端 terminals.json 分配/认回。
- 在线更新（core/src/update.rs）：GitHub soft 仓库 releases 查 dj56/dj56v
  资产匹配架构；加速源前缀多源竞速探测、失败切源、Range 续传、直连兜底，
  关于页可配置；下载完原生桥（MainActivity Dj56Native）拉起安装器。
- 版本：显示 v0.1.01，tauri.conf version 0.1.1（semver 限制），
  bundle.android.versionCode 2000101（2000000+major*10000+minor*100+patch）。
- 优化：opt-level="z"/LTO/strip/panic abort；gen/android release 已开 R8
  isMinifyEnabled+isShrinkResources，proguard-rules.pro keep 规则写全
  （Tauri/Jackson/Kotlin/原生桥，含 -dontwarn java.beans.**）。
- gen/android 手工补丁清单（重跑 init 会覆盖，须重打）：SDK35/AGP8.8.2/
  Kotlin2.0.21/Gradle8.13、固定 debug keystore 签名、R8 开+keep 规则、
  MainActivity 原生桥 Dj56Native（机型/版本/installApk/openUrl）、
  Manifest REQUEST_INSTALL_PACKAGES + WRITE_EXTERNAL_STORAGE(maxSdk28)
  + allowBackup=false、file_paths 补 files-path/external-files-path、
  图标 mipmap（双环+56）。前端 ui/app.src.js 经 esbuild 转译压缩为 app.js
  （ES2019+IIFE+minify）；旧 WebView 注意：不用 CSS inset、flatMap、
  color-mix，env(safe-area-inset-top) 需 max() 兜底。
