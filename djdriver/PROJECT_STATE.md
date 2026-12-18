# Dj驱动备份 — 项目状态

## 定位
驱动备份/还原单文件工具，复刻并加强原版 driver.exe（VB6 驱动备份1.0，24KB）。
发布目标：GitHub soft 仓库 `djdriver/` 目录（主对话核对成品后发布，本目录即 djdriver/ 内容）。

## 版本与规格（用户已确认）
- 当前版本 1.0.2，标题「Dj驱动备份1.0.2 · A版 VX :adjlevis」/「Dj驱动备份1.0.2 · B版 WX:adjlevis」
- 1.0.2 与 1.0.1 功能相同：云端构建编码修复 + A/B 体积优化，1.0.1 在线升级到 1.0.2
- A版 `dj driver-A.exe`：32位纯C、ANSI老接口、无运行库、PE子系统4.0，目标 Win95-11，≤100KB
- B版 `dj driver-B.exe`：64位 Rust、原生Win32界面（无WebView2/.NET），Win7-11含精简，≤1MB
- 两版单文件、原版绿色图标（dj-driver.ico，从原版提取 32x32）
- 界面照原版排版：设备类型/设备名称/配置文件列表，左下非微软驱动+全选，
  备份按钮下还原，右下驱动信息四行，底部状态栏（右侧检查更新链接），左下版本标识
- 功能：注册表Class枚举、非微软判定(oem*.inf或厂商非Microsoft)、INF解析信息、
  标准驱动包备份(DriversBackUp\<驱动名>\)、INF去重、DriverStore整包优先、
  老系统SourceDisksFiles清单复制、驱动信息.txt/备份报告.txt/一键还原.bat、
  还原列表+兼容检查+setupapi安装、在线更新(WinINet动态加载/三镜像轮换/sha256/bat替换重启)

## 在线更新
- 版本文件 update/version-a.txt、version-b.txt（版本/下载地址/sha256/更新内容）
- 拉取地址 raw.githubusercontent.com/.../soft/main/djdriver/update/version-{a,b}.txt
- 镜像轮换：gh-proxy.com、ghfast.top、ghproxy.net、GitHub直连
- 状态栏右侧「检查更新」，发现新版黄色提示+「点击更新」；双击标题手动检查
- A版老系统HTTPS失败静默；B版手写WinINet FFI+自带sha256/WaitOnAddress桩(Win7兼容)

## 构建与发布
- `python build.py all`（本地与GitHub Actions共用；A版zig cc，B版cargo；Windows云端B版MSVC静态CRT）
- 体积优化：A版 -Os+gc-sections+strip；B版 opt-z+fat LTO+strip symbols+panic abort
- 流水线 .github/workflows/djdriver.yml（驱动备份-djdriver，只管 djdriver/**）：
  普通推送只验证构建不发布；发布用手动触发 publish=true + version=版本号 + update_log=文案，
  流水线建 Release 后自动回填 update/version-{a,b}.txt 四行(版本/地址/sha256/文案, UTF8无BOM)，
  旧版 Release 在新版成功后才删，只保留最新一版
- 发版前先改源码 CUR_VER(A: src-a/update.inc.c, B: src-b/src/update.rs)+标题版本号，
  推送验证通过后再 dispatch publish；version 文件不要预改，等流水线回填，避免升级窗口期指向不存在的包

## 已知风险 / 待真机验证
- Win95/98/ME/XP 真机未测（A版导入表全为老API、子系统4.0，理论可跑）
- 精简系统真机未测（设计上只依赖核心DLL；B版UCRT在无更新的Win7精简版可能缺失，
  届时用A版兜底；CI用MinGW链接msvcrt可缓解）
- 真驱动还原未测（需管理员+真实硬件）；Wine自测只验枚举/备份/列表/兼容提示
- ListView勾选框需comctl32 4.70+（Win95 OSR2.5+/98+），原版Win95首版可能无勾选框

- 2026-12-18 云端构建验证：启用隔离流水线 Build A/B 纯验证（Publish 禁用，Release 保持本地实测包，version sha 不变）。
- 2026-12-18 云端 Build A 失败根因已定位（#7-#11 日志实证）：zig cc 编译本身成功、exe 已写出，
  死在 build.py 最后打印中文「A版: … 字节」时 stdout 重定向到日志文件默认 cp1252，
  UnicodeEncodeError 使脚本 exit 1。缓存/shell 均无关。昨晚 #3 同样报错，
  只是 continue-on-error 掩盖、Package 用了 build/ 里已编出的 exe，看似云端成功。
- 2026-12-18 修复：build.py 启动时 stdout/stderr reconfigure utf-8；
  工作流 PYTHONUTF8 必须用 env 注入（cmd `set PYTHONUTF8=1 &&` 值带尾随空格，
  Python 启动 fatal，#12 实证）。
- 2026-12-18 1.0.2 已云端发布（验证 run #15、发布 run #16 均成功）：
  A版 33280 字节（原 33792），B版 379904 字节（原 406016）；
  Release djdriver-v1.0.2，version-{a,b}.txt 已回填 1.0.2/新地址/资产 sha256，
  端到端实测 raw 版本文件→下载资产→sha256 一致，1.0.1 客户端判定可升级。
  artifact 上传加 5 分钟超时+continue-on-error（#13 上传卡住阻塞过队列）。
