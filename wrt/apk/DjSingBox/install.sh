#!/bin/sh
# DjSingBox v0.1.3 OpenWrt 安装脚本
# 照 DjMihomo 的 install.sh 的办法抄的, 只改了名字/端口。
# 用法: 解压后在解压目录里执行 ./install.sh
# 安装位置: 程序 /usr/share/djsingbox, 数据 /etc/djsingbox
# 卸载: /usr/share/djsingbox/uninstall.sh

set -e

APP_DIR="/usr/share/djsingbox"
DATA_DIR="/etc/djsingbox"
INIT="/etc/init.d/djsingbox"

echo "== DjSingBox v0.1.3 OpenWrt 安装 =="

# 1. 检查架构, 选对二进制
ARCH="$(uname -m)"
case "$ARCH" in
aarch64|arm64) BIN_ARCH="arm64";;
armv7*|armv6*) BIN_ARCH="armv7";;
x86_64|amd64) BIN_ARCH="amd64";;
*) echo "不支持的架构: $ARCH (仅支持 arm64/armv7/x86_64)"; exit 1;;
esac
echo "检测到架构: $ARCH -> $BIN_ARCH"

# 2. 停掉旧服务 (覆盖安装时)
if [ -x "$INIT" ]; then
  "$INIT" stop >/dev/null 2>&1 || true
fi
# 杀掉残留进程 (按完整路径, 避免误杀)
pkill -f "$APP_DIR/bin/djsbconsole" 2>/dev/null || true
pkill -f "$APP_DIR/bin/sing-box" 2>/dev/null || true
sleep 1

# 3. 装程序文件
mkdir -p "$APP_DIR/bin"
cp "bin/djsbconsole-$BIN_ARCH" "$APP_DIR/bin/djsbconsole"
cp "bin/sing-box-$BIN_ARCH" "$APP_DIR/bin/sing-box"
chmod 755 "$APP_DIR/bin/djsbconsole" "$APP_DIR/bin/sing-box"
echo "程序文件已装到 $APP_DIR"

# 4. 数据目录 (覆盖安装不清空, 保留订阅和配置)
mkdir -p "$DATA_DIR"
if [ ! -f "$DATA_DIR/settings.json" ]; then
  echo "数据目录已建: $DATA_DIR (首次启动自动生成默认设置)"
else
  echo "保留现有数据: $DATA_DIR"
fi

# 5. init 脚本 + 开机自启
cp djsingbox.init "$INIT"
chmod 755 "$INIT"
"$INIT" enable
echo "已安装 init 脚本, 开机自启已开启"

# 6. 卸载脚本
cp uninstall.sh "$APP_DIR/uninstall.sh"
chmod 755 "$APP_DIR/uninstall.sh"

# 7. 启动
"$INIT" start
sleep 2
if pgrep -f "$APP_DIR/bin/djsbconsole" >/dev/null; then
  echo ""
  echo "安装完成! 控制台: http://$(uci get network.lan.ipaddr 2>/dev/null || hostname -I | awk '{print $1}'):19091"
  echo "sing-box Clash API: 19090, 混合端口: 17890"
  echo "首次使用: 打开控制台, 在里添加订阅, 打开代理开关。"
else
  echo "警告: 控制台没有跑起来, 看日志: logread -e djsingbox"
  exit 1
fi
