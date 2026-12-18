# 8120C-Extract v1.2

华为 HG8120C 光猫换猫数据提取工具，Windows 单文件 exe，只读运行，不修改光猫设置。

它只保存换猫必需的十一样，再加一段原机信息：

1. LOID
2. LOID 密码
3. SN（十六进制和字母两种形式）
4. MAC
5. Vendor ID
6. Equipment ID
7. 硬件版本
8. 软件版本
9. 上网 VLAN
10. IPTV VLAN
11. 超密账号和超级密码

原机信息段：原机型号、管理 IP、PON 模式、PON 状态、ONT ID、接收/发送光功率、全部业务 VLAN、普通账号 `useradmin`。

## 用法

1. 电脑网线直连光猫，关 WiFi；有线网卡设 `192.168.1.2 / 255.255.255.0`，网关 `192.168.1.1`。
2. 双击 `8120C-Extract.exe`。
3. 账号直接回车默认 `telecomadmin`，密码填超级密码；登录成功后超级密码会保存到本机输出文件。
4. 只有标签上的普通账号时，账号输入 `useradmin`。普通账号网页里读不到超密，第 11 项会标“未获取”，普通密码则会保存到原机信息段。
5. 结果保存在 exe 同目录的 `8120C-11items-local-only.txt`。窗口只脱敏显示；文件含完整 LOID、密码和超密，不要外发。

只登录尝试一次，失败不重试，避免账号锁定。仅用于本人拥有或经授权管理的设备。

## 说明

- Rust 标准库实现，单个 console exe，无第三方依赖。
- 除华为登录的两次 POST 外全部只读 GET，只抓取十一样和原机信息需要的少数页面，不全站爬取。
- 与同目录的 telnet 版 `hg8120c_auto.py` 互补：本工具走 Web 管理页，不需要开 23 端口；telnet 版能从配置里读超管和 PPPoE，但需要 23 端口开放。
- 构建：`cargo build --release`（Windows x64）。模拟光猫测试：`bash tests/run_mock_test.sh`。
