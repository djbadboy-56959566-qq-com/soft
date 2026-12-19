"use strict";
try { var __bs = document.querySelector("#boot-status"); if (__bs) __bs.textContent = "页面脚本已开始执行，正在初始化..."; } catch (e) {}
/* 物流站点账本 dj56 前端（原生 JS，无框架）。
   公式与 Rust core/src/calc.rs 一致（2026-12-17 用户定版基线）：
   每车利润 = 到站收入 + 发站现付 − 送货 − 赔偿 − 车运价 − 临时加价。 */
const $ = (s, el) => (el || document).querySelector(s);
const $$ = (s, el) => [...(el || document).querySelectorAll(s)];
const esc = s => String(s ?? "").replace(/[&<>"']/g, c => ({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"}[c]));
const fmt = n => (Number(n) || 0).toLocaleString("zh-CN", {minimumFractionDigits:2, maximumFractionDigits:2});
const fmt0 = n => (Number(n) || 0).toLocaleString("zh-CN", {maximumFractionDigits:0});
const pad2 = n => String(n).padStart(2, "0");
const monthRange = (y, m) => [`${y}-${pad2(m)}-01`, `${y}-${pad2(m)}-${pad2(new Date(y, m, 0).getDate())}`];
const num = v => Number(v) || 0;

let toastTimer = null;
function toast(message, type = "info") {
  const el = $("#toast");
  el.textContent = message;
  el.className = "toast " + type;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => el.classList.add("hidden"), 3200);
  el.onclick = () => el.classList.add("hidden");
}

function modal({title, bodyHtml, buttons}) {
  return new Promise(resolve => {
    const root = $("#modal-root");
    root.innerHTML = `<div class="modal-mask"><div class="modal">
      <div class="m-head"><h2>${esc(title)}</h2></div>
      <div class="m-body">${bodyHtml}</div>
      <div class="m-foot">${buttons.map((b,i)=>`<button class="btn ${b.cls||""}" data-i="${i}">${esc(b.label)}</button>`).join("")}</div>
    </div></div>`;
    $$("button[data-i]", root).forEach(btn => btn.onclick = () => {
      const v = buttons[Number(btn.dataset.i)].value;
      root.innerHTML = ""; resolve(v);
    });
    $(".modal-mask", root).addEventListener("click", e => {
      if (e.target.classList.contains("modal-mask")) { root.innerHTML = ""; resolve(null); }
    });
  });
}
const alertBox = (title, text) => modal({title, bodyHtml:`<p style="white-space:pre-line">${esc(text)}</p>`, buttons:[{label:"确定", cls:"primary", value:true}]});
const confirmBox = (title, text, okLabel="确定") => modal({title, bodyHtml:`<p style="white-space:pre-line">${esc(text)}</p>`,
  buttons:[{label:"取消", value:false},{label:okLabel, cls:"danger", value:true}]});

/* ---------- 中文日期选择器（2026-12-17 用户报原生 date 控件英文） ----------
   系统原生 <input type=date> 弹窗语言跟系统走（Wed, Dec 16 / Clear Cancel Set），
   改不了，故全软件不用原生 date 控件，改自定义中文日历：
   2026年12月16日 星期三、日一二三四五六、清除/取消/确定、月份左右切换。
   输入框 readonly 显示中文，真实值 YYYY-MM-DD 存 data-date-value。 */
const WEEK_CN = ["日","一","二","三","四","五","六"];
const fmtDateCn = iso => {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso || "");
  if (!m) return "请选择日期";
  const d = new Date(+m[1], +m[2] - 1, +m[3]);
  return `${+m[1]}年${+m[2]}月${+m[3]}日 周${WEEK_CN[d.getDay()]}`;
};
function openDatePicker(inputEl, onPick) {
  const cur = /^(\d{4})-(\d{2})-(\d{2})$/.exec(inputEl.dataset.dateValue || "");
  const now = new Date();
  let viewY = cur ? +cur[1] : now.getFullYear();
  let viewM = cur ? +cur[2] : now.getMonth() + 1;
  let sel = cur ? inputEl.dataset.dateValue : "";
  const root = $("#modal-root");
  const renderCal = () => {
    const first = new Date(viewY, viewM - 1, 1);
    const days = new Date(viewY, viewM, 0).getDate();
    const todayIso = `${now.getFullYear()}-${pad2(now.getMonth() + 1)}-${pad2(now.getDate())}`;
    let cells = WEEK_CN.map(w => `<span class="cal-week">${w}</span>`).join("");
    for (let i = 0; i < first.getDay(); i++) cells += `<span></span>`;
    for (let d = 1; d <= days; d++) {
      const iso = `${viewY}-${pad2(viewM)}-${pad2(d)}`;
      cells += `<button type="button" class="cal-day${iso === sel ? " sel" : ""}${iso === todayIso ? " today" : ""}" data-cal-day="${iso}">${d}</button>`;
    }
    root.innerHTML = `<div class="modal-mask"><div class="modal cal-modal">
      <div class="m-head"><h2>${sel ? fmtDateCn(sel) : "请选择日期"}</h2></div>
      <div class="m-body">
        <div class="cal-nav">
          <button type="button" class="btn small" data-cal-nav="-1">‹ 上月</button>
          <b>${viewY}年${viewM}月</b>
          <button type="button" class="btn small" data-cal-nav="1">下月 ›</button>
        </div>
        <div class="cal-grid">${cells}</div>
      </div>
      <div class="m-foot">
        <button type="button" class="btn" data-cal-act="clear">清除</button>
        <button type="button" class="btn" data-cal-act="cancel">取消</button>
        <button type="button" class="btn primary" data-cal-act="ok">确定</button>
      </div></div></div>`;
    root.querySelectorAll("[data-cal-day]").forEach(b => b.onclick = () => { sel = b.dataset.calDay; renderCal(); });
    root.querySelectorAll("[data-cal-nav]").forEach(b => b.onclick = () => {
      viewM += +b.dataset.calNav;
      if (viewM < 1) { viewM = 12; viewY--; }
      if (viewM > 12) { viewM = 1; viewY++; }
      renderCal();
    });
    root.querySelectorAll("[data-cal-act]").forEach(b => b.onclick = () => {
      const act = b.dataset.calAct;
      root.innerHTML = "";
      if (act === "ok" && sel) onPick(sel);
      else if (act === "clear") onPick("");
    });
    root.querySelector(".modal-mask").addEventListener("click", e => {
      if (e.target.classList.contains("modal-mask")) root.innerHTML = "";
    });
  };
  renderCal();
}

/* ---------- Tauri invoke + 浏览器模拟 fallback ---------- */
const isTauriApp = !!(window.__TAURI__ && window.__TAURI__.core);
function bootStage(text) {
  console.log("[boot]", text);
  const el = document.querySelector("#boot-status");
  if (el) el.textContent = text;
}
const INVOKE_TIMEOUTS = {get_bootstrap:8000, get_range_trips:20000, get_month_trips:20000,
  sync_now:240000, create_backup:240000, restore_backup:240000, list_backups:60000,
  test_webdav:60000, save_webdav_config:240000, confirm_cloud_settings:240000,
  check_update:30000, delete_backup:60000, export_backup_local:120000,
  import_backup_file:120000};
async function invoke(cmd, args = {}) {
  const timeoutMs = INVOKE_TIMEOUTS[cmd] || 30000;
  const call = isTauriApp ? window.__TAURI__.core.invoke(cmd, args) : mockInvoke(cmd, args);
  let timer = null;
  try {
    return await Promise.race([
      call,
      new Promise((_, reject) => {
        timer = setTimeout(() =>
          reject(new Error(`命令 ${cmd} 超时（${Math.round(timeoutMs/1000)} 秒无响应）`)), timeoutMs);
      }),
    ]);
  } finally {
    clearTimeout(timer);
  }
}
window.addEventListener("error", e => {
  console.error("[window.onerror]", e.message, e.filename, e.lineno);
  const el = document.querySelector("#boot-status");
  if (el) el.textContent = "页面脚本出错：" + (e.message || "未知错误");
});

/* 原生桥（MainActivity 注入）：机型、装 APK、打开链接 */
const Native = {
  call(name, arg) {
    try {
      const b = window.Dj56Native;
      if (b && typeof b[name] === "function") return arg === undefined ? b[name]() : b[name](arg);
    } catch (e) { console.error("[native]", name, e); }
    return null;
  }
};

/* 浏览器打开时的数据模拟（仅调试/演示，APK 内走 Rust） */
const mockDb = (() => {
  try { return JSON.parse(localStorage.getItem("dj56-mock") || "null"); } catch { return null; }
})();
let mock = mockDb || (() => {
  const stations = ["昆明","广东","景洪","大理"].map((name,i)=>({id:"st_"+i,name,status:"运行中"}));
  const settings = {version:"1.0",stationName:"昆明站（模拟）",stations,
    vehicles:["9.6栏","9.6柜","9.6三桥","12柜","13.7柜","13.7宽","13.7侧","13.7宽侧","14宽侧","15柜","15宽侧","13.7板","16板","17.5板"],
    tonnages:["17T","27T","32T","34T"],
    defaultVehicle:"9.6柜",defaultTonnage:"17T",defaultDepartureStation:"昆明",defaultArrivalStation:"广东",
    fazhanRevenueRateByYear:{},fazhanRevenueRateByYearAndRoute:{},fazhanRate:0.45,
    fixedRoutes:[{id:"r1",departureStation:"昆明",arrivalStation:"广东"}],defaultRouteId:"r1",
    lastSyncTime:""};
  const config = {webdavUrl:"https://dav.jianguoyun.com/dav/",webdavUser:"",webdavPassword:"",
    webdavDir:"56",webdavProfiles:{},autoSync:true,theme:"light",deviceId:"dev_mock1234",hasSeenOnboarding:false,
    themeColor:null,terminalId:"dj56v01",deviceModel:"模拟设备",androidVersion:"14",updateSources:null};
  const trips = [];
  const now = new Date(), y = now.getFullYear(), m = now.getMonth()+1;
  const mk = (d, plate, freight, sur, init, cash, song, pei, arr) => ({
    id:"mock-"+d+"-"+plate, date:`${y}-${pad2(m)}-${pad2(d)}`, departureStation:"昆明", arrivalStation:"广东",
    vehicle:"13.7柜", plate, arrivalIncome:arr, departureCash:cash, freight, tempSurcharge:sur,
    inKindCompensation:song, compensation:pei, initialCalc:init, tonnage:"32T",
    createdAt:"", updatedAt:"", isDeleted:false});
  trips.push(mk(16,"湘AC1111",2000,0,5200,300,100,50,5000));
  trips.push(mk(15,"云A12345",2600,200,3000,0,300,100,2000));
  trips.push(mk(17,"云C88888",1000,0,4000,0,0,0,4300));
  return {config, settings, trips, recentPlates:["湘AC1111"]};
})();
function mockSave(){ try{ localStorage.setItem("dj56-mock", JSON.stringify(mock)); }catch{} }
async function mockInvoke(cmd, args) {
  const now = new Date();
  switch (cmd) {
    case "get_bootstrap": return {config:mock.config, settings:mock.settings, recentPlates:mock.recentPlates,
      today:`${now.getFullYear()}-${pad2(now.getMonth()+1)}-${pad2(now.getDate())}`,
      currentYear:now.getFullYear(), currentMonth:now.getMonth()+1, appVersion:"0.1.06",
      years:[now.getFullYear()], terminalDisplay:"终端：模拟设备（Android 14）· ID dj56v01",
      updateSources:["https://gh-proxy.com/","https://ghfast.top/",""]};
    case "get_month_trips": return mock.trips.filter(t=>t.date.startsWith(`${args.year}-${pad2(args.month)}`));
    case "get_range_trips": return mock.trips.filter(t=>t.date>=args.start && t.date<=args.end);
    case "get_trip": return mock.trips.find(t=>t.id===args.id && !t.isDeleted) || null;
    case "save_trip": {
      const t = args.trip;
      if (args.editingId) { const i = mock.trips.findIndex(x=>x.id===args.editingId);
        if (i<0) throw "未找到要编辑的记录"; mock.trips[i] = {...t, id:args.editingId, isDeleted:false}; }
      else { t.id = "mock-"+Date.now(); mock.trips.push({...t, isDeleted:false}); }
      mockSave(); return t;
    }
    case "delete_trips": { let n=0; mock.trips.forEach(t=>{ if(args.ids.includes(t.id)&&!t.isDeleted){t.isDeleted=true;n++;} });
      mockSave(); if(!n) throw "删除失败：未找到要删除的记录（可能已删除）"; return n; }
    case "update_settings": mock.settings = args.settings; mockSave(); return mock.settings;
    case "update_local_config": mock.config = args.config; mockSave(); return mock.config;
    case "test_webdav": return {ok:false, message:"浏览器模拟模式不支持 WebDAV"};
    case "save_webdav_config": return {status:"error", message:"浏览器模拟模式不支持 WebDAV", syncMessage:null, cloudSettings:null};
    case "confirm_cloud_settings": return {status:"error", message:"浏览器模拟模式不支持", syncMessage:null, cloudSettings:null};
    case "sync_now": return {ok:false, uploaded:0, downloaded:0, merged:0, error:"浏览器模拟模式不支持同步"};
    case "list_backups": return [];
    case "create_backup": case "restore_backup": case "delete_backup": throw "浏览器模拟模式不支持备份";
    case "export_backup_local": return {message:"（模拟）备份已导出", ledgers:1, trips:mock.trips.length};
    case "list_import_files": return [];
    case "import_backup_file": throw "浏览器模拟模式不支持导入";
    case "set_device_info": return "终端：模拟设备（Android 14）· ID dj56v01";
    case "check_update": return null;
    case "start_update_download": return "开始下载";
    case "update_status": return {progress:{phase:"idle",source:"",downloaded:0,total:0,percent:0,message:""},filePath:"",running:false};
    case "cancel_update": return null;
    case "export_file": return "（模拟）"+args.fileName;
    default: throw "未知命令 "+cmd;
  }
}

/* ---------- 全局状态 ---------- */
const S = {
  config:null, settings:null, recentPlates:[], today:"", curY:0, curM:0,
  appVersion:"0.1.06", years:[], terminalDisplay:"", updateSources:[],
  page:"home", syncMessage:"", lastSyncAt:0,
  homeYear:0, homeDay:null,
  dash:{routeId:"", dep:"", arr:"", year:0, month:0, plate:"", vehicle:"", sort:"date", onlyLoss:false, expandId:"", page:1},
  report:{mode:"month", year:0, month:0, page:1},
  entry:{editingId:"", form:null, errors:{}, saving:false},
  settingsTab:"basic", lineOpen:{routes:true,stations:false,vehicles:false,tonnages:false}, aboutFuncOpen:false, syncForm:null, syncResult:null, backups:null, davOpen:false, davServer:null,
  updateInfo:null, updatePoll:null,
};

