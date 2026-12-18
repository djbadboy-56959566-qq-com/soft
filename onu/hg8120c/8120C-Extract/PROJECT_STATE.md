# 8120C-Extract 项目状态

- 仓库位置：soft 仓库 `onu/hg8120c/8120C-Extract/`，与 telnet 版 `hg8120c_auto.py` 同属 HG8120C 项目，Release 标签 `hg8120c-v<版本>`，只保留最新一版，旧 telnet 工具包随新版一并保留在 Release 资产中。
- 当前版本：v1.2.0。Windows x64 单文件 console exe，Rust 标准库，无第三方依赖。
- 功能基线：只保存换猫十一样（LOID、LOID 密码、SN 双形式、MAC、Vendor ID、Equipment ID、硬件版本、软件版本、上网 VLAN、IPTV VLAN、超密账号密码）加原机信息段（型号、管理 IP、PON 模式/状态、ONT ID、收发光功率、全部业务 VLAN、普通账号）。不要恢复全站爬取、页面摘录或脱敏汇总文件。
- 超密规则：账号默认 telecomadmin，登录成功后把用户输入的超级密码保存到本机输出文件；useradmin 登录时第 11 项标未获取，普通密码保存到原机信息段。窗口始终脱敏显示。
- 安全规则：只登录尝试一次；除登录 POST 外只读 GET；输出文件含完整凭据，禁止外发，禁止把真实 LOID/密码/SN/MAC 写进仓库、记忆或聊天。
- 发布：独立流水线 `.github/workflows/hg8120c-extract.yml`，只在 `onu/hg8120c/8120C-Extract/**` 或流水线本身变更时云构建、模拟测试并直接发布，只清理 `hg8120c-*` 旧 Release，不动其他项目。
- 验证：模拟光猫 28 项检查通过；Windows exe 已在 Wine 下对模拟光猫实际运行并写出文件。v1.2 真实 HG8120C 运行待用户确认。
