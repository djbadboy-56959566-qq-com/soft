# Median Browser Windows 变更记录

## V1.0.0 OEM 基线版 — 2026-12-19（同版云备份版本恢复，不升版本号）

用户定版：本地导入导出都是原格式，不做备份口令修正；WebDAV
不用导出，只做云备份恢复管理。设置页坚果云 WebDAV 卡增加
「上传云备份」（原格式备份 zip 上传到 WebDAV 目录，文件名
MedianBrowser-YYYYMMDD-HHMMSS.zip）；「云备份恢复」点击
展开/收缩，默认收缩只显示一行（共 N 个版本·最新时间），
展开时 PROPFIND 刷新列表（时间/大小），每份可「恢复这个
版本」「删除」（删除需确认，WebDAV DELETE）；恢复前先自动
上传一份当前云备份（-pre 后缀，失败则停止恢复），再下载所选
版本合并恢复（复用本地导入合并逻辑，不删现有数据），结果
提示。未填账号时展开显示填写提示不报错。自动同步默认开、
声明、单文件系统目录等 OEM 功能全保留，其他不动。
验证：logic 自测 17 项（新增云备份文件名解析/PROPFIND 列表
解析排序），本地编过、导入表干净。同版本号在线更新不会
提示，需手动下载覆盖。

## V1.0.0 OEM 基线版 — 2026-12-19（同版自动同步+本地备份+书签导入导出）

在数据改存系统目录基础上同版增加（OEM 功能全保留，声明保留）：
1. 坚果云 WebDAV 自动同步默认开启（设置页开关）：填好账号后
   启动时自动同步一次，数据变更后约 30 秒防抖自动上传合并
   （最短间隔 60 秒、不重叠），未填账号不报错刷屏，失败只写
   日志，设置页显示上次同步时间。exe 单文件随时可带走，
   数据靠 WebDAV 同步。
2. 本地备份：设置页底部「数据与关于」增加导出数据到本地/
   从本地导入恢复。备份文件 MedianBrowser-backup-日期时间.zip
   （stored zip 自实现，含书签/历史/常用站/脚本/OneTab/设置/
   订阅规则，密码库 DPAPI 加密导出，WebDAV 密码不导出）；
   导入合并恢复不删现有数据，密码库仅恢复到空本地库。
3. 书签导入/导出：书签页加导入书签/导出书签按钮（界面不列
   格式清单），导入内部自动识别 Netscape HTML（Chrome/Edge/
   Firefox/360/QQ/Via 通用）、Chrome Bookmarks JSON、Firefox
   bookmarks JSON，合并去重保留文件夹；导出时文件类型下拉
   选 HTML（标准 Netscape 结构含文件夹/添加日期）或 JSON
   （Chrome roots 结构），别的浏览器可直接导入。设置页导入
   入口统一走同一导入。
验证：logic 自测 15 项（新增书签文件夹解析/HTML+JSON 导出/
zip 往返校验），Chrome/Firefox JSON 样本解析实测，本地编过。
同版本号在线更新不会提示，需手动下载覆盖。

## V1.0.0 OEM 基线版 — 2026-12-19（同版数据改存系统目录，不升版本号）

用户选定：数据改存系统目录 `%LOCALAPPDATA%\MedianBrowser`
（data.json/profile/offline/subscriptions），exe 旁边不再产生
任何文件/文件夹。首次运行若旧 `MedianBrowser.data`（exe 旁或
旧回退位置 %LOCALAPPDATA%\MedianBrowser.data）有数据且系统
目录无数据，自动复制迁移并写日志，旧文件夹不自动删除（用户
手动删），之后只用系统目录。设置页/关于页/README 数据位置
说明同步。声明保留，OEM 功能全保留，其他功能样式不动。
同版本号在线更新不会提示，需手动下载覆盖。

## V1.0.0 OEM 基线版 — 2026-12-19（同版加声明，不升版本号）

关于页底部加浅黄底细边框声明框：「声明：仅供个人学习使用，
禁止商用。」仓库 README 同步加同一句。其他功能样式不动，
OEM 功能全保留。同版本号在线更新不会提示，需手动下载覆盖。

## V1.0.0 OEM 基线版 — 2026-12-19（同版修复悬停提示，不升版本号）

用户定版：V1.0.0 设为 OEM 基线版，以后发布的版本都要在它
基础上、保留它全部功能，只增加功能或修正不足，不得回滚/删减
OEM 功能。下一版本规划（未执行）：主题色换肤（Theme Color/
Primary Color/Accent Color，CSS 变量）、网页翻译（Bing 默认/
Edge 备用/Google 仅代理时，右键+Alt+T）。