/* ---------- 公式（与 core/calc.rs 一致） ---------- */
/* 比例归一：存量数据可能存 0.45（小数）或 45（百分数），统一成 0-1 并钳制。
   标签与计算必须用同一口径（2026-12-17 用户报标签 100%/0% 金额却是 45/55）。 */
const normalizeRate = v => {
  if (typeof v !== "number" || isNaN(v)) return null;
  const r = v > 1 && v <= 100 ? v / 100 : v;
  return Math.min(1, Math.max(0, r));
};
function rateFor(trip) {
  const year = (trip.date||"").slice(0,4);
  const byRoute = S.settings?.fazhanRevenueRateByYearAndRoute?.[year];
  const key = `${trip.departureStation}→${trip.arrivalStation}`;
  if (byRoute && byRoute[key] != null) return normalizeRate(byRoute[key]) ?? 1;
  const byYear = normalizeRate(S.settings?.fazhanRevenueRateByYear?.[year]);
  if (byYear != null) return byYear;
  const global = normalizeRate(S.settings?.fazhanRate) ?? normalizeRate(S.settings?.fazhanRevenueRate);
  return global ?? 1;
}
const profitOf = t => num(t.arrivalIncome) + num(t.departureCash) - num(t.inKindCompensation)
  - num(t.compensation) - num(t.freight) - num(t.tempSurcharge);
const shuifenOf = t => Math.max(num(t.initialCalc) - num(t.arrivalIncome), 0);
const overOf = t => Math.max(num(t.arrivalIncome) - num(t.initialCalc), 0);
function summarize(trips) {
  const s = {totalTrips:0,totalProfit:0,arrivalIncome:0,departureCash:0,freight:0,freightBase:0,
    tempSurcharge:0,compensationAll:0,fazhanIncome:0,daozhanIncome:0,shuifen:0,
    lossTrips:0,lossTotal:0,overTrips:0,overTotal:0,overList:[],lossList:[]};
  for (const t of trips) {
    if (t.isDeleted) continue;
    const p = profitOf(t), rate = rateFor(t), over = overOf(t);
    s.totalTrips++; s.totalProfit += p;
    s.arrivalIncome += num(t.arrivalIncome);
    s.departureCash += num(t.departureCash);
    s.freight += num(t.freight) + num(t.tempSurcharge);
    s.freightBase += num(t.freight);
    s.tempSurcharge += num(t.tempSurcharge);
    s.compensationAll += num(t.inKindCompensation) + num(t.compensation);
    s.fazhanIncome += p * rate;
    s.daozhanIncome += p * (1 - rate);
    s.shuifen += shuifenOf(t);
    if (p < 0) { s.lossTrips++; s.lossTotal += -p; s.lossList.push(t); }
    if (over > 0) { s.overTrips++; s.overTotal += over; s.overList.push(t); }
  }
  return s;
}
const globalRatePct = () => {
  const r = normalizeRate(S.settings?.fazhanRate)
    ?? normalizeRate(S.settings?.fazhanRevenueRate) ?? 1;
  return Math.min(100, Math.max(0, Math.round(r * 10000) / 100));
};
/* 标签比例从汇总金额反推，与计算绝对一致（年度/线路单独配时全局标签会骗人） */
const effectiveRatePct = s => s && Math.abs(s.totalProfit) > 0.005
  ? Math.min(100, Math.max(0, Math.round(s.fazhanIncome / s.totalProfit * 10000) / 100))
  : globalRatePct();

/* ---------- 主题色 Theme Color ---------- */
const DEFAULT_THEME = "#123a8f";
const THEME_PRESETS = [["默认蓝","#123a8f"],["青","#0e7490"],["绿","#15803d"],["橙","#ea580c"],
  ["红","#b91c1c"],["紫","#6d28d9"],["粉","#be185d"],["黑","#1f2937"]];
function shade(hex, amt) { // amt -1..1，负变暗正变亮
  const n = parseInt(hex.slice(1), 16);
  let r = (n >> 16) & 255, g = (n >> 8) & 255, b = n & 255;
  const t = amt < 0 ? 0 : 255, p = Math.abs(amt);
  r = Math.round(r + (t - r) * p); g = Math.round(g + (t - g) * p); b = Math.round(b + (t - b) * p);
  return "#" + [r,g,b].map(v => v.toString(16).padStart(2,"0")).join("");
}
function applyTheme(hex) {
  const c = /^#[0-9a-fA-F]{6}$/.test(hex || "") ? hex : DEFAULT_THEME;
  const root = document.documentElement.style;
  root.setProperty("--primary", c);
  root.setProperty("--primary-dark", shade(c, -0.25));
  root.setProperty("--primary-light", shade(c, 0.45));
  root.setProperty("--primary-soft", shade(c, 0.88));
  root.setProperty("--primary-bg", shade(c, 0.94));
  return c;
}
async function saveTheme(hex) {
  applyTheme(hex);
  S.config.themeColor = hex;
  try { S.config = await invoke("update_local_config", {config: S.config}); } catch {}
}
function themePicker() {
  const cur = (S.config.themeColor || DEFAULT_THEME).toLowerCase();
  const root = $("#modal-root");
  root.innerHTML = `<div class="modal-mask"><div class="modal">
    <div class="m-head"><h2>主题色 Theme Color</h2></div>
    <div class="m-body">
      <p>点一个颜色，全软件主色跟着变；也可以自己调。改完自动保存。</p>
      <div class="swatches">${THEME_PRESETS.map(([name,c]) =>
        `<button class="swatch ${c===cur?"sel":""}" data-theme="${c}" title="${name}" style="background:${c}"></button>`).join("")}</div>
      <div class="theme-custom">
        <input type="color" id="theme-custom" value="${cur}">
        <span>自定义颜色 <b id="theme-hex">${cur.toUpperCase()}</b></span>
        <button class="btn small" id="theme-reset">恢复默认</button>
      </div>
    </div>
    <div class="m-foot"><button class="btn primary" id="theme-done">完成</button></div>
  </div></div>`;
  const close = () => { root.innerHTML = ""; };
  $$("[data-theme]", root).forEach(b => b.onclick = async () => {
    await saveTheme(b.dataset.theme);
    $$("[data-theme]", root).forEach(x => x.classList.toggle("sel", x === b));
    $("#theme-custom").value = b.dataset.theme;
    $("#theme-hex").textContent = b.dataset.theme.toUpperCase();
  });
  $("#theme-custom").addEventListener("input", async e => {
    $("#theme-hex").textContent = e.target.value.toUpperCase();
    await saveTheme(e.target.value);
  });
  $("#theme-reset").onclick = async () => { await saveTheme(DEFAULT_THEME); themePicker(); };
  $("#theme-done").onclick = close;
  $(".modal-mask", root).addEventListener("click", e => {
    if (e.target.classList.contains("modal-mask")) close();
  });
}

/* ---------- 共用 UI ---------- */
function emptyState(title, desc) {
  return `<div class="empty"><div class="t">${esc(title)}</div>${desc?`<div class="d">${esc(desc)}</div>`:""}</div>`;
}
function statCard(label, value, opts = {}) {
  const tone = opts.tone || "";
  const val = opts.money === false ? esc(value)
    : `<span class="yen">¥</span>${fmt(value)}`;
  return `<div class="stat ${tone}">
    ${opts.help?`<button class="help" data-action="metric-help" data-label="${esc(label)}" data-help="${esc(opts.help)}">?</button>`:""}
    <div class="label">${esc(label)}</div><div class="value">${val}</div>
    ${opts.sub?`<div class="sub">${esc(opts.sub)}</div>`:""}</div>`;
}
function summaryCards(s) {
  const rate = effectiveRatePct(s);
  return `<div class="grid3">
    ${statCard("总车次", s.totalTrips, {money:false, help:"筛选范围内车次条数，已删除不算。"})}
    ${statCard("总收入利润", s.totalProfit, {tone:"primary", help:"每车利润 = 到站收入 + 发站现付 − 送货 − 赔偿 − 车运价 − 临时加价，逐车相加，亏损照常扣。"})}
    ${statCard("亏损车次", s.lossTrips, {money:false, tone:s.lossTrips?"error":"", sub:s.lossTrips?`亏损合计 ¥${fmt(s.lossTotal)}`:"", help:"利润为负的车次，汇总已扣亏损。"})}
    ${statCard("车运价", s.freight, {tone:"error", sub:`正常 ¥${fmt0(s.freightBase)} + 临时加价 ¥${fmt0(s.tempSurcharge)}`, help:"Σ(车运价 + 临时加价)，明细分开显示。"})}
    ${statCard("送货赔偿", s.compensationAll, {tone:"error", help:"Σ(送货 + 赔偿)。"})}
    ${statCard("发站总现付", s.departureCash, {tone:"secondary", help:"Σ发站现付。"})}
    ${statCard("水分", s.shuifen, {tone:"secondary", help:"每车水分 = 发站初计 − 到站收入；到站超初计按多的算、水分记0不抵扣。每月相加，年度累积。"})}
    ${statCard(`发站应总收入利润（${rate}%）`, s.fazhanIncome, {tone:"secondary", help:"Σ(每车利润 × 发站比例)，亏损同比例分担。可按年度+线路单独配。"})}
    ${statCard(`到站应总收入利润（${100-rate}%）`, s.daozhanIncome, {tone:"primary", help:"Σ(每车利润 × (1 − 发站比例))，亏损同比例分担。"})}
  </div>`;
}
function warnBox(s) {
  const parts = [];
  if (s.overTrips) {
    const names = s.overList.map(t => `${t.plate||"未填车牌"} 超 ¥${fmt(overOf(t))}`).join("、");
    parts.push(`⚠ ${s.overTrips} 车到站收入超发站初计，超出合计 ¥${fmt(s.overTotal)}（${names}），已按到站收入算利润，水分记 0。`);
  }
  if (s.lossTrips) {
    const names = s.lossList.map(t => `${t.plate||"未填车牌"} 亏损 ¥${fmt(-profitOf(t))}`).join("、");
    parts.push(`🔴 ${s.lossTrips} 车亏损，亏损合计 ¥${fmt(s.lossTotal)}（${names}），汇总已扣。`);
  }
  return parts.length ? `<div class="warn-box">${parts.map(esc).join("<br>")}</div>` : "";
}
const TABLE_COLS = ["日期","发站","到站","车牌","车型","车运价","临时加价","发站初计","发站现付","送货","赔偿","到站收入","利润","水分"];
function tripRow(t, action) {
  const p = profitOf(t);
  return `<tr data-action="${action}" data-id="${esc(t.id)}" class="${p<0?"loss-row":""}">
    <td>${esc(t.date.slice(5))}</td><td>${esc(t.departureStation)}</td><td>${esc(t.arrivalStation)}</td>
    <td>${esc(t.plate)}</td><td>${esc(t.vehicle)}</td>
    <td class="r">${fmt0(t.freight)}</td><td class="r">${fmt0(t.tempSurcharge)}</td>
    <td class="r">${fmt0(t.initialCalc)}</td><td class="r">${fmt0(t.departureCash)}</td>
    <td class="r">${fmt0(t.inKindCompensation)}</td><td class="r">${fmt0(t.compensation)}</td>
    <td class="r">${fmt0(t.arrivalIncome)}</td>
    <td class="r ${p<0?"neg":"pos"}">${p<0?"亏损 ":""}${fmt0(p)}</td>
    <td class="r">${fmt0(shuifenOf(t))}</td></tr>`;
}
/* 流水表格：每页 10 车分页（用户 2026-12-17 定），合计行是全部筛选结果合计 */
const PAGE_SIZE = 10;
function tripsTable(trips, action, expandHtml, pageKey) {
  const s = summarize(trips);
  const totalPages = Math.max(1, Math.ceil(trips.length / PAGE_SIZE));
  const state = pageKey === "report" ? S.report : S.dash;
  if (state.page > totalPages) state.page = totalPages;
  if (state.page < 1) state.page = 1;
  const shown = trips.slice((state.page - 1) * PAGE_SIZE, state.page * PAGE_SIZE);
  const rows = shown.map(t => tripRow(t, action) + (expandHtml ? expandHtml(t) : "")).join("");
  const pager = totalPages > 1 ? `<div class="pager">
      <button class="btn small" data-action="pager-prev" data-key="${pageKey}" ${state.page<=1?"disabled":""}>上一页</button>
      <span>第 ${state.page} / ${totalPages} 页 · 共 ${trips.length} 车</span>
      <button class="btn small" data-action="pager-next" data-key="${pageKey}" ${state.page>=totalPages?"disabled":""}>下一页</button>
    </div>` : `<div class="pager"><span>共 ${trips.length} 车</span></div>`;
  return `<div class="table-wrap"><table class="trips">
    <thead><tr>${TABLE_COLS.map(c=>`<th>${c}</th>`).join("")}</tr></thead>
    <tbody>${rows || `<tr><td colspan="14" class="empty-cell">暂无记录</td></tr>`}</tbody>
    <tfoot><tr><td colspan="5">合计（全部 ${s.totalTrips} 车）</td>
      <td class="r">${fmt0(s.freightBase)}</td><td class="r">${fmt0(s.tempSurcharge)}</td>
      <td class="r">${fmt0(trips.filter(t=>!t.isDeleted).reduce((a,t)=>a+num(t.initialCalc),0))}</td>
      <td class="r">${fmt0(s.departureCash)}</td>
      <td class="r">${fmt0(trips.filter(t=>!t.isDeleted).reduce((a,t)=>a+num(t.inKindCompensation),0))}</td>
      <td class="r">${fmt0(trips.filter(t=>!t.isDeleted).reduce((a,t)=>a+num(t.compensation),0))}</td>
      <td class="r">${fmt0(s.arrivalIncome)}</td>
      <td class="r ${s.totalProfit<0?"neg":"pos"}">${fmt0(s.totalProfit)}</td>
      <td class="r">${fmt0(s.shuifen)}</td></tr></tfoot>
  </table></div>${pager}`;
}
function optionsHtml(values, current, allLabel) {
  return `<option value="">${esc(allLabel)}</option>` +
    values.map(v=>`<option value="${esc(v)}" ${v===current?"selected":""}>${esc(v)}</option>`).join("");
}
const stationNames = () => S.settings.stations.map(s=>s.name);
const fixedRoutes = () => S.settings.fixedRoutes || [];
const defaultRoute = () => fixedRoutes().find(r=>r.id===S.settings.defaultRouteId) || fixedRoutes()[0] || null;

