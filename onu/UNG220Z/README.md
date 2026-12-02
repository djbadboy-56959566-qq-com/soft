# UNG220Z 凭据提取工具（Windows 单文件版）

针对 **UNG220Z（九联 / Unionman 中国移动光猫）** 的一键凭据提取工具。基于
[prince90s/ung220z-tool](https://github.com/prince90s/ung220z-tool)（MIT）改造，
产出 **Windows 单文件 exe**，不装 Python、不装依赖，双击即用。

> ⚠️ 仅用于**你自己的设备**：找回自己忘记的管理密码、迁移宽带配置或安全自查。
> 未经授权对他人设备使用属于违法行为。

## 能拿到什么

走 Telnet 通道直接读设备配置库（`sidbg 1 DB decry`），拿到**当下有效**的全部凭据：

- **逻辑ID（Loid，宽带注册号）** 及 Loid 密码
- Web 超管 / Web 普通用户
- Telnet / root shell 口令（`TS_UPwd`）
- PPPoE 宽带账号密码
- Linux root（`/etc/shadow` 比对常见出厂口令）
- 各 SSID 的 WiFi 密码

Loid 的取法是全库匹配 `loid` 字段：先剔除 `LoidEnable` / `LoidMode` /
`LoidStatus` / `LoidType` 这类开关项，优先取字段名正好是 `Loid` / `LogicID` 的值，
命不中再退回 `Loid` / `LOID` / `LogicID` / `RegAccount` 单值键。少数固件不存明文
逻辑ID，此时只会打印一行 `未从配置库中读到 Loid`。

光猫 Web 登录口令由 TR-069 定期轮换（约 15 分钟），本工具不依赖 Web 会话，
取不到就重跑一遍。

## 下载

到 Releases 页下载 `UNG220Z.exe`（已带 Authenticode 签名 + 时间戳），双击运行。

## 用法

双击运行，按提示输入：

```
① 光猫地址 [192.168.1.1]
② 用户名 [user]
③ 密码（输入时不显示）
```

用户名和密码印在光猫**背面贴纸**上，形如「用户名：user  密码：xxxxxxxx」。

命令行跳过交互：

```bat
UNG220Z.exe -i 192.168.1.1 -u user -p "你的密码"
UNG220Z.exe -i 192.168.1.1 -u user -p "你的密码" --no-browser
```

| 参数 | 说明 |
|---|---|
| `-i, --ip` | 光猫地址，默认 `192.168.1.1` |
| `-u, --user` | 用户名，默认 `user` |
| `-p, --password` | 密码，不填则交互输入 |
| `--telnet-user` | Telnet 用户名，默认 `CMCCAdmin` |
| `--telnet-password` | Telnet 口令（部分机型与 Web 口令不同） |
| `--no-browser` | 不开浏览器，纯 HTTP 请求 |
| `--no-release` | 不尝试释放残留 Web 会话 |
| `--unlock` | Web 被单会话锁占住时重启 httpd 解锁 |

运行后在 exe 同目录生成两个文件：

```
ung220z.txt                 本次提取结果清单（纯文本，方便复制粘贴）
ung220z_<日期>_<时间>.log   完整运行日志
```

## 相比上游的改动

1. **去掉 openssl 命令依赖**。上游用 `subprocess` 调 `openssl passwd` 校验 `/etc/shadow`，
   Windows 上没有 openssl，root 口令这一项必然空转。改为纯 Python 实现
   SHA-256 / SHA-512 crypt，并与 passlib 参考实现逐字节比对通过
   （`$5$` 43 位、`$6$` 86 位全部命中）。
2. **修正 `rounds=` 哈希解析**。上游用 `split("$")[2]` 取盐，遇到
   `$6$rounds=10000$salt$hash` 会取错。
3. **修正命令回显剥离**。上游用 `cmd[:24] in lines[0]` 子串匹配删首行，
   导致 `id` 的输出 `uid=0(root)` 被自己吃掉；改为整行精确比对。
4. **控制台强制 UTF-8**，管道 / 重定向下中文不再变 GBK 乱码。
5. **日志写到 exe 同目录**，双击运行时不会因工作目录变化找不到日志。
6. **退出前停留等待回车**，双击运行不会一闪而过；异常统一捕获后提示。
7. **Authenticode 数字签名 + RFC3161 时间戳**。
8. **新增逻辑ID（Loid / 注册宽带号）提取**，并把整份结果另存为同目录 `ung220z.txt`。

## 签名

```
签名者    CN=UNG220Z Tools, O=UNG220Z, C=CN
指纹      EA3DF6BA923D90569A75C67F98A890F8DC45DFD8
有效期    至 2036-12-02
时间戳    DigiCert SHA256 RSA4096 Timestamp Responder
```

自签证书，不是 OV/EV。本机装好根证书即显示「有效」；换机器需要先装
`cert/UNG220Z.cer`（右键「安装证书」→ 本地计算机 → 受信任的根证书颁发机构，
或运行 `安装证书.bat`）。SmartScreen 的「已保护你的电脑」取决于文件信誉，
自签证书消不掉。

## 构建

需要 Python 3.10+（勾选 Add to PATH）。

```bat
build.bat             :: 建虚拟环境 → 装 PyInstaller → 打包 → 自动调用签名
签名.bat UNG220Z.exe  :: 只重新签名（需要本机证书库里有对应私钥）
```

签名依赖 `signtool.exe`（Windows SDK 或
`Microsoft.Windows.SDK.BuildTools` NuGet 包里取），签名逻辑见 `签名.ps1`。

## 目录

```
UNG220Z.py        源码（改造版，也可直接 python UNG220Z.py 运行）
build.bat         一键打包 + 签名
签名.bat          重新签名的入口
签名.ps1          签名逻辑
使用说明.txt      面向使用者的完整说明
LICENSE           上游 MIT 许可证
cert/UNG220Z.cer  公钥证书，给其他机器装信任用
```

## 许可

上游 [prince90s/ung220z-tool](https://github.com/prince90s/ung220z-tool) 为 MIT
（Copyright (c) 2026 Hut-hzf），本目录改动同样以 MIT 发布，见 `LICENSE`。
