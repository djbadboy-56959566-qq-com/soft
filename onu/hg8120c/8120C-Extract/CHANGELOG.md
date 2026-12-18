# Changelog

## v1.2.0 - 2026-12-18

- 输出精简为换猫十一样：LOID、LOID 密码、SN 双形式、MAC、Vendor ID、Equipment ID、硬件版本、软件版本、上网 VLAN、IPTV VLAN、超密账号密码。
- 新增原机信息段：原机型号、管理 IP、PON 模式、PON 状态、ONT ID、接收/发送光功率、全部业务 VLAN、普通账号。
- LOID 与 LOID 密码按 `stAuthGetLoidPwd` 精确解析，不再混入网页垃圾候选。
- 账号默认 telecomadmin，登录成功后保存超级密码到本机文件；useradmin 登录时超密标未获取。
- 去掉全站爬取、页面摘录和脱敏汇总文件，只生成 `8120C-11items-local-only.txt`，窗口脱敏显示。
- 模拟光猫 28 项检查通过，Windows exe 经 Wine 实测写文件正常。