/* ---------- 首页 ---------- */
async function renderHome(el) {
  const station = (S.settings.stationName || "").trim() || "未设置站点（到设置-基础填写）";
  const [ms, me] = monthRange(S.curY, S.curM);
  const monthTrips = (await invoke("get_range_trips", {start:ms, end:me})).filter(t=>!t.isDeleted);
  const ms2 = summarize(monthTrips);
  const daysInMonth = new Date(S.curY, S.curM, 0).getDate();
  const byDay = Array.from({length:daysInMonth}, () => ({profit:0, trips:0}));
  for (const t of monthTrips) {
    const d = Number(t.date.slice(8,10)) - 1;
    if (byDay[d]) { byDay[d].profit += profitOf(t); byDay[d].trips++; }
  }
  const maxDay = Math.max(1, ...byDay.map(d=>Math.abs(d.profit)));
  const bars = byDay.map((d,i) => {
    const h = d.trips ? Math.max(6, Math.abs(d.profit)/maxDay*100) : 3;
    const cls = d.profit < 0 ? "bar loss" : d.trips ? "bar" : "bar zero";
    return `<div class="day-col" data-action="home-day" data-day="${i+1}" title="${i+1}日">
      <span class="${cls}" style="height:${h}%"></span></div>`;
  }).join("");
  const year = S.homeYear || S.curY;
  const yearTrips = (await invoke("get_range_trips", {start:`${year}-01-01`, end:`${year}-12-31`}))
    .filter(t=>!t.isDeleted);
  const ys = summarize(yearTrips);
  const rate = globalRatePct();
  const byMonth = Array.from({length:12}, (_,i) =>
    summarize(yearTrips.filter(t=>Number(t.date.slice(5,7))===i+1)));
  const maxMon = Math.max(1, ...byMonth.map(m=>Math.abs(m.totalProfit)));
  const monBars = byMonth.map((m,i) => {
    const h = Math.max(4, Math.abs(m.totalProfit)/maxMon*100);
    const cls = m.totalProfit < 0 ? "bar loss" : (year===S.curY && i+1===S.curM) ? "bar cur" : "bar light";
    return `<div class="day-col" title="${i+1}月 ¥${fmt(m.totalProfit)}"><span class="${cls}" style="height:${h}%"></span></div>`;
  }).join("");
  const years = [...new Set([...S.years, S.curY])].sort((a,b)=>b-a);
  const dayInfo = S.homeDay
    ? `<div class="help-text">${S.curM}月${S.homeDay}日：${byDay[S.homeDay-1].trips} 车，利润 ¥${fmt(byDay[S.homeDay-1].profit)}</div>`
    : "";
  el.innerHTML = `
    <div class="page-head">
      <div><h1>首页</h1><div class="sub">${esc(station)} · ${S.curY}年${S.curM}月</div></div>
      <button class="btn small primary" data-action="theme-open">🎨 主题色</button>
    </div>
    <section class="card">
      <div class="toolbar"><h2>总收入利润趋势（本月）</h2><span class="extra">${S.curM}月录入情况</span></div>
      <div class="home-month-line">
        <span>本月利润 <b class="pos">¥${fmt(ms2.totalProfit)}</b></span>
        <span>车次 <b>${ms2.totalTrips}</b></span>
        <span class="${ms2.lossTrips?"neg":""}">亏损 <b>${ms2.lossTrips}车</b></span>
        <span>水分 <b class="green">¥${fmt0(ms2.shuifen)}</b></span>
      </div>
      <div class="bars">${bars}</div>
      <div class="bars-axis"><span>1日</span><span>点柱看当天 · 红柱亏损</span><span>${daysInMonth}日</span></div>
      ${dayInfo}
      <div class="grid3">
        ${statCard(`发站应得（${effectiveRatePct(ms2)}%）`, ms2.fazhanIncome, {tone:"secondary"})}
        ${statCard(`到站应得（${100-effectiveRatePct(ms2)}%）`, ms2.daozhanIncome, {tone:"primary"})}
        ${statCard("送货赔偿", ms2.compensationAll, {tone:"error"})}
      </div>
    </section>
    <section class="card grow">
      <div class="toolbar"><h2>年度概览</h2>
        <div class="chip-row scroll">${years.map(y =>
          `<button class="chip ${y===year?"active":""}" data-action="home-year" data-year="${y}">${y}</button>`).join("")}</div>
      </div>
      <div class="grid2">
        ${statCard("总车次", ys.totalTrips, {money:false, sub:`月均 ${(ys.totalTrips/12).toFixed(1)} 次`, help:"全年车次总数，月均 = 总车次 ÷ 12。"})}
        ${statCard("总收入利润", ys.totalProfit, {tone:"primary", sub:`月均 ¥${fmt(ys.totalProfit/12)}`, help:"每车利润 = 到站收入 + 发站现付 − 送货 − 赔偿 − 车运价 − 临时加价，全年相加。"})}
        ${statCard(`发站应收入利润（${effectiveRatePct(ys)}%）`, ys.fazhanIncome, {tone:"secondary", sub:`月均 ¥${fmt(ys.fazhanIncome/12)}`, help:"总收入利润按发站比例分，亏损同比例分担；可按年度+线路单独配。"})}
        ${statCard(`到站应收入利润（${100-effectiveRatePct(ys)}%）`, ys.daozhanIncome, {tone:"primary", sub:`月均 ¥${fmt(ys.daozhanIncome/12)}`, help:"总收入利润按到站比例分，亏损同比例分担。"})}
        ${statCard("总水分", ys.shuifen, {tone:"secondary", sub:`月均 ¥${fmt(ys.shuifen/12)}`, help:"每车水分 = 发站初计 − 到站收入，到站超初计记0；每月相加，年度累积。"})}
        ${statCard("累计赔偿", ys.compensationAll, {tone:"error", sub:`月均 ¥${fmt(ys.compensationAll/12)}`, help:"Σ(送货 + 赔偿)，全年相加。"})}
      </div>
      <div class="help-text">每月利润</div>
      <div class="bars small">${monBars}</div>
      <div class="bars-axis"><span>1月</span><span>6月</span><span>12月</span></div>
    </section>`;
}

/* ---------- 录入 ---------- */
/* 录入页基线（用户 2026-12-17 确认）：车牌两段、拼音首字母选省份、
   第二段自动大写、存 湘AC1111 兼容旧数据；顺序 车运价→临时加价→
   发站初计→发站现付→送货/赔偿并排→到站收入；按钮 保存|新增|清空。 */
/* 第三项为拼音首字母别名（含简称读音）：输 y 出云/渝/粤/豫/鄂 */
const PLATE_PROVINCES = [
  ["京","北京","b"],["津","天津","tj"],["冀","河北","hj"],["晋","山西","sj"],
  ["蒙","内蒙古","nm"],["辽","辽宁","l"],["吉","吉林","j"],["黑","黑龙江","h"],
  ["沪","上海","sh"],["苏","江苏","js"],["浙","浙江","z"],["皖","安徽","aw"],
  ["闽","福建","fm"],["赣","江西","jg"],["鲁","山东","sl"],["豫","河南","hy"],
  ["鄂","湖北","hey"],["湘","湖南","hx"],["粤","广东","gy"],["桂","广西","g"],
  ["琼","海南","hq"],["渝","重庆","cy"],["川","四川","sc"],["贵","贵州","g"],
  ["云","云南","y"],["藏","西藏","xz"],["陕","陕西","s"],["甘","甘肃","g"],
  ["青","青海","q"],["宁","宁夏","n"],["新","新疆","x"],["港","香港","xg"],
  ["澳","澳门","a"],["台","台湾","t"],
];
const PLATE_LETTERS = "ABCDEFGHIJKLMNOPQRSTUVWXYZ".split("");
function splitPlate(plate) {
  const clean = String(plate || "").toUpperCase().replace(/[^\u4e00-\u9fa5A-Z0-9]/g, "");
  const m = clean.match(/^([\u4e00-\u9fa5][A-Z])([A-Z0-9]*)$/);
  if (m) return {seg1: m[1], seg2: m[2]};
  return {seg1: "", seg2: clean};
}
const plateOf = f => ((f.plateSeg1 || "").trim() + (f.plateSeg2 || "").trim()).toUpperCase();
function entryDefaults() {
  const st = S.settings, cfg = S.config;
  const names = stationNames();
  const pick = v => names.includes(v) ? v : "";
  const route = defaultRoute();
  return {
    date: cfg.lastEntryDate || S.today,
    departureStation: pick(route?.departureStation || cfg.lastEntryDepartureStation || st.defaultDepartureStation || ""),
    arrivalStation: pick(route?.arrivalStation || cfg.lastEntryArrivalStation || st.defaultArrivalStation || ""),
    plateSeg1: splitPlate(S.recentPlates[0]).seg1 || "", plateSeg2: "",
    vehicle: st.defaultVehicle || "", tonnage: st.defaultTonnage || "",
    arrivalIncome:"", departureCash:"", freight:"", tempSurcharge:"",
    inKindCompensation:"", compensation:"", initialCalc:"",
  };
}
/* 清空=全清（连日期/站点/车型一起空）；新增=空白新表单（日期今天，
   发站/到站跟用户自己的默认线路，金额车牌全空）。2026-12-18 用户定。 */
const entryBlank = () => ({date:"", departureStation:"", arrivalStation:"",
  plateSeg1:"", plateSeg2:"", vehicle:"", tonnage:"", arrivalIncome:"",
  departureCash:"", freight:"", tempSurcharge:"", inKindCompensation:"",
  compensation:"", initialCalc:""});
const MONEY_RE = /^\d+(\.\d{0,2})?$/;
const parseMoney = v => { const n = Number(String(v ?? "").replace(/[^\d.]/g,"")); return isNaN(n)?0:n; };
function validateEntry(f) {
  const e = {};
  if (!f.date || f.date.length !== 10) e.date = "日期格式建议为 YYYY-MM-DD";
  if (!f.departureStation.trim()) e.departureStation = "请选择发站（先到设置-站点建好）";
  if (!f.arrivalStation.trim()) e.arrivalStation = "请选择到站（先到设置-站点建好）";
  if (!f.vehicle.trim()) e.vehicle = "请填写车型";
  if (!(f.plateSeg1 || "").trim() && !(f.plateSeg2 || "").trim()) e.plate = "请填写车牌";
  else if (!/^[\u4e00-\u9fa5][A-Za-z]$/.test((f.plateSeg1 || "").trim())
        || !/^[A-Za-z0-9]{3,6}$/.test((f.plateSeg2 || "").trim()))
    e.plate = "车牌格式不正确，第一段如云A，第二段字母+数字";
  const money = (key, required, label) => {
    const v = String(f[key] ?? "").trim();
    if (required && !v) e[key] = label;
    else if (v && !MONEY_RE.test(v)) e[key] = "金额格式应为数字，最多保留两位小数";
  };
  money("arrivalIncome", true, "请填写到站收入");
  money("freight", true, "请填写车运价");
  money("tempSurcharge", false); money("departureCash", false);
  money("inKindCompensation", false); money("compensation", false);
  money("initialCalc", false);
  if (!f.tonnage.trim()) e.tonnage = "请填写吨位";
  return e;
}
function fieldHtml(label, inner, error, help) {
  return `<label class="field">${esc(label)}${inner}
    ${error?`<span class="err-text">${esc(error)}</span>`:help?`<span class="help-text">${esc(help)}</span>`:""}</label>`;
}
function entryPreview(f) {
  const profit = parseMoney(f.arrivalIncome) + parseMoney(f.departureCash)
    - parseMoney(f.inKindCompensation) - parseMoney(f.compensation)
    - parseMoney(f.freight) - parseMoney(f.tempSurcharge);
  const init = String(f.initialCalc).trim() ? parseMoney(f.initialCalc) : profit;
  const shui = Math.max(init - parseMoney(f.arrivalIncome), 0);
  return {profit, suggested: profit, shuifen: shui};
}
async function renderEntry(el) {
  const e = S.entry;
  if (!e.form) e.form = entryDefaults();
  const f = e.form, err = e.errors;
  const stations = stationNames();
  const sel = (name, values, current, placeholder) =>
    `<select data-entry="${name}" class="${err[name]?"err":""}">
      <option value="">${esc(placeholder)}</option>
      ${values.map(v=>`<option value="${esc(v)}" ${v===current?"selected":""}>${esc(v)}</option>`).join("")}</select>`;
  const moneyInput = (name, placeholder) =>
    `<input data-entry="${name}" inputmode="decimal" placeholder="${placeholder}" value="${esc(f[name])}" class="${err[name]?"err":""}">`;
  const pv = entryPreview(f);
  let recent = [];
  try {
    const base = S.today ? new Date(S.today + "T00:00:00") : new Date();
    const iso = d => `${d.getFullYear()}-${pad2(d.getMonth()+1)}-${pad2(d.getDate())}`;
    const from = new Date(base); from.setDate(from.getDate() - 120);
    const to = new Date(base); to.setDate(to.getDate() + 31);
    recent = (await invoke("get_range_trips", {start: iso(from), end: iso(to)}))
      .filter(t=>!t.isDeleted)
      .sort((a,b)=> b.date.localeCompare(a.date)
        || String(b.updatedAt||"").localeCompare(String(a.updatedAt||"")))
      .slice(0, 12);
  } catch (err) { recent = []; }
  const recentRows = recent.map(t => {
    const p = profitOf(t);
    return `<div class="recent-row" data-action="entry-recent" data-id="${esc(t.id)}">
      <span class="recent-main">${esc(t.date.slice(5))}&ensp;${esc(t.plate)}&ensp;${esc(t.departureStation)}→${esc(t.arrivalStation)}</span>
      <b class="${p<0?"neg":"pos"}">¥${fmt(p)}</b></div>`;
  }).join("");
  el.innerHTML = `
    <div class="page-head"><div><h1>录入</h1>
      <div class="sub">${e.editingId ? "正在修改一车" : "记每车"} · ${S.curY}年${S.curM}月</div></div></div>
    <section class="card entry-card">
      <div class="two-col entry-top">
        ${fieldHtml("日期", `<input type="text" readonly data-datepick="entry" data-date-value="${esc(f.date)}" value="${esc(fmtDateCn(f.date))}" class="${err.date?"err":""}">`, err.date)}
        <div class="field">车牌（分两段）
          <div class="plate-row">
            <div class="plate-seg1-wrap">
              <input data-entry="plateSeg1" placeholder="云A" value="${esc(f.plateSeg1)}"
                class="plate-seg1 ${err.plate?"err":""}" autocomplete="off">
              <div id="plate-pop" class="plate-pop hidden"></div>
            </div>
            <span class="plate-dot">·</span>
            <input data-entry="plateSeg2" placeholder="字母+数字" value="${esc(f.plateSeg2)}"
              class="plate-seg2 ${err.plate?"err":""}" autocomplete="off">
          </div>
          ${err.plate?`<span class="err-text">${esc(err.plate)}</span>`
            :`<span class="plate-prev" id="plate-prev">车牌：${esc(f.plateSeg1 || "？")}·${esc((f.plateSeg2 || "？").toUpperCase())}</span>`}
        </div>
      </div>
      <div class="two-col">
        ${fieldHtml("发站", sel("departureStation", stations, f.departureStation, "请选择发站"), err.departureStation)}
        ${fieldHtml("到站", sel("arrivalStation", stations, f.arrivalStation, "请选择到站"), err.arrivalStation)}
      </div>
      <div class="two-col">
        ${fieldHtml("车型", sel("vehicle", S.settings.vehicles, f.vehicle, "请选择车型"), err.vehicle)}
        ${fieldHtml("吨位", sel("tonnage", S.settings.tonnages, f.tonnage, "请选择吨位"), err.tonnage)}
      </div>
      <div class="two-col">
        ${fieldHtml("车运价", moneyInput("freight","请输入车运价"), err.freight)}
        ${fieldHtml("临时加价（选填）", moneyInput("tempSurcharge","超重/临时加运费"), err.tempSurcharge)}
      </div>
      <div class="two-col">
        ${fieldHtml("发站初计（发站统计毛利）", moneyInput("initialCalc","选填，留空=建议值"), err.initialCalc)}
        ${fieldHtml("发站现付", moneyInput("departureCash","选填"), err.departureCash)}
      </div>
      <div class="two-col">
        ${fieldHtml("送货", moneyInput("inKindCompensation","请输入送货"), err.inKindCompensation)}
        ${fieldHtml("赔偿", moneyInput("compensation","请输入赔偿"), err.compensation)}
      </div>
      ${fieldHtml("到站收入（收到的实毛利）", moneyInput("arrivalIncome","请输入到站收入"), err.arrivalIncome)}
      <div class="entry-preview" id="entry-preview">
        本车利润 <b class="${pv.profit<0?"neg":"pos"}">¥${fmt(pv.profit)}</b>
        · 水分 <b class="green">¥${fmt(pv.shuifen)}</b>
      </div>
      <div class="btn-row">
        <button class="btn primary" data-action="entry-save" ${e.saving?"disabled":""}>${e.saving?"保存中...":e.editingId?"保存修改":"保存记录"}</button>
        <button class="btn green" data-action="entry-new">新增</button>
        <button class="btn" data-action="entry-clear">清空</button>
      </div>
      ${e.editingId?`<div class="entry-link-row">
        <button class="link-btn danger" data-action="entry-delete">删除记录</button>
        <button class="link-btn" data-action="entry-exit">退出编辑</button></div>`:""}
    </section>
    <section class="card grow recent-card">
      <div class="toolbar"><h2>最近录入</h2><span class="extra">${recent.length} 条 · 点一条进编辑</span></div>
      <div class="recent-list" id="recent-list">${recentRows ||
        `<div class="recent-empty">暂无最近录入，保存一车后显示在这里</div>`}</div>
    </section>`;
  requestAnimationFrame(fitRecent);
  [120, 500, 1200].forEach(ms=>setTimeout(fitRecent, ms));
}
/* 最近录入条数按可用高度自适应：高屏约 6 条填满，矮屏少显示，不留大空白不拖拉 */
function fitRecent() {
  const list = document.getElementById("recent-list");
  if (!list) return;
  const rows = [...list.querySelectorAll(".recent-row")];
  if (!rows.length) return;
  const rowH = 40;
  const fit = Math.max(1, Math.min(rows.length, Math.floor(list.clientHeight / rowH)));
  rows.forEach((r,i)=>{ r.style.display = i < fit ? "" : "none"; });
}
window.addEventListener("resize", fitRecent);
async function startEdit(id) {
  const trip = await invoke("get_trip", {id});
  if (!trip) { toast("未找到要编辑的记录，可能已被删除", "error"); return; }
  const names = stationNames();
  const sp = splitPlate(trip.plate);
  S.entry.editingId = id;
  S.entry.errors = {};
  S.entry.form = {
    date: trip.date,
    departureStation: names.includes(trip.departureStation) ? trip.departureStation : trip.departureStation,
    arrivalStation: names.includes(trip.arrivalStation) ? trip.arrivalStation : trip.arrivalStation,
    plateSeg1: sp.seg1, plateSeg2: sp.seg2,
    vehicle: trip.vehicle, tonnage: trip.tonnage,
    arrivalIncome: String(trip.arrivalIncome ?? ""), departureCash: String(trip.departureCash ?? ""),
    freight: String(trip.freight ?? ""), tempSurcharge: trip.tempSurcharge ? String(trip.tempSurcharge) : "",
    inKindCompensation: String(trip.inKindCompensation ?? ""),
    compensation: String(trip.compensation ?? ""),
    initialCalc: trip.initialCalc ? String(trip.initialCalc) : "",
  };
  S.page = "entry";
  render();
}
async function saveEntry() {
  const e = S.entry, f = e.form;
  e.errors = validateEntry(f);
  if (Object.keys(e.errors).length) {
    toast("保存失败，请先补全必填项并修正输入格式", "error");
    render(); return;
  }
  if (e.saving) return;
  e.saving = true; render();
  const pv = entryPreview(f);
  const trip = {
    id: e.editingId || "", date: f.date, departureStation: f.departureStation,
    arrivalStation: f.arrivalStation, vehicle: f.vehicle, plate: plateOf(f),
    arrivalIncome: parseMoney(f.arrivalIncome), departureCash: parseMoney(f.departureCash),
    freight: parseMoney(f.freight), tempSurcharge: parseMoney(f.tempSurcharge),
    inKindCompensation: parseMoney(f.inKindCompensation),
    compensation: parseMoney(f.compensation),
    initialCalc: String(f.initialCalc).trim() ? parseMoney(f.initialCalc) : pv.suggested,
    tonnage: f.tonnage, createdAt:"", updatedAt:"", isDeleted:false,
  };
  try {
    const saved = await invoke("save_trip", {trip, editingId: e.editingId});
    const wasEditing = !!e.editingId;
    /* 保存后保留刚保存内容显示（2026-12-18 用户定）：不清空表单；
       转为编辑这条，再点保存是修改同一条不重复新增；点「新增」才空白。 */
    e.editingId = (saved && saved.id) || e.editingId;
    e.errors = {};
    await refreshBootstrap();
    toast(S.config.webdavUser && S.config.webdavPassword
      ? (wasEditing ? "已保存修改" : "记录保存成功")
      : "已保存到本地（未配置 WebDAV，暂无法同步）", "success");
    maybeAutoSync(true);
  } catch (err) {
    toast("保存失败：" + err, "error");
  } finally {
    e.saving = false; render();
  }
}

