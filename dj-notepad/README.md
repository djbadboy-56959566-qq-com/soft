# Dj记事本

Windows 单文件记事本，单个 exe 运行，不用安装。笔记数据压缩保存在 exe 本体里，拷贝这一个文件就带走全部笔记。

当前版本：**V1.3**，下载见 [Releases](https://github.com/djbadboy-56959566-qq-com/soft/releases/tag/dj-notepad-v1.3)。

联系方式 TG: [@djkyc](https://t.me/djkyc)

## 功能

- 多标签记事，顶部大标签栏，支持新建 / 重命名 / 复制 / 关闭 / 左右移动，Ctrl+Tab 切换
- 分类管理：新建、重命名、删除分类，标签归入分类，按分类筛选
- 代码编辑高亮、行号、米色底
- 编码切换：UTF-8 / GBK / UTF-16 LE / UTF-16 BE，导入文件自动识别编码
- 跨标签搜索（Ctrl+Shift+F），当前标签查找 / 替换（Ctrl+F / Ctrl+H）
- 导出 TXT / PDF 两种格式（Ctrl+Shift+S）
- 备份数据 / 恢复数据（.djbak，LZMS 最大压缩；兼容导入悟空记事本 .wkbak 备份）
- 标签密码与全局密码保护（PBKDF2 + ChaCha20 + HMAC 真加密，密码忘记无法恢复）
- 在线更新：帮助菜单「检查更新」，自动下载、校验 SHA256、保留笔记数据替换并重启
- 关闭窗口 / 关机时自动保存

## 在线更新机制

程序默认读取本仓库的 `dj-notepad/update/version.txt`：

```
1.3
https://github.com/djbadboy-56959566-qq-com/soft/releases/download/dj-notepad-v1.3/DjNotepad.exe
<exe 的 SHA256>
```

第一行版本号，第二行 exe 下载地址，第三行可选 SHA256 校验。发新版时更新这个文件并发布新的 Release 即可。更新地址也可在程序「帮助 → 设置更新地址」里改成自己的服务器。

## 构建

源码是单个 C++ 文件（原生 Win32，无第三方库），Windows 10/11 64 位。

用 zig（推荐，任意平台交叉编译）：

```bat
build.bat
```

或手动：

```sh
python make_icon.py
zig c++ -target x86_64-windows-gnu -O2 -s -std=c++17 -municode -DUNICODE -D_UNICODE \
  src/main.cpp src/app.rc -o DjNotepad.exe -Wl,--subsystem,windows \
  -lcomctl32 -lgdi32 -luser32 -lkernel32 -ladvapi32 -lbcrypt -lshell32 -lole32 \
  -lcomdlg32 -lcabinet -lwininet
```

也可以用 mingw-w64 的 g++ + windres，见 build.bat。

## 说明

- exe 未做数字签名，首次运行 SmartScreen 可能提示，点「更多信息 → 仍要运行」。
- 保存时用改名替换方式把数据写回 exe 本体，运行期间同目录可能短暂出现隐藏临时文件，退出自动清理。
- exe 放在只读目录时，数据自动改存 AppData 兜底。
