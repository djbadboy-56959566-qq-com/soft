#!/bin/sh
# DjSingBox OpenWrt 卸载脚本
# 照 DjMihomo 的 uninstall.sh 的办法抄的。
# 用法: /usr/share/djsingbox/uninstall.sh
# 默认保留数据 (/etc/djsingbox); 加 --purge 连数据一起删

set -e
APP_DIR="/usr/share/djsingbox"
DATA_DIR="/etc/djsingbox"
INIT="/etc/init.d/djsingbox"

echo "== 卸载 DjSingBox =="
[ -x "$INIT" ] && "$INIT" stop >/dev/null 2>&1 || true
"$INIT" disable >/dev/null 2>&1 || true
pkill -f "$APP_DIR/bin/djsbconsole" 2>/dev/null || true
pkill -f "$APP_DIR/bin/sing-box" 2>/dev/null || true
sleep 1
rm -f "$INIT"
rm -rf "$APP_DIR"
# 清 LuCI 缓存, 让菜单项随卸载消失
rm -f /tmp/luci-indexcache 2>/dev/null
rm -rf /tmp/luci-modulecache 2>/dev/null
if [ "$1" = "--purge" ]; then
  rm -rf "$DATA_DIR"
  echo "已删除程序和数据 ($DATA_DIR)"
else
  echo "已删除程序, 数据保留在 $DATA_DIR (重装可继续用; 彻底删除请加 --purge)"
fi
echo "卸载完成。"
