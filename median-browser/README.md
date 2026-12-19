# Median Browser Windows V1.0.0

轻量浏览器，单个 exe 免安装（约 0.85MB），原生 Win32 界面（Rust）+ 系统
WebView2 渲染，功能对齐安卓版 Median。这是非官方 Windows 版，名字与功能
对齐开源项目 [bi-box/Median](https://github.com/bi-box/Median)（GPL-3.0）。

**V1.0.0 为 OEM 基线版**：后续版本都在它基础上保留全部功能，
只增加功能或修正不足，不回滚/删减已有功能。下一版本规划
（未执行）：主题色换肤、网页翻译（Bing/Edge/Google 免费接口）。

当前版本 V1.0.0，下载见
[Releases](https://github.com/djbadboy-56959566-qq-com/soft/releases)
里的 `dj.MedianBrowser-v1.0.0.exe`，只保留最新一版。

## 功能

- 左侧竖排标签（可折叠）、多标签、分屏（左右两页、拖分隔条、右键链接
  在另一侧打开）
- 主页常用站、书签/历史、地址栏搜索（百度/Google/Bing/DuckDuckGo）
- 广告过滤（内置规则+ABP/hosts 订阅+元素隐藏+逐站开关）
- 用户脚本（GM API）、下载中心、阅读模式、离线保存、页内查找、网页翻译
- 本地密码库（DPAPI 加密）、隐私窗口
- 书签导入/导出：导入自动识别其他浏览器导出的书签文件并保留
  文件夹，导出可选 HTML/JSON；Via 书签同样可导入
- 坚果云 WebDAV 同步（书签/脚本/常用站/设置），自动同步默认开：
  填好账号后启动时自动同步一次，数据变更后约 30 秒防抖自动
  同步合并（最短间隔 1 分钟），未填账号不报错
- 本地备份：设置页「数据与关于」可导出数据到本地
  （MedianBrowser-backup-日期时间.zip，含书签/历史/常用站/脚本/
  OneTab/设置，密码库加密导出，WebDAV 密码不导出），
  从本地导入为合并恢复，不删现有数据
- 云备份：设置页 WebDAV 卡可上传云备份（原格式备份 zip 存到
  坚果云目录）；「云备份恢复」展开后列出各版本，可选一个版本
  恢复（恢复前自动留一份当前备份，合并恢复）或删除旧版本
- 内存优化：后台标签超时自动挂起释放内存（默认 5 分钟，可选
  1/5/15/30；当前/分屏/播放中/下载中不挂起，切回自动恢复）、
  限制渲染进程、当前占用显示
- OneTab：一键收起全部标签到列表并关闭释放内存，按时间分组，
  「在此窗口中还原」整组恢复，也可单个还原/删除，重启保留
- 关于页一键更新：检查更新、三条加速线路+直连轮换、校验后自动
  替换重启，数据不动
- 工具栏按钮中文悬停提示

## 怎么用

1. 下载 `dj.MedianBrowser-v1.0.0.exe`，双击运行，免安装。
2. 数据存在系统目录 `%LOCALAPPDATA%\MedianBrowser`，exe 旁边
   不产生任何文件。旧版 exe 旁边的 `MedianBrowser.data` 首次
   运行会自动复制迁移到系统目录，旧文件夹确认无误后可手动删除。
3. 工具栏蓝色漏斗是 OneTab；☰ 主菜单进书签/历史/下载/脚本/
   密码库/设置同步/关于。

## 系统要求

- Windows 10/11 64 位，需系统 WebView2 运行时（装了 Edge 一般都有）。
- 缺运行时时程序会先中文弹窗询问，同意后才从微软官方下载约 2MB
  的 Evergreen Bootstrapper 安装，不会静默下载。精简版 Windows
  已实测可运行（需保留 WebView2）。
- 未签名，SmartScreen 拦截时点「更多信息 → 仍要运行」。

## 在线更新机制

关于页点「检查更新」，程序轮换三条加速线路
（gh-proxy.com / ghfast.top / ghproxy.net）加 GitHub 直连，拉取
`median-browser/update/version.txt`（version/url/sha256/size 四行），
发现新版一键下载、校验 SHA256、替换 exe 并自动重启，
系统目录里的数据不动。

## 构建

源码在仓库 `median-browser/` 目录。本地（Linux 交叉编译）运行
`./build.sh`；云端由隔离流水线 `.github/workflows/median-browser.yml`
在 `median-browser/**` 变更时自动构建发布，只保留本项目最新 Release，
不影响仓库里其他项目。

## 说明

- 单 exe 无伴随 DLL，不静态导入 WebView2Loader.dll 等，精简系统友好。
- 启动失败会中文弹窗说明卡在哪一步，日志在 `%TEMP%\MedianBrowser.log`。
- 本程序为非官方 Windows 版，与上游 Median 官方无关。

联系方式：Telegram @djkyc

声明：仅供个人学习使用，禁止商用。