同版修复：工具栏悬停提示真机不显示。根因是标准 TOOLTIPS
控件未调用 InitCommonControlsEx，在精简版 Windows 上创建失败
被静默跳过。改自绘提示小窗+100ms 悬停轮询（不依赖
comctl32），停约 0.5 秒在按钮下方弹白底细边框中文提示，
移开消失、不挡点击；收藏星提示随状态「收藏此页/取消收藏」，
侧栏「折叠侧栏/展开侧栏」。同时动态调用
InitCommonControlsEx 并写日志。其他功能样式不动。
同版本号在线更新不会提示，需手动下载覆盖。

## V1.0.0 — 2026-12-19（首版：内存优化+一键更新+OneTab+悬停提示）

版本号统一为 1.0.0（Cargo.toml + 程序内 VERSION）。成品
849,408 字节单 exe 无伴随 DLL，
sha256 `ef15291f60c5cc23bcad663f1844b3a06829521b797b86f3d147e5d668281019`，
留在 target/ 未覆盖交付版、未发布 GitHub。本程序为非官方 Windows 版。

1. 内存优化：设置同步页新增「内存优化」卡片——后台标签挂起开关
   （默认开）、挂起时间 1/5/15/30 分钟（默认 5）、限制渲染进程开关
   （默认开，`--renderer-process-limit=4`，重启生效）、当前占用行
   （本进程 + WebView2 子进程工作集合计，读不到时提示看任务管理器）。
   真实实现 ICoreWebView2_3 TrySuspend/Resume：30 秒定时检查，
   当前标签/分屏两侧/播放声音（IsDocumentPlayingAudio）/有进行中
   下载的标签不挂起；挂起标签边栏变淡+月亮标记，切回自动恢复；
   挂起/恢复写日志。设置存 data.json，新字段带默认值兼容旧数据。
2. 关于页一键更新：关于弹窗改为内部关于页（官方图标、Median
   Browser、v1.0.0、检查更新按钮）。后台拉
   median-browser/update/version.txt（version=/url=/sha256=/size=），
   三条加速线路（gh-proxy.com/ghfast.top/ghproxy.net 前缀）+直连
   轮换；发现新版显示版本号+一键更新安装，下载进度（百分比+线路名）
   回页面显示，失败自动换线；校验大小/SHA256 后写 exe 同目录临时
   文件，旧 exe 改名 .old、新版就位、自动重启，下次启动清理 .old；
   MedianBrowser.data 不动；已最新明确提示，全部失败中文报错。
3. OneTab：工具栏新增蓝色漏斗按钮（分屏与收藏之间，自绘抗锯齿）。
   点击把全部普通网页标签（含分屏右栏）收进 OneTab 并关闭释放
   内存，内部页/主页不收，只剩内部页时保留主页。列表按收起时间
   分组（今天/日期+时间、N 个标签），标题+域名+单个 × 删除，组头
   「在此窗口中还原」+「删除全部」；整组/单个还原后从列表移除；
   数据存 data.json 重启保留；主菜单新增 OneTab 入口，内部页导航
   也有 OneTab/关于入口。
4. 悬停提示：工具栏全部按钮（后退/前进/刷新/主页/分屏/OneTab/
   收藏/下载/主菜单）+边栏折叠/展开按钮加中文 tooltip
   （Win32 TOOLTIPS_CLASS + TTF_SUBCLASS，悬停约 0.5 秒显示，
   折叠/展开文案随状态切换），不遮挡点击。

验证：build.sh 完整编译（仅 linker 提示警告）；logic 单元测试
13 项全过（新增挂起判定、版本比较、update 文件解析、线路轮换、
OneTab 收起/删除、分组日期标签）；旧 data.json（无新字段）解析
兼容实测通过；设置/OneTab/关于/主页四页渲染后 Node 模拟全过
（脚本语法、关键 postMessage、默认开关/进度/分组文案）；导入表
无 WebView2Loader.dll/urlmon/synchronization/winrt-error/psapi/
comctl32（tooltip/内存/时区全走 user32+kernel32 动态加载）。
Wine 本轮环境连已交付的 785,408 版都建不了主窗口（同错误
0x80070578），属环境问题非本轮回归，未能目视验证；防静默失败的
FAIL 日志+中文弹窗路径在 Wine 下实际触发。真机待验：挂起/恢复
实际效果与内存下降、tooltip 显示、OneTab 收起还原、检查更新
（version.txt 尚未发布到仓库时应提示全部线路失败）、一键更新
全流程。

## 清单 6 条轮（2026-12-19，未发布）

用户真机找 bug 后确认样式一次性修：成品 785,408 字节单 exe，
sha256 `824c5075739d6ebc423dde945636af27c373d5811a4ecb3e2d9aec576134ad25`。