/* ---------- 仪表盘（查流水 + 改流水） ---------- */
async function renderDashboard(el) {
  const f = S.dash;
  const [start, end] = monthRange(f.year, f.month);
  const all = (await invoke("get_range_trips", {start, end})).filter(t=>!t.isDeleted);
  let list = [...all];
  if (f.dep) list = list.filter(t=>t.departureStation===f.dep);
  if (f.arr) list = list.filter(t=>t.arrivalStation===f.arr);
  if (f.vehicle) list = list.filter(t=>t.vehicle===f.vehicle);
  if (f.plate) list = list.filter(t=>(t.plate||"").toUpperCase().includes(f.plate.toUpperCase()));
  if (f.onlyLoss) list = list.filter(t=>profitOf(t)<0);
  list.sort((a,b)=> f.sort==="profit"
    ? profitOf(b)-profitOf(a)
    : b.date.localeCompare(a.date) || String(b.updatedAt||"").localeCompare(String(a.updatedAt||"")));
  const s = summarize(list);
  const years = [...new Set([...S.years, S.curY])].sort((a,b)=>b-a);
  const routeOpts = `<option value="">全部线路</option>` + fixedRoutes().map(r =>
    `<option value="${esc(r.id)}" ${r.id===f.routeId?"selected":""}>${esc(r.departureStation)}→${esc(r.arrivalStation)}</option>`).join("");
  const expandHtml = t => {
    if (S.dash.expandId !== t.id) return "";
    const inp = (name, val) => `<input data-edit="${name}" inputmode="decimal" value="${esc(val)}">`;
    const selE = (name, values, cur) => `<select data-edit="${name}">${values.map(v =>
      `<option value="${esc(v)}" ${v===cur?"selected":""}>${esc(v)}</option>`).join("")}</select>`;
    return `<tr class="edit-row"><td colspan="14">
      <div class="edit-grid">
        <label class="field">日期<input type="text" readonly data-datepick="edit" data-edit="date" data-date-value="${esc(t.date)}" value="${esc(fmtDateCn(t.date))}"></label>
        <label class="field">发站${selE("departureStation", stationNames(), t.departureStation)}</label>
        <label class="field">到站${selE("arrivalStation", stationNames(), t.arrivalStation)}</label>
        <label class="field">车牌<input data-edit="plate" value="${esc(t.plate)}"></label>
        <label class="field">车型${selE("vehicle", S.settings.vehicles, t.vehicle)}</label>
        <label class="field">吨位${selE("tonnage", S.settings.tonnages, t.tonnage)}</label>
        <label class="field">车运价${inp("freight", t.freight)}</label>
        <label class="field">临时加价${inp("tempSurcharge", t.tempSurcharge || 0)}</label>
        <label class="field">发站初计${inp("initialCalc", t.initialCalc)}</label>
        <label class="field">发站现付${inp("departureCash", t.departureCash)}</label>
        <label class="field">送货${inp("inKindCompensation", t.inKindCompensation)}</label>
        <label class="field">赔偿${inp("compensation", t.compensation)}</label>
        <label class="field">到站收入${inp("arrivalIncome", t.arrivalIncome)}</label>
      </div>
      <div class="btn-row">
        <button class="btn primary small" data-action="dash-edit-save" data-id="${esc(t.id)}">保存修改</button>
        <button class="btn danger small" data-action="dash-edit-delete" data-id="${esc(t.id)}">删除</button>
        <button class="btn small" data-action="dash-edit-cancel">取消</button>
      </div>
      <div class="help-text">保存后该车利润、水分与报表汇总自动重算（同一份数据）。</div>
    </td></tr>`;
  };
  el.innerHTML = `
    <div class="page-head"><div><h1>仪表盘</h1><div class="sub">查每车/每月流水，点一行展开修改</div></div></div>
    <section class="card filter-card">
      <div class="filter-grid">
        <label class="field">线路<select data-dash="routeId">${routeOpts}</select></label>
        <label class="field">发站<select data-dash="dep">${optionsHtml(stationNames(), f.dep, "全部发站")}</select></label>
        <label class="field">到站<select data-dash="arr">${optionsHtml(stationNames(), f.arr, "全部到站")}</select></label>
        <label class="field">年份<select data-dash="year">${years.map(y =>
          `<option value="${y}" ${y===f.year?"selected":""}>${y}年</option>`).join("")}</select></label>
        <label class="field">月份<select data-dash="month">${Array.from({length:12},(_,i)=>i+1).map(m =>
          `<option value="${m}" ${m===f.month?"selected":""}>${pad2(m)}月</option>`).join("")}</select></label>
        <label class="field">车型<select data-dash="vehicle">${optionsHtml(S.settings.vehicles, f.vehicle, "全部车型")}</select></label>
        <div class="filter-row2">
          <label class="field plate-field">车牌<input data-dash="plate" placeholder="车牌关键字" value="${esc(f.plate)}"></label>
          <div class="field sort-field">排序
            <div class="chip-row nowrap">
              <button class="chip ${f.sort==="date"?"active":""}" data-action="dash-sort" data-sort="date">按日期</button>
              <button class="chip ${f.sort==="profit"?"active":""}" data-action="dash-sort" data-sort="profit">按利润</button>
              <button class="chip ${f.onlyLoss?"active":""}" data-action="dash-only-loss">只看亏损</button>
            </div>
          </div>
        </div>
      </div>
    </section>
    <section class="card grow">
      <div class="toolbar"><h2>查询结果汇总</h2><span class="extra">${f.year}年${f.month}月 · ${s.totalTrips} 车</span></div>
      ${summaryCards(s)}
      ${warnBox(s)}
      <div class="scroll-y">${tripsTable(list, "dash-row", expandHtml, "dash")}</div>
    </section>`;
}

