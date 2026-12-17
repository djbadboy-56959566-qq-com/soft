# Flectar Mail Lite

基于 Flectar Mail 官方源码的精简版，非官方版。去掉日历、通讯录、文件浏览、AI、拼写检查、PDF 预览、OpenPGP、官方跨设备同步、导入、配置文件分组等；加上国内邮箱预设、验证码置顶、到期红标、WebDAV 备份同步、Telegram/微信新邮件推送、附件自动下载、在线更新。只留简体中文和英文，主题默认绿。

## 下载安装（免安装包）

当前发布 Flectar-Mail-Lite-v0.1.0：https://github.com/djbadboy-56959566-qq-com/soft/releases/tag/flectar-mail-lite-v0.1.0

Release 里 8 个包按系统选一个：

- Windows x64 / arm64 ZIP：解压直接运行。未代码签名，SmartScreen 提示时选「仍要运行」。
- macOS Apple Silicon / Intel ZIP：解压把 App 拖到应用程序。未做 Apple 公证，第一次右键点 App 选「打开」。
- Linux x64 / arm64 AppImage：chmod +x 后运行。未签名。
- Android arm64 APK：已用自有密钥签名，可直接安装。包名 com.flectar.mail.lite，和官方版本并存，不能覆盖升级官方版本。
- iOS arm64 IPA：未签名，只能用自己的 Apple ID 侧载（AltStore 等），不能直接安装。

## 常用设置在哪

- 添加账号：设置-账户，QQ/163/126/新浪/2925 预设填授权码即可，2925 默认仅收信。
- WebDAV 备份同步：设置-存储最上面，下拉选坚果云 / InfiniCLOUD / 自建，填账号和应用密码（坚果云要用应用密码，不是登录密码），点「备份到 WebDAV」；另一台填一样的地方点「从 WebDAV 恢复」。手机和电脑指向同一处即可同步账号和设置，邮件本身不同步。
- 新邮件推送：设置-通知，填 Telegram Bot Token + Chat ID，或微信推送地址（自建或第三方都可以）+ Token，点发送测试推送。
- 在线更新：设置-关于，自动检查开关 + 立即检查更新，走加速下载，自动覆盖保留数据。
- 主题色：点顶栏右上 Ⓓ，或设置-常规-外观。
