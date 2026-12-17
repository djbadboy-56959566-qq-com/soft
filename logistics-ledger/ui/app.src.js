"use strict";
try { var __bs = document.querySelector("#boot-status"); if (__bs) __bs.textContent = "页面脚本已开始执行，正在初始化..."; } catch (e) {}
/* 物流站点账本 Rust 版前端（原生 JS，无框架）。
   计算口径与 Rust core/src/calc.rs 一致（旧移动端口径，待用户定版）。 */
const $ = (s, el) => (el || document).querySelector(s);
const $$ = (s, el) => [...(el || document).querySelectorAll(s)];
const esc = s => String(s ?? "").replace(/[&<>"']/g, c => ({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"}[c]));
const fmt = n => (Number(n) || 0).toLocaleString("zh-CN", {minimumFractionDigits:2, maximumFractionDigits:2});
const fmtCompact = n => { const v = Number(n) || 0, a = Math.abs(v);
  if (a >= 1e8) return fmt(v/1e8) + "亿"; if (a >= 1e4) return fmt(v/1e4) + "万"; return fmt(v); };
const pad2 = n => String(n).padStart(2, "0");
const monthRange = (y, m) => [`${y}-${pad2(m)}-01`, `${y}-${pad2(m)}-${pad2(new Date(y, m, 0).getDate())}`];

let toastTimer = null;
function toast(message, type = "info") {
  const el = $("#toast");
  el.textContent = message;
  el.className = "toast " + type;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => el.classList.add("hidden"), 2600);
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
    $$("button", root).forEach(btn => btn.onclick = () => {
      const v = buttons[Number(btn.dataset.i)].value;
      root.innerHTML = ""; resolve(v);
    });
    $(".modal-mask", root).addEventListener("click", e => {
      if (e.target.classList.contains("modal-mask")) { root.innerHTML = ""; resolve(null); }
    });
  });
}
const alertBox = (title, text) => modal({title, bodyHtml:`<p>${esc(text)}</p>`, buttons:[{label:"确定", cls:"primary", value:true}]});
const confirmBox = (title, text, okLabel="确定") => modal({title, bodyHtml:`<p>${esc(text)}</p>`,
  buttons:[{label:"取消", value:false},{label:okLabel, cls:"danger", value:true}]});

/* ---------- Tauri invoke + 浏览器模拟 fallback ---------- */
const isTauriApp = !!(window.__TAURI__ && window.__TAURI__.core);
function bootStage(text) {
  console.log("[boot]", text);
  const el = document.querySelector("#boot-status");
  if (el) el.textContent = text;
}
const INVOKE_TIMEOUTS = {get_bootstrap:8000, get_range_trips:15000, get_month_trips:15000,
  sync_now:180000, create_backup:180000, restore_backup:180000, list_backups:60000,
  test_webdav:60000, save_webdav_config:180000, inspect_remote_settings:60000,
  pull_remote_settings:60000};
async function invoke(cmd, args = {}) {
  const timeoutMs = INVOKE_TIMEOUTS[cmd] || 30000;
  const started = Date.now();
  console.log("[invoke]", cmd, "start");
  const call = isTauriApp ? window.__TAURI__.core.invoke(cmd, args) : mockInvoke(cmd, args);
  let timer = null;
  try {
    const result = await Promise.race([
      call,
      new Promise((_, reject) => {
        timer = setTimeout(() =>
          reject(new Error(`命令 ${cmd} 超时（${Math.round(timeoutMs/1000)} 秒无响应）`)), timeoutMs);
      }),
    ]);
    console.log("[invoke]", cmd, "ok", Date.now()-started, "ms");
    return result;
  } catch (e) {
    console.error("[invoke]", cmd, "failed", Date.now()-started, "ms", e);
    throw e;
  } finally {
    clearTimeout(timer);
  }
}
window.addEventListener("error", e => {
  console.error("[window.onerror]", e.message, e.filename, e.lineno);
  const el = document.querySelector("#boot-status");
  if (el) el.textContent = "页面脚本出错：" + (e.message || "未知错误");
});
window.addEventListener("unhandledrejection", e => {
  console.error("[unhandledrejection]", e.reason);
});

/* 浏览器打开时的数据模拟（仅调试/演示，APK 内走 Rust） */
const mockDb = (() => {
  try { return JSON.parse(localStorage.getItem("rust-ledger-mock") || "null"); } catch { return null; }
})();
let mock = mockDb || (() => {
  const stations = ["昆明","广东","景洪","大理"].map((name,i)=>({id:"st_"+i,name,status:"运行中"}));
  const settings = {version:"1.0",stationName:"昆明站（模拟）",stations,
    vehicles:["9.6栏","9.6柜","13.7板","17.5板"],tonnages:["17T","27T","32T","34T"],
    defaultVehicle:"9.6柜",defaultTonnage:"17T",defaultDepartureStation:"昆明",defaultArrivalStation:"广东",
    fazhanRevenueRateByYear:{},fazhanRevenueRateByYearAndRoute:{"2026":{"昆明→广东":0.9}},lastSyncTime:""};
  const config = {webdavUrl:"https://dav.jianguoyun.com/dav/",webdavUser:"",webdavPassword:"",
    webdavDir:"logistics_station_ledger",autoSync:true,theme:"light",deviceId:"dev_mock1234",hasSeenOnboarding:true};
  const trips = [];
  let seed = 42; const rnd = () => (seed = (seed*1103515245+12345)%2147483648) / 2147483648;
  const now = new Date();
  for (let back = 13; back >= 0; back--) {
    const d = new Date(now.getFullYear(), now.getMonth()-back, 1);
    const y = d.getFullYear(), m = d.getMonth()+1;
    for (let i = 0; i < 8; i++) {
      const dep = stations[Math.floor(rnd()*4)].name;
      let arr = stations[Math.floor(rnd()*4)].name; if (arr===dep) arr = "广东";
      const ai = 3000+Math.floor(rnd()*90)*100, dc = Math.floor(rnd()*30)*100, fr = 2000+Math.floor(rnd()*60)*100;
      trips.push({id:`mock-${y}-${m}-${i}`,date:`${y}-${pad2(m)}-${pad2(1+Math.floor(rnd()*27))}`,
        departureStation:dep,arrivalStation:arr,vehicle:settings.vehicles[Math.floor(rnd()*4)],
        plate:"云A"+(10000+Math.floor(rnd()*89999)),arrivalIncome:ai,departureCash:dc,freight:fr,
        inKindCompensation:0,compensation:0,initialCalc:ai+dc-fr,tonnage:"17T",
        createdAt:"",updatedAt:"",isDeleted:false});
    }
  }
  return {config, settings, trips, recentPlates:["云A12345"]};
})();
function mockSave(){ try{ localStorage.setItem("rust-ledger-mock", JSON.stringify(mock)); }catch{} }
async function mockInvoke(cmd, args) {
  const now = new Date();
  switch (cmd) {
    case "get_bootstrap": return {config:mock.config, settings:mock.settings, recentPlates:mock.recentPlates,
      today:`${now.getFullYear()}-${pad2(now.getMonth()+1)}-${pad2(now.getDate())}`,
      currentYear:now.getFullYear(), currentMonth:now.getMonth()+1};
    case "get_month_trips": return mock.trips.filter(t=>t.date.startsWith(`${args.year}-${pad2(args.month)}`));
    case "get_range_trips": return mock.trips.filter(t=>t.date>=args.start && t.date<=args.end);
    case "get_trip": return mock.trips.find(t=>t.id===args.id && !t.isDeleted) || null;
    case "save_trip": {
      const t = args.trip;
      if (args.editingId) { const i = mock.trips.findIndex(x=>x.id===args.editingId);
        if (i<0) throw "未找到要编辑的记录"; mock.trips[i] = {...t, id:args.editingId, isDeleted:false}; }
      else mock.trips.push({...t, id:"mock-"+Date.now(), isDeleted:false});
      mockSave(); return t;
    }
    case "delete_trips": { let n=0; mock.trips.forEach(t=>{ if(args.ids.includes(t.id)&&!t.isDeleted){t.isDeleted=true;n++;} });
      mockSave(); if(!n) throw "删除失败：未找到要删除的记录（可能已删除）"; return n; }
    case "update_settings": mock.settings = args.settings; mockSave(); return mock.settings;
    case "update_local_config": mock.config = args.config; mockSave(); return mock.config;
    case "test_webdav": return {ok:false, message:"浏览器模拟模式不支持 WebDAV"};
    case "save_webdav_config": return {status:"error", message:"浏览器模拟模式不支持 WebDAV", syncMessage:null};
    case "sync_now": return {ok:false, uploaded:0, downloaded:0, merged:0, error:"浏览器模拟模式不支持同步"};
    case "list_backups": throw "浏览器模拟模式不支持备份";
    case "create_backup": case "restore_backup": throw "浏览器模拟模式不支持备份";
    case "inspect_remote_settings": case "pull_remote_settings": throw "浏览器模拟模式不支持";
    case "export_file": return "（模拟）"+args.fileName;
    default: throw "未知命令 "+cmd;
  }
}

