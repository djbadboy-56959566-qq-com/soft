#!/bin/sh
# DjSingBox OpenWrt .apk 打包脚本 (apk-tools v3, apk v3 格式)
# 照 DjMihomo 的 wrt/apk/DjMihomo/mkapk.sh 的办法抄的, 只改了名字/版本/端口。
# 用法: ./mkapk.sh [arm64|armv7|amd64 ...]   默认三个架构都打
# 输出: dist/djsingbox-0.1.3-r0.<openwrt-arch>.apk
# 安装 (路由器上): apk add --allow-untrusted ./djsingbox-0.1.3-r0.<arch>.apk
# 依赖: apk-tools v3 静态二进制 (APK 变量指向它), 由脚本自动下载
# 注意: 必须用 apk-tools v3 (apk mkpkg) 打 v3 包; v2 的拼接 tar.gz 格式
#       在 OpenWrt 25.12+/PonWrt SNAPSHOT (apk-tools 3) 上会报 "v2 package format error"。
# staging 准备 (打之前先备好, 见 README.txt):
#   staging/$tag/djsingbox/bin/djsbconsole  (Go 编译, GOOS=linux GOARCH=arm64/arm/amd64)
#   staging/$tag/djsingbox/bin/sing-box     (sing-box 官方 1.14.6 发布包里的二进制)
set -e
cd "$(dirname "$0")"

VERSION="0.1.4"
PKGREL="r0"
APK_VER="3.0.11-r0"
APK_URL="https://dl-cdn.alpinelinux.org/alpine/edge/main/x86_64/apk-tools-static-${APK_VER}.apk"
APK="${APK:-/tmp/apkstatic3/sbin/apk.static}"
# 签名密钥 (有则签名, 否则打无签名包; 公钥放设备 /etc/apk/keys/ 后可免 --allow-untrusted 安装)
# 注意: 没有自己的密钥就留空打无签名包, 不要借用 DjMihomo 的密钥。
SIGN_KEY="${SIGN_KEY:-keys/djsingbox-sign.key}"

# 1. 准备 apk-tools v3 (静态二进制, x86_64 宿主)
if [ ! -x "$APK" ]; then
  echo "== 下载 apk-tools ${APK_VER} =="
  mkdir -p /tmp/apkstatic3
  curl -fsSL -o /tmp/apk-tools3.apk "$APK_URL"
  tar -xzf /tmp/apk-tools3.apk -C /tmp/apkstatic3 2>/dev/null || true
  APK="/tmp/apkstatic3/sbin/apk.static"
fi
"$APK" --version

# 2. 架构映射: 我们的标签 -> OpenWrt apk arch (必须和设备 /etc/apk/arch 里的值一致)
openwrt_arch() {
  case "$1" in
    arm64) echo "aarch64_cortex-a53" ;;
    armv7) echo "arm_cortex-a7_neon-vfpv4" ;;
    amd64) echo "x86_64" ;;
    *) echo "未知架构: $1" >&2; exit 1 ;;
  esac
}