/* ---------- 报表 ---------- */
let reportCache = {trips:[], mode:"month", year:0, month:0};
async function renderReport(el) {
  const f = S.report;
  const isYear = f.mode === "year";
  const [start, end] = isYear ? [`${f.year}-01-01`, `${f.year}-12-31`] : monthRange(f.year, f.month);
  const trips = (await invoke("get_range_trips", {start, end})).filter(t=>!t.isDeleted)
    .sort((a,b)=> a.date.localeCompare(b.date));
  reportCache = {trips, mode:f.mode, year:f.year, month:f.month};
  const s = summarize(trips);
  let monthlyTable = "";
  if (isYear) {
    let cumShui = 0;
    const rows = Array.from({length:12}, (_,i) => {
      const m = summarize(trips.filter(t=>Number(t.date.slice(5,7))===i+1));
      cumShui += m.shuifen;
      return `<tr><td>${i+1}月</td><td class="r">${m.totalTrips}</td>
        <td class="r ${m.totalProfit<0?"neg":"pos"}">${fmt(m.totalProfit)}</td>
        <td class="r">${fmt(m.shuifen)}</td><td class="r">${fmt(cumShui)}</td></tr>`;
    }).join("");
    monthlyTable = `<div class="help-text">每月明细</div>
      <div class="table-wrap"><table class="trips">
        <thead><tr><th>月份</th><th>车次</th><th>总收入利润</th><th>当月水分</th><th>累积水分</th></tr></thead>
        <tbody>${rows}</tbody>
        <tfoot><tr><td>全年合计</td><td class="r">${s.totalTrips}</td>
          <td class="r ${s.totalProfit<0?"neg":"pos"}">${fmt(s.totalProfit)}</td>
          <td class="r">${fmt(s.shuifen)}</td><td class="r">${fmt(s.shuifen)}</td></tr></tfoot>
      </table></div>`;
  }
  el.innerHTML = `
    <div class="page-head"><div><h1>报表</h1><div class="sub">${isYear ? `${f.year}年全年` : `${f.year}年${f.month}月`}</div></div>
      <div class="btn-row head-btns">
        <button class="btn small" data-action="report-print">打印</button>
        <button class="btn small" data-action="report-csv">导出CSV</button>
      </div>
    </div>
    <section class="card grow">
      <div class="report-switch">
        <button class="chip ${!isYear?"active":""}" data-action="report-mode" data-mode="month">月度报表</button>
        <button class="chip ${isYear?"active":""}" data-action="report-mode" data-mode="year">年度总报表</button>
        <span class="period-nav">
          <button class="btn small" data-action="report-prev">‹</button>
          <b>${isYear ? f.year + "年" : `${f.year}年${f.month}月`}</b>
          <button class="btn small" data-action="report-next">›</button>
        </span>
      </div>
      ${warnBox(s)}
      ${summaryCards(s)}
      <div class="scroll-y">
        ${monthlyTable}
        <div class="help-text">记录明细（点一行进编辑，左右滑动看全）</div>
        ${tripsTable(trips, "report-row", null, "report")}
      </div>
    </section>`;
}
function reportTitle() {
  const {mode, year, month} = reportCache;
  return mode === "year" ? `${year}年年度总报表` : `${year}年${month}月报表`;
}
function reportHtml() {
  const trips = reportCache.trips;
  const s = summarize(trips);
  const td = (v, r) => `<td style="padding:5px 8px;border:1px solid #c5c5d3;${r?"text-align:right;":""}">${v}</td>`;
  const rows = trips.map((t,i) => {
    const p = profitOf(t);
    return `<tr style="background:${i%2?"#f6f9ff":"#fff"}">
      ${td(esc(t.date))}${td(esc(t.departureStation))}${td(esc(t.arrivalStation))}
      ${td(esc(t.plate))}${td(esc(t.vehicle))}
      ${td(fmt(t.freight),1)}${td(fmt(t.tempSurcharge),1)}${td(fmt(t.initialCalc),1)}
      ${td(fmt(t.departureCash),1)}${td(fmt(t.inKindCompensation),1)}${td(fmt(t.compensation),1)}
      ${td(fmt(t.arrivalIncome),1)}
      <td style="padding:5px 8px;border:1px solid #c5c5d3;text-align:right;color:${p<0?"#ba1a1a":"#123a8f"};font-weight:700">${p<0?"亏损 ":""}${fmt(p)}</td>
      ${td(fmt(shuifenOf(t)),1)}</tr>`;
  }).join("");
  let monthly = "";
  if (reportCache.mode === "year") {
    let cum = 0;
    const mrows = Array.from({length:12}, (_,i) => {
      const m = summarize(trips.filter(t=>Number(t.date.slice(5,7))===i+1));
      cum += m.shuifen;
      return `<tr>${td((i+1)+"月")}${td(m.totalTrips,1)}${td(fmt(m.totalProfit),1)}${td(fmt(m.shuifen),1)}${td(fmt(cum),1)}</tr>`;
    }).join("");
    monthly = `<h2 style="font-size:15px">每月明细</h2>
      <table style="width:100%;border-collapse:collapse;font-size:12px">
      <thead><tr>${["月份","车次","总收入利润","当月水分","累积水分"].map(h =>
        `<th style="background:#dce9ff;padding:5px 8px;border:1px solid #c5c5d3;text-align:left">${h}</th>`).join("")}</tr></thead>
      <tbody>${mrows}</tbody>
      <tfoot><tr>${td("全年合计")}${td(s.totalTrips,1)}${td(fmt(s.totalProfit),1)}${td(fmt(s.shuifen),1)}${td(fmt(s.shuifen),1)}</tr></tfoot></table>`;
  }
  return `<div style="font-family:-apple-system,'PingFang SC','Microsoft YaHei';padding:20px;color:#16233f">
    <h1 style="font-size:18px;text-align:center">物流站点账本 · ${reportTitle()}</h1>
    <p style="font-size:12px;color:#666;text-align:center">${esc(S.settings.stationName||"")} | 生成时间：${new Date().toLocaleString("zh-CN")}</p>
    <p style="font-size:13px">总车次 ${s.totalTrips} · 总收入利润 ¥${fmt(s.totalProfit)} ·
      车运价（含临时加价）¥${fmt(s.freight)} · 送货赔偿 ¥${fmt(s.compensationAll)} ·
      发站总现付 ¥${fmt(s.departureCash)} · 水分 ¥${fmt(s.shuifen)} ·
      发站应 ¥${fmt(s.fazhanIncome)} · 到站应 ¥${fmt(s.daozhanIncome)} ·
      亏损 ${s.lossTrips} 车 ¥${fmt(s.lossTotal)}</p>
    ${s.overTrips?`<p style="background:#fff8e1;border:1px solid #f59e0b;padding:8px">⚠ ${s.overTrips} 车到站超初计，超出合计 ¥${fmt(s.overTotal)}</p>`:""}
    ${monthly}
    <h2 style="font-size:15px">记录明细</h2>
    <table style="width:100%;border-collapse:collapse;font-size:12px">
      <thead><tr>${TABLE_COLS.map(h =>
        `<th style="background:#dce9ff;padding:5px 8px;border:1px solid #c5c5d3;text-align:left">${h}</th>`).join("")}</tr></thead>
      <tbody>${rows}</tbody>
      <tfoot><tr>${td(`合计（${s.totalTrips}车）`)}${td("")}${td("")}${td("")}${td("")}
        ${td(fmt(s.freightBase),1)}${td(fmt(s.tempSurcharge),1)}${td("",1)}${td(fmt(s.departureCash),1)}
        ${td("",1)}${td("",1)}${td(fmt(s.arrivalIncome),1)}${td(fmt(s.totalProfit),1)}${td(fmt(s.shuifen),1)}</tr></tfoot>
    </table></div>`;
}


/* ---------- WebDAV 各服务器独立账号（2026-12-18 用户定第19条） ----------
   坚果云-国内 / InfiniCLOUD-国外开代理 / 自定义，各存各的账号密码，
   切换显示各自的，没填过为空，切回再显示原来的，不串。 */
const DAV_URLS = {jianguoyun:"https://dav.jianguoyun.com/dav/",
  infinicloud:"https://dav.infini-cloud.net/dav/", custom:""};
function davKeyForUrl(url) {
  if (url === DAV_URLS.jianguoyun) return "jianguoyun";
  if (url === DAV_URLS.infinicloud) return "infinicloud";
  return "custom";
}
function makeSyncForm(cfg) {
  const form = {...cfg, webdavProfiles: JSON.parse(JSON.stringify(cfg.webdavProfiles || {}))};
  const key = davKeyForUrl(form.webdavUrl);
  if (!form.webdavProfiles[key]) {
    form.webdavProfiles[key] = {webdavUrl:form.webdavUrl || "", webdavUser:form.webdavUser || "",
      webdavPassword:form.webdavPassword || "", webdavDir:form.webdavDir || "56"};
  }
  S.davServer = key;
  return form;
}
function stashDavProfile() {
  const f = S.syncForm; if (!f) return;
  f.webdavProfiles = f.webdavProfiles || {};
  const key = S.davServer || davKeyForUrl(f.webdavUrl);
  f.webdavProfiles[key] = {webdavUrl:f.webdavUrl || "", webdavUser:f.webdavUser || "",
    webdavPassword:f.webdavPassword || "", webdavDir:f.webdavDir || "56"};
}
function switchDavServer(key) {
  stashDavProfile();
  const f = S.syncForm;
  const p = (f.webdavProfiles || {})[key];
  S.davServer = key;
  if (p) {
    f.webdavUrl = p.webdavUrl || DAV_URLS[key] || "";
    f.webdavUser = p.webdavUser || "";
    f.webdavPassword = p.webdavPassword || "";
    f.webdavDir = p.webdavDir || "56";
  } else {
    f.webdavUrl = DAV_URLS[key] || "";
    f.webdavUser = "";
    f.webdavPassword = "";
    f.webdavDir = "56";
  }
  S.syncResult = null;
}

/* ---------- 设置 ---------- */
const SETTINGS_TABS = [["basic","基础"],["lineStation","线路站点"],["about","关于"]];
function settingsTabs() {
  return `<div class="chip-row scroll settings-tabs">${SETTINGS_TABS.map(([k,label]) =>
    `<button class="chip ${S.settingsTab===k?"active":""}" data-action="settings-tab" data-tab="${k}">${label}</button>`).join("")}</div>`;
}
function basicSection() {
  const st = S.settings, cfg = S.config;
  if (!S.syncForm) S.syncForm = makeSyncForm(cfg);
  const f = S.syncForm;
  /* 比例未配置时输入框空（默认值空），不预填；配过才显示数值 */
  const rateCfg = normalizeRate(st.fazhanRate) ?? normalizeRate(st.fazhanRevenueRate);
  const rate = rateCfg == null ? "" : Math.round(rateCfg * 10000) / 100;
  const years = Array.from({length:8},(_,i)=>S.curY-i);
  const rates = st.fazhanRevenueRateByYearAndRoute || {};
  const rateRows = [];
  Object.keys(rates).sort().reverse().forEach(year =>
    Object.keys(rates[year]).sort().forEach(route =>
      rateRows.push({year, route, rate:rates[year][route]})));
  const last = st.lastSyncTime ? st.lastSyncTime.replace("T"," ").slice(0,19) : "尚未同步";
  const serverSel = S.davServer || davKeyForUrl(f.webdavUrl);
  const backups = S.backups;
  return `
  <section class="card">
    <div class="toolbar"><h2>基础</h2></div>
    ${fieldHtml("站点名称", `<input id="station-name" placeholder="请输入你的站点名称" value="${esc((st.stationName || "").trim() === "默认站点" ? "" : st.stationName)}">`,
      "", (st.stationName || "").trim() ? "" : "首次使用先填你自己的站点名称，别人拿去用填他们自己的。")}
    <div class="field">发站应收入比例（到站自动补满）
      <div class="add-row rate-row">
        <input id="global-rate" inputmode="decimal" placeholder="请输入发站比例" value="${rate}">
        <span class="rate-suffix">发站 % · 到站 <b id="daozhan-rate">${rate === "" ? "—" : 100-rate}</b>%</span>
      </div>
      <span class="help-text">亏损同比例分担；没配单独比例的线路用这个全局比例兜底。</span>
    </div>
    <div class="btn-row">
      <button class="btn primary small" data-action="save-basic">保存站点与比例</button>
    </div>
    <div class="section-title">按年度+线路单独配比例（%）</div>
    <div class="help-text"><b>单独比例优先：</b>配了年度+线路比例的，按单独比例算；没配的，用上面的全局比例兜底。</div>
    <div class="filter-grid">
      <label class="field">年份<select id="rate-year">${years.map(y=>`<option value="${y}">${y}年</option>`).join("")}</select></label>
      <label class="field">发站<select id="rate-dep"><option value="">请选择</option>
        ${stationNames().map(s=>`<option>${esc(s)}</option>`).join("")}</select></label>
      <label class="field">到站<select id="rate-arr"><option value="">请选择</option>
        ${stationNames().map(s=>`<option>${esc(s)}</option>`).join("")}</select></label>
    </div>
    <label class="field">发站比例%<div class="add-row rate-row">
      <input id="rate-value" inputmode="decimal" placeholder="请输入该线路发站比例">
      <button class="btn primary small" data-action="rate-add">添加</button></div></label>
    ${rateRows.length ? rateRows.map(r=>`<div class="list-row"><span>${r.year}年 ${esc(r.route)}：发站 ${parseFloat((r.rate*100).toFixed(2))}% / 到站 ${parseFloat(((1-r.rate)*100).toFixed(2))}%</span>
        <button class="btn small danger del-btn" data-action="rate-del" data-year="${r.year}" data-route="${esc(r.route)}">删除</button></div>`).join("")
      : `<div class="help-text">暂未单独配比例，全部线路用上面的全局比例。</div>`}
  </section>
  <section class="card">
    <div class="toolbar"><h2>同步与备份</h2><span class="extra">最新同步：${esc(last)}</span></div>
    <div class="switch-row"><span>自动同步（前台每 5 分钟）</span>
      <button class="switch ${cfg.autoSync?"on":""}" data-action="sync-autosync"></button></div>
    <div class="help-text">${esc(S.syncMessage || "同步管多设备一份账；云端快照同步前自动留一份、保留最近 5 份；本地备份文件离线保底。")}</div>
    <div class="btn-row">
      <button class="btn primary small" data-action="sync-now">立即同步</button>
      <button class="btn small" data-action="backup-export-local">导出备份到本地</button>
      <button class="btn small" data-action="backup-import-local">从本地导入恢复</button>
    </div>
    <div class="section-title">云端快照（56-时间.zip）</div>
    ${backups === null ? `<div class="help-text">正在读取快照列表…（未配置 WebDAV 时为空）</div>`
      : backups.length === 0 ? `<div class="help-text">暂无云端快照，同步前会自动留一份。</div>`
      : backups.map(b=>`<div class="list-row"><div><div class="name">${esc(b.name)}</div>
          <div class="meta">${new Date(b.timeMs).toLocaleString("zh-CN")}</div></div>
          <span>
            <button class="btn small" data-action="backup-restore" data-path="${esc(b.path)}" data-name="${esc(b.name)}">恢复</button>
            <button class="btn small danger" data-action="backup-delete" data-path="${esc(b.path)}" data-name="${esc(b.name)}">删除</button>
          </span></div>`).join("")}
    <div class="help-text">备份含全部录入数据 + 设置，不含 WebDAV 密码。本地备份文件在 Download/dj56，删除去文件管理里删。</div>
  </section>
  <section class="card">
    <div class="dav-head" data-action="dav-toggle">
      <span><span class="dav-bar">▎</span><b>WebDAV 配置（扩展模式）</b></span>
      <span class="dav-arrow">${S.davOpen ? "▾" : "▸"}</span>
    </div>
    ${S.davOpen ? `
    <div class="help-text">把账本同步到 WebDAV 网盘。坚果云密码要用「应用密码」，不是登录密码。</div>
    <label class="field">服务器<select id="dav-server">
      <option value="jianguoyun" ${serverSel==="jianguoyun"?"selected":""}>坚果云-国内</option>
      <option value="infinicloud" ${serverSel==="infinicloud"?"selected":""}>InfiniCLOUD-国外开代理</option>
      <option value="custom" ${serverSel==="custom"?"selected":""}>自定义</option>
    </select></label>
    ${fieldHtml("WebDAV 地址", `<input data-sync="webdavUrl" value="${esc(f.webdavUrl)}">`)}
    ${fieldHtml("账号（用户名）", `<input data-sync="webdavUser" placeholder="输入 WebDAV 用户名" value="${esc(f.webdavUser)}">`)}
    ${fieldHtml("密码", `<input type="password" data-sync="webdavPassword" placeholder="输入应用密码" value="${esc(f.webdavPassword)}">`)}
    ${fieldHtml("WebDAV 目录", `<input data-sync="webdavDir" placeholder="56" value="${esc(f.webdavDir || "56")}">`)}
    ${S.syncResult?`<div style="font-weight:700;color:${S.syncResult.ok?"var(--secondary)":"var(--error)"}">${esc(S.syncResult.message)}</div>`:""}
    <div class="btn-row">
      <button class="btn small" data-action="sync-test">测试连接</button>
      <button class="btn primary small" data-action="sync-save">保存配置</button>
    </div>` : `<div class="help-text">默认收缩，点标题展开填账号密码。</div>`}
  </section>`;
}
/* 线路站点页四块可展开收缩（2026-12-18 用户定）：默认展开固定线路，
   其余收缩，满屏一页不拖动，列表内部滚动。 */