/* ---------- 全局状态 ---------- */
const S = {
  config:null, settings:null, recentPlates:[], today:"", curY:0, curM:0,
  page:"home", selectedRoute:null, syncMessage:"", lastSyncAt:0,
  homeYear:0, homeMetric:"totalIncome",
  dash:{year:0, month:0, dep:"", arr:"", plate:"", vehicle:"", sort:"date", adv:false},
  report:{year:0, month:0, dep:"", arr:"", plate:"", vehicle:"", sort:"date", adv:false,
          page:0, multi:false, selected:new Set()},
  entry:{editingId:"", form:null, errors:{}, saving:false},
  settingsTab:"sync", editingSync:false, syncForm:null, syncResult:null, backups:null,
};

function rateFor(trip) {
  const year = (trip.date||"").slice(0,4);
  const byRoute = S.settings?.fazhanRevenueRateByYearAndRoute?.[year];
  const key = `${trip.departureStation}→${trip.arrivalStation}`;
  if (byRoute && byRoute[key] != null) return byRoute[key];
  const byYear = S.settings?.fazhanRevenueRateByYear?.[year];
  if (typeof byYear === "number") return byYear;
  return 1;
}
function summarize(trips) {
  const s = {totalTrips:0,totalIncome:0,arrivalIncome:0,departureCash:0,freight:0,
             compensationAll:0,fazhanIncome:0,daozhanIncome:0,shuifen:0};
  for (const t of trips) {
    if (t.isDeleted) continue;
    const base = (t.arrivalIncome||0) + (t.departureCash||0), rate = rateFor(t);
    s.totalTrips++; s.totalIncome += base; s.arrivalIncome += t.arrivalIncome||0;
    s.departureCash += t.departureCash||0; s.freight += t.freight||0;
    s.compensationAll += (t.inKindCompensation||0) + (t.compensation||0);
    s.fazhanIncome += base*rate; s.daozhanIncome += base*(1-rate);
    s.shuifen += (t.initialCalc||0) - (t.arrivalIncome||0);
  }
  return s;
}
const METRICS = [
  {key:"totalTrips", label:"总车次", tone:"", money:false, help:"分录数量（已排除已删除记录）。"},
  {key:"totalIncome", label:"总收入", tone:"primary", money:true, help:"Σ(到站收入 + 发站现付)。"},
  {key:"fazhanIncome", label:"发站应收入", tone:"secondary", money:true, help:"Σ((到站收入 + 发站现付) × 发站应收入比例)，比例按分录年份+线路读取，未配置默认 100%。"},
  {key:"daozhanIncome", label:"到站应收入", tone:"primary", money:true, help:"Σ((到站收入 + 发站现付) × (1 - 发站应收入比例))，未配置默认 100%。"},
  {key:"shuifen", label:"总水分", tone:"auto", money:true, help:"Σ(发站初计 - 到站收入)。"},
  {key:"compensationAll", label:"累计赔偿", tone:"error", money:true, help:"Σ(送货(实物赔偿) + 赔偿)。"},
];
function statCard(metric, value, sub, onclick) {
  const tone = metric.tone === "auto" ? (value >= 0 ? "secondary" : "error") : metric.tone;
  const val = metric.money
    ? `<span class="yen">¥</span> ${fmtCompact(value)}`
    : `${value}`;
  return `<div class="stat ${tone}" ${onclick?`data-action="${onclick}" data-metric="${metric.key}"`:""}>
    <button class="help" data-action="metric-help" data-label="${esc(metric.label)}" data-help="${esc(metric.help)}">?</button>
    <div class="label">${esc(metric.label)}</div><div class="value">${val}</div>
    ${sub?`<div class="sub">${esc(sub)}</div>`:""}</div>`;
}
function emptyState(title, desc) {
  return `<div class="empty"><div class="t">${esc(title)}</div>${desc?`<div class="d">${esc(desc)}</div>`:""}</div>`;
}
function pageHead(title, sub, badge) {
  return `<div class="page-head head-row"><div><h1>${esc(title)}</h1>${sub?`<div class="sub">${esc(sub)}</div>`:""}</div>${badge||""}</div>`;
}

/* ---------- 首页 ---------- */
async function renderHome(el) {
  const station = S.settings.stationName || "默认站点";
  const [ms, me] = monthRange(S.curY, S.curM);
  const monthTrips = await invoke("get_range_trips", {start:ms, end:me});
  const monthSum = summarize(monthTrips);
  const year = S.homeYear || S.curY;
  const yearTrips = await invoke("get_range_trips", {start:`${year-1}-01-01`, end:`${year}-12-31`});
  const thisYear = yearTrips.filter(t => t.date.startsWith(String(year)));
  const yearSum = summarize(thisYear);
  const monthsDenom = year === S.curY ? S.curM : 12;
  const years = Array.from({length:6}, (_,i)=>S.curY-i);
  // 近12个月趋势（截至所选年当前月/12月）
  const endM = year === S.curY ? S.curM : 12;
  const buckets = [];
  for (let i = 11; i >= 0; i--) {
    const d = new Date(year, endM-1-i, 1);
    const key = `${d.getFullYear()}-${pad2(d.getMonth()+1)}`;
    buckets.push({key, sum:summarize(yearTrips.filter(t=>t.date.startsWith(key)))});
  }
  const metric = METRICS.find(m=>m.key===S.homeMetric) || METRICS[1];
  const max = Math.max(1, ...buckets.map(b=>Math.abs(b.sum[metric.key])));
  const trend = buckets.every(b=>b.sum[metric.key]===0)
    ? emptyState("暂无该指标趋势数据")
    : `<div class="trend">${buckets.map(b=>{
        const v = b.sum[metric.key];
        const h = Math.max(Math.abs(v)/max*120, 8);
        return `<div class="col"><div class="pct">${v>0?Math.round(v/max*100):0}%</div>
          <div class="track"><div class="bar" style="height:${h}px"></div></div>
          <div class="mon">${b.key}</div>
          <div class="amt">${metric.money?"¥ "+fmt(v):v+" 次"}</div></div>`;
      }).join("")}</div>`;
  el.innerHTML = `
    ${pageHead("物流站点账本系统", `【 ${station} 】`)}
    <section class="card"><div class="toolbar"><div><h2>本月概览</h2><div class="extra">${S.curY}-${pad2(S.curM)}</div></div></div>
      <div class="grid">${METRICS.map(m=>statCard(m, monthSum[m.key])).join("")}</div></section>
    <section class="card"><div class="toolbar"><div><h2>年度概览</h2></div>
      <div class="chip-row scroll">${years.map(y=>`<button class="chip ${y===year?"active":""}" data-action="home-year" data-year="${y}">${y}</button>`).join("")}</div></div>
      <div class="grid">${METRICS.map(m=>statCard(m, yearSum[m.key],
        m.money ? `月均 ¥${fmtCompact(yearSum[m.key]/monthsDenom)}` : `月均 ${(yearSum[m.key]/monthsDenom).toFixed(1)} 次`,
        "home-metric")).join("")}</div></section>
    <section class="card"><div class="toolbar"><div><h2>月度趋势 · ${esc(metric.label)}</h2>
      <div class="extra">近 12 个月（截至 ${year}-${pad2(endM)}）</div></div></div>${trend}</section>`;
}

