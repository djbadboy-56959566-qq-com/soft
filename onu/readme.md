收集光猫工具

https://github.com/dellzou/Huawei_V175_Flashing_Software_and_Tutorial

https://github.com/inonzi/fiberhome-auto-flash

https://github.com/33646341/ModemCommander

https://github.com/qiudz/zte-f7015tv3-telnet-solidify

https://github.com/KDEV3003/ONTproject

- [UNG220Z 光猫凭据提取工具（Windows 单文件版）](UNG220Z/) —— 基于 prince90s/ung220z-tool 改造, 带签名的 exe

UNG220Z.exe 使用说明
======================================================================

单文件，Windows 10/11 x64 直接运行，不需要装 Python，不需要 pip 依赖。
适用设备：UNG220Z（九联 / Unionman 中国移动光猫）。

【怎么用】

  方式一：双击 UNG220Z.exe，按提示依次输入
          ① 光猫地址（默认 192.168.1.1）
          ② 用户名（默认 user）
          ③ 密码 —— 印在光猫背面贴纸上「用户名：user  密码：xxxxxxxx」

  方式二：命令行带参数，跳过交互

      UNG220Z.exe -i 192.168.1.1 -u user -p "你的密码"
      UNG220Z.exe -i 192.168.1.1 -u user -p "你的密码" --no-browser

  可选参数
      -i, --ip              光猫地址，默认 192.168.1.1
      -u, --user            用户名，默认 user
      -p, --password        密码，不填则交互输入
      --telnet-user         Telnet 用户名，默认 CMCCAdmin
      --telnet-password     Telnet 口令（部分机型与 Web 口令不同）
      --no-browser          不开浏览器，纯 HTTP 请求
      --no-release          不尝试释放残留 Web 会话
      --unlock              Web 被单会话锁占住时重启 httpd 解锁

  运行结果：控制台打印凭据汇总表，并在 exe 同目录生成 ung220z_<日期>_<时间>.log。
  口令每 15 分钟轮换一次，取不到就重跑一遍。

【输出内容】

  Telnet / root shell、Web 超管、Web 普通用户、PPPoE 宽带账号、Linux root、各 SSID 的 WiFi 密码。


======================================================================
数字签名
======================================================================

UNG220Z.exe 已带 Authenticode 签名（SHA-256 摘要 + RFC3161 时间戳）：

  签名者    CN=UNG220Z Tools, O=UNG220Z, C=CN
  证书指纹  EA3DF6BA923D90569A75C67F98A890F8DC45DFD8
  有效期    至 2036-12-02
  时间戳    DigiCert SHA256 RSA4096 Timestamp Responder

这是自签证书（本机生成的 CA），不是花钱买的 OV/EV 代码签名证书，所以：

  * 本机已经装好了根证书，签名状态就是「有效」。
    右键 exe → 属性 → 数字签名，能看到签名者和时间戳。
  * 拿到别的电脑上，要先装 cert\UNG220Z.cer 才会显示有效，
    否则是「已签名但不受信任」（不是未签名）。

验证命令：

  PowerShell>  Get-AuthenticodeSignature .\UNG220Z.exe | fl Status,SignerCertificate,TimeStamperCertificate
  cmd>         signtool verify /pa UNG220Z.exe

【在别的电脑上让签名变成「有效」】

  把 cert\UNG220Z.cer 和 安装证书.bat 一起拷过去，
  右键 安装证书.bat → 以管理员身份运行（会装进本机「受信任的根」和「受信任的发布者」）。

  也可以手动：双击 cert\UNG220Z.cer → 安装证书 → 本地计算机 →
  「将所有的证书都放入下列存储」→ 受信任的根证书颁发机构。

【签名是怎么加上去的】

  签名.bat（用 PowerShell 实现，tools\signtool.exe 做实际签名）
  私钥非导出，留在本机 CurrentUser\My 证书库，指纹 EA3DF6BA…，所以没有 .pfx 文件。

  重新编译并签名：build.bat（最后会自动调 签名.bat）
  只重签名：签名.bat UNG220Z.exe

  说明：签名必须在打包之后做。如果私钥丢了（重装系统、换电脑），
  签名.bat 会报「证书不在证书库里」，那时需要生成一套新证书并重新分发 .cer。

【关于杀软和 SmartScreen】

  签名能消掉「未知发布者」，但 SmartScreen 的「已保护你的电脑」还取决于
  文件信誉/下载量，自签证书不能完全绕过；新编译的文件前几次仍可能提示，
  点「更多信息 → 仍要运行」即可。


======================================================================
相比 GitHub 原版（prince90s/ung220z-tool）的改动
======================================================================

  1. 去掉 openssl 命令行依赖。原版靠 subprocess 调 openssl 校验 /etc/shadow，
     Windows 上根本没有 openssl，root 口令这一项一定空转。
     现改为纯 Python 实现 SHA-256/SHA-512 crypt，已与 passlib 参考实现
     逐字节比对通过（$5$ 43 位、$6$ 86 位全部命中）。
  2. 修正带 rounds= 参数的哈希解析。原版用 split("$")[2] 取盐，
     遇到 $6$rounds=10000$salt$hash 会直接取错。
  3. 修正命令回显剥离。原版用 cmd[:24] 子串匹配删第一行，
     导致 `id` 的输出 uid=0(root) 被自己吃掉；现改为整行精确比对。
  4. 控制台强制 UTF-8，管道/重定向下中文不再变 GBK 乱码。
  5. 日志写到 exe 所在目录，双击运行时不会因为工作目录乱跑找不到日志。
  6. 退出前停留等待回车，双击运行不会一闪而过；异常统一捕获后提示。
  7. Authenticode 数字签名 + 时间戳。


【注意事项】

  * 只用于你自己的设备。未经授权对他人设备操作属于违法行为。
  * 需要电脑先连上这台光猫的网络（有线或 WiFi 都行）。
  * 首次运行若被 Defender / SmartScreen 拦截：选「更多信息 → 仍要运行」。


【文件清单】

  UNG220Z.exe      主程序（已签名）
  UNG220Z.py       源码（改造版，可直接 python 运行）
  cert\UNG220Z.cer 公钥证书，给别的电脑装信任用
  安装证书.bat     管理员运行，把证书装进本机受信任存储
  签名.bat / 签名.ps1  重新签名
  tools\signtool.exe   签名工具
  build.bat        从源码重新打包并自动签名

