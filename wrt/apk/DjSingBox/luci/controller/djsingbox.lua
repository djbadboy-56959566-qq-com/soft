-- DjSingBox LuCI 控制器
-- 照 DjMihomo 的 luci/controller/djmihomo.lua 的办法抄的, 只改了名字/端口。
-- 兼容性: 经典 Lua controller 注册菜单, 覆盖所有 OpenWrt LuCI 版本
-- (15.05 / 17.01 / 18.06 / 19.07 / 21.02 / 22.03 / 23.05 / 24.10 / SNAPSHOT,
--  以及 ImmortalWrt 各版本)。不依赖 menu.d JSON, 不依赖 JS view, 不用任何
-- PonWrt / ImmortalWrt 专有 API, 只用标准 LuCI (luci-base) 的 API。
-- 菜单: 服务 -> DjSingBox
-- 功能: 状态页 (嵌控制台) + 启动/停止/重启服务/重启核心
-- 重启核心调控制台自己的开关接口 POST /api/toggle (先关再开, 开时会重新生成配置并拉起核心),
-- 不直接杀 sing-box 进程, 避免和控制台抢核心管理权。

module("luci.controller.djsingbox", package.seeall)

function index()
	entry({"admin", "services", "djsingbox"},
		template("djsingbox/status"), _("DjSingBox"), 60)
	entry({"admin", "services", "djsingbox", "start"},
		call("action_start"), nil, nil).leaf = true
	entry({"admin", "services", "djsingbox", "stop"},
		call("action_stop"), nil, nil).leaf = true
	entry({"admin", "services", "djsingbox", "restart"},
		call("action_restart"), nil, nil).leaf = true
	entry({"admin", "services", "djsingbox", "restart-core"},
		call("action_restart_core"), nil, nil).leaf = true
end

local function back()
	luci.http.redirect(luci.dispatcher.build_url("admin", "services", "djsingbox"))
end

function action_start()
	luci.sys.call("/etc/init.d/djsingbox start >/dev/null 2>&1")
	luci.sys.call("sleep 2")
	back()
end

function action_stop()
	luci.sys.call("/etc/init.d/djsingbox stop >/dev/null 2>&1")
	luci.sys.call("sleep 1")
	back()
end

function action_restart()
	luci.sys.call("/etc/init.d/djsingbox restart >/dev/null 2>&1")
	luci.sys.call("sleep 2")
	back()
end

-- 重启核心: 调控制台开关接口, 先关 (停核心) 再开 (重新生成配置并拉起核心)。
-- wget 是 OpenWrt 自带的, 没有 curl 也能用; 有 curl 就优先用 curl。
local function toggle(enabled)
	local body = string.format('{"enabled":%s}', tostring(enabled))
	local url = "http://127.0.0.1:19091/api/toggle"
	if luci.sys.call("command -v curl >/dev/null 2>&1") == 0 then
		luci.sys.call(string.format(
			"curl -s -m 10 -X POST -H 'Content-Type: application/json' -d '%s' %s >/dev/null 2>&1",
			body, url))
	else
		luci.sys.call(string.format(
			"wget -qO- --timeout=10 --header='Content-Type: application/json' --post-data='%s' %s >/dev/null 2>&1",
			body, url))
	end
end

function action_restart_core()
	toggle(false)
	luci.sys.call("sleep 1")
	toggle(true)
	luci.sys.call("sleep 2")
	back()
end