1. 抗锯齿：全部自绘（工具栏图标/圆底/侧栏标签/地址栏胶囊/窗格条）
   4x 超采样离屏 + HALFTONE 缩小；地址栏细边、聚焦才蓝边；工具栏左右留白。
2. 主页常用站 × 删除：26px 圆形真按钮，点击立即移除卡片+宿主按
   URL/名称删并保存，刷新/重开不回来，不误打开网站。
3. 主页搜索新标签：根因是搜索跳转触发 NewWindowRequested 被一律开新标签；
   改为宿主导航（主页搜索/常用站/地址栏）后 4 秒内、及非用户触发的
   新窗口请求留在当前标签，真人点 target=_blank 才开新标签，日志记录判定。
4. 分屏（照 Edge 行为复刻）：工具栏 ▦ 开/关，左右两 WebView，
   分隔条拖动调比例（20%–80%）、双击恢复一半，每侧小地址条+关闭钮
   （关一侧另一侧占满），主地址栏/后退前进跟随当前侧（点窗格切换），
   右键链接「在另一侧打开」（ContextMenuRequested 自定义项）。
5. 左侧竖排标签：展开 170px 标题+关闭钮，底部收起钮，收起 52px 只剩
   圆点，状态存 data.json settings.sidebar_collapsed；顶部只留工具栏，
   顺序 后退/前进/刷新/主页/地址栏/分屏/收藏/下载/菜单。
6. 主页按参考图：居中官方深色图标+标题+标语，搜索胶囊一体化
   （框内右侧「百度▾」选择，无蓝色搜索按钮，回车搜索），常用站 4 列
   卡片黑色加粗字形+「＋添加」卡，底部状态胶囊真实计数
   （广告过滤/脚本/下载/坚果云同步状态，同步成功才显示已同步）。

验证：build.sh 完整编译；logic.rs 单元测试 8 项全过（含侧栏宽度/
分屏比例/同标签判定）；主页删除 JS 经 Node 模拟点击验证
（卡片移除+post shortcut_del）；抗锯齿灰阶模拟有中间灰阶过渡像素；
导入表无 WebView2Loader.dll/urlmon/synchronization/winrt-error。
Wine 本轮挂在环境初始化/缺运行时弹窗，未能目视验证；
分屏/侧栏/主页新样式真机效果待用户确认。

## 1.0.0 美化轮（2026-12-19，未发布）

用户真机主页跑通后确认样式，只改外观和图标，功能不动。成品
`MedianBrowser.exe` 756,736 字节（比全功能版 +48,128，主要是图标资源），
单 exe 无伴随 DLL，
sha256 `67d19713b580ce2d4efcf107b91eeb321e9d4d90158034dfbe062ee97d3d58ca`。

- 官方图标：单文件从官方仓库取到 assets/median-browser-icon.svg 与
  512px 官方 PNG，生成 assets/median.ico（16/24/32/48/64/128/256），
  app.rc + zig rc 嵌入 exe 资源 id 1（build.sh 自动处理，图标变更强制重链）；
  窗口类 hIcon + WM_SETICON 大小图标，文件夹/任务栏/标题栏统一官方图标。
- 工具栏：BS_OWNERDRAW 扁平圆钮 34px，GDI 矢量图标（后退/前进/刷新/
  主页/星/下载/菜单/加号/关闭），不靠符号字体；悬停浅蓝圆底、按下深一档、
  后退/前进不可用变灰（CanGoBack/CanGoForward 同步）、已收藏黄星填充。
- 标签圆角化：活动白底+蓝点、非活动灰蓝底、悬停变浅，关闭钮悬停红底；
  标签条底色 #e8ecf3，工具栏白底。
- 地址栏胶囊化：无边框 EDIT + 父窗口自绘胶囊（浅灰底，聚焦白底蓝边），
  占位文字「搜索或输入网址」，14px 微软雅黑 UI。
- 主页蓝色 M 换官方图标内嵌 SVG，内部页导航栏加小图标。
- 自绘控件子类化跟踪悬停/按下/焦点，不持有 STATE 借用跨 Win32 调用；
  不新增静态导入（仍无 WebView2Loader.dll/urlmon/synchronization/winrt-error，
  仅 user32/gdi32 等核心系统 DLL）。
- 验证：build.sh 完整编译；PE 资源确认 RT_ICON 7 尺寸 + 图标组 id 1；
  导入表检查通过。Wine 能启动到「窗口已显示→缺 WebView2 中文询问」
  （日志确认），但 Xvfb 截图为黑屏，未能目视验证自绘效果；
  真机外观（圆钮/标签/胶囊/图标）待用户确认。

## 1.0.0（2026-12-19，全功能版，未发布）

