HG8120C 换猫数据提取工具 v1.2.0（Web 版，Windows 单文件 exe，只读）。

## 下载哪个

- `8120C-Extract-v1.2.0.exe`：本次新增的 Web 版。双击运行，走光猫 Web 管理页，不需要开 23 端口。
- `HG8120C-Tool-v1.0.zip`：原 telnet 版工具包，保留不删。能从配置里读超管和 PPPoE，但需要光猫 23 端口开放。

## Web 版保存什么

只保存换猫必需的十一样：LOID、LOID 密码、SN（双形式）、MAC、Vendor ID、Equipment ID、硬件版本、软件版本、上网 VLAN、IPTV VLAN、超密账号密码；另加原机信息段：原机型号、管理 IP、PON 模式、PON 状态、ONT ID、接收/发送光功率、全部业务 VLAN、普通账号。

账号直接回车默认 `telecomadmin`，填超级密码登录成功后会保存到本机输出文件 `8120C-11items-local-only.txt`。只有普通账号时输入 `useradmin`，超密一项会标“未获取”。窗口只脱敏显示，输出文件含完整凭据，不要外发。

只登录尝试一次，失败不重试，避免锁定。仅用于本人拥有或经授权管理的设备。

源码与说明见仓库 `onu/hg8120c/8120C-Extract/`。