# 3. 打包一个架构
build_one() {
  local tag="$1"          # arm64 | armv7 | amd64
  local arch
  arch="$(openwrt_arch "$tag")"
  local src="staging/$tag"
  local root="build-apk/$tag"
  local out="dist/djsingbox-${VERSION}-${PKGREL}.${arch}.apk"
  [ -d "$src/djsingbox/bin" ] || { echo "缺少 $src/djsingbox/bin, 先按 README.txt 备好 staging" >&2; exit 1; }

  echo "== 打包 $tag -> $arch =="
  rm -rf "$root"
  mkdir -p "$root/usr/share/djsingbox" "$root/etc/init.d"

  # 程序文件 (按装机后的路径摆)
  cp -r "$src/djsingbox/bin" "$root/usr/share/djsingbox/"
  cp "$src/uninstall.sh" "$root/usr/share/djsingbox/uninstall.sh"
  cp "$src/djsingbox.init" "$root/etc/init.d/djsingbox"
  chmod 755 "$root/usr/share/djsingbox/bin/djsbconsole" "$root/usr/share/djsingbox/bin/sing-box" \
            "$root/usr/share/djsingbox/uninstall.sh" "$root/etc/init.d/djsingbox"

  # LuCI 界面 (架构无关, 三个包都带): 经典 Lua controller + 模板,
  # 兼容所有 OpenWrt LuCI (15.05~24.10/SNAPSHOT, 含 ImmortalWrt)。
  # 文件在 luci/ 下: controller/djsingbox.lua, view/djsingbox/status.htm
  mkdir -p "$root/usr/lib/lua/luci/controller" "$root/usr/lib/lua/luci/view/djsingbox"
  cp luci/controller/djsingbox.lua "$root/usr/lib/lua/luci/controller/djsingbox.lua"
  cp luci/view/djsingbox/status.htm "$root/usr/lib/lua/luci/view/djsingbox/status.htm"

  # post-install: 建数据目录, 开机自启 + 启动
  cat > "$root/.post-install" <<'EOF'
#!/bin/sh
DATA_DIR="/etc/djsingbox"
INIT="/etc/init.d/djsingbox"
mkdir -p "$DATA_DIR"
[ -x "$INIT" ] && "$INIT" enable
[ -x "$INIT" ] && "$INIT" start
# 让 LuCI 立即认出新菜单 (清 dispatcher 缓存, 不用重启 uhttpd)
rm -f /tmp/luci-indexcache 2>/dev/null
rm -rf /tmp/luci-modulecache 2>/dev/null
EOF
  # pre-deinstall: 停服务 + 关自启 (数据 /etc/djsingbox 不在包里, 卸载后保留)
  cat > "$root/.pre-deinstall" <<'EOF'
#!/bin/sh
INIT="/etc/init.d/djsingbox"
APP_DIR="/usr/share/djsingbox"
[ -x "$INIT" ] && "$INIT" stop >/dev/null 2>&1 || true
[ -x "$INIT" ] && "$INIT" disable >/dev/null 2>&1 || true
pkill -f "$APP_DIR/bin/djsbconsole" 2>/dev/null || true
pkill -f "$APP_DIR/bin/sing-box" 2>/dev/null || true
# 清 LuCI 缓存, 让菜单项随卸载消失
rm -f /tmp/luci-indexcache 2>/dev/null
rm -rf /tmp/luci-modulecache 2>/dev/null
EOF
  chmod 755 "$root/.post-install" "$root/.pre-deinstall"

  mkdir -p dist
  # 签名: 有 keys/djsingbox-sign.key 就签名 (公钥放设备 /etc/apk/keys/ 后可免 --allow-untrusted)
  local sign_args=""
  [ -f "$SIGN_KEY" ] && sign_args="--sign-key $SIGN_KEY"
  # 注意: -I 用 apk v3 字段名 (name/version/description), 不是 v2 的 pkgname/pkgver/pkgdesc
  "$APK" mkpkg \
    -F "$root" \
    -o "$out" \
    $sign_args \
    -I "name:djsingbox" \
    -I "version:${VERSION}-${PKGREL}" \
    -I "arch:${arch}" \
    -I "description:DjSingBox - sing-box console, simple proxy with subscription, direct at home and proxy abroad" \
    -I "url:https://github.com/djbadboy-56959566-qq-com/soft" \
    -I "license:GPL-3.0-only" \
    -I "origin:djsingbox" \
    -I "maintainer:djkyc" \
    -s "post-install:$root/.post-install" \
    -s "pre-deinstall:$root/.pre-deinstall"
  rm -f "$root/.post-install" "$root/.pre-deinstall"
  ls -lh "$out"
}

if [ "$#" -eq 0 ]; then set -- arm64 armv7 amd64; fi
for t in "$@"; do build_one "$t"; done
echo "== 完成 =="
ls -lh dist/