/* ---------- 筛选共用 ---------- */
function filterTrips(trips, f) {
  let list = trips.filter(t=>!t.isDeleted)
    .sort((a,b)=> b.date.localeCompare(a.date) || String(b.updatedAt||"").localeCompare(String(a.updatedAt||"")));
  if (S.selectedRoute) {
    const [dep, arr] = S.selectedRoute.split("→");
    list = list.filter(t=>t.departureStation===dep && t.arrivalStation===arr);
  }
  const routeFiltered = list;
  if (f.vehicle) list = list.filter(t=>t.vehicle===f.vehicle);
  if (f.plate) list = list.filter(t=>(t.plate||"").includes(f.plate));
  if (f.dep) list = list.filter(t=>t.departureStation===f.dep);
  if (f.arr) list = list.filter(t=>t.arrivalStation===f.arr);
  if (f.sort === "income") list = [...list].sort((a,b)=>(b.arrivalIncome||0)-(a.arrivalIncome||0));
  return {list, routeFiltered};
}
function routesOf(trips) {
  return [...new Set(trips.filter(t=>!t.isDeleted && t.departureStation && t.arrivalStation)
    .map(t=>`${t.departureStation}→${t.arrivalStation}`))].sort();
}
function optionsHtml(values, current, allLabel) {
  return `<option value="">${esc(allLabel)}</option>` +
    values.map(v=>`<option value="${esc(v)}" ${v===current?"selected":""}>${esc(v)}</option>`).join("");
}
function filterCard(kind, f, trips, routeFiltered) {
  const years = Array.from({length:6},(_,i)=>S.curY-5+i);
  const deps = [...new Set(routeFiltered.map(t=>t.departureStation).filter(Boolean))];
  const arrs = [...new Set(routeFiltered.map(t=>t.arrivalStation).filter(Boolean))];
  const vehicles = [...new Set(routeFiltered.map(t=>t.vehicle).filter(Boolean))];
  return `<section class="card">
    <div class="toolbar"><div><h2>条件筛选</h2>${kind==="report"?'<div class="extra">支持年份和月份筛选</div>':""}</div>
      <button class="btn small" data-action="${kind}-reset">重置</button></div>
    <label class="field">线路筛选<select data-filter="${kind}:route">
      ${optionsHtml(routesOf(trips), S.selectedRoute||"", "全部线路")}</select></label>
    <div class="two-col">
      <label class="field">年份<select data-filter="${kind}:year">
        ${years.map(y=>`<option value="${y}" ${y===f.year?"selected":""}>${y}年</option>`).join("")}</select></label>
      <label class="field">月份<select data-filter="${kind}:month">
        ${Array.from({length:12},(_,i)=>i+1).map(m=>`<option value="${m}" ${m===f.month?"selected":""}>${pad2(m)}月</option>`).join("")}</select></label>
    </div>
    <div class="two-col">
      <label class="field">发站<select data-filter="${kind}:dep">${optionsHtml(deps, f.dep, "全部发站")}</select></label>
      <label class="field">到站<select data-filter="${kind}:arr">${optionsHtml(arrs, f.arr, "全部到站")}</select></label>
    </div>
    ${f.adv ? `
    <label class="field">车牌<input data-filter="${kind}:plate" placeholder="输入车牌关键字" value="${esc(f.plate)}"></label>
    <div class="chip-row">
      <button class="chip ${f.sort==="date"?"active":""}" data-action="${kind}-sort" data-sort="date">按日期</button>
      <button class="chip ${f.sort==="income"?"active":""}" data-action="${kind}-sort" data-sort="income">按收入</button>
    </div>
    ${kind==="report"
      ? `<div class="chip-row"><button class="chip ${!f.vehicle?"active":""}" data-action="report-vehicle" data-v="">全部车型</button>
         ${vehicles.map(v=>`<button class="chip ${f.vehicle===v?"active":""}" data-action="report-vehicle" data-v="${esc(v)}">${esc(v)}</button>`).join("")}</div>`
      : `<label class="field">车型筛选<select data-filter="${kind}:vehicle">${optionsHtml(vehicles, f.vehicle, "全部车型")}</select></label>`}
    ` : ""}
    <div style="text-align:right"><button class="btn small" data-action="${kind}-adv">${f.adv?"收起高级筛选":"高级筛选"}</button></div>
  </section>`;
}
const SUMMARY_CARDS = [
  {key:"totalTrips",label:"总车次",tone:"",money:false,help:"当前筛选条件下的分录数量（已排除已删除记录）。"},
  {key:"arrivalIncome",label:"到站收入",tone:"primary",money:true,help:"Σ(到站收入)，按当前筛选条件汇总。"},
  {key:"freight",label:"运费",tone:"error",money:true,help:"Σ(车费)，按当前筛选条件汇总。"},
  {key:"compensationAll",label:"送货赔偿",tone:"error",money:true,help:"Σ(送货(实物赔偿) + 赔偿)，按当前筛选条件汇总。"},
  {key:"departureCash",label:"发站总现付",tone:"secondary",money:true,help:"Σ(发站现付)，按当前筛选条件汇总。"},
  {key:"shuifen",label:"水分",tone:"auto",money:true,help:"Σ(发站初计 - 到站收入)，按当前筛选条件汇总。"},
  {key:"fazhanIncome",label:"发站应总收入",tone:"secondary",money:true,help:"Σ((到站收入 + 发站现付) × 发站应收入比例)，未配置默认 100%。"},
  {key:"daozhanIncome",label:"到站应总收入",tone:"primary",money:true,help:"Σ((到站收入 + 发站现付) × (1 - 发站应收入比例))，未配置默认 100%。"},
];
function summaryCard(title, list) {
  if (!list.length) return `<section class="card"><div class="toolbar"><h2>${title}</h2></div>${emptyState("暂无数据","当前筛选条件下没有记录。")}</section>`;
  const s = summarize(list);
  return `<section class="card"><div class="toolbar"><h2>${title}</h2></div>
    <div class="grid">${SUMMARY_CARDS.map(m=>statCard(m, s[m.key])).join("")}</div></section>`;
}

/* ---------- 仪表盘 ---------- */
async function renderDashboard(el) {
  const f = S.dash;
  const [start, end] = monthRange(f.year, f.month);
  const trips = await invoke("get_range_trips", {start, end});
  const {list, routeFiltered} = filterTrips(trips, f);
  el.innerHTML = pageHead("仪表盘") + filterCard("dash", f, trips, routeFiltered) + summaryCard("查询结果", list);
}