用户确认样式后，按安卓版 Median 功能全做。成品
`MedianBrowser.exe` 708,608 字节，单 exe 无伴随 DLL，
sha256 `318786f723f095a62bfba91f8513ddcb7ef1f344b920068bd0b7b9edce12188c`。

已实现：

- 多标签：新建/关闭/切换/标题同步/新窗口链接开新标签，Ctrl+T/W/L/F/R/D、
  Ctrl+加减缩放；主页搜索框+常用网站增删、搜索引擎选择（百度/Google/Bing/DuckDuckGo）、
  地址栏搜索词自动搜索；书签（☆收藏）/历史持久化；页内查找；缩放；右键菜单保留系统默认。
- 下载中心：WebView2 DownloadStarting 接管，列表/进度/暂停/继续/取消/
  打开文件/打开文件夹/移除记录，保存到系统下载文件夹（设置可改）。
- 广告过滤：内置基础规则（约 45 条域名+元素隐藏）、ABP/hosts 订阅添加与更新
  （规则存 data/subscriptions/ 独立文件）、自定义规则、总开关、逐站开关、
  WebResourceRequested 拦截（403）、元素隐藏注入。
- 用户脚本：粘贴安装/网址安装、启用停用/编辑/删除、@match 注入（document-start），
  GM_getValue/setValue/deleteValue/listValues、GM_xmlhttpRequest（宿主 WinHTTP 代发，
  跨域）、GM_registerMenuCommand（页内脚本菜单按钮）、GM_addStyle、GM_log、GM.* Promise 版。
- 阅读模式（正文提取新标签）、离线保存为本地 HTML（data/offline/）、
  隐私窗口（独立进程+临时 profile，关窗清理，不记历史）、
  本地密码库（DPAPI 加密、手动添加/显示/删除、保存当前页密码、自动填充、
  ChaCha20+口令派生加密备份导出导入合并）。
- 网页翻译（微软翻译整页）、设置页（引擎/下载目录/启动页/恢复标签/清历史/Cookie）、
  导入 Via bookmarks.html（文件选择或粘贴，合并去重）、
  坚果云 WebDAV 同步书签/脚本/常用站/设置（测试连接/上传前合并/下载合并，
  账号密码只存本机、密码 DPAPI 加密）。
- 数据存 exe 同目录 `MedianBrowser.data/`（data.json + profile/ + offline/ +
  subscriptions/）；目录不可写时回退 %LOCALAPPDATA%。
- 保留防静默失败：窗口先显示、分步日志 %TEMP%\MedianBrowser.log、
  中文错误弹窗、缺 WebView2 中文询问补装、try_borrow 防重入。
- 导入表无 WebView2Loader.dll/urlmon/synchronization/winrt-error；
  WinHTTP/DPAPI/文件对话框均为运行时动态加载，不静态导入。

简化/限制（如实记录）：

- 功能面板是内部页面标签（等效面板），不是右侧抽屉动画。
- 广告过滤 @@ 例外规则不处理；逐站开关按页面域名；订阅/脚本新增修改后
  新开标签页生效（已开标签的注入快照不变）；GM 值在已开标签内刷新页面
  可能回到注入时快照（跨标签/重启持久化正常）。
- 页内查找用系统 prompt 输入，无匹配计数高亮条。
- 网页翻译走微软在线整页翻译，需要联网，国内可用性未验证。
- 密码自动填充为启发式找表单框，复杂登录页可能填不上；无保存提示弹窗，
  需手动点主菜单「保存当前页密码」。
- 官方图标仍未嵌入（取图被系统安全检查拦截，未克隆官方仓库、未绕过）。
- 未发布 GitHub、未登记基线、未动其他项目。

验证：

- ./build.sh 完整编译成功；PE32+ x86-64 GUI；导入表检查通过；
  大小 708,608 字节（约 0.68MiB，低于 1.5–3.5MB 目标）。
- 纯逻辑自测 7 项全过（rustc --test src/logic.rs）：地址/搜索归一化、
  规则解析与拦截、元素隐藏选择器、@match、脚本头解析、
  bookmarks.html 解析、SHA-256/ChaCha20 备份加解密往返、WebDAV URL/Basic 认证。
- GM 注入脚本与内部页 JS 经 Node 语法检查；GM 包装器在 Node 模拟
  window/document 下实跑：@match 命中、GM_setValue 发出、菜单命令注册成功。
- Wine 本轮未能运行验证：Wine 环境卡在 wineboot --init（与上一轮相同），
  程序 main 未进入，无日志产生。真实渲染/交互/下载/同步均未验证，
  必须用户真机实测（清单见交付报告）。

## 骨架版（2026-12-18）

398,336 字节：后退/前进/刷新/地址栏 + WebView2 渲染，用户真机打开 Google 成功。
含双击无反应诊断修复与 RefCell 重入 panic 修复，详见 README 历史段落。
