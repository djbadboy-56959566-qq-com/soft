# Median Browser Windows —— 项目状态基线

本文件是本项目唯一状态基线。最后更新：2026-12-19（V1.3.0，OEM 基础上八项增加）。

## 基本信息

- 形态：Windows 64 位单 exe 轻量浏览器，免安装，UPX 压缩后约 0.4MB（未压缩约 0.97MB）。
- 技术栈：Rust 原生 Win32 界面 + 系统 WebView2 渲染（非 Tauri/Electron）；
  WebView2Loader 静态链接 + msvc_shims.c，导入表无 WebView2Loader.dll/
  urlmon/synchronization/VCRUNTIME，精简版 Windows 可启动。
- 仓库：djbadboy-56959566-qq-com/soft 的 `median-browser/` 目录；
  隔离流水线 `.github/workflows/median-browser.yml`，只在
  `median-browser/**` 变更时触发（update/ 回填除外），改流水线本身不触发，
  不构建其他项目。
- 发布：云构建直接发布，只保留本项目最新 Release（tag
  `median-browser-v<版本>`，资产 `dj.MedianBrowser-v<版本>.exe`（随版本号改名））；
  版本号唯一来源 src/main.rs 的 VERSION 常量，须与 Cargo.toml 一致。
- 在线更新：关于页检查更新，三条加速线 gh-proxy.com/ghfast.top/
  ghproxy.net + 直连轮换拉 `median-browser/update/version.txt`
  （version/url/sha256/size），校验后替换 exe 重启，数据不动。
- 数据：系统目录 `%LOCALAPPDATA%\MedianBrowser/`（data.json/profile/
  offline/subscriptions），exe 旁边不产生任何文件（用户 2026-12-19
  选定）。首次运行若旧 `MedianBrowser.data`（exe 旁或旧回退位置）
  有数据且系统目录无数据，自动复制迁移并写日志，旧文件夹不自动
  删除、用户手动删，之后只用系统目录。
- 联系方式：Telegram @djkyc。
- 名称/图标：用户决定用官方名 Median Browser + 官方图标；本程序为
  非官方 Windows 版，功能对齐开源 bi-box/Median（GPL-3.0），
  README/Release 说明须注明非官方。主页大图标保持官方深色图标。

## OEM 基线（用户 2026-12-19 定版）

- **V1.0.0 为 OEM 基线版**：以后发布的每个版本都必须在 V1.0.0
  基础上、保留它全部功能，只允许增加功能或修正不足，
  不得回滚/删减 OEM 功能。
- V1.3.0 已执行（2026-12-19）：地址栏粘贴并转到/搜索、密码
  保存/更新圆角主题窗、收藏选分组+书签栏（拖拽收藏、网站
  信息面板、内部页去文字导航条）、🕶 无痕模式（工具栏按钮/
  Ctrl+Shift+N/深色主题跟随/关窗清除）、主题色移关于页、
  快捷键与手势页+真实鼠标手势、默认浏览器开关/首次提示、
  用户脚本 .user.js 一键安装。见 CHANGELOG V1.3.0 八项。
- V1.2.0 已执行（2026-12-19）：侧栏拖宽、WebDAV 卡收缩、
  书签分组/一键智能分组（学习/代码/AI/购物）、侧栏标签悬停
  滚动提示、密码智能保存多账号填入、历史时间跟踪、历史搜索、
  下载默认 D 盘多线程加速、会话恢复最后关闭状态。
- V1.1.0 已执行（2026-12-19）：主题色换肤、网页翻译、大圆角、
  性能优化、UPX 体积压缩，见已确认功能。国内翻译实测（用户
  没开代理）：Bing 通、Edge 通、Google 不通，引擎定版
  Bing 默认、Edge 备用、Google 仅代理。

## 已确认功能（勿回滚）

- 左侧竖排标签（展开 170px/折叠 52px，状态持久化）、分屏（拖分隔条、
  双击半分、每侧地址条、右键在另一侧打开、主栏跟随当前侧）。
- 主页参考图样式：居中官方图标+标语、搜索胶囊一体化（框内引擎选择）、
  常用站 4 列+添加卡、底部状态胶囊真实计数；主页搜索/常用站当前
  标签打开，只有真人点 target=_blank 才开新标签；常用站 × 立即删除。
- 工具栏扁平圆钮自绘抗锯齿、地址栏胶囊细边、悬停中文 tooltip
  （自绘提示小窗+悬停轮询，不依赖 comctl32；标准 TOOLTIPS 控件
  因未 InitCommonControlsEx 在精简系统创建失败，V1.0.0 同版修复）。
- 书签/历史/下载中心/广告过滤（订阅+元素隐藏+逐站）/用户脚本 GM API/
  密码库 DPAPI/无痕窗口/阅读模式/离线保存/页内查找/网页翻译。
- 书签导入/导出：书签页只有导入/导出按钮（界面不列格式），导入
  内部自动识别 Netscape HTML（Chrome/Edge/Firefox/360/QQ/Via）/
  Chrome Bookmarks JSON/Firefox JSON，合并去重保留文件夹
  （Bookmark.folder）；导出文件类型下拉 HTML（标准 Netscape 含
  文件夹/ADD_DATE）/JSON（Chrome roots 结构）。设置页导入入口
  统一走同一导入。