/* ---------- 报表 ---------- */
function recordCard(t) {
  const r = S.report, selected = r.selected.has(t.id);
  return `<div class="record ${selected?"selected":""}" data-action="record" data-id="${esc(t.id)}">
    <div class="r1"><span class="date">${esc(t.date)}</span>
      <span class="route">${esc(t.departureStation||"-")} → ${esc(t.arrivalStation||"-")}</span></div>
    <div class="r2"><span>${esc(t.plate)} · ${esc(t.vehicle)} · ${esc(t.tonnage)}</span>
      ${r.multi?`<span style="color:var(--primary);font-weight:800">${selected?"已选":"未选"}</span>`:""}</div>
    <div class="fin"><span>到站 ¥ ${fmt(t.arrivalIncome)}</span><span>现付 ¥ ${fmt(t.departureCash)}</span>
      <span>车费 ¥ ${fmt(t.freight)}</span><span>送 ¥${fmt(t.inKindCompensation)} · 赔 ¥${fmt(t.compensation)}</span>
      <span>初计 ¥ ${fmt(t.initialCalc)}</span></div></div>`;
}
let reportListCache = [];
async function renderReport(el) {
  const f = S.report;
  const [start, end] = monthRange(f.year, f.month);
  const trips = await invoke("get_range_trips", {start, end});
  const {list, routeFiltered} = filterTrips(trips, f);
  reportListCache = list;
  const pageCount = Math.max(1, Math.ceil(list.length/10));
  if (f.page >= pageCount) f.page = pageCount-1;
  const pageList = list.slice(f.page*10, f.page*10+10);
  el.innerHTML = pageHead("报表", `周期： ${start} ~ ${end}`)
    + filterCard("report", f, trips, routeFiltered)
    + summaryCard("筛选结果汇总", list)
    + `<section class="card"><div class="toolbar"><div><h2>列表工具</h2>
        <div class="extra">${f.multi?`已选 ${f.selected.size} 条`:"点按记录可直接进入编辑"}</div></div>
        <div class="btn-row">
          <button class="btn small" data-action="report-print">打印</button>
          <button class="btn small" data-action="report-csv">导出CSV</button>
          <button class="btn small" data-action="report-multi">${f.multi?"退出多选":"多选删除"}</button>
          ${f.multi?`<button class="btn small danger" data-action="report-del" ${f.selected.size?"":"disabled"}>删除选中</button>`:""}
        </div></div></section>
      <section class="card"><div class="toolbar"><h2>记录明细</h2></div>
        <div class="pager"><span class="info-text">共 ${list.length} 条 · 第 ${f.page+1}/${pageCount} 页</span>
          <span><button class="btn small" data-action="report-prev" ${f.page===0?"disabled":""}>上一页</button>
          <button class="btn small" data-action="report-next" ${f.page>=pageCount-1?"disabled":""}>下一页</button></span></div>
        ${pageList.length ? pageList.map(recordCard).join("") : emptyState("暂无符合条件的数据","可以调整日期范围或其他筛选条件。")}
      </section>`;
}
function reportHtml(list) {
  const f = S.report, [start, end] = monthRange(f.year, f.month);
  const s = summarize(list);
  const kpi = (label, value, color) => `<div style="border:1px solid #e5eeff;border-top:4px solid ${color};border-radius:8px;padding:10px">
    <div style="font-size:11px;color:#666">${label}</div><div style="font-size:16px;font-weight:700;font-family:monospace">${value}</div></div>`;
  const rows = list.map((t,i)=>`<tr style="background:${i%2?"#f8f9ff":"#fff"}">
    <td>${esc(t.date)}</td><td>${esc(t.departureStation||"-")}</td><td>${esc(t.arrivalStation||"-")}</td>
    <td>${esc(t.vehicle)}</td><td>${esc(t.plate)}</td>
    <td style="text-align:right">${fmt(t.arrivalIncome)}</td><td style="text-align:right">${fmt(t.departureCash)}</td>
    <td style="text-align:right">${fmt(t.freight)}</td><td>${esc(t.tonnage)}</td>
    <td style="text-align:right">${fmt(t.inKindCompensation)}</td><td style="text-align:right">${fmt(t.compensation)}</td>
    <td style="text-align:right">${fmt(t.initialCalc)}</td></tr>`).join("");
  return `<div style="font-family:-apple-system,'PingFang SC','Microsoft YaHei';padding:24px;color:#0b1c30">
    <h1 style="font-size:18px;text-align:center">物流站点报表</h1>
    <p style="font-size:12px;color:#666;text-align:center">统计周期：${start} 至 ${end} | 生成时间：${new Date().toLocaleString("zh-CN")}</p>
    <div style="display:grid;grid-template-columns:repeat(4,1fr);gap:12px;margin:16px 0">
      ${kpi("到站收入合计（元）","¥"+fmt(s.arrivalIncome),"#00236f")}
      ${kpi("发站总现付（元）","¥"+fmt(s.departureCash),"#00236f")}
      ${kpi("水分（元）","¥"+fmt(s.shuifen), s.shuifen>=0?"#006c49":"#ba1a1a")}
      ${kpi("总车次数", String(s.totalTrips), "#00236f")}
    </div>
    <table style="width:100%;border-collapse:collapse;font-size:12px">
      <thead><tr>${["日期","发站","到站","车型","车牌","到站收入","发站现付","车费","吨位","送货","赔偿","发站初计"]
        .map(h=>`<th style="background:#dce9ff;padding:6px 10px;border:1px solid #c5c5d3;text-align:left">${h}</th>`).join("")}</tr></thead>
      <tbody>${rows}</tbody></table>
    <style>td{padding:6px 10px;border:1px solid #c5c5d3}</style></div>`;
}

