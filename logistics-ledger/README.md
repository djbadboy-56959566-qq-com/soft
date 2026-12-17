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

注意：本机 SDK 只有 35、Java 直连下载易超时，`src-tauri/gen/android/` 已手动降级
（compile/targetSdk 35、AGP 8.8.2、Kotlin 2.0.21、Gradle 8.13 本地 zip、
`android.useAndroidX=true`、release 用 debug 签名）。重跑 `cargo tauri android init`
会覆盖这些改动，需按上面清单重新打补丁；构建前先 `unset http_proxy https_proxy`
（env.sh 的本地镜像转发靠 init.d 脚本，不走代理变量）。

## 口径说明
计算公式暂时沿用旧移动端口径，集中在 `core/src/calc.rs`，待用户定版后统一修改。