function lineBlock(key, title, count, bodyHtml) {
  const open = !!S.lineOpen[key];
  return `<div class="line-block${open ? " open" : ""}">
    <div class="dav-head line-head" data-action="line-toggle" data-key="${key}">
      <span><b>${title}</b> <span class="help-text">${count}</span></span>
      <span class="dav-arrow">${open ? "▾" : "▸"}</span>
    </div>
    ${open ? `<div class="line-body">${bodyHtml}</div>` : ""}
  </div>`;
}
function lineStationSection() {
  const st = S.settings;
  const routes = fixedRoutes();
  const def = defaultRoute();
  const stationOpts = stationNames().map(n=>`<option>${esc(n)}</option>`).join("");
  const routesBody = `
    <div class="help-text">录入默认、仪表盘筛选都用这里的线路；设一条为默认，录入不手动换时发站/到站跟着默认线路走。站点先在「站点」块建好。</div>
    <div class="two-col">
      <label class="field">发站<select id="route-dep"><option value="">请选择发站</option>${stationOpts}</select></label>
      <label class="field">到站<select id="route-arr"><option value="">请选择到站</option>${stationOpts}</select></label>
    </div>
    <button class="btn primary small" data-action="route-add">添加线路</button>
    <div class="scroll-y line-list">
    ${routes.length ? routes.map(r=>`<div class="list-row">
        <div><div class="name">${esc(r.departureStation)} → ${esc(r.arrivalStation)}</div>
        <div class="meta">${def && r.id===def.id ? "默认线路" : ""}</div></div>
        <span class="row-btns">
          ${def && r.id===def.id ? "" : `<button class="btn small" data-action="route-default" data-id="${esc(r.id)}">设为默认</button>`}
          <button class="btn small danger del-btn" data-action="route-del" data-id="${esc(r.id)}">删除</button>
        </span></div>`).join("")
      : emptyState("还没有固定线路","先建站点，再在这里添加线路并设默认。")}
    </div>`;
  const stationsBody = `
    <div class="help-text">站点自建，建好后录入和线路才能选。已有站点不会被清空。</div>
    <div class="add-row"><input id="new-station" placeholder="请输入站点名称">
      <button class="btn primary small" data-action="station-add">添加</button></div>
    <div class="scroll-y line-list">
    ${st.stations.length ? st.stations.map(x=>`<div class="list-row">
        <div class="name">${esc(x.name)}</div>
        <button class="btn small danger del-btn" data-action="station-del" data-id="${esc(x.id)}" data-name="${esc(x.name)}">删除</button>
      </div>`).join("")
      : emptyState("还没有站点","在上方输入你自己的站点名称添加，录入和线路才能选。")}
    </div>`;
  const tagGroup = (kind, items, placeholder) => `
    <div class="add-row"><input id="new-${kind}" placeholder="${placeholder}">
      <button class="btn primary small" data-action="item-add" data-kind="${kind}">添加</button></div>
    <div class="scroll-y line-list">
      <div class="chip-row tag-row">${items.map(v =>
        `<button class="chip tag-chip" data-action="item-del" data-kind="${kind}" data-v="${esc(v)}">${esc(v)} ✕</button>`).join("")}</div>
      <div class="help-text">点标签删除，与录入页选项同步。</div>
    </div>`;
  return `<section class="card grow line-card">
    ${lineBlock("routes", "固定线路", routes.length + " 条", routesBody)}
    ${lineBlock("stations", "站点", st.stations.length + " 个", stationsBody)}
    ${lineBlock("vehicles", "车型", st.vehicles.length + " 个", tagGroup("vehicles", st.vehicles, "请输入车型"))}
    ${lineBlock("tonnages", "吨位", st.tonnages.length + " 个", tagGroup("tonnages", st.tonnages, "请输入数字，自动加 T"))}
  </section>`;
}
function aboutSection() {
  const sources = S.updateSources;
  const label = p => p ? p.replace(/^https?:\/\//,"").replace(/\/$/,"") : "GitHub 直连";
  return `<section class="card grow about-card">
    <div class="about-head">
      <img class="about-logo" src="logo.png" alt="dj56">
      <div class="about-name">物流站点账本 dj56</div>
      <div class="help-text">当前版本 <b id="about-version" title="双击打开仓库">v${esc(S.appVersion)}</b></div>
      <div id="update-area">
        ${S.updateInfo
          ? `<div class="update-found">发现新版本 <b>v${esc(S.updateInfo.version)}</b>（${esc(S.updateInfo.assetName)}）</div>
             <div class="btn-row">
               <button class="btn primary" data-action="update-install">一键更新安装</button>
               <button class="btn" data-action="update-check">重新检查</button>
             </div>`
          : `<button class="btn primary" data-action="update-check">检查更新</button>`}
        <div id="update-progress"></div>
      </div>
    </div>
    <div class="line-block${S.aboutFuncOpen ? " open" : ""}">
      <div class="dav-head line-head" data-action="about-func-toggle">
        <span><b>软件功能</b></span>
        <span class="dav-arrow">${S.aboutFuncOpen ? "▾" : "▸"}</span>
      </div>
      ${S.aboutFuncOpen ? `<div class="about-text about-func">
        · 每车录入：车牌两段选、车运价、临时加价、发站初计、到站收入<br>
        · 利润自动算：发站/到站按比例分，水分、亏损自动提示<br>
        · 仪表盘查流水改流水，报表月度/年度汇总打印导出<br>
        · WebDAV 同步（坚果云等），多设备一份账，云端快照+本地备份<br>
        · 主题色自定义，满屏一页不用拖拉
      </div>` : ""}
    </div>
    <div class="section-title">在线更新加速线路</div>
    <div class="help-text">更新下载多源竞速：并行探测下面线路，哪个快用哪个，中途失败自动切源并断点续传；GitHub 直连兜底。线路可增删。</div>
    <div class="source-tags">${sources.map((p,i)=>`<span class="source-tag">${esc(label(p))}<button type="button" data-action="source-del" data-i="${i}" title="删除">×</button></span>`).join("")}</div>
    <div class="add-row"><input id="new-source" placeholder="请输入加速前缀">
      <button class="btn primary small" data-action="source-add">添加</button>
      <button class="btn small" data-action="source-reset">恢复默认</button></div>
    <div class="about-text about-release">发布包：dj56v-v${esc(S.appVersion)}.apk<b>「双击版本号打开仓库」</b></div>
    <div class="section-title">联系方式</div>
    <div class="about-text">
      微信：<b>adjleivs</b>（暗号 dj56）<br>
      Telegram：<b>@djkyc</b><br>
      Email：<b>aff@v.cd</b>
    </div>
    <div class="btn-row">
      <button class="btn small" data-action="show-welcome">查看欢迎提示</button>
    </div>
  </section>`;
}
async function renderSettings(el) {
  const tab = S.settingsTab;
  let body = "";
  const inner = tab === "basic" ? basicSection()
    : tab === "lineStation" ? lineStationSection()
    : aboutSection();
  body = `<div class="scroll-y page-scroll" data-settings-tab="${tab}">${inner}</div>`;
  el.innerHTML = `
    <div class="page-head"><div><h1>设置</h1><div class="sub">${esc(S.terminalDisplay)}</div></div></div>
    ${settingsTabs()}${body}`;
  if (tab === "basic" && S.backups === null) refreshBackups(false);
}
async function refreshBackups(notify) {
  try {
    S.backups = await invoke("list_backups");
  } catch (e) {
    S.backups = [];
    if (notify) toast(String(e), "error");
  }
  if (S.page === "settings" && S.settingsTab === "basic") render();
}
async function saveSettingsAndMaybeSync(message) {
  S.settings = await invoke("update_settings", {settings: S.settings});
  if (S.config.webdavUser && S.config.webdavPassword) {
    toast("正在同步到云端...", "info");
    const r = await invoke("sync_now", {manual:false});
    S.syncMessage = r.ok ? `同步完成：上传 ${r.uploaded}，下载 ${r.downloaded}，合并 ${r.merged}` : (r.error || "同步失败");
    toast(r.ok ? message : S.syncMessage, r.ok ? "success" : "error");
    await refreshBootstrap();
  } else {
    toast(message + "（未配置 WebDAV，仅保存到本地）", "success");
  }
  render();
}
async function saveUpdateSources() {
  S.config.updateSources = S.updateSources;
  S.config = await invoke("update_local_config", {config: S.config});
  render();
}

/* ---------- 欢迎提示 ---------- */
function showWelcome() {
  const root = $("#modal-root");
  root.innerHTML = `<div class="modal-mask"><div class="modal">
    <div class="m-head"><h2>欢迎使用物流站点账本</h2></div>
    <div class="m-body">
      <div class="welcome-list">
        1. 先到「设置」建站点和固定线路<br>
        2. 「录入」记每车，车牌分两段选<br>
        3. 「仪表盘」查流水、改临时加价<br>
        4. 「报表」看月度/年度汇总和水分<br>
        5. 设置里配 WebDAV 可多设备同步（坚果云用应用密码）
      </div>
      <label class="welcome-check">
        <input type="checkbox" id="welcome-no-show"> 已阅读，下次不再显示
      </label>
      <div class="help-text">不勾选的话，每次打开都会弹出这个提示</div>
    </div>
    <div class="m-foot"><button class="btn primary" id="welcome-ok">知道了，开始使用</button></div>
  </div></div>`;
  $("#welcome-ok").onclick = async () => {
    const checked = $("#welcome-no-show").checked;
    root.innerHTML = "";
    if (checked && !S.config.hasSeenOnboarding) {
      S.config.hasSeenOnboarding = true;
      try { S.config = await invoke("update_local_config", {config: S.config}); } catch {}
    }
  };
}

/* ---------- 导航与渲染（五页常驻 DOM，不重建） ---------- */
const TABS = [["home","首页","⌂"],["entry","录入","＋"],["dashboard","仪表盘","◔"],["report","报表","▥"],["settings","设置","⚙"]];
function buildPages() {
  $("#app").innerHTML = TABS.map(([k]) =>
    `<section class="page" id="page-${k}"></section>`).join("");
  $("#tabbar").innerHTML = TABS.map(([k,label,ico]) =>
    `<button class="tab" data-action="nav" data-page="${k}">
      <span class="ico">${ico}</span><span>${label}</span></button>`).join("");
}
let rendering = false, renderQueued = false, lastRenderKey = "";
async function render() {
  if (rendering) { renderQueued = true; return; }
  rendering = true;
  /* 第18条：同页重绘保持滚动位置和输入焦点，填 WebDAV 不跳顶。 */
  const renderKey = S.page + "|" + (S.page === "settings" ? S.settingsTab : "");
  const sameView = renderKey === lastRenderKey;
  let savedScroll = null, savedFocus = null;
  if (sameView) {
    const sc = $("#page-" + S.page + " .page-scroll");
    if (sc) savedScroll = sc.scrollTop;
    const ae = document.activeElement;
    if (ae && (ae.dataset?.sync || ae.id)) {
      savedFocus = {sync: ae.dataset?.sync || "", id: ae.id || "",
        start: ae.selectionStart, end: ae.selectionEnd};
    }
  }
  $$("#tabbar .tab").forEach(b => b.classList.toggle("active", b.dataset.page === S.page));
  $$(".page").forEach(p => p.classList.toggle("active", p.id === "page-" + S.page));
  const el = $("#page-" + S.page);
  try {
    if (S.page === "home") await renderHome(el);
    else if (S.page === "entry") await renderEntry(el);
    else if (S.page === "dashboard") await renderDashboard(el);
    else if (S.page === "report") await renderReport(el);
    else if (S.page === "settings") await renderSettings(el);
  } catch (e) {
    el.innerHTML = emptyState("加载失败", String(e && e.message ? e.message : e));
  } finally {
    lastRenderKey = renderKey;
    if (sameView && savedScroll != null) {
      const sc = $("#page-" + S.page + " .page-scroll");
      if (sc) sc.scrollTop = savedScroll;
    }
    if (sameView && savedFocus) {
      const fe = savedFocus.sync ? $(`[data-sync="${savedFocus.sync}"]`)
        : savedFocus.id ? document.getElementById(savedFocus.id) : null;
      if (fe && document.activeElement !== fe) {
        fe.focus({preventScroll:true});
        try { fe.setSelectionRange(savedFocus.start, savedFocus.end); } catch {}
        const sc = $("#page-" + S.page + " .page-scroll");
        if (sc && savedScroll != null) sc.scrollTop = savedScroll;
      }
    }
    rendering = false;
    if (renderQueued) { renderQueued = false; render(); }
  }
}
async function refreshBootstrap() {
  const b = await invoke("get_bootstrap");
  S.config = b.config; S.settings = b.settings; S.recentPlates = b.recentPlates;
  S.today = b.today; S.curY = b.currentYear; S.curM = b.currentMonth;
  S.appVersion = b.appVersion || S.appVersion;
  S.years = b.years || [S.curY];
  S.terminalDisplay = b.terminalDisplay || "";
  S.updateSources = (b.updateSources || []).filter(p => !/mirror\.ghproxy\.com|gh\.llkk\.cc/.test(p));
  if (!S.syncForm) S.syncForm = makeSyncForm(S.config);
}
let syncing = false;
async function doSync(silent, manual) {
  if (syncing) return;
  if (!S.config?.webdavUser || !S.config?.webdavPassword) {
    if (!silent) toast("请先在设置-基础展开 WebDAV 配置填账号密码", "error");
    return;
  }
  syncing = true;
  S.syncMessage = "同步中...";
  if (S.page === "settings") render();
  try {
    const r = await invoke("sync_now", {manual: !!manual});
    S.lastSyncAt = Date.now();
    S.syncMessage = r.ok
      ? `同步完成：上传 ${r.uploaded}，下载 ${r.downloaded}，合并 ${r.merged}`
      : (r.error || "同步失败");
    if (!silent || !r.ok) toast(r.ok ? "同步完成" : S.syncMessage, r.ok ? "success" : "error");
    if (r.ok) { S.backups = null; await refreshBootstrap(); }
  } catch (e) {
    S.syncMessage = String(e);
    if (!silent) toast(S.syncMessage, "error");
  } finally {
    syncing = false;
    render();
  }
}
function maybeAutoSync(force) {
  if (!S.config?.autoSync) return;
  if (!force && Date.now() - S.lastSyncAt < 5*60*1000) return;
  doSync(true, false);
}

/* ---------- 在线更新（加速下载 + 自动安装） ---------- */
async function checkUpdateFlow() {
  toast("正在检查更新…", "info");
  try {
    const info = await invoke("check_update");
    if (!info) {
      S.updateInfo = null;
      toast(`已是最新版本 v${S.appVersion}（仓库暂无更新的 dj56 发布）`, "success");
    } else {
      S.updateInfo = info;
      toast(`发现新版本 v${info.version}`, "success");
    }
  } catch (e) {
    toast(String(e), "error");
  }
  render();
}
async function startUpdateFlow() {
  if (!S.updateInfo) return;
  await invoke("start_update_download", {info: S.updateInfo});
  clearInterval(S.updatePoll);
  S.updatePoll = setInterval(async () => {
    try {
      const st = await invoke("update_status");
      const p = st.progress;
      const box = $("#update-progress");
      if (box) {
        box.innerHTML = `<div class="update-bar"><span style="width:${p.percent}%"></span></div>
          <div class="help-text">${esc(p.message)}${p.total ? `（${(p.downloaded/1048576).toFixed(1)}/${(p.total/1048576).toFixed(1)} MB · ${p.percent}%）` : ""}</div>
          ${st.running ? `<button class="btn small danger" data-action="update-cancel">取消下载</button>` : ""}`;
      }
      if (!st.running) {
        clearInterval(S.updatePoll);
        if (p.phase === "done" && st.filePath) {
          toast("下载完成，正在打开安装…", "success");
          const r = Native.call("installApk", st.filePath);
          if (r === "need_permission") {
            await alertBox("允许安装", "更新包已下载。\n请允许本应用的安装/存储权限，授权后会自动打开安装界面覆盖安装（数据保留），更新包同时保存在手机 Download 目录。");
          } else if (r !== "installing" && r !== true) {
            await alertBox("下载完成", `更新包已下载到手机 Download 目录，请在文件管理 Download 里点它安装（数据保留）。${r ? "\n" + r : ""}`);
          }
        } else if (p.phase === "error") {
          toast(p.message, "error");
        }
        render();
      }
    } catch (e) {
      clearInterval(S.updatePoll);
    }
  }, 500);
}

/* ---------- 事件 ---------- */
/* 输入重复守卫（2026-12-17 用户 ApkStart 实测：比例框输 45 变 4455）：
   ApkStart/模拟器物理键盘 + 输入法会把同一字符经硬件按键与 IME 提交
   两条路各插入一遍（inputmode=decimal 数字框最明显），页面代码本身
   没有回写也会重复。beforeinput 阶段拦截：同一输入框、同一单字符、
   光标紧跟上一字符、40ms 内的第二次 insertText 视为重复插入丢弃。
   正常连打相同数字（2000 的 00）人工间隔远大于 40ms，不受影响；
   输入法组合输入（isComposing）不拦截。覆盖全部 input/textarea。 */
let lastInsert = null;
document.addEventListener("beforeinput", e => {
  if (e.isComposing || e.inputType !== "insertText" || !e.data || e.data.length !== 1) return;
  const el = e.target;
  if (!el || (el.tagName !== "INPUT" && el.tagName !== "TEXTAREA")) return;
  const now = performance.now();
  const caret = typeof el.selectionStart === "number" ? el.selectionStart : -1;
  if (lastInsert && lastInsert.el === el && lastInsert.data === e.data
      && now - lastInsert.time < 40 && caret === lastInsert.caret + 1) {
    e.preventDefault();
    return;
  }
  lastInsert = {el, data: e.data, time: now, caret};
}, true);
document.addEventListener("click", async e => {
  const dateEl = e.target.closest("[data-datepick]");
  if (dateEl) {
    openDatePicker(dateEl, iso => {
      dateEl.dataset.dateValue = iso;
      dateEl.value = fmtDateCn(iso);
      if (dateEl.dataset.datepick === "entry") {
        if (!S.entry.form) S.entry.form = entryDefaults();
        S.entry.form.date = iso;
        delete S.entry.errors.date;
      }
    });
    return;
  }
  const plateBtn = e.target.closest("[data-plate-seg1]");
  if (plateBtn && window.__plateDragged) { window.__plateDragged = false; return; }
  if (plateBtn) {
    if (!S.entry.form) S.entry.form = entryDefaults();
    S.entry.form.plateSeg1 = plateBtn.dataset.plateSeg1;
    delete S.entry.errors.plate;
    const input = $("[data-entry='plateSeg1']");
    if (input) input.value = plateBtn.dataset.plateSeg1;
    const pop = $("#plate-pop");
    if (pop) { pop.classList.add("hidden"); pop.innerHTML = ""; }
    const prev = $("#plate-prev");
    if (prev) prev.textContent =
      `车牌：${S.entry.form.plateSeg1}·${(S.entry.form.plateSeg2 || "？").toUpperCase()}`;
    const seg2 = $("[data-entry='plateSeg2']");
    if (seg2) seg2.focus();
    return;
  }
  const btn = e.target.closest("[data-action]");
  if (!btn) return;
  const action = btn.dataset.action;
  try {
    switch (action) {
      case "nav": S.page = btn.dataset.page; render(); break;
      case "metric-help": e.stopPropagation(); alertBox(btn.dataset.label, btn.dataset.help); break;
      case "theme-open": themePicker(); break;
      case "home-year": S.homeYear = Number(btn.dataset.year); render(); break;
      case "home-day": S.homeDay = Number(btn.dataset.day); render(); break;
      case "entry-save": await saveEntry(); break;
      case "entry-new":
        S.entry.form = entryDefaults(); S.entry.errors = {}; S.entry.editingId = "";
        render(); toast("已新增空白表单，请填写", "success"); break;
      case "entry-exit":
        S.entry.form = entryDefaults(); S.entry.errors = {}; S.entry.editingId = "";
        render(); toast("已退出编辑", "info"); break;
      case "entry-clear": {
        if (await confirmBox("清空表单", "清空当前表单全部内容？已保存的记录不受影响。", "清空")) {
          S.entry.form = entryBlank(); S.entry.errors = {}; S.entry.editingId = "";
          render(); toast("已清空", "success");
        }
        break;
      }
      case "entry-delete": {
        if (await confirmBox("确认删除", "删除后不可恢复", "删除")) {
          try { await invoke("delete_trips", {ids:[S.entry.editingId]}); toast("已删除", "success"); }
          catch (err) { toast(String(err), "error"); }
          S.entry.editingId = ""; S.entry.form = null; render();
          maybeAutoSync(true);
        }
        break;
      }
      case "dash-sort": S.dash.sort = btn.dataset.sort; S.dash.page = 1; render(); break;
      case "pager-prev": case "pager-next": {
        const st = btn.dataset.key === "report" ? S.report : S.dash;
        st.page += action === "pager-next" ? 1 : -1;
        if (st.page < 1) st.page = 1;
        render(); break;
      }
      case "dash-only-loss": S.dash.onlyLoss = !S.dash.onlyLoss; S.dash.page = 1; render(); break;
      case "dash-row": {
        const id = btn.dataset.id;
        S.dash.expandId = S.dash.expandId === id ? "" : id;
        render().then(() => {
          const er = document.querySelector(".edit-row");
          if (er) er.scrollIntoView({block:"nearest"});
        }); break;
      }
      case "dash-edit-cancel": S.dash.expandId = ""; render(); break;
      case "dash-edit-delete": {
        if (await confirmBox("确认删除", "删除这一车？删除后不可恢复。", "删除")) {
          await invoke("delete_trips", {ids:[btn.dataset.id]});
          S.dash.expandId = "";
          toast("已删除", "success"); render(); maybeAutoSync(true);
        }
        break;
      }
      case "dash-edit-save": {
        const id = btn.dataset.id;
        const orig = await invoke("get_trip", {id});
        if (!orig) { toast("未找到要修改的记录", "error"); break; }
        const get = name => $(`[data-edit="${name}"]`)?.value ?? "";
        const trip = {...orig,
          date: $(`[data-edit="date"]`)?.dataset.dateValue || orig.date,
          departureStation: get("departureStation"),
          arrivalStation: get("arrivalStation"), plate: get("plate").toUpperCase(),
          vehicle: get("vehicle"), tonnage: get("tonnage"),
          freight: parseMoney(get("freight")), tempSurcharge: parseMoney(get("tempSurcharge")),
          initialCalc: parseMoney(get("initialCalc")), departureCash: parseMoney(get("departureCash")),
          inKindCompensation: parseMoney(get("inKindCompensation")),
          compensation: parseMoney(get("compensation")),
          arrivalIncome: parseMoney(get("arrivalIncome"))};
        await invoke("save_trip", {trip, editingId: id});
        S.dash.expandId = "";
        await refreshBootstrap();
        toast("已保存，利润/水分与报表已重算", "success");
        render(); maybeAutoSync(true);
        break;
      }
      case "report-mode": S.report.mode = btn.dataset.mode; S.report.page = 1; render(); break;
      case "report-prev": case "report-next": {
        const d = action === "report-prev" ? -1 : 1;
        if (S.report.mode === "year") S.report.year += d;
        else {
          S.report.month += d;
          if (S.report.month < 1) { S.report.month = 12; S.report.year--; }
          if (S.report.month > 12) { S.report.month = 1; S.report.year++; }
        }
        S.report.page = 1;
        render(); break;
      }
      case "report-row": case "entry-recent": await startEdit(btn.dataset.id); break;
      case "report-print": {
        if (!reportCache.trips.length) { toast("暂无数据可打印", "info"); break; }
        const html = reportHtml();
        const choice = await modal({title:"报表预览", buttons:[
          {label:"取消", value:null},{label:"保存文件", value:"save"},{label:"打印", cls:"primary", value:"print"}],
          bodyHtml:`<iframe class="preview-frame" srcdoc="${esc(html)}"></iframe>`});
        if (choice === "save") {
          const path = await invoke("export_file", {
            fileName:`物流站点账本-${reportTitle()}.html`,
            content:`<!doctype html><html><head><meta charset="utf-8"></head><body>${html}</body></html>`});
          toast("已保存：" + path, "success");
        } else if (choice === "print") {
          $("#print-area").innerHTML = html;
          window.print();
        }
        break;
      }
      case "report-csv": {
        if (!reportCache.trips.length) { toast("暂无数据可导出", "info"); break; }
        const cell = v => `"${String(v ?? "").replace(/"/g,'""')}"`;
        const lines = [TABLE_COLS.join(",")];
        for (const t of reportCache.trips) {
          lines.push([t.date,t.departureStation,t.arrivalStation,t.plate,t.vehicle,
            t.freight,t.tempSurcharge||0,t.initialCalc,t.departureCash,
            t.inKindCompensation,t.compensation,t.arrivalIncome,
            profitOf(t).toFixed(2),shuifenOf(t).toFixed(2)].map(cell).join(","));
        }
        const s = summarize(reportCache.trips);
        lines.push(["合计","","","",`${s.totalTrips}车`,s.freightBase,s.tempSurcharge,"",
          s.departureCash,"","",s.arrivalIncome,s.totalProfit.toFixed(2),s.shuifen.toFixed(2)].map(cell).join(","));
        const path = await invoke("export_file", {
          fileName:`物流站点账本-${reportTitle()}.csv`,
          content:"\ufeff" + lines.join("\n")});
        toast("已导出：" + path, "success");
        break;
      }
      case "settings-tab": S.settingsTab = btn.dataset.tab; render(); break;
      case "dav-toggle": S.davOpen = !S.davOpen; render(); break;
      case "line-toggle": {
        /* 手风琴：展开一块、其余收缩，满屏不挤压重叠 */
        const k = btn.dataset.key;
        const willOpen = !S.lineOpen[k];
        Object.keys(S.lineOpen).forEach(x => S.lineOpen[x] = false);
        S.lineOpen[k] = willOpen;
        render(); break;
      }
      case "about-func-toggle": S.aboutFuncOpen = !S.aboutFuncOpen; render(); break;
      case "show-welcome": showWelcome(); break;
      case "save-basic": {
        const name = $("#station-name").value.trim();
        const rawRate = $("#global-rate").value.trim();
        const pct = Number(rawRate);
        if (!rawRate || isNaN(pct) || pct < 0 || pct > 100) { toast("发站比例请输入 0-100", "error"); break; }
        S.settings.stationName = name;
        S.settings.fazhanRate = pct / 100;
        await saveSettingsAndMaybeSync("站点与比例已保存");
        break;
      }
      case "rate-add": {
        const year = $("#rate-year").value, dep = $("#rate-dep").value, arr = $("#rate-arr").value;
        const raw = $("#rate-value").value.trim();
        const pct = Number(raw);
        if (!raw || isNaN(pct) || pct < 0 || pct > 100) { toast("请输入 0-100 之间的比例值（%）", "error"); break; }
        if (!dep || !arr) { toast("请选择发站和到站", "error"); break; }
        const route = `${dep}→${arr}`;
        S.settings.fazhanRevenueRateByYearAndRoute = S.settings.fazhanRevenueRateByYearAndRoute || {};
        const byYear = S.settings.fazhanRevenueRateByYearAndRoute[year] =
          S.settings.fazhanRevenueRateByYearAndRoute[year] || {};
        byYear[route] = pct/100;
        await saveSettingsAndMaybeSync("已保存年度+线路比例");
        break;
      }
      case "rate-del": {
        const {year, route} = btn.dataset;
        if (await confirmBox("确认删除", `删除 ${year} 年 ${route} 比例配置`, "删除")) {
          const byYear = S.settings.fazhanRevenueRateByYearAndRoute?.[year];
          if (byYear) { delete byYear[route];
            if (!Object.keys(byYear).length) delete S.settings.fazhanRevenueRateByYearAndRoute[year]; }
          await saveSettingsAndMaybeSync("已删除年度+线路比例");
        }
        break;
      }
      case "sync-autosync": {
        S.config.autoSync = !S.config.autoSync;
        S.config = await invoke("update_local_config", {config: S.config});
        if (S.syncForm) S.syncForm.autoSync = S.config.autoSync;
        toast(S.config.autoSync ? "自动同步已开" : "自动同步已关", "success");
        render(); break;
      }
      case "sync-test": {
        stashDavProfile();
        btn.disabled = true; btn.textContent = "测试中...";
        const r = await invoke("test_webdav", {config: S.syncForm});
        S.syncResult = r; render(); break;
      }
      case "sync-save": {
        stashDavProfile();
        let r = await invoke("save_webdav_config", {config: S.syncForm, confirmed:false});
        if (r.status === "need_confirm") {
          const ok = await confirmBox("确认更换 WebDAV", r.message, "确定更换");
          if (!ok) break;
          r = await invoke("save_webdav_config", {config: S.syncForm, confirmed:true});
        }
        if (r.status === "ask_cloud") {
          const info = r.cloudSettings;
          const detail = info
            ? `\n云端站点：${info.stationName}，站点 ${info.stations} 个，线路/车型 ${info.vehicles} 个，吨位 ${info.tonnages} 个。`
            : "";
          const pull = await confirmBox("拉取云端设置？",
            r.message + detail + "\n选「拉取」用云端站点/线路/比例；选「取消」保留本机设置并上传覆盖云端。账本都会合并。", "拉取");
          r = await invoke("confirm_cloud_settings", {pull});
        }
        if (r.status === "saved") {
          S.backups = null;
          S.syncResult = {ok:true, message:r.message};
          if (r.syncMessage) S.syncMessage = r.syncMessage;
          await refreshBootstrap();
          S.syncForm = makeSyncForm(S.config);
          toast(r.message, "success");
        } else {
          S.syncResult = {ok:false, message:r.message};
          toast(r.message, "error");
        }
        render(); break;
      }
      case "sync-now": await doSync(false, true); break;
      case "backup-export-local": {
        const r = await invoke("export_backup_local");
        toast(r.message, "success"); break;
      }
      case "backup-import-local": {
        const files = await invoke("list_import_files");
        if (!files.length) {
          await alertBox("从本地导入恢复",
            "没找到本地备份文件。先「导出备份到本地」，或把 56-时间.zip 放到 Download/dj56 文件夹再来导入。");
          break;
        }
        const pick = await modal({title:"选择本地备份恢复", buttons:[{label:"取消", value:null}],
          bodyHtml: files.map((f,i) =>
            `<div class="list-row"><div><div class="name">${esc(f.name)}</div>
             <div class="meta">${esc(f.path)} · ${(f.size/1024).toFixed(0)} KB</div></div>
             <button class="btn small primary" data-import="${i}">恢复</button></div>`).join("")});
        void pick;
        break;
      }
      case "backup-restore": {
        if (await confirmBox("恢复云端快照", `确认恢复 ${btn.dataset.name}？当前数据将被覆盖（恢复前会自动再留一份快照）。`, "恢复")) {
          const r = await invoke("restore_backup", {path: btn.dataset.path});
          toast(r.message, "success");
          S.backups = null;
          await refreshBootstrap(); render();
        }
        break;
      }
      case "backup-delete": {
        if (await confirmBox("删除快照", `删除云端快照 ${btn.dataset.name}？`, "删除")) {
          toast(await invoke("delete_backup", {path: btn.dataset.path}), "success");
          S.backups = null; render();
        }
        break;
      }
      case "route-add": {
        const dep = $("#route-dep").value, arr = $("#route-arr").value;
        if (!dep || !arr) { toast("请选择发站和到站", "error"); break; }
        S.settings.fixedRoutes = fixedRoutes();
        if (S.settings.fixedRoutes.some(r=>r.departureStation===dep && r.arrivalStation===arr)) {
          toast("这条线路已存在", "info"); break;
        }
        const route = {id:"r"+Date.now().toString(36), departureStation:dep, arrivalStation:arr};
        S.settings.fixedRoutes.push(route);
        if (!S.settings.defaultRouteId) S.settings.defaultRouteId = route.id;
        await saveSettingsAndMaybeSync("线路已添加");
        break;
      }
      case "route-default":
        S.settings.defaultRouteId = btn.dataset.id;
        await saveSettingsAndMaybeSync("已设为默认线路");
        break;
      case "route-del": {
        if (await confirmBox("确认删除", "删除这条固定线路？", "删除")) {
          S.settings.fixedRoutes = fixedRoutes().filter(r=>r.id!==btn.dataset.id);
          if (S.settings.defaultRouteId === btn.dataset.id)
            S.settings.defaultRouteId = S.settings.fixedRoutes[0]?.id || null;
          await saveSettingsAndMaybeSync("线路已删除");
        }
        break;
      }
      case "station-add": {
        const name = $("#new-station").value.trim();
        if (!name) break;
        if (stationNames().includes(name)) { toast("站点已存在", "info"); break; }
        S.settings.stations.push({id:"st_"+Date.now().toString(36), name, status:"运行中"});
        await saveSettingsAndMaybeSync("站点已添加");
        break;
      }
      case "station-del": {
        if (await confirmBox("确认删除", `删除站点：${btn.dataset.name}（已有记录不受影响）`, "删除")) {
          S.settings.stations = S.settings.stations.filter(x=>x.id!==btn.dataset.id);
          await saveSettingsAndMaybeSync("站点已删除");
        }
        break;
      }
      case "item-add": {
        const kind = btn.dataset.kind;
        let v = $("#new-"+kind).value.trim();
        if (kind === "tonnages" && /^\d+(\.\d+)?[tT]?$/.test(v))
          v = v.replace(/[tT]$/, "") + "T";
        if (!v) break;
        const list = kind === "vehicles" ? S.settings.vehicles : S.settings.tonnages;
        if (!list.includes(v)) list.push(v);
        await saveSettingsAndMaybeSync("已添加");
        break;
      }
      case "item-del": {
        const kind = btn.dataset.kind, v = btn.dataset.v;
        const label = kind === "vehicles" ? "车型" : "吨位";
        if (await confirmBox("确认删除", `删除${label}：${v}`, "删除")) {
          if (kind === "vehicles") S.settings.vehicles = S.settings.vehicles.filter(x=>x!==v);
          else S.settings.tonnages = S.settings.tonnages.filter(x=>x!==v);
          await saveSettingsAndMaybeSync("已删除");
        }
        break;
      }
      case "update-check": await checkUpdateFlow(); break;
      case "update-install": await startUpdateFlow(); break;
      case "update-cancel": await invoke("cancel_update"); break;
      case "source-del": {
        S.updateSources.splice(Number(btn.dataset.i), 1);
        await saveUpdateSources(); break;
      }
      case "source-add": {
        let v = $("#new-source").value.trim();
        if (!v) break;
        if (!v.endsWith("/")) v += "/";
        if (!S.updateSources.includes(v)) S.updateSources.push(v);
        await saveUpdateSources();
        toast("加速线路已添加", "success");
        break;
      }
      case "source-reset": {
        S.updateSources = ["https://gh-proxy.com/","https://ghfast.top/","https://ghproxy.net/",""];
        await saveUpdateSources();
        toast("已恢复默认加速线路", "success");
        break;
      }
      case "open-repo": e.preventDefault(); openRepo(); break;
    }
  } catch (err) {
    toast(String(err && err.message ? err.message : err), "error");
  }
});
/* 本地导入文件选择（modal 内按钮） */
document.addEventListener("click", async e => {
  const b = e.target.closest("[data-import]");
  if (!b) return;
  const files = await invoke("list_import_files");
  const f = files[Number(b.dataset.import)];
  $("#modal-root").innerHTML = "";
  if (!f) return;
  if (await confirmBox("导入恢复", `确认从 ${f.name} 恢复？当前数据将被覆盖。`, "恢复")) {
    try {
      const r = await invoke("import_backup_file", {path: f.path});
      toast(r.message, "success");
      await refreshBootstrap(); render();
    } catch (err) { toast(String(err), "error"); }
  }
});
document.addEventListener("change", e => {
  const dashEl = e.target.closest("[data-dash]");
  if (dashEl) {
    const key = dashEl.dataset.dash;
    if (key === "routeId") {
      S.dash.routeId = dashEl.value;
      const r = fixedRoutes().find(x=>x.id===dashEl.value);
      S.dash.dep = r ? r.departureStation : "";
      S.dash.arr = r ? r.arrivalStation : "";
    } else if (key === "year" || key === "month") S.dash[key] = Number(dashEl.value);
    else {
      S.dash[key] = dashEl.value;
      if (key === "dep" || key === "arr") {
        const r = fixedRoutes().find(x=>x.departureStation===S.dash.dep && x.arrivalStation===S.dash.arr);
        S.dash.routeId = r ? r.id : "";
      }
    }
    S.dash.expandId = "";
    render();
    return;
  }
  const entryEl = e.target.closest("[data-entry]");
  if (entryEl) {
    if (!S.entry.form) S.entry.form = entryDefaults();
    S.entry.form[entryEl.dataset.entry] = entryEl.value;
    delete S.entry.errors[entryEl.dataset.entry];
    return;
  }
  const syncEl = e.target.closest("[data-sync]");
  if (syncEl) { S.syncForm[syncEl.dataset.sync] = syncEl.value; stashDavProfile(); return; }
  if (e.target.id === "dav-server") {
    switchDavServer(e.target.value);
    render();
  }
});
document.addEventListener("input", e => {
  const syncInput = e.target.closest("[data-sync]");
  if (syncInput && S.syncForm) { S.syncForm[syncInput.dataset.sync] = syncInput.value; stashDavProfile(); }
  const seg1El = e.target.closest("[data-entry='plateSeg1']");
  const seg2El = e.target.closest("[data-entry='plateSeg2']");
  if (seg1El || seg2El) {
    if (!S.entry.form) S.entry.form = entryDefaults();
    const f = S.entry.form;
    if (seg1El) f.plateSeg1 = seg1El.value;
    if (seg2El) {
      const up = seg2El.value.toUpperCase();
      if (up !== seg2El.value) seg2El.value = up; // 只在变化时回写，避免打断输入法组合
      f.plateSeg2 = up;
    }
    delete S.entry.errors.plate;
    const prev = $("#plate-prev");
    if (prev) prev.textContent = `车牌：${f.plateSeg1 || "？"}·${(f.plateSeg2 || "？").toUpperCase()}`;
    const pop = $("#plate-pop");
    if (pop && seg1El) {
      const q = seg1El.value.trim().toLowerCase();
      /* 输拼音首字母出全部相关省份（输 y 出云/渝/粤/豫/鄂）；输汉字出该省 */
      let hits = !q ? [] : PLATE_PROVINCES.filter(d =>
        (/^[a-z]$/.test(q) && d[2].includes(q))
        || d[0] === q[0] || d[1].includes(q)
        || (/^[a-z][a-z0-9]?$/.test(q) && d[2].includes(q[0])));
      if (q === "y") { /* 输 y 顺序：云/渝/粤/豫/鄂（2026-12-18 用户定） */
        const order = ["云","渝","粤","豫","鄂"];
        hits = hits.sort((a,b) => order.indexOf(a[0]) - order.indexOf(b[0]));
      }
      if (!hits.length) { pop.classList.add("hidden"); pop.innerHTML = ""; }
      else {
        pop.innerHTML = hits.map(d =>
          `<div class="plate-pop-row"><div class="plate-pop-head"><b>${d[0]}</b>`
          + `<span class="plate-pop-name">${d[1]}</span></div>`
          + `<div class="plate-pop-btns">`
          + PLATE_LETTERS.map(c =>
            `<button type="button" class="plate-pop-btn" data-plate-seg1="${d[0]}${c}">${d[0]}${c}</button>`).join("")
          + `</div></div>`).join("");
        pop.classList.remove("hidden");
        /* 面板固定在屏幕内：左右贴边留 12px，顶在输入框下方，高度封顶上下滑 */
        const rect = seg1El.getBoundingClientRect();
        pop.style.top = Math.round(rect.bottom + 6) + "px";
        pop.style.maxHeight = Math.max(180, window.innerHeight - rect.bottom - 96) + "px";
      }
    }
  }
  const moneyEl = e.target.closest("[data-entry]");
  if (moneyEl && S.page === "entry" && S.entry.form) {
    S.entry.form[moneyEl.dataset.entry] = moneyEl.value;
    const pv = entryPreview(S.entry.form);
    const box = $("#entry-preview");
    if (box) box.innerHTML =
      `本车利润 <b class="${pv.profit<0?"neg":"pos"}">¥${fmt(pv.profit)}</b> · 水分 <b class="green">¥${fmt(pv.shuifen)}</b>`;
    const sug = $("#entry-suggested");
    if (sug) sug.textContent = fmt(pv.suggested);
  }
  const plateFilter = e.target.closest("[data-dash='plate']");
  if (plateFilter) {
    S.dash.plate = plateFilter.value;
    clearTimeout(window.__plateTimer);
    window.__plateTimer = setTimeout(() => {
      render().then(() => {
        const el = $("[data-dash='plate']");
        if (el) { el.focus(); el.setSelectionRange(el.value.length, el.value.length); }
      });
    }, 450);
  }
  if (e.target.id === "new-tonnages") {
    const el = e.target;
    const core = el.value.replace(/[tT]+$/, "");
    if (/^\d+(\.\d*)?$/.test(core)) {
      const next = core + "T";
      if (el.value !== next) {
        el.value = next;
        try { el.setSelectionRange(core.length, core.length); } catch {}
      }
    } else if (/^[tT]$/.test(el.value)) el.value = "";
  }
  if (e.target.id === "global-rate") {
    const pct = Number(e.target.value);
    const el = $("#daozhan-rate");
    if (el && !isNaN(pct)) el.textContent = Math.round((100 - pct) * 100) / 100;
  }
});
/* 双击版本号打开仓库（2026-12-18 用户定；查更新用「检查更新」按钮） */
let lastVersionTap = 0, lastRepoOpen = 0;
function openRepo() {
  const now = Date.now();
  if (now - lastRepoOpen < 800) return;
  lastRepoOpen = now;
  const url = "https://github.com/djbadboy-56959566-qq-com/soft";
  if (!Native.call("openUrl", url)) toast(url, "info");
}
document.addEventListener("dblclick", e => {
  if (e.target.closest("#about-version")) openRepo();
});
document.addEventListener("click", e => {
  if (e.target.closest("#about-version")) {
    const now = Date.now();
    if (now - lastVersionTap < 450) { lastVersionTap = 0; openRepo(); }
    else lastVersionTap = now;
  }
  const pop = $("#plate-pop");
  if (pop && !pop.classList.contains("hidden")
      && !e.target.closest("#plate-pop") && !e.target.closest("[data-entry='plateSeg1']")) {
    pop.classList.add("hidden"); pop.innerHTML = "";
  }
});
document.addEventListener("visibilitychange", () => {
  if (!document.hidden) maybeAutoSync(false);
});

/* ---------- 启动 ---------- */
let bootTimerStarted = false;
async function startApp() {
  window.__ledgerBooted = true;
  try {
    bootStage(isTauriApp ? "正在读取本地数据..." : "浏览器模拟模式，正在加载模拟数据...");
    await refreshBootstrap();
    applyTheme(S.config.themeColor || DEFAULT_THEME);
    S.homeYear = S.curY;
    S.dash.year = S.curY; S.dash.month = S.curM;
    S.report.year = S.curY; S.report.month = S.curM;
    S.davOpen = false;
    buildPages();
    await render();
    bootStage("首页打开完成");
    // 原生桥上报机型 → 终端显示（桥未就绪重试；ApkStart 机型为空时用 UA 兜底，
    // 至少显示安卓版本，不长期「未知设备」）
    for (let attempt = 0; attempt < 5; attempt++) {
      let model = Native.call("deviceModel");
      let ver = Native.call("androidVersion");
      if (!model || !ver) {
        const ua = /Android ([\d.]+)(?:; ([^;)]+?)(?: Build\/|\)))?/.exec(navigator.userAgent || "");
        if (ua) { ver = ver || ua[1]; model = model || (ua[2] || "").trim(); }
      }
      if (model || ver) {
        try {
          S.terminalDisplay = await invoke("set_device_info",
            {model: String(model || ""), androidVersion: String(ver || "")});
          if (S.page === "settings") render();
        } catch {}
        break;
      }
      await new Promise(r => setTimeout(r, 600));
    }
    if (!S.config.hasSeenOnboarding) showWelcome();
    if (!bootTimerStarted) {
      bootTimerStarted = true;
      setInterval(() => maybeAutoSync(false), 60*1000);
    }
    maybeAutoSync(false);
  } catch (e) {
    console.error("[boot] failed", e);
    $("#app").innerHTML = `<div class="empty"><div class="t">启动失败</div>
      <div class="d">${esc(String(e && e.message ? e.message : e))}</div>
      <div style="margin-top:16px"><button class="btn primary" id="boot-retry">重试</button></div></div>`;
    const retry = $("#boot-retry");
    if (retry) retry.onclick = () => startApp();
  }
}
startApp();

document.addEventListener("touchstart", e => {
  if (e.target.closest(".plate-pop")) window.__plateTouchY = e.touches[0].clientY;
}, {passive:true});
document.addEventListener("touchmove", e => {
  if (window.__plateTouchY != null &&
      Math.abs(e.touches[0].clientY - window.__plateTouchY) > 12)
    window.__plateDragged = true;
}, {passive:true});