/* ---------- 录入 ---------- */
function entryDefaults() {
  const st = S.settings, cfg = S.config;
  const stationNames = st.stations.map(s=>s.name);
  const pick = v => stationNames.includes(v) ? v : "";
  return {
    date: cfg.lastEntryDate || S.today,
    departureStation: pick(cfg.lastEntryDepartureStation || st.defaultDepartureStation || ""),
    arrivalStation: pick(cfg.lastEntryArrivalStation || st.defaultArrivalStation || ""),
    plate:"", vehicle: st.defaultVehicle || "", tonnage: st.defaultTonnage || "",
    arrivalIncome:"", departureCash:"", freight:"", inKindCompensation:"", compensation:"", initialCalc:"",
  };
}
const MONEY_RE = /^\d+(\.\d{0,2})?$/;
const parseMoney = v => { const n = Number(String(v).replace(/[^\d.]/g,"")); return isNaN(n)?0:n; };
function validateEntry(f) {
  const e = {};
  if (!f.date || f.date.length !== 10) e.date = "日期格式建议为 YYYY-MM-DD";
  if (!f.departureStation.trim()) e.departureStation = "请选择发站";
  if (!f.arrivalStation.trim()) e.arrivalStation = "请选择到站";
  if (!f.vehicle.trim()) e.vehicle = "请填写车型";
  if (!f.plate.trim()) e.plate = "请填写车牌";
  else if (!/^[\u4e00-\u9fa5A-Za-z0-9]{5,8}$/.test(f.plate.trim())) e.plate = "车牌格式不正确";
  const money = (key, required, label) => {
    const v = String(f[key]).trim();
    if (required && !v) e[key] = label;
    else if (v && !MONEY_RE.test(v)) e[key] = key==="initialCalc"
      ? "初计格式应为数字，最多保留两位小数" : "金额格式应为数字，最多保留两位小数";
  };
  money("arrivalIncome", true, "请填写到站收入");
  money("freight", true, "请填写车费");
  money("departureCash", false); money("inKindCompensation", false);
  money("compensation", false); money("initialCalc", false);
  if (!f.tonnage.trim()) e.tonnage = "请填写吨位";
  return e;
}
function fieldHtml(label, inner, error, help) {
  return `<label class="field">${esc(label)}${inner}
    ${error?`<span class="err-text">${esc(error)}</span>`:help?`<span class="help-text">${esc(help)}</span>`:""}</label>`;
}
function renderEntry(el) {
  const e = S.entry;
  if (!e.form) e.form = entryDefaults();
  const f = e.form, err = e.errors;
  const stations = S.settings.stations.map(s=>s.name);
  const sel = (name, values, current, placeholder) =>
    `<select data-entry="${name}" class="${err[name]?"err":""}">
      <option value="">${esc(placeholder)}</option>
      ${values.map(v=>`<option value="${esc(v)}" ${v===current?"selected":""}>${esc(v)}</option>`).join("")}</select>`;
  const moneyInput = (name, placeholder) =>
    `<input data-entry="${name}" inputmode="decimal" placeholder="${placeholder}" value="${esc(f[name])}" class="${err[name]?"err":""}">`;
  const suggested = parseMoney(f.arrivalIncome)+parseMoney(f.departureCash)-parseMoney(f.freight)
    -parseMoney(f.inKindCompensation)-parseMoney(f.compensation);
  el.innerHTML = pageHead("录入", `${S.curY}年${S.curM}月 · 支持编辑/删除`,
      `<span class="badge ${e.editingId?"warning":""}">${e.editingId?"编辑中":"新增"}</span>`)
    + `<section class="card"><div class="toolbar"><h2>车次信息</h2></div>
      ${fieldHtml("日期", `<input type="date" data-entry="date" value="${esc(f.date)}" class="${err.date?"err":""}">`, err.date)}
      <div class="two-col">
        ${fieldHtml("发站", sel("departureStation", stations, f.departureStation, "请选择发站"), err.departureStation)}
        ${fieldHtml("到站", sel("arrivalStation", stations, f.arrivalStation, "请选择到站"), err.arrivalStation)}
      </div>
      ${fieldHtml("车牌", `<input data-entry="plate" list="recent-plates" placeholder="请输入车牌" value="${esc(f.plate)}" class="${err.plate?"err":""}">
        <datalist id="recent-plates">${S.recentPlates.map(p=>`<option value="${esc(p)}">`).join("")}</datalist>`,
        err.plate, "支持中文/字母/数字，长度 5-10。")}
      <div class="section-title">常用选项</div>
      <div class="two-col">
        ${fieldHtml("车型", sel("vehicle", S.settings.vehicles, f.vehicle, "请选择车型"), err.vehicle)}
        ${fieldHtml("吨位", sel("tonnage", S.settings.tonnages, f.tonnage, "请选择吨位"), err.tonnage)}
      </div>
      <div class="section-title">财务信息</div>
      ${fieldHtml("到站收入", moneyInput("arrivalIncome","0.00"), err.arrivalIncome)}
      ${fieldHtml("发站现付", moneyInput("departureCash","选填，默认0"), err.departureCash)}
      ${fieldHtml("车费", moneyInput("freight","0.00"), err.freight)}
      <div class="two-col">
        ${fieldHtml("送货", moneyInput("inKindCompensation","0.00"), err.inKindCompensation)}
        ${fieldHtml("赔偿", moneyInput("compensation","0.00"), err.compensation)}
      </div>
      ${fieldHtml("发站初计", moneyInput("initialCalc","选填，默认按建议值"), err.initialCalc,
        `建议值：到站收入 + 发站现付 - 车费 - 送货 - 赔偿 = ${fmt(suggested)}（留空自动采用）`)}
      <div class="btn-row">
        <button class="btn primary" data-action="entry-save" ${e.saving?"disabled":""}>${e.saving?"保存中...":e.editingId?"保存修改":"保存记录"}</button>
        <button class="btn" data-action="entry-clear">清空</button>
      </div>
      ${e.editingId?`<div class="btn-row">
        <button class="btn danger" data-action="entry-delete">删除记录</button>
        <button class="btn" data-action="entry-exit">退出编辑</button></div>`:""}
    </section>
    <section class="info"><h3>录入规则说明</h3><ul>
      <li>车牌请确认正确输入，保存时自动转大写。</li>
      <li>发站现付、送货、赔偿、发站初计选填，其余必填。</li></ul></section>`;
}
async function startEdit(id) {
  const trip = await invoke("get_trip", {id});
  if (!trip) { toast("未找到要编辑的记录，可能已被删除", "error"); return; }
  const stationNames = S.settings.stations.map(s=>s.name);
  S.entry.editingId = id;
  S.entry.errors = {};
  S.entry.form = {
    date: trip.date,
    departureStation: stationNames.includes(trip.departureStation) ? trip.departureStation : "",
    arrivalStation: stationNames.includes(trip.arrivalStation) ? trip.arrivalStation : "",
    plate: (trip.plate||"").toUpperCase(), vehicle: trip.vehicle, tonnage: trip.tonnage,
    arrivalIncome: String(trip.arrivalIncome ?? ""), departureCash: String(trip.departureCash ?? ""),
    freight: String(trip.freight ?? ""), inKindCompensation: String(trip.inKindCompensation ?? ""),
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
  const suggested = parseMoney(f.arrivalIncome)+parseMoney(f.departureCash)-parseMoney(f.freight)
    -parseMoney(f.inKindCompensation)-parseMoney(f.compensation);
  const trip = {
    id: e.editingId || "", date: f.date, departureStation: f.departureStation,
    arrivalStation: f.arrivalStation, vehicle: f.vehicle, plate: f.plate.trim().toUpperCase(),
    arrivalIncome: parseMoney(f.arrivalIncome), departureCash: parseMoney(f.departureCash),
    freight: parseMoney(f.freight), inKindCompensation: parseMoney(f.inKindCompensation),
    compensation: parseMoney(f.compensation),
    initialCalc: String(f.initialCalc).trim() ? parseMoney(f.initialCalc) : suggested,
    tonnage: f.tonnage, createdAt:"", updatedAt:"", isDeleted:false,
  };
  try {
    await invoke("save_trip", {trip, editingId: e.editingId});
    const wasEditing = !!e.editingId;
    e.editingId = ""; e.form = null; e.errors = {};
    await refreshBootstrap();
    toast(S.config.webdavUser && S.config.webdavPassword
      ? (wasEditing ? "已保存修改" : "记录保存成功")
      : "已保存到本地（未配置 WebDAV，暂无法同步）", "success");
    maybeAutoSync(true);
  } catch (err) {
    toast("保存失败：" + err, "error");
  } finally {
    e.saving = false; render();
    window.scrollTo(0,0);
  }
}

/* ---------- 设置 ---------- */
function settingsTabs() {
  const tabs = [["sync","同步"],["basic","基础"],["stations","站点"],["vehicles","车型"],["tonnages","吨位"]];
  return `<section class="card"><div class="toolbar"><div><h2>设置导航</h2>
    <div class="extra">可左右滑动查看更多配置项</div></div></div>
    <div class="chip-row scroll">${tabs.map(([k,label])=>
      `<button class="chip ${S.settingsTab===k?"active":""}" data-action="settings-tab" data-tab="${k}">${label}</button>`).join("")}</div></section>`;
}
function syncSection() {
  const cfg = S.config, configured = !!(cfg.webdavUser && cfg.webdavPassword);
  if (!S.syncForm) S.syncForm = {...cfg};
  const f = S.syncForm, ro = S.editingSync ? "" : "readonly";
  const last = S.settings.lastSyncTime
    ? S.settings.lastSyncTime.replace("T"," ").slice(0,19) : "尚未同步";
  const backups = S.backups;
  return `
  <section class="card"><div class="toolbar"><div><h2>同步状态</h2>
      <div class="extra">${configured?"已配置 WebDAV":"尚未配置"}</div></div>
      <button class="btn small" data-action="sync-edit-toggle">${S.editingSync?"取消编辑":"修改配置"}</button></div>
    <div><span class="status-dot" style="background:${configured?"var(--secondary)":"var(--warning)"}"></span>
      <strong>${configured?"云端同步已启用（前台默认5分钟一次）":"请先完成 WebDAV 配置"}</strong></div>
    <div class="help-text">最新同步时间：${esc(last)}</div>
    <div class="help-text">${esc(S.syncMessage || "尚未执行同步")}</div></section>
  <section class="card"><div class="toolbar"><div><h2>WebDAV 配置</h2>
      <div class="extra">测试连接后再保存更稳妥</div></div></div>
    ${fieldHtml("WebDAV 地址", `<input data-sync="webdavUrl" value="${esc(f.webdavUrl)}" ${ro}>`)}
    ${fieldHtml("WebDAV 用户名", `<input data-sync="webdavUser" value="${esc(f.webdavUser)}" ${ro}>`)}
    ${fieldHtml("WebDAV 密码", `<input type="password" data-sync="webdavPassword" value="${esc(f.webdavPassword)}" ${ro}>`)}
    ${fieldHtml("WebDAV 目录", `<input data-sync="webdavDir" placeholder="logistics_station_ledger" value="${esc(f.webdavDir||"")}" ${ro}>`)}
    <div class="switch-row"><span>自动同步</span>
      <button class="switch ${f.autoSync?"on":""}" data-action="sync-autosync" ${S.editingSync?"":"disabled"}></button></div>
    ${S.syncResult?`<div style="font-weight:700;color:${S.syncResult.ok?"var(--secondary)":"var(--error)"}">${esc(S.syncResult.message)}</div>`:""}
    <div class="btn-row">
      <button class="btn" data-action="sync-test">测试连接</button>
      <button class="btn primary" data-action="sync-save" ${S.editingSync?"":"disabled"}>保存配置</button>
    </div>
    <div class="btn-row">
      <button class="btn" data-action="sync-now">立即同步</button>
      <button class="btn" data-action="sync-inspect">查看云端设置</button>
      <button class="btn" data-action="sync-pull">拉取云端设置</button>
    </div></section>
  <section class="card"><div class="toolbar"><div><h2>备份与恢复</h2>
      <div class="extra">与桌面端设置页能力对齐</div></div>
      <span><button class="btn small" data-action="backup-refresh">刷新备份</button>
      <button class="btn small primary" data-action="backup-create">创建备份</button></span></div>
    ${backups === null ? `<div class="help-text">正在读取备份列表...</div>`
      : backups.length === 0 ? emptyState("暂无云端备份","可以先创建一次备份，后续再按时间点恢复。")
      : backups.map(b=>`<div class="list-row"><div><div class="name">${esc(b.name)}</div>
          <div class="meta">${new Date(b.timeMs).toLocaleString("zh-CN")}</div></div>
          <button class="btn small danger" data-action="backup-restore" data-path="${esc(b.path)}" data-name="${esc(b.name)}">恢复</button></div>`).join("")}
  </section>
  <section class="info"><h3>同步说明</h3><ul>
    <li>建议先测试连接，确保账号和目录可用。</li>
    <li>创建备份会把全部账本和共享设置上传到云端备份目录（不含密码）。</li>
    <li>恢复备份会覆盖当前数据，请在确认后执行。</li></ul></section>
  <section class="card"><div class="toolbar"><div><h2>使用帮助</h2>
      <div class="extra">查看首次使用说明</div></div></div>
    <div class="help-text">如需重新查看系统使用说明，可点击下方按钮。</div>
    <button class="btn" data-action="show-onboarding">查看使用说明</button></section>`;
}
function basicSection() {
  const st = S.settings;
  const years = Array.from({length:8},(_,i)=>S.curY-i);
  const rates = st.fazhanRevenueRateByYearAndRoute || {};
  const rows = Object.keys(rates).sort().reverse().flatMap(year =>
    Object.keys(rates[year]).sort().map(route => ({year, route, rate:rates[year][route]})));
  const stations = st.stations.map(s=>s.name);
  return `<section class="card"><div class="toolbar"><div><h2>基础设置</h2>
      <div class="extra">保留最小必要配置</div></div></div>
    ${fieldHtml("站点名称", `<input id="station-name" value="${esc(st.stationName)}">`)}
    <button class="btn primary" data-action="save-station-name">保存站点名称</button>
    <div class="section-title">发站应收入比例（按年度+线路配置，%）</div>
    <label class="field">年份<select id="rate-year">${years.map(y=>`<option value="${y}">${y}年</option>`).join("")}</select></label>
    <div class="two-col">
      <label class="field">发站<select id="rate-dep"><option value="">请选择发站</option>
        ${stations.map(s=>`<option>${esc(s)}</option>`).join("")}</select></label>
      <label class="field">到站<select id="rate-arr"><option value="">请选择到站</option>
        ${stations.map(s=>`<option>${esc(s)}</option>`).join("")}</select></label>
    </div>
    <div class="add-row"><input id="rate-value" inputmode="decimal" placeholder="例如：60">
      <button class="btn primary small" data-action="rate-add">添加</button></div>
    <div class="help-text">用于仪表盘“发站应总收入 / 到站应总收入”计算；未配置的年份+线路默认按 100% 计算。</div>
    ${rows.length ? rows.map(r=>`<div class="list-row"><span>${r.year}年 ${esc(r.route)}：${parseFloat((r.rate*100).toFixed(2))}%</span>
        <button class="btn small danger" data-action="rate-del" data-year="${r.year}" data-route="${esc(r.route)}">删</button></div>`).join("")
      : `<div class="help-text">尚未配置任何年度+线路比例。</div>`}
  </section>`;
}
function manageSection(kind) {
  const st = S.settings;
  if (kind === "stations") {
    return `<section class="card"><div class="toolbar"><h2>站点管理</h2><span class="extra">${st.stations.length} 个</span></div>
      <div class="add-row"><input id="new-station" placeholder="新增站点名称">
        <button class="btn primary small" data-action="station-add">添加</button></div>
      ${st.stations.map(s=>`<div class="list-row"><div><div class="name">${esc(s.name)}</div>
          <div class="meta">${esc(s.status)}</div></div>
        <span><button class="chip" data-action="station-toggle" data-id="${esc(s.id)}">${s.status==="运行中"?"设为已维护":"设为运行中"}</button>
        <button class="btn small danger" data-action="station-del" data-id="${esc(s.id)}" data-name="${esc(s.name)}">删</button></span></div>`).join("")}
    </section>`;
  }
  const isVehicle = kind === "vehicles";
  const items = isVehicle ? st.vehicles : st.tonnages;
  const label = isVehicle ? "车型" : "吨位";
  return `<section class="card"><div class="toolbar"><h2>${label}管理</h2><span class="extra">${items.length} 个</span></div>
    <div class="add-row"><input id="new-item" placeholder="新增${label}">
      <button class="btn primary small" data-action="item-add" data-kind="${kind}">添加</button></div>
    <div class="chip-row">${items.map(v=>`<button class="chip" data-action="item-del" data-kind="${kind}" data-v="${esc(v)}">${esc(v)}</button>`).join("")}</div>
    <div class="help-text">提示：点选${label}即可删除。</div></section>`;
}
async function renderSettings(el) {
  const tab = S.settingsTab;
  let body = "";
  if (tab === "sync") body = syncSection();
  else if (tab === "basic") body = basicSection();
  else body = manageSection(tab);
  el.innerHTML = pageHead("设置", "同步配置、备份恢复、基础项管理")
    + settingsTabs() + body
    + `<div style="text-align:center;color:var(--muted);font-weight:600">-- 终端ID：${esc((S.config.deviceId||"").slice(-8) || "生成中...")} --</div>`;
  if (tab === "sync" && S.backups === null) refreshBackups(false);
}
async function refreshBackups(notify) {
  try {
    S.backups = await invoke("list_backups");
  } catch (e) {
    S.backups = [];
    if (notify) toast(String(e), "error");
  }
  if (S.page === "settings" && S.settingsTab === "sync") render();
}
async function saveSettingsAndMaybeSync(message) {
  S.settings = await invoke("update_settings", {settings: S.settings});
  if (S.config.webdavUser && S.config.webdavPassword) {
    toast("正在同步到云端...", "info");
    const r = await invoke("sync_now");
    S.syncMessage = r.ok ? `同步完成：上传 ${r.uploaded}，下载 ${r.downloaded}，合并 ${r.merged}` : (r.error || "同步失败");
    toast(r.ok ? message : S.syncMessage, r.ok ? "success" : "error");
    await refreshBootstrap();
  } else {
    toast("尚未配置 WebDAV，本次仅保存到本地", "info");
  }
  render();
}

/* ---------- 引导 ---------- */
async function showOnboarding() {
  await modal({title:"欢迎使用物流站点账本系统", buttons:[{label:"开始使用", cls:"primary", value:true}],
    bodyHtml:`<p style="text-align:center">首次使用说明</p>
    <h3>📱 关于本系统</h3><p>本系统用于管理物流站点的日常账目，支持多终端数据同步。</p>
    <h3>☁️ WebDAV 配置（重要）</h3>
    <p><strong>必须使用坚果云配置第三方 WebDAV 应用：</strong></p>
    <ol><li>登录坚果云网页版，进入"账户信息"</li>
    <li>找到"安全选项" → "第三方应用管理"</li>
    <li>添加应用并生成应用密码</li>
    <li>在本系统"设置"页面填入：WebDAV 地址（默认已填写）、坚果云账号（邮箱）、应用密码（非登录密码）、同步路径（默认 logistics_station_ledger）</li></ol>
    <h3>⚠️ 重要提醒</h3>
    <div class="warn-box"><strong>请勿随意修改</strong>同步到坚果云上的 JSON 文件！手动修改可能导致数据损坏或同步失败。</div>
    <h3>⚙️ 自定义配置</h3>
    <p>在"设置"页面可以配置：站点管理、车型管理、吨位管理、发站应收入比例。</p>
    <h3>🔄 多终端同步</h3>
    <p><strong>默认同步间隔：5 分钟</strong>。系统会自动在后台同步数据，也可以在"设置"页面手动触发同步。</p>`});
  if (!S.config.hasSeenOnboarding) {
    S.config.hasSeenOnboarding = true;
    try { S.config = await invoke("update_local_config", {config: S.config}); } catch {}
  }
}

/* ---------- 导航与渲染 ---------- */
const TABS = [["home","首页","⌂"],["dashboard","仪表盘","◔"],["entry","录入","＋"],["report","报表","▥"],["settings","设置","⚙"]];
function renderTabbar() {
  $("#tabbar").innerHTML = TABS.map(([k,label,ico]) =>
    `<button class="tab ${S.page===k?"active":""}" data-action="nav" data-page="${k}">
      <span class="ico">${ico}</span><span>${label}</span></button>`).join("");
}
let rendering = false;
async function render() {
  if (rendering) return;
  rendering = true;
  renderTabbar();
  const el = $("#app");
  try {
    if (S.page === "home") await renderHome(el);
    else if (S.page === "dashboard") await renderDashboard(el);
    else if (S.page === "entry") renderEntry(el);
    else if (S.page === "report") await renderReport(el);
    else if (S.page === "settings") await renderSettings(el);
  } catch (e) {
    el.innerHTML = emptyState("加载失败", String(e));
  } finally {
    rendering = false;
    renderTabbar();
  }
}
async function refreshBootstrap() {
  const b = await invoke("get_bootstrap");
  S.config = b.config; S.settings = b.settings; S.recentPlates = b.recentPlates;
  S.today = b.today; S.curY = b.currentYear; S.curM = b.currentMonth;
}
let syncing = false;
async function doSync(silent) {
  if (syncing) return;
  if (!S.config?.webdavUser || !S.config?.webdavPassword) {
    if (!silent) toast("请先完善 WebDAV 配置", "error");
    return;
  }
  syncing = true;
  S.syncMessage = "同步中...";
  try {
    const r = await invoke("sync_now");
    S.lastSyncAt = Date.now();
    S.syncMessage = r.ok
      ? `同步完成：上传 ${r.uploaded}，下载 ${r.downloaded}，合并 ${r.merged}`
      : (r.error || "同步失败");
    if (!silent || !r.ok) toast(r.ok ? "同步完成" : S.syncMessage, r.ok ? "success" : "error");
    if (r.ok) await refreshBootstrap();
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
  doSync(true);
}

/* ---------- 事件 ---------- */
document.addEventListener("click", async e => {
  const btn = e.target.closest("[data-action]");
  if (!btn) return;
  const action = btn.dataset.action;
  try {
    switch (action) {
      case "nav": S.page = btn.dataset.page; window.scrollTo(0,0); render(); break;
      case "metric-help": e.stopPropagation(); alertBox(btn.dataset.label, btn.dataset.help); break;
      case "home-year": S.homeYear = Number(btn.dataset.year); render(); break;
      case "home-metric": if (!e.target.closest(".help")) { S.homeMetric = btn.dataset.metric; render(); } break;
      case "dash-reset": Object.assign(S.dash, {year:S.curY, month:S.curM, dep:"", arr:"", plate:"", vehicle:"", sort:"date"});
        S.selectedRoute = null; render(); break;
      case "report-reset": Object.assign(S.report, {year:S.curY, month:S.curM, dep:"", arr:"", plate:"", vehicle:"", sort:"date", page:0, multi:false});
        S.report.selected.clear(); S.selectedRoute = null; render(); break;
      case "dash-adv": S.dash.adv = !S.dash.adv; render(); break;
      case "report-adv": S.report.adv = !S.report.adv; render(); break;
      case "dash-sort": S.dash.sort = btn.dataset.sort; render(); break;
      case "report-sort": S.report.sort = btn.dataset.sort; S.report.page = 0; render(); break;
      case "report-vehicle": S.report.vehicle = btn.dataset.v; S.report.page = 0; render(); break;
      case "report-prev": S.report.page--; render(); break;
      case "report-next": S.report.page++; render(); break;
      case "report-multi": S.report.multi = !S.report.multi; S.report.selected.clear(); render(); break;
      case "record": {
        const id = btn.dataset.id;
        if (S.report.multi) {
          S.report.selected.has(id) ? S.report.selected.delete(id) : S.report.selected.add(id);
          render();
        } else await startEdit(id);
        break;
      }
      case "report-del": {
        const ids = [...S.report.selected];
        if (!ids.length) { toast("请先选择记录", "info"); break; }
        if (await confirmBox("删除选中记录", `确认删除 ${ids.length} 条记录吗？删除后不可恢复。`, "删除")) {
          const n = await invoke("delete_trips", {ids});
          toast(`已删除 ${n} 条分录`, "success");
          S.report.selected.clear(); S.report.multi = false; render();
        }
        break;
      }
      case "report-print": {
        if (!reportListCache.length) { toast("暂无数据可打印", "info"); break; }
        const html = reportHtml(reportListCache);
        const choice = await modal({title:"PDF预览", buttons:[
          {label:"取消", value:null},{label:"保存文件", value:"save"},{label:"打印", cls:"primary", value:"print"}],
          bodyHtml:`<iframe class="preview-frame" srcdoc="${esc(html)}"></iframe>`});
        if (choice === "save") {
          const path = await invoke("export_file", {fileName:`物流站点报表-${S.report.year}-${pad2(S.report.month)}.html`,
            content:`<!doctype html><html><head><meta charset="utf-8"></head><body>${html}</body></html>`});
          toast("已保存：" + path, "success");
        } else if (choice === "print") {
          $("#print-area").innerHTML = html;
          window.print();
        }
        break;
      }
      case "report-csv": {
        if (!reportListCache.length) { toast("暂无数据可导出", "info"); break; }
        const headers = ["日期","发站","到站","车型","车牌","到站收入","发站现付","车费","吨位","送货","赔偿","发站初计"];
        const cell = v => `"${String(v ?? "").replace(/"/g,'""')}"`;
        const lines = [headers.join(","), ...reportListCache.map(t =>
          [t.date,t.departureStation,t.arrivalStation,t.vehicle,t.plate,t.arrivalIncome,t.departureCash,
           t.freight,t.tonnage,t.inKindCompensation,t.compensation,t.initialCalc].map(cell).join(","))];
        const path = await invoke("export_file", {
          fileName:`物流站点报表-${S.report.year}-${pad2(S.report.month)}.csv`,
          content:"\ufeff" + lines.join("\n")});
        toast("已导出：" + path, "success");
        break;
      }
      case "entry-save": await saveEntry(); break;
      case "entry-clear": S.entry.form = null; S.entry.errors = {}; S.entry.editingId = ""; render(); break;
      case "entry-exit": S.entry.editingId = ""; S.entry.form = null; S.entry.errors = {}; render(); break;
      case "entry-delete": {
        if (await confirmBox("确认删除", "删除后不可恢复", "删除")) {
          try { await invoke("delete_trips", {ids:[S.entry.editingId]}); toast("已删除", "success"); }
          catch (err) { toast(String(err), "error"); }
          S.entry.editingId = ""; S.entry.form = null; render();
        }
        break;
      }
      case "settings-tab": S.settingsTab = btn.dataset.tab; render(); break;
      case "show-onboarding": showOnboarding(); break;
      case "sync-edit-toggle":
        S.editingSync = !S.editingSync;
        if (!S.editingSync) { S.syncForm = {...S.config}; S.syncResult = null; }
        render(); break;
      case "sync-autosync":
        if (S.editingSync) { S.syncForm.autoSync = !S.syncForm.autoSync; render(); } break;
      case "sync-test": {
        btn.disabled = true; btn.textContent = "测试中...";
        const r = await invoke("test_webdav", {config: S.syncForm});
        S.syncResult = r; render(); break;
      }
      case "sync-save": {
        let r = await invoke("save_webdav_config", {config: S.syncForm, confirmed:false});
        if (r.status === "need_confirm") {
          const ok = await confirmBox("确认更换 WebDAV", r.message, "确定更换");
          if (!ok) break;
          r = await invoke("save_webdav_config", {config: S.syncForm, confirmed:true});
        }
        if (r.status === "saved") {
          S.editingSync = false; S.backups = null;
          S.syncResult = {ok:true, message:r.message};
          if (r.syncMessage) S.syncMessage = r.syncMessage;
          await refreshBootstrap();
          S.syncForm = {...S.config};
          toast(r.message, "success");
        } else {
          S.syncResult = {ok:false, message:r.message};
          toast(r.message, "error");
        }
        render(); break;
      }
      case "sync-now": await doSync(false); break;
      case "sync-inspect": {
        const info = await invoke("inspect_remote_settings");
        alertBox("云端 shared-settings.json",
          `站点名称：${info.stationName}\n站点数：${info.stations}\n车型数：${info.vehicles}\n吨位数：${info.tonnages}\n年度比例数：${info.rateYears}`);
        break;
      }
      case "sync-pull": {
        if (await confirmBox("拉取云端设置", "将用云端共享设置覆盖本机设置，确定继续？", "拉取")) {
          S.settings = await invoke("pull_remote_settings");
          toast("已从云端拉取共享设置并写入本机", "success");
          render();
        }
        break;
      }
      case "backup-refresh": S.backups = null; render(); refreshBackups(true); break;
      case "backup-create": {
        const r = await invoke("create_backup");
        toast(r.message, "success"); S.backups = null; render(); refreshBackups(false);
        break;
      }
      case "backup-restore": {
        if (await confirmBox("恢复备份", `确认恢复 ${btn.dataset.name}？当前数据将被覆盖。`, "恢复")) {
          const r = await invoke("restore_backup", {path: btn.dataset.path});
          toast(r.message, "success");
          await refreshBootstrap(); render();
        }
        break;
      }
      case "save-station-name": {
        S.settings.stationName = $("#station-name").value;
        await saveSettingsAndMaybeSync("站点名称已保存");
        break;
      }
      case "rate-add": {
        const year = $("#rate-year").value, dep = $("#rate-dep").value, arr = $("#rate-arr").value;
        const raw = $("#rate-value").value.trim();
        const pct = Number(raw);
        if (!raw || isNaN(pct) || pct < 0 || pct > 100) { toast("请输入 0-100 之间的比例值（%）", "error"); break; }
        if (!dep) { toast("请选择发站", "error"); break; }
        if (!arr) { toast("请选择到站", "error"); break; }
        const route = `${dep}→${arr}`;
        S.settings.fazhanRevenueRateByYearAndRoute = S.settings.fazhanRevenueRateByYearAndRoute || {};
        const byYear = S.settings.fazhanRevenueRateByYearAndRoute[year] =
          S.settings.fazhanRevenueRateByYearAndRoute[year] || {};
        if (byYear[route] != null) { toast(`${year}年 ${route} 已配置，请勿重复添加`, "error"); break; }
        byYear[route] = pct/100;
        await saveSettingsAndMaybeSync("已添加年度+线路比例并保存");
        break;
      }
      case "rate-del": {
        const {year, route} = btn.dataset;
        if (await confirmBox("确认删除", `删除 ${year} 年 ${route} 比例配置`, "删除")) {
          const byYear = S.settings.fazhanRevenueRateByYearAndRoute?.[year];
          if (byYear) { delete byYear[route];
            if (!Object.keys(byYear).length) delete S.settings.fazhanRevenueRateByYearAndRoute[year]; }
          await saveSettingsAndMaybeSync("已删除年度+线路比例并保存");
        }
        break;
      }
      case "station-add": {
        const name = $("#new-station").value.trim();
        if (!name) break;
        S.settings.stations.push({id:"st_"+Date.now().toString(36), name, status:"运行中"});
        S.settings = await invoke("update_settings", {settings:S.settings});
        render(); break;
      }
      case "station-toggle": {
        const s = S.settings.stations.find(x=>x.id===btn.dataset.id);
        if (s) s.status = s.status === "运行中" ? "已维护" : "运行中";
        S.settings = await invoke("update_settings", {settings:S.settings});
        render(); break;
      }
      case "station-del": {
        if (await confirmBox("确认删除", `删除站点：${btn.dataset.name}`, "删除")) {
          S.settings.stations = S.settings.stations.filter(x=>x.id!==btn.dataset.id);
          S.settings = await invoke("update_settings", {settings:S.settings});
          render();
        }
        break;
      }
      case "item-add": {
        const v = $("#new-item").value.trim();
        if (!v) break;
        const list = btn.dataset.kind === "vehicles" ? S.settings.vehicles : S.settings.tonnages;
        if (!list.includes(v)) list.push(v);
        S.settings = await invoke("update_settings", {settings:S.settings});
        render(); break;
      }
      case "item-del": {
        const kind = btn.dataset.kind, v = btn.dataset.v;
        const label = kind === "vehicles" ? "车型" : "吨位";
        if (await confirmBox("确认删除", `删除${label}：${v}`, "删除")) {
          if (kind === "vehicles") S.settings.vehicles = S.settings.vehicles.filter(x=>x!==v);
          else S.settings.tonnages = S.settings.tonnages.filter(x=>x!==v);
          S.settings = await invoke("update_settings", {settings:S.settings});
          render();
        }
        break;
      }
    }
  } catch (err) {
    toast(String(err), "error");
  }
});
document.addEventListener("change", e => {
  const fEl = e.target.closest("[data-filter]");
  if (fEl) {
    const [kind, key] = fEl.dataset.filter.split(":");
    const f = kind === "dash" ? S.dash : S.report;
    if (key === "route") S.selectedRoute = fEl.value || null;
    else if (key === "year" || key === "month") f[key] = Number(fEl.value);
    else f[key] = fEl.value;
    if (kind === "report") { S.report.page = 0; S.report.selected.clear(); S.report.multi = false; }
    render();
    return;
  }
  const entryEl = e.target.closest("[data-entry]");
  if (entryEl) {
    S.entry.form[entryEl.dataset.entry] = entryEl.value;
    delete S.entry.errors[entryEl.dataset.entry];
    if (["arrivalIncome","departureCash","freight","inKindCompensation","compensation"].includes(entryEl.dataset.entry)) render();
    return;
  }
  const syncEl = e.target.closest("[data-sync]");
  if (syncEl) S.syncForm[syncEl.dataset.sync] = syncEl.value;
});
document.addEventListener("input", e => {
  const entryEl = e.target.closest("[data-entry='plate']");
  if (entryEl) {
    entryEl.value = entryEl.value.toUpperCase();
    S.entry.form.plate = entryEl.value;
  }
  const plateFilter = e.target.closest("[data-filter$=':plate']");
  if (plateFilter) {
    const kind = plateFilter.dataset.filter.split(":")[0];
    (kind === "dash" ? S.dash : S.report).plate = plateFilter.value;
    clearTimeout(window.__plateTimer);
    window.__plateTimer = setTimeout(render, 400);
  }
});
document.addEventListener("visibilitychange", () => {
  if (!document.hidden) maybeAutoSync(false);
});

/* ---------- 启动 ---------- */
let bootTimerStarted = false;
async function startApp() {
  window.__ledgerBooted = true;
  const appEl = $("#app");
  appEl.innerHTML = `<div class="loading"><div>加载中...</div>
    <div id="boot-status" style="margin-top:12px;font-size:14px;color:#666">正在启动...</div></div>`;
  try {
    bootStage(isTauriApp ? "正在读取本地数据..." : "浏览器模拟模式，正在加载模拟数据...");
    await refreshBootstrap();
    bootStage("本地数据读取完成，正在打开首页...");
    S.homeYear = S.curY;
    S.dash.year = S.curY; S.dash.month = S.curM;
    S.report.year = S.curY; S.report.month = S.curM;
    S.editingSync = !S.config.webdavUser;
    await render();
    bootStage("首页打开完成");
    if (!S.config.hasSeenOnboarding) showOnboarding();
    if (!bootTimerStarted) {
      bootTimerStarted = true;
      setInterval(() => maybeAutoSync(false), 60*1000);
    }
    maybeAutoSync(false);
  } catch (e) {
    console.error("[boot] failed", e);
    appEl.innerHTML = `<div class="empty"><div class="t">启动失败</div>
      <div class="d">${esc(String(e && e.message ? e.message : e))}</div>
      <div style="margin-top:16px"><button class="btn primary" id="boot-retry">重试</button></div></div>`;
    const retry = $("#boot-retry");
    if (retry) retry.onclick = () => startApp();
  }
}
startApp();