- 坚果云 WebDAV 自动同步默认开（webdav.auto_sync，设置页开关）：
  填好账号后启动自动同步一次，数据变更约 30 秒防抖后自动
  上传合并（最短间隔 60 秒，不重叠），未填账号静默不报错，
  失败只写日志，设置页显示上次同步时间。数据靠 WebDAV 带走，
  exe 单文件随时可带走。
- 本地备份：设置页底部「数据与关于」导出数据到本地
  （MedianBrowser-backup-日期时间.zip，stored zip 自实现；
  含书签/历史/常用站/脚本/OneTab/设置/订阅，密码库 DPAPI
  加密导出 vault.enc，WebDAV 密码不导出），从本地导入合并
  恢复不删现有数据，密码库仅恢复到空本地库不覆盖。
  本地导入导出都是原格式，不做备份口令修正（用户定版）。
- 云备份版本恢复：设置页 WebDAV 卡「上传云备份」把原格式
  备份 zip 上传到 WebDAV 目录（MedianBrowser-YYYYMMDD-
  HHMMSS.zip）；「云备份恢复」点击展开/收缩（默认收缩一行：
  共 N 个版本·最新时间），展开 PROPFIND 刷新列表（时间/
  大小），每份恢复这个版本/删除（确认后 DELETE）；恢复前
  先自动上传当前云备份（-pre，失败停止恢复），再下载所选
  版本合并恢复不删现有数据。WebDAV 不做导出。未填账号展开
  显示填写提示不报错。
- 内存优化：后台标签挂起（默认开、5 分钟，当前/分屏/播放/下载不挂起，
  边栏变淡+月亮，切回恢复）、限制渲染进程（默认开，重启生效）、
  当前占用显示。
- OneTab：漏斗按钮一键收起全部普通标签释放内存，按时间分组，
  「在此窗口中还原」整组/单个还原，删除单个/整组，重启保留。
- 关于页一键更新（见上）；关于页底部声明框「声明：仅供个人
  学习使用，禁止商用。」（浅黄底细边框，README 同步同一句）。
- 主题色换肤（V1.1.0，V1.3.0 移到关于页）：settings.theme_
  color，关于页预设色+自定义+恢复默认蓝，内部页 CSS 变量、
  自绘 chrome 同步，保存重启保留；无痕窗口深色版跟随。
- 网页翻译（V1.1.0）：右键翻译此页/选中文字、Alt+T 整页逐段、
  恢复原文；Bing 默认（token 缓存 1 小时）、Edge 备用、Google
  仅代理，失败自动切换、全失败明确提示；settings.translate_
  engine/target。
- 大圆角（V1.1.0）：主页卡片 22px 圆角；主菜单自绘大圆角窗+
  阴影+悬停圆角，顺序不变，失败回退原生菜单。
- 性能优化（V1.1.0）：启动预热、图片懒加载、退出清理缓存
  （只清缓存）、当前占用，settings.perf_* 开关保存。
- 体积压缩（V1.1.0）：流水线 UPX --best --lzma 发布，
  version.txt 回填压缩后 sha/size，图标资源保留。
- 书签栏（V1.3.0）：工具栏下一行，标志+文件夹 chip+单个书签
  混排、溢出 »；点星选分组/新建/编辑；地址栏网站信息图标
  点击看面板、拖到书签栏收藏；侧栏标签拖入分组。内部页无
  文字导航条，入口都在主菜单。
- 无痕窗口（V1.3.0）：🕶 按钮/主菜单/Ctrl+Shift+N，深色主题
  跟随，临时 profile 不存历史/Cookie/数据，关窗删目录。
- 鼠标手势（V1.3.0）：settings.mouse_gestures 默认开，右键
  拖动轨迹+方向识别，短拖保留网页右键菜单；快捷键表在
  主菜单「⌨ 快捷键与手势」。
- 默认浏览器（V1.3.0）：注册 HKCU 候选（MedianBrowserHTML），
  关于页开关查 UserChoice，点开系统默认应用设置；首次提示
  一次（settings.default_prompt_shown/never）。
- 用户脚本一键安装（V1.3.0）：.user.js 导航/下载拦截，
  校验头/@name/@match 后圆角窗确认安装，同名更新覆盖，
  普通 .js 不拦截，校验不过不安装可按普通文件下载。
- 防静默失败：窗口先显示、%TEMP%\MedianBrowser.log、中文错误弹窗；
  STATE 访问 try_borrow，不在 Win32 调用期间持借用。

## 工作约定

- 界面改动先贴全页+局部样式图，用户确认后才编译发布。
- 云构建直接发布（用户 2026-12-18 standing 规则），发布后回读
  Release/资产/update 文件核对；服务端校验不等于真机可用，
  真机验证由用户确认。
- 构建失败先读 Actions 真实日志/步骤记录再修，不盲猜。
- 只动 median-browser/ 与本项目流水线，不碰仓库其他项目。

## 已知简化/待验证

- 广告过滤 @@ 例外规则未处理；订阅/脚本变更对新开标签生效；
  页内查找无匹配计数条；密码填充启发式、无自动保存提示；
  微软网页翻译国内可用性未验证。
- V1.1.0 真机待验：换肤全软件变色、右键/Alt+T 翻译与恢复
  原文、自绘主菜单圆角与点外关闭、压缩版启动速度、
  关于页一键更新到 V1.1.0 替换重启。
