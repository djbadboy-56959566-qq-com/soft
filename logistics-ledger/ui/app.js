"use strict";
(() => {
  try {
    var __bs = document.querySelector("#boot-status");
    if (__bs) __bs.textContent = "\u9875\u9762\u811A\u672C\u5DF2\u5F00\u59CB\u6267\u884C\uFF0C\u6B63\u5728\u521D\u59CB\u5316...";
  } catch (e) {
  }
  const $ = (s, el) => (el || document).querySelector(s);
  const $$ = (s, el) => [...(el || document).querySelectorAll(s)];
  const esc = (s) => String(s != null ? s : "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
  const fmt = (n) => (Number(n) || 0).toLocaleString("zh-CN", { minimumFractionDigits: 2, maximumFractionDigits: 2 });
  const fmtCompact = (n) => {
    const v = Number(n) || 0, a = Math.abs(v);
    if (a >= 1e8) return fmt(v / 1e8) + "\u4EBF";
    if (a >= 1e4) return fmt(v / 1e4) + "\u4E07";
    return fmt(v);
  };
  const pad2 = (n) => String(n).padStart(2, "0");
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
  function modal({ title, bodyHtml, buttons }) {
    return new Promise((resolve) => {
      const root = $("#modal-root");
      root.innerHTML = `<div class="modal-mask"><div class="modal">
      <div class="m-head"><h2>${esc(title)}</h2></div>
      <div class="m-body">${bodyHtml}</div>
      <div class="m-foot">${buttons.map((b, i) => `<button class="btn ${b.cls || ""}" data-i="${i}">${esc(b.label)}</button>`).join("")}</div>
    </div></div>`;
      $$("button", root).forEach((btn) => btn.onclick = () => {
        const v = buttons[Number(btn.dataset.i)].value;
        root.innerHTML = "";
        resolve(v);
      });
      $(".modal-mask", root).addEventListener("click", (e) => {
        if (e.target.classList.contains("modal-mask")) {
          root.innerHTML = "";
          resolve(null);
        }
      });
    });
  }
  const alertBox = (title, text) => modal({ title, bodyHtml: `<p>${esc(text)}</p>`, buttons: [{ label: "\u786E\u5B9A", cls: "primary", value: true }] });
  const confirmBox = (title, text, okLabel = "\u786E\u5B9A") => modal({
    title,
    bodyHtml: `<p>${esc(text)}</p>`,
    buttons: [{ label: "\u53D6\u6D88", value: false }, { label: okLabel, cls: "danger", value: true }]
  });
  const isTauriApp = !!(window.__TAURI__ && window.__TAURI__.core);
  function bootStage(text) {
    console.log("[boot]", text);
    const el = document.querySelector("#boot-status");
    if (el) el.textContent = text;
  }
  const INVOKE_TIMEOUTS = {
    get_bootstrap: 8e3,
    get_range_trips: 15e3,
    get_month_trips: 15e3,
    sync_now: 18e4,
    create_backup: 18e4,
    restore_backup: 18e4,
    list_backups: 6e4,
    test_webdav: 6e4,
    save_webdav_config: 18e4,
    inspect_remote_settings: 6e4,
    pull_remote_settings: 6e4
  };
  async function invoke(cmd, args = {}) {
    const timeoutMs = INVOKE_TIMEOUTS[cmd] || 3e4;
    const started = Date.now();
    console.log("[invoke]", cmd, "start");
    const call = isTauriApp ? window.__TAURI__.core.invoke(cmd, args) : mockInvoke(cmd, args);
    let timer = null;
    try {
      const result = await Promise.race([
        call,
        new Promise((_, reject) => {
          timer = setTimeout(() => reject(new Error(`\u547D\u4EE4 ${cmd} \u8D85\u65F6\uFF08${Math.round(timeoutMs / 1e3)} \u79D2\u65E0\u54CD\u5E94\uFF09`)), timeoutMs);
        })
      ]);
      console.log("[invoke]", cmd, "ok", Date.now() - started, "ms");
      return result;
    } catch (e) {
      console.error("[invoke]", cmd, "failed", Date.now() - started, "ms", e);
      throw e;
    } finally {
      clearTimeout(timer);
    }
  }
  window.addEventListener("error", (e) => {
    console.error("[window.onerror]", e.message, e.filename, e.lineno);
    const el = document.querySelector("#boot-status");
    if (el) el.textContent = "\u9875\u9762\u811A\u672C\u51FA\u9519\uFF1A" + (e.message || "\u672A\u77E5\u9519\u8BEF");
  });
  window.addEventListener("unhandledrejection", (e) => {
    console.error("[unhandledrejection]", e.reason);
  });
  const mockDb = (() => {
    try {
      return JSON.parse(localStorage.getItem("rust-ledger-mock") || "null");
    } catch {
      return null;
    }
  })();
  let mock = mockDb || (() => {
    const stations = ["\u6606\u660E", "\u5E7F\u4E1C", "\u666F\u6D2A", "\u5927\u7406"].map((name, i) => ({ id: "st_" + i, name, status: "\u8FD0\u884C\u4E2D" }));
    const settings = {
      version: "1.0",
      stationName: "\u6606\u660E\u7AD9\uFF08\u6A21\u62DF\uFF09",
      stations,
      vehicles: ["9.6\u680F", "9.6\u67DC", "13.7\u677F", "17.5\u677F"],
      tonnages: ["17T", "27T", "32T", "34T"],
      defaultVehicle: "9.6\u67DC",
      defaultTonnage: "17T",
      defaultDepartureStation: "\u6606\u660E",
      defaultArrivalStation: "\u5E7F\u4E1C",
      fazhanRevenueRateByYear: {},
      fazhanRevenueRateByYearAndRoute: { "2026": { "\u6606\u660E\u2192\u5E7F\u4E1C": 0.9 } },
      lastSyncTime: ""
    };
    const config = {
      webdavUrl: "https://dav.jianguoyun.com/dav/",
      webdavUser: "",
      webdavPassword: "",
      webdavDir: "logistics_station_ledger",
      autoSync: true,
      theme: "light",
      deviceId: "dev_mock1234",
      hasSeenOnboarding: true
    };
    const trips = [];
    let seed = 42;
    const rnd = () => (seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648;
    const now = /* @__PURE__ */ new Date();
    for (let back = 13; back >= 0; back--) {
      const d = new Date(now.getFullYear(), now.getMonth() - back, 1);
      const y = d.getFullYear(), m = d.getMonth() + 1;
      for (let i = 0; i < 8; i++) {
        const dep = stations[Math.floor(rnd() * 4)].name;
        let arr = stations[Math.floor(rnd() * 4)].name;
        if (arr === dep) arr = "\u5E7F\u4E1C";
        const ai = 3e3 + Math.floor(rnd() * 90) * 100, dc = Math.floor(rnd() * 30) * 100, fr = 2e3 + Math.floor(rnd() * 60) * 100;
        trips.push({
          id: `mock-${y}-${m}-${i}`,
          date: `${y}-${pad2(m)}-${pad2(1 + Math.floor(rnd() * 27))}`,
          departureStation: dep,
          arrivalStation: arr,
          vehicle: settings.vehicles[Math.floor(rnd() * 4)],
          plate: "\u4E91A" + (1e4 + Math.floor(rnd() * 89999)),
          arrivalIncome: ai,
          departureCash: dc,
          freight: fr,
          inKindCompensation: 0,
          compensation: 0,
          initialCalc: ai + dc - fr,
          tonnage: "17T",
          createdAt: "",
          updatedAt: "",
          isDeleted: false
        });
      }
    }
    return { config, settings, trips, recentPlates: ["\u4E91A12345"] };
  })();
  function mockSave() {
    try {
      localStorage.setItem("rust-ledger-mock", JSON.stringify(mock));
    } catch {
    }
  }
  async function mockInvoke(cmd, args) {
    const now = /* @__PURE__ */ new Date();
    switch (cmd) {
      case "get_bootstrap":
        return {
          config: mock.config,
          settings: mock.settings,
          recentPlates: mock.recentPlates,
          today: `${now.getFullYear()}-${pad2(now.getMonth() + 1)}-${pad2(now.getDate())}`,
          currentYear: now.getFullYear(),
          currentMonth: now.getMonth() + 1
        };
      case "get_month_trips":
        return mock.trips.filter((t) => t.date.startsWith(`${args.year}-${pad2(args.month)}`));
      case "get_range_trips":
        return mock.trips.filter((t) => t.date >= args.start && t.date <= args.end);
      case "get_trip":
        return mock.trips.find((t) => t.id === args.id && !t.isDeleted) || null;
      case "save_trip": {
        const t = args.trip;
        if (args.editingId) {
          const i = mock.trips.findIndex((x) => x.id === args.editingId);
          if (i < 0) throw "\u672A\u627E\u5230\u8981\u7F16\u8F91\u7684\u8BB0\u5F55";
          mock.trips[i] = { ...t, id: args.editingId, isDeleted: false };
        } else mock.trips.push({ ...t, id: "mock-" + Date.now(), isDeleted: false });
        mockSave();
        return t;
      }
      case "delete_trips": {
        let n = 0;
        mock.trips.forEach((t) => {
          if (args.ids.includes(t.id) && !t.isDeleted) {
            t.isDeleted = true;
            n++;
          }
        });
        mockSave();
        if (!n) throw "\u5220\u9664\u5931\u8D25\uFF1A\u672A\u627E\u5230\u8981\u5220\u9664\u7684\u8BB0\u5F55\uFF08\u53EF\u80FD\u5DF2\u5220\u9664\uFF09";
        return n;
      }
      case "update_settings":
        mock.settings = args.settings;
        mockSave();
        return mock.settings;
      case "update_local_config":
        mock.config = args.config;
        mockSave();
        return mock.config;
      case "test_webdav":
        return { ok: false, message: "\u6D4F\u89C8\u5668\u6A21\u62DF\u6A21\u5F0F\u4E0D\u652F\u6301 WebDAV" };
      case "save_webdav_config":
        return { status: "error", message: "\u6D4F\u89C8\u5668\u6A21\u62DF\u6A21\u5F0F\u4E0D\u652F\u6301 WebDAV", syncMessage: null };
      case "sync_now":
        return { ok: false, uploaded: 0, downloaded: 0, merged: 0, error: "\u6D4F\u89C8\u5668\u6A21\u62DF\u6A21\u5F0F\u4E0D\u652F\u6301\u540C\u6B65" };
      case "list_backups":
        throw "\u6D4F\u89C8\u5668\u6A21\u62DF\u6A21\u5F0F\u4E0D\u652F\u6301\u5907\u4EFD";
      case "create_backup":
      case "restore_backup":
        throw "\u6D4F\u89C8\u5668\u6A21\u62DF\u6A21\u5F0F\u4E0D\u652F\u6301\u5907\u4EFD";
      case "inspect_remote_settings":
      case "pull_remote_settings":
        throw "\u6D4F\u89C8\u5668\u6A21\u62DF\u6A21\u5F0F\u4E0D\u652F\u6301";
      case "export_file":
        return "\uFF08\u6A21\u62DF\uFF09" + args.fileName;
      default:
        throw "\u672A\u77E5\u547D\u4EE4 " + cmd;
    }
  }
  const S = {
    config: null,
    settings: null,
    recentPlates: [],
    today: "",
    curY: 0,
    curM: 0,
    page: "home",
    selectedRoute: null,
    syncMessage: "",
    lastSyncAt: 0,
    homeYear: 0,
    homeMetric: "totalIncome",
    dash: { year: 0, month: 0, dep: "", arr: "", plate: "", vehicle: "", sort: "date", adv: false },
    report: {
      year: 0,
      month: 0,
      dep: "",
      arr: "",
      plate: "",
      vehicle: "",
      sort: "date",
      adv: false,
      page: 0,
      multi: false,
      selected: /* @__PURE__ */ new Set()
    },
    entry: { editingId: "", form: null, errors: {}, saving: false },
    settingsTab: "sync",
    editingSync: false,
    syncForm: null,
    syncResult: null,
    backups: null
  };
  function rateFor(trip) {
    var _a, _b, _c, _d;
    const year = (trip.date || "").slice(0, 4);
    const byRoute = (_b = (_a = S.settings) == null ? void 0 : _a.fazhanRevenueRateByYearAndRoute) == null ? void 0 : _b[year];
    const key = `${trip.departureStation}\u2192${trip.arrivalStation}`;
    if (byRoute && byRoute[key] != null) return byRoute[key];
    const byYear = (_d = (_c = S.settings) == null ? void 0 : _c.fazhanRevenueRateByYear) == null ? void 0 : _d[year];
    if (typeof byYear === "number") return byYear;
    return 1;
  }
  function summarize(trips) {
    const s = {
      totalTrips: 0,
      totalIncome: 0,
      arrivalIncome: 0,
      departureCash: 0,
      freight: 0,
      compensationAll: 0,
      fazhanIncome: 0,
      daozhanIncome: 0,
      shuifen: 0
    };
    for (const t of trips) {
      if (t.isDeleted) continue;
      const base = (t.arrivalIncome || 0) + (t.departureCash || 0), rate = rateFor(t);
      s.totalTrips++;
      s.totalIncome += base;
      s.arrivalIncome += t.arrivalIncome || 0;
      s.departureCash += t.departureCash || 0;
      s.freight += t.freight || 0;
      s.compensationAll += (t.inKindCompensation || 0) + (t.compensation || 0);
      s.fazhanIncome += base * rate;
      s.daozhanIncome += base * (1 - rate);
      s.shuifen += (t.initialCalc || 0) - (t.arrivalIncome || 0);
    }
    return s;
  }
  const METRICS = [
    { key: "totalTrips", label: "\u603B\u8F66\u6B21", tone: "", money: false, help: "\u5206\u5F55\u6570\u91CF\uFF08\u5DF2\u6392\u9664\u5DF2\u5220\u9664\u8BB0\u5F55\uFF09\u3002" },
    { key: "totalIncome", label: "\u603B\u6536\u5165", tone: "primary", money: true, help: "\u03A3(\u5230\u7AD9\u6536\u5165 + \u53D1\u7AD9\u73B0\u4ED8)\u3002" },
    { key: "fazhanIncome", label: "\u53D1\u7AD9\u5E94\u6536\u5165", tone: "secondary", money: true, help: "\u03A3((\u5230\u7AD9\u6536\u5165 + \u53D1\u7AD9\u73B0\u4ED8) \xD7 \u53D1\u7AD9\u5E94\u6536\u5165\u6BD4\u4F8B)\uFF0C\u6BD4\u4F8B\u6309\u5206\u5F55\u5E74\u4EFD+\u7EBF\u8DEF\u8BFB\u53D6\uFF0C\u672A\u914D\u7F6E\u9ED8\u8BA4 100%\u3002" },
    { key: "daozhanIncome", label: "\u5230\u7AD9\u5E94\u6536\u5165", tone: "primary", money: true, help: "\u03A3((\u5230\u7AD9\u6536\u5165 + \u53D1\u7AD9\u73B0\u4ED8) \xD7 (1 - \u53D1\u7AD9\u5E94\u6536\u5165\u6BD4\u4F8B))\uFF0C\u672A\u914D\u7F6E\u9ED8\u8BA4 100%\u3002" },
    { key: "shuifen", label: "\u603B\u6C34\u5206", tone: "auto", money: true, help: "\u03A3(\u53D1\u7AD9\u521D\u8BA1 - \u5230\u7AD9\u6536\u5165)\u3002" },
    { key: "compensationAll", label: "\u7D2F\u8BA1\u8D54\u507F", tone: "error", money: true, help: "\u03A3(\u9001\u8D27(\u5B9E\u7269\u8D54\u507F) + \u8D54\u507F)\u3002" }
  ];
  function statCard(metric, value, sub, onclick) {
    const tone = metric.tone === "auto" ? value >= 0 ? "secondary" : "error" : metric.tone;
    const val = metric.money ? `<span class="yen">\xA5</span> ${fmtCompact(value)}` : `${value}`;
    return `<div class="stat ${tone}" ${onclick ? `data-action="${onclick}" data-metric="${metric.key}"` : ""}>
    <button class="help" data-action="metric-help" data-label="${esc(metric.label)}" data-help="${esc(metric.help)}">?</button>
    <div class="label">${esc(metric.label)}</div><div class="value">${val}</div>
    ${sub ? `<div class="sub">${esc(sub)}</div>` : ""}</div>`;
  }
  function emptyState(title, desc) {
    return `<div class="empty"><div class="t">${esc(title)}</div>${desc ? `<div class="d">${esc(desc)}</div>` : ""}</div>`;
  }
  function pageHead(title, sub, badge) {
    return `<div class="page-head head-row"><div><h1>${esc(title)}</h1>${sub ? `<div class="sub">${esc(sub)}</div>` : ""}</div>${badge || ""}</div>`;
  }
  async function renderHome(el) {
    const station = S.settings.stationName || "\u9ED8\u8BA4\u7AD9\u70B9";
    const [ms, me] = monthRange(S.curY, S.curM);
    const monthTrips = await invoke("get_range_trips", { start: ms, end: me });
    const monthSum = summarize(monthTrips);
    const year = S.homeYear || S.curY;
    const yearTrips = await invoke("get_range_trips", { start: `${year - 1}-01-01`, end: `${year}-12-31` });
    const thisYear = yearTrips.filter((t) => t.date.startsWith(String(year)));
    const yearSum = summarize(thisYear);
    const monthsDenom = year === S.curY ? S.curM : 12;
    const years = Array.from({ length: 6 }, (_, i) => S.curY - i);
    const endM = year === S.curY ? S.curM : 12;
    const buckets = [];
    for (let i = 11; i >= 0; i--) {
      const d = new Date(year, endM - 1 - i, 1);
      const key = `${d.getFullYear()}-${pad2(d.getMonth() + 1)}`;
      buckets.push({ key, sum: summarize(yearTrips.filter((t) => t.date.startsWith(key))) });
    }
    const metric = METRICS.find((m) => m.key === S.homeMetric) || METRICS[1];
    const max = Math.max(1, ...buckets.map((b) => Math.abs(b.sum[metric.key])));
    const trend = buckets.every((b) => b.sum[metric.key] === 0) ? emptyState("\u6682\u65E0\u8BE5\u6307\u6807\u8D8B\u52BF\u6570\u636E") : `<div class="trend">${buckets.map((b) => {
      const v = b.sum[metric.key];
      const h = Math.max(Math.abs(v) / max * 120, 8);
      return `<div class="col"><div class="pct">${v > 0 ? Math.round(v / max * 100) : 0}%</div>
          <div class="track"><div class="bar" style="height:${h}px"></div></div>
          <div class="mon">${b.key}</div>
          <div class="amt">${metric.money ? "\xA5 " + fmt(v) : v + " \u6B21"}</div></div>`;
    }).join("")}</div>`;
    el.innerHTML = `
    ${pageHead("\u7269\u6D41\u7AD9\u70B9\u8D26\u672C\u7CFB\u7EDF", `\u3010 ${station} \u3011`)}
    <section class="card"><div class="toolbar"><div><h2>\u672C\u6708\u6982\u89C8</h2><div class="extra">${S.curY}-${pad2(S.curM)}</div></div></div>
      <div class="grid">${METRICS.map((m) => statCard(m, monthSum[m.key])).join("")}</div></section>
    <section class="card"><div class="toolbar"><div><h2>\u5E74\u5EA6\u6982\u89C8</h2></div>
      <div class="chip-row scroll">${years.map((y) => `<button class="chip ${y === year ? "active" : ""}" data-action="home-year" data-year="${y}">${y}</button>`).join("")}</div></div>
      <div class="grid">${METRICS.map((m) => statCard(
      m,
      yearSum[m.key],
      m.money ? `\u6708\u5747 \xA5${fmtCompact(yearSum[m.key] / monthsDenom)}` : `\u6708\u5747 ${(yearSum[m.key] / monthsDenom).toFixed(1)} \u6B21`,
      "home-metric"
    )).join("")}</div></section>
    <section class="card"><div class="toolbar"><div><h2>\u6708\u5EA6\u8D8B\u52BF \xB7 ${esc(metric.label)}</h2>
      <div class="extra">\u8FD1 12 \u4E2A\u6708\uFF08\u622A\u81F3 ${year}-${pad2(endM)}\uFF09</div></div></div>${trend}</section>`;
  }
  function filterTrips(trips, f) {
    let list = trips.filter((t) => !t.isDeleted).sort((a, b) => b.date.localeCompare(a.date) || String(b.updatedAt || "").localeCompare(String(a.updatedAt || "")));
    if (S.selectedRoute) {
      const [dep, arr] = S.selectedRoute.split("\u2192");
      list = list.filter((t) => t.departureStation === dep && t.arrivalStation === arr);
    }
    const routeFiltered = list;
    if (f.vehicle) list = list.filter((t) => t.vehicle === f.vehicle);
    if (f.plate) list = list.filter((t) => (t.plate || "").includes(f.plate));
    if (f.dep) list = list.filter((t) => t.departureStation === f.dep);
    if (f.arr) list = list.filter((t) => t.arrivalStation === f.arr);
    if (f.sort === "income") list = [...list].sort((a, b) => (b.arrivalIncome || 0) - (a.arrivalIncome || 0));
    return { list, routeFiltered };
  }
  function routesOf(trips) {
    return [...new Set(trips.filter((t) => !t.isDeleted && t.departureStation && t.arrivalStation).map((t) => `${t.departureStation}\u2192${t.arrivalStation}`))].sort();
  }
  function optionsHtml(values, current, allLabel) {
    return `<option value="">${esc(allLabel)}</option>` + values.map((v) => `<option value="${esc(v)}" ${v === current ? "selected" : ""}>${esc(v)}</option>`).join("");
  }
  function filterCard(kind, f, trips, routeFiltered) {
    const years = Array.from({ length: 6 }, (_, i) => S.curY - 5 + i);
    const deps = [...new Set(routeFiltered.map((t) => t.departureStation).filter(Boolean))];
    const arrs = [...new Set(routeFiltered.map((t) => t.arrivalStation).filter(Boolean))];
    const vehicles = [...new Set(routeFiltered.map((t) => t.vehicle).filter(Boolean))];
    return `<section class="card">
    <div class="toolbar"><div><h2>\u6761\u4EF6\u7B5B\u9009</h2>${kind === "report" ? '<div class="extra">\u652F\u6301\u5E74\u4EFD\u548C\u6708\u4EFD\u7B5B\u9009</div>' : ""}</div>
      <button class="btn small" data-action="${kind}-reset">\u91CD\u7F6E</button></div>
    <label class="field">\u7EBF\u8DEF\u7B5B\u9009<select data-filter="${kind}:route">
      ${optionsHtml(routesOf(trips), S.selectedRoute || "", "\u5168\u90E8\u7EBF\u8DEF")}</select></label>
    <div class="two-col">
      <label class="field">\u5E74\u4EFD<select data-filter="${kind}:year">
        ${years.map((y) => `<option value="${y}" ${y === f.year ? "selected" : ""}>${y}\u5E74</option>`).join("")}</select></label>
      <label class="field">\u6708\u4EFD<select data-filter="${kind}:month">
        ${Array.from({ length: 12 }, (_, i) => i + 1).map((m) => `<option value="${m}" ${m === f.month ? "selected" : ""}>${pad2(m)}\u6708</option>`).join("")}</select></label>
    </div>
    <div class="two-col">
      <label class="field">\u53D1\u7AD9<select data-filter="${kind}:dep">${optionsHtml(deps, f.dep, "\u5168\u90E8\u53D1\u7AD9")}</select></label>
      <label class="field">\u5230\u7AD9<select data-filter="${kind}:arr">${optionsHtml(arrs, f.arr, "\u5168\u90E8\u5230\u7AD9")}</select></label>
    </div>
    ${f.adv ? `
    <label class="field">\u8F66\u724C<input data-filter="${kind}:plate" placeholder="\u8F93\u5165\u8F66\u724C\u5173\u952E\u5B57" value="${esc(f.plate)}"></label>
    <div class="chip-row">
      <button class="chip ${f.sort === "date" ? "active" : ""}" data-action="${kind}-sort" data-sort="date">\u6309\u65E5\u671F</button>
      <button class="chip ${f.sort === "income" ? "active" : ""}" data-action="${kind}-sort" data-sort="income">\u6309\u6536\u5165</button>
    </div>
    ${kind === "report" ? `<div class="chip-row"><button class="chip ${!f.vehicle ? "active" : ""}" data-action="report-vehicle" data-v="">\u5168\u90E8\u8F66\u578B</button>
         ${vehicles.map((v) => `<button class="chip ${f.vehicle === v ? "active" : ""}" data-action="report-vehicle" data-v="${esc(v)}">${esc(v)}</button>`).join("")}</div>` : `<label class="field">\u8F66\u578B\u7B5B\u9009<select data-filter="${kind}:vehicle">${optionsHtml(vehicles, f.vehicle, "\u5168\u90E8\u8F66\u578B")}</select></label>`}
    ` : ""}
    <div style="text-align:right"><button class="btn small" data-action="${kind}-adv">${f.adv ? "\u6536\u8D77\u9AD8\u7EA7\u7B5B\u9009" : "\u9AD8\u7EA7\u7B5B\u9009"}</button></div>
  </section>`;
  }
  const SUMMARY_CARDS = [
    { key: "totalTrips", label: "\u603B\u8F66\u6B21", tone: "", money: false, help: "\u5F53\u524D\u7B5B\u9009\u6761\u4EF6\u4E0B\u7684\u5206\u5F55\u6570\u91CF\uFF08\u5DF2\u6392\u9664\u5DF2\u5220\u9664\u8BB0\u5F55\uFF09\u3002" },
    { key: "arrivalIncome", label: "\u5230\u7AD9\u6536\u5165", tone: "primary", money: true, help: "\u03A3(\u5230\u7AD9\u6536\u5165)\uFF0C\u6309\u5F53\u524D\u7B5B\u9009\u6761\u4EF6\u6C47\u603B\u3002" },
    { key: "freight", label: "\u8FD0\u8D39", tone: "error", money: true, help: "\u03A3(\u8F66\u8D39)\uFF0C\u6309\u5F53\u524D\u7B5B\u9009\u6761\u4EF6\u6C47\u603B\u3002" },
    { key: "compensationAll", label: "\u9001\u8D27\u8D54\u507F", tone: "error", money: true, help: "\u03A3(\u9001\u8D27(\u5B9E\u7269\u8D54\u507F) + \u8D54\u507F)\uFF0C\u6309\u5F53\u524D\u7B5B\u9009\u6761\u4EF6\u6C47\u603B\u3002" },
    { key: "departureCash", label: "\u53D1\u7AD9\u603B\u73B0\u4ED8", tone: "secondary", money: true, help: "\u03A3(\u53D1\u7AD9\u73B0\u4ED8)\uFF0C\u6309\u5F53\u524D\u7B5B\u9009\u6761\u4EF6\u6C47\u603B\u3002" },
    { key: "shuifen", label: "\u6C34\u5206", tone: "auto", money: true, help: "\u03A3(\u53D1\u7AD9\u521D\u8BA1 - \u5230\u7AD9\u6536\u5165)\uFF0C\u6309\u5F53\u524D\u7B5B\u9009\u6761\u4EF6\u6C47\u603B\u3002" },
    { key: "fazhanIncome", label: "\u53D1\u7AD9\u5E94\u603B\u6536\u5165", tone: "secondary", money: true, help: "\u03A3((\u5230\u7AD9\u6536\u5165 + \u53D1\u7AD9\u73B0\u4ED8) \xD7 \u53D1\u7AD9\u5E94\u6536\u5165\u6BD4\u4F8B)\uFF0C\u672A\u914D\u7F6E\u9ED8\u8BA4 100%\u3002" },
    { key: "daozhanIncome", label: "\u5230\u7AD9\u5E94\u603B\u6536\u5165", tone: "primary", money: true, help: "\u03A3((\u5230\u7AD9\u6536\u5165 + \u53D1\u7AD9\u73B0\u4ED8) \xD7 (1 - \u53D1\u7AD9\u5E94\u6536\u5165\u6BD4\u4F8B))\uFF0C\u672A\u914D\u7F6E\u9ED8\u8BA4 100%\u3002" }
  ];
  function summaryCard(title, list) {
    if (!list.length) return `<section class="card"><div class="toolbar"><h2>${title}</h2></div>${emptyState("\u6682\u65E0\u6570\u636E", "\u5F53\u524D\u7B5B\u9009\u6761\u4EF6\u4E0B\u6CA1\u6709\u8BB0\u5F55\u3002")}</section>`;
    const s = summarize(list);
    return `<section class="card"><div class="toolbar"><h2>${title}</h2></div>
    <div class="grid">${SUMMARY_CARDS.map((m) => statCard(m, s[m.key])).join("")}</div></section>`;
  }
  async function renderDashboard(el) {
    const f = S.dash;
    const [start, end] = monthRange(f.year, f.month);
    const trips = await invoke("get_range_trips", { start, end });
    const { list, routeFiltered } = filterTrips(trips, f);
    el.innerHTML = pageHead("\u4EEA\u8868\u76D8") + filterCard("dash", f, trips, routeFiltered) + summaryCard("\u67E5\u8BE2\u7ED3\u679C", list);
  }
  function recordCard(t) {
    const r = S.report, selected = r.selected.has(t.id);
    return `<div class="record ${selected ? "selected" : ""}" data-action="record" data-id="${esc(t.id)}">
    <div class="r1"><span class="date">${esc(t.date)}</span>
      <span class="route">${esc(t.departureStation || "-")} \u2192 ${esc(t.arrivalStation || "-")}</span></div>
    <div class="r2"><span>${esc(t.plate)} \xB7 ${esc(t.vehicle)} \xB7 ${esc(t.tonnage)}</span>
      ${r.multi ? `<span style="color:var(--primary);font-weight:800">${selected ? "\u5DF2\u9009" : "\u672A\u9009"}</span>` : ""}</div>
    <div class="fin"><span>\u5230\u7AD9 \xA5 ${fmt(t.arrivalIncome)}</span><span>\u73B0\u4ED8 \xA5 ${fmt(t.departureCash)}</span>
      <span>\u8F66\u8D39 \xA5 ${fmt(t.freight)}</span><span>\u9001 \xA5${fmt(t.inKindCompensation)} \xB7 \u8D54 \xA5${fmt(t.compensation)}</span>
      <span>\u521D\u8BA1 \xA5 ${fmt(t.initialCalc)}</span></div></div>`;
  }
  let reportListCache = [];
  async function renderReport(el) {
    const f = S.report;
    const [start, end] = monthRange(f.year, f.month);
    const trips = await invoke("get_range_trips", { start, end });
    const { list, routeFiltered } = filterTrips(trips, f);
    reportListCache = list;
    const pageCount = Math.max(1, Math.ceil(list.length / 10));
    if (f.page >= pageCount) f.page = pageCount - 1;
    const pageList = list.slice(f.page * 10, f.page * 10 + 10);
    el.innerHTML = pageHead("\u62A5\u8868", `\u5468\u671F\uFF1A ${start} ~ ${end}`) + filterCard("report", f, trips, routeFiltered) + summaryCard("\u7B5B\u9009\u7ED3\u679C\u6C47\u603B", list) + `<section class="card"><div class="toolbar"><div><h2>\u5217\u8868\u5DE5\u5177</h2>
        <div class="extra">${f.multi ? `\u5DF2\u9009 ${f.selected.size} \u6761` : "\u70B9\u6309\u8BB0\u5F55\u53EF\u76F4\u63A5\u8FDB\u5165\u7F16\u8F91"}</div></div>
        <div class="btn-row">
          <button class="btn small" data-action="report-print">\u6253\u5370</button>
          <button class="btn small" data-action="report-csv">\u5BFC\u51FACSV</button>
          <button class="btn small" data-action="report-multi">${f.multi ? "\u9000\u51FA\u591A\u9009" : "\u591A\u9009\u5220\u9664"}</button>
          ${f.multi ? `<button class="btn small danger" data-action="report-del" ${f.selected.size ? "" : "disabled"}>\u5220\u9664\u9009\u4E2D</button>` : ""}
        </div></div></section>
      <section class="card"><div class="toolbar"><h2>\u8BB0\u5F55\u660E\u7EC6</h2></div>
        <div class="pager"><span class="info-text">\u5171 ${list.length} \u6761 \xB7 \u7B2C ${f.page + 1}/${pageCount} \u9875</span>
          <span><button class="btn small" data-action="report-prev" ${f.page === 0 ? "disabled" : ""}>\u4E0A\u4E00\u9875</button>
          <button class="btn small" data-action="report-next" ${f.page >= pageCount - 1 ? "disabled" : ""}>\u4E0B\u4E00\u9875</button></span></div>
        ${pageList.length ? pageList.map(recordCard).join("") : emptyState("\u6682\u65E0\u7B26\u5408\u6761\u4EF6\u7684\u6570\u636E", "\u53EF\u4EE5\u8C03\u6574\u65E5\u671F\u8303\u56F4\u6216\u5176\u4ED6\u7B5B\u9009\u6761\u4EF6\u3002")}
      </section>`;
  }
  function reportHtml(list) {
    const f = S.report, [start, end] = monthRange(f.year, f.month);
    const s = summarize(list);
    const kpi = (label, value, color) => `<div style="border:1px solid #e5eeff;border-top:4px solid ${color};border-radius:8px;padding:10px">
    <div style="font-size:11px;color:#666">${label}</div><div style="font-size:16px;font-weight:700;font-family:monospace">${value}</div></div>`;
    const rows = list.map((t, i) => `<tr style="background:${i % 2 ? "#f8f9ff" : "#fff"}">
    <td>${esc(t.date)}</td><td>${esc(t.departureStation || "-")}</td><td>${esc(t.arrivalStation || "-")}</td>
    <td>${esc(t.vehicle)}</td><td>${esc(t.plate)}</td>
    <td style="text-align:right">${fmt(t.arrivalIncome)}</td><td style="text-align:right">${fmt(t.departureCash)}</td>
    <td style="text-align:right">${fmt(t.freight)}</td><td>${esc(t.tonnage)}</td>
    <td style="text-align:right">${fmt(t.inKindCompensation)}</td><td style="text-align:right">${fmt(t.compensation)}</td>
    <td style="text-align:right">${fmt(t.initialCalc)}</td></tr>`).join("");
    return `<div style="font-family:-apple-system,'PingFang SC','Microsoft YaHei';padding:24px;color:#0b1c30">
    <h1 style="font-size:18px;text-align:center">\u7269\u6D41\u7AD9\u70B9\u62A5\u8868</h1>
    <p style="font-size:12px;color:#666;text-align:center">\u7EDF\u8BA1\u5468\u671F\uFF1A${start} \u81F3 ${end} | \u751F\u6210\u65F6\u95F4\uFF1A${(/* @__PURE__ */ new Date()).toLocaleString("zh-CN")}</p>
    <div style="display:grid;grid-template-columns:repeat(4,1fr);gap:12px;margin:16px 0">
      ${kpi("\u5230\u7AD9\u6536\u5165\u5408\u8BA1\uFF08\u5143\uFF09", "\xA5" + fmt(s.arrivalIncome), "#00236f")}
      ${kpi("\u53D1\u7AD9\u603B\u73B0\u4ED8\uFF08\u5143\uFF09", "\xA5" + fmt(s.departureCash), "#00236f")}
      ${kpi("\u6C34\u5206\uFF08\u5143\uFF09", "\xA5" + fmt(s.shuifen), s.shuifen >= 0 ? "#006c49" : "#ba1a1a")}
      ${kpi("\u603B\u8F66\u6B21\u6570", String(s.totalTrips), "#00236f")}
    </div>
    <table style="width:100%;border-collapse:collapse;font-size:12px">
      <thead><tr>${["\u65E5\u671F", "\u53D1\u7AD9", "\u5230\u7AD9", "\u8F66\u578B", "\u8F66\u724C", "\u5230\u7AD9\u6536\u5165", "\u53D1\u7AD9\u73B0\u4ED8", "\u8F66\u8D39", "\u5428\u4F4D", "\u9001\u8D27", "\u8D54\u507F", "\u53D1\u7AD9\u521D\u8BA1"].map((h) => `<th style="background:#dce9ff;padding:6px 10px;border:1px solid #c5c5d3;text-align:left">${h}</th>`).join("")}</tr></thead>
      <tbody>${rows}</tbody></table>
    <style>td{padding:6px 10px;border:1px solid #c5c5d3}</style></div>`;
  }
  function entryDefaults() {
    const st = S.settings, cfg = S.config;
    const stationNames = st.stations.map((s) => s.name);
    const pick = (v) => stationNames.includes(v) ? v : "";
    return {
      date: cfg.lastEntryDate || S.today,
      departureStation: pick(cfg.lastEntryDepartureStation || st.defaultDepartureStation || ""),
      arrivalStation: pick(cfg.lastEntryArrivalStation || st.defaultArrivalStation || ""),
      plate: "",
      vehicle: st.defaultVehicle || "",
      tonnage: st.defaultTonnage || "",
      arrivalIncome: "",
      departureCash: "",
      freight: "",
      inKindCompensation: "",
      compensation: "",
      initialCalc: ""
    };
  }
  const MONEY_RE = /^\d+(\.\d{0,2})?$/;
  const parseMoney = (v) => {
    const n = Number(String(v).replace(/[^\d.]/g, ""));
    return isNaN(n) ? 0 : n;
  };
  function validateEntry(f) {
    const e = {};
    if (!f.date || f.date.length !== 10) e.date = "\u65E5\u671F\u683C\u5F0F\u5EFA\u8BAE\u4E3A YYYY-MM-DD";
    if (!f.departureStation.trim()) e.departureStation = "\u8BF7\u9009\u62E9\u53D1\u7AD9";
    if (!f.arrivalStation.trim()) e.arrivalStation = "\u8BF7\u9009\u62E9\u5230\u7AD9";
    if (!f.vehicle.trim()) e.vehicle = "\u8BF7\u586B\u5199\u8F66\u578B";
    if (!f.plate.trim()) e.plate = "\u8BF7\u586B\u5199\u8F66\u724C";
    else if (!/^[\u4e00-\u9fa5A-Za-z0-9]{5,8}$/.test(f.plate.trim())) e.plate = "\u8F66\u724C\u683C\u5F0F\u4E0D\u6B63\u786E";
    const money = (key, required, label) => {
      const v = String(f[key]).trim();
      if (required && !v) e[key] = label;
      else if (v && !MONEY_RE.test(v)) e[key] = key === "initialCalc" ? "\u521D\u8BA1\u683C\u5F0F\u5E94\u4E3A\u6570\u5B57\uFF0C\u6700\u591A\u4FDD\u7559\u4E24\u4F4D\u5C0F\u6570" : "\u91D1\u989D\u683C\u5F0F\u5E94\u4E3A\u6570\u5B57\uFF0C\u6700\u591A\u4FDD\u7559\u4E24\u4F4D\u5C0F\u6570";
    };
    money("arrivalIncome", true, "\u8BF7\u586B\u5199\u5230\u7AD9\u6536\u5165");
    money("freight", true, "\u8BF7\u586B\u5199\u8F66\u8D39");
    money("departureCash", false);
    money("inKindCompensation", false);
    money("compensation", false);
    money("initialCalc", false);
    if (!f.tonnage.trim()) e.tonnage = "\u8BF7\u586B\u5199\u5428\u4F4D";
    return e;
  }
  function fieldHtml(label, inner, error, help) {
    return `<label class="field">${esc(label)}${inner}
    ${error ? `<span class="err-text">${esc(error)}</span>` : help ? `<span class="help-text">${esc(help)}</span>` : ""}</label>`;
  }
  function renderEntry(el) {
    const e = S.entry;
    if (!e.form) e.form = entryDefaults();
    const f = e.form, err = e.errors;
    const stations = S.settings.stations.map((s) => s.name);
    const sel = (name, values, current, placeholder) => `<select data-entry="${name}" class="${err[name] ? "err" : ""}">
      <option value="">${esc(placeholder)}</option>
      ${values.map((v) => `<option value="${esc(v)}" ${v === current ? "selected" : ""}>${esc(v)}</option>`).join("")}</select>`;
    const moneyInput = (name, placeholder) => `<input data-entry="${name}" inputmode="decimal" placeholder="${placeholder}" value="${esc(f[name])}" class="${err[name] ? "err" : ""}">`;
    const suggested = parseMoney(f.arrivalIncome) + parseMoney(f.departureCash) - parseMoney(f.freight) - parseMoney(f.inKindCompensation) - parseMoney(f.compensation);
    el.innerHTML = pageHead(
      "\u5F55\u5165",
      `${S.curY}\u5E74${S.curM}\u6708 \xB7 \u652F\u6301\u7F16\u8F91/\u5220\u9664`,
      `<span class="badge ${e.editingId ? "warning" : ""}">${e.editingId ? "\u7F16\u8F91\u4E2D" : "\u65B0\u589E"}</span>`
    ) + `<section class="card"><div class="toolbar"><h2>\u8F66\u6B21\u4FE1\u606F</h2></div>
      ${fieldHtml("\u65E5\u671F", `<input type="date" data-entry="date" value="${esc(f.date)}" class="${err.date ? "err" : ""}">`, err.date)}
      <div class="two-col">
        ${fieldHtml("\u53D1\u7AD9", sel("departureStation", stations, f.departureStation, "\u8BF7\u9009\u62E9\u53D1\u7AD9"), err.departureStation)}
        ${fieldHtml("\u5230\u7AD9", sel("arrivalStation", stations, f.arrivalStation, "\u8BF7\u9009\u62E9\u5230\u7AD9"), err.arrivalStation)}
      </div>
      ${fieldHtml(
      "\u8F66\u724C",
      `<input data-entry="plate" list="recent-plates" placeholder="\u8BF7\u8F93\u5165\u8F66\u724C" value="${esc(f.plate)}" class="${err.plate ? "err" : ""}">
        <datalist id="recent-plates">${S.recentPlates.map((p) => `<option value="${esc(p)}">`).join("")}</datalist>`,
      err.plate,
      "\u652F\u6301\u4E2D\u6587/\u5B57\u6BCD/\u6570\u5B57\uFF0C\u957F\u5EA6 5-10\u3002"
    )}
      <div class="section-title">\u5E38\u7528\u9009\u9879</div>
      <div class="two-col">
        ${fieldHtml("\u8F66\u578B", sel("vehicle", S.settings.vehicles, f.vehicle, "\u8BF7\u9009\u62E9\u8F66\u578B"), err.vehicle)}
        ${fieldHtml("\u5428\u4F4D", sel("tonnage", S.settings.tonnages, f.tonnage, "\u8BF7\u9009\u62E9\u5428\u4F4D"), err.tonnage)}
      </div>
      <div class="section-title">\u8D22\u52A1\u4FE1\u606F</div>
      ${fieldHtml("\u5230\u7AD9\u6536\u5165", moneyInput("arrivalIncome", "0.00"), err.arrivalIncome)}
      ${fieldHtml("\u53D1\u7AD9\u73B0\u4ED8", moneyInput("departureCash", "\u9009\u586B\uFF0C\u9ED8\u8BA40"), err.departureCash)}
      ${fieldHtml("\u8F66\u8D39", moneyInput("freight", "0.00"), err.freight)}
      <div class="two-col">
        ${fieldHtml("\u9001\u8D27", moneyInput("inKindCompensation", "0.00"), err.inKindCompensation)}
        ${fieldHtml("\u8D54\u507F", moneyInput("compensation", "0.00"), err.compensation)}
      </div>
      ${fieldHtml(
      "\u53D1\u7AD9\u521D\u8BA1",
      moneyInput("initialCalc", "\u9009\u586B\uFF0C\u9ED8\u8BA4\u6309\u5EFA\u8BAE\u503C"),
      err.initialCalc,
      `\u5EFA\u8BAE\u503C\uFF1A\u5230\u7AD9\u6536\u5165 + \u53D1\u7AD9\u73B0\u4ED8 - \u8F66\u8D39 - \u9001\u8D27 - \u8D54\u507F = ${fmt(suggested)}\uFF08\u7559\u7A7A\u81EA\u52A8\u91C7\u7528\uFF09`
    )}
      <div class="btn-row">
        <button class="btn primary" data-action="entry-save" ${e.saving ? "disabled" : ""}>${e.saving ? "\u4FDD\u5B58\u4E2D..." : e.editingId ? "\u4FDD\u5B58\u4FEE\u6539" : "\u4FDD\u5B58\u8BB0\u5F55"}</button>
        <button class="btn" data-action="entry-clear">\u6E05\u7A7A</button>
      </div>
      ${e.editingId ? `<div class="btn-row">
        <button class="btn danger" data-action="entry-delete">\u5220\u9664\u8BB0\u5F55</button>
        <button class="btn" data-action="entry-exit">\u9000\u51FA\u7F16\u8F91</button></div>` : ""}
    </section>
    <section class="info"><h3>\u5F55\u5165\u89C4\u5219\u8BF4\u660E</h3><ul>
      <li>\u8F66\u724C\u8BF7\u786E\u8BA4\u6B63\u786E\u8F93\u5165\uFF0C\u4FDD\u5B58\u65F6\u81EA\u52A8\u8F6C\u5927\u5199\u3002</li>
      <li>\u53D1\u7AD9\u73B0\u4ED8\u3001\u9001\u8D27\u3001\u8D54\u507F\u3001\u53D1\u7AD9\u521D\u8BA1\u9009\u586B\uFF0C\u5176\u4F59\u5FC5\u586B\u3002</li></ul></section>`;
  }
  async function startEdit(id) {
    var _a, _b, _c, _d, _e;
    const trip = await invoke("get_trip", { id });
    if (!trip) {
      toast("\u672A\u627E\u5230\u8981\u7F16\u8F91\u7684\u8BB0\u5F55\uFF0C\u53EF\u80FD\u5DF2\u88AB\u5220\u9664", "error");
      return;
    }
    const stationNames = S.settings.stations.map((s) => s.name);
    S.entry.editingId = id;
    S.entry.errors = {};
    S.entry.form = {
      date: trip.date,
      departureStation: stationNames.includes(trip.departureStation) ? trip.departureStation : "",
      arrivalStation: stationNames.includes(trip.arrivalStation) ? trip.arrivalStation : "",
      plate: (trip.plate || "").toUpperCase(),
      vehicle: trip.vehicle,
      tonnage: trip.tonnage,
      arrivalIncome: String((_a = trip.arrivalIncome) != null ? _a : ""),
      departureCash: String((_b = trip.departureCash) != null ? _b : ""),
      freight: String((_c = trip.freight) != null ? _c : ""),
      inKindCompensation: String((_d = trip.inKindCompensation) != null ? _d : ""),
      compensation: String((_e = trip.compensation) != null ? _e : ""),
      initialCalc: trip.initialCalc ? String(trip.initialCalc) : ""
    };
    S.page = "entry";
    render();
  }
  async function saveEntry() {
    const e = S.entry, f = e.form;
    e.errors = validateEntry(f);
    if (Object.keys(e.errors).length) {
      toast("\u4FDD\u5B58\u5931\u8D25\uFF0C\u8BF7\u5148\u8865\u5168\u5FC5\u586B\u9879\u5E76\u4FEE\u6B63\u8F93\u5165\u683C\u5F0F", "error");
      render();
      return;
    }
    if (e.saving) return;
    e.saving = true;
    render();
    const suggested = parseMoney(f.arrivalIncome) + parseMoney(f.departureCash) - parseMoney(f.freight) - parseMoney(f.inKindCompensation) - parseMoney(f.compensation);
    const trip = {
      id: e.editingId || "",
      date: f.date,
      departureStation: f.departureStation,
      arrivalStation: f.arrivalStation,
      vehicle: f.vehicle,
      plate: f.plate.trim().toUpperCase(),
      arrivalIncome: parseMoney(f.arrivalIncome),
      departureCash: parseMoney(f.departureCash),
      freight: parseMoney(f.freight),
      inKindCompensation: parseMoney(f.inKindCompensation),
      compensation: parseMoney(f.compensation),
      initialCalc: String(f.initialCalc).trim() ? parseMoney(f.initialCalc) : suggested,
      tonnage: f.tonnage,
      createdAt: "",
      updatedAt: "",
      isDeleted: false
    };
    try {
      await invoke("save_trip", { trip, editingId: e.editingId });
      const wasEditing = !!e.editingId;
      e.editingId = "";
      e.form = null;
      e.errors = {};
      await refreshBootstrap();
      toast(S.config.webdavUser && S.config.webdavPassword ? wasEditing ? "\u5DF2\u4FDD\u5B58\u4FEE\u6539" : "\u8BB0\u5F55\u4FDD\u5B58\u6210\u529F" : "\u5DF2\u4FDD\u5B58\u5230\u672C\u5730\uFF08\u672A\u914D\u7F6E WebDAV\uFF0C\u6682\u65E0\u6CD5\u540C\u6B65\uFF09", "success");
      maybeAutoSync(true);
    } catch (err) {
      toast("\u4FDD\u5B58\u5931\u8D25\uFF1A" + err, "error");
    } finally {
      e.saving = false;
      render();
      window.scrollTo(0, 0);
    }
  }
  function settingsTabs() {
    const tabs = [["sync", "\u540C\u6B65"], ["basic", "\u57FA\u7840"], ["stations", "\u7AD9\u70B9"], ["vehicles", "\u8F66\u578B"], ["tonnages", "\u5428\u4F4D"]];
    return `<section class="card"><div class="toolbar"><div><h2>\u8BBE\u7F6E\u5BFC\u822A</h2>
    <div class="extra">\u53EF\u5DE6\u53F3\u6ED1\u52A8\u67E5\u770B\u66F4\u591A\u914D\u7F6E\u9879</div></div></div>
    <div class="chip-row scroll">${tabs.map(([k, label]) => `<button class="chip ${S.settingsTab === k ? "active" : ""}" data-action="settings-tab" data-tab="${k}">${label}</button>`).join("")}</div></section>`;
  }
  function syncSection() {
    const cfg = S.config, configured = !!(cfg.webdavUser && cfg.webdavPassword);
    if (!S.syncForm) S.syncForm = { ...cfg };
    const f = S.syncForm, ro = S.editingSync ? "" : "readonly";
    const last = S.settings.lastSyncTime ? S.settings.lastSyncTime.replace("T", " ").slice(0, 19) : "\u5C1A\u672A\u540C\u6B65";
    const backups = S.backups;
    return `
  <section class="card"><div class="toolbar"><div><h2>\u540C\u6B65\u72B6\u6001</h2>
      <div class="extra">${configured ? "\u5DF2\u914D\u7F6E WebDAV" : "\u5C1A\u672A\u914D\u7F6E"}</div></div>
      <button class="btn small" data-action="sync-edit-toggle">${S.editingSync ? "\u53D6\u6D88\u7F16\u8F91" : "\u4FEE\u6539\u914D\u7F6E"}</button></div>
    <div><span class="status-dot" style="background:${configured ? "var(--secondary)" : "var(--warning)"}"></span>
      <strong>${configured ? "\u4E91\u7AEF\u540C\u6B65\u5DF2\u542F\u7528\uFF08\u524D\u53F0\u9ED8\u8BA45\u5206\u949F\u4E00\u6B21\uFF09" : "\u8BF7\u5148\u5B8C\u6210 WebDAV \u914D\u7F6E"}</strong></div>
    <div class="help-text">\u6700\u65B0\u540C\u6B65\u65F6\u95F4\uFF1A${esc(last)}</div>
    <div class="help-text">${esc(S.syncMessage || "\u5C1A\u672A\u6267\u884C\u540C\u6B65")}</div></section>
  <section class="card"><div class="toolbar"><div><h2>WebDAV \u914D\u7F6E</h2>
      <div class="extra">\u6D4B\u8BD5\u8FDE\u63A5\u540E\u518D\u4FDD\u5B58\u66F4\u7A33\u59A5</div></div></div>
    ${fieldHtml("WebDAV \u5730\u5740", `<input data-sync="webdavUrl" value="${esc(f.webdavUrl)}" ${ro}>`)}
    ${fieldHtml("WebDAV \u7528\u6237\u540D", `<input data-sync="webdavUser" value="${esc(f.webdavUser)}" ${ro}>`)}
    ${fieldHtml("WebDAV \u5BC6\u7801", `<input type="password" data-sync="webdavPassword" value="${esc(f.webdavPassword)}" ${ro}>`)}
    ${fieldHtml("WebDAV \u76EE\u5F55", `<input data-sync="webdavDir" placeholder="logistics_station_ledger" value="${esc(f.webdavDir || "")}" ${ro}>`)}
    <div class="switch-row"><span>\u81EA\u52A8\u540C\u6B65</span>
      <button class="switch ${f.autoSync ? "on" : ""}" data-action="sync-autosync" ${S.editingSync ? "" : "disabled"}></button></div>
    ${S.syncResult ? `<div style="font-weight:700;color:${S.syncResult.ok ? "var(--secondary)" : "var(--error)"}">${esc(S.syncResult.message)}</div>` : ""}
    <div class="btn-row">
      <button class="btn" data-action="sync-test">\u6D4B\u8BD5\u8FDE\u63A5</button>
      <button class="btn primary" data-action="sync-save" ${S.editingSync ? "" : "disabled"}>\u4FDD\u5B58\u914D\u7F6E</button>
    </div>
    <div class="btn-row">
      <button class="btn" data-action="sync-now">\u7ACB\u5373\u540C\u6B65</button>
      <button class="btn" data-action="sync-inspect">\u67E5\u770B\u4E91\u7AEF\u8BBE\u7F6E</button>
      <button class="btn" data-action="sync-pull">\u62C9\u53D6\u4E91\u7AEF\u8BBE\u7F6E</button>
    </div></section>
  <section class="card"><div class="toolbar"><div><h2>\u5907\u4EFD\u4E0E\u6062\u590D</h2>
      <div class="extra">\u4E0E\u684C\u9762\u7AEF\u8BBE\u7F6E\u9875\u80FD\u529B\u5BF9\u9F50</div></div>
      <span><button class="btn small" data-action="backup-refresh">\u5237\u65B0\u5907\u4EFD</button>
      <button class="btn small primary" data-action="backup-create">\u521B\u5EFA\u5907\u4EFD</button></span></div>
    ${backups === null ? `<div class="help-text">\u6B63\u5728\u8BFB\u53D6\u5907\u4EFD\u5217\u8868...</div>` : backups.length === 0 ? emptyState("\u6682\u65E0\u4E91\u7AEF\u5907\u4EFD", "\u53EF\u4EE5\u5148\u521B\u5EFA\u4E00\u6B21\u5907\u4EFD\uFF0C\u540E\u7EED\u518D\u6309\u65F6\u95F4\u70B9\u6062\u590D\u3002") : backups.map((b) => `<div class="list-row"><div><div class="name">${esc(b.name)}</div>
          <div class="meta">${new Date(b.timeMs).toLocaleString("zh-CN")}</div></div>
          <button class="btn small danger" data-action="backup-restore" data-path="${esc(b.path)}" data-name="${esc(b.name)}">\u6062\u590D</button></div>`).join("")}
  </section>
  <section class="info"><h3>\u540C\u6B65\u8BF4\u660E</h3><ul>
    <li>\u5EFA\u8BAE\u5148\u6D4B\u8BD5\u8FDE\u63A5\uFF0C\u786E\u4FDD\u8D26\u53F7\u548C\u76EE\u5F55\u53EF\u7528\u3002</li>
    <li>\u521B\u5EFA\u5907\u4EFD\u4F1A\u628A\u5168\u90E8\u8D26\u672C\u548C\u5171\u4EAB\u8BBE\u7F6E\u4E0A\u4F20\u5230\u4E91\u7AEF\u5907\u4EFD\u76EE\u5F55\uFF08\u4E0D\u542B\u5BC6\u7801\uFF09\u3002</li>
    <li>\u6062\u590D\u5907\u4EFD\u4F1A\u8986\u76D6\u5F53\u524D\u6570\u636E\uFF0C\u8BF7\u5728\u786E\u8BA4\u540E\u6267\u884C\u3002</li></ul></section>
  <section class="card"><div class="toolbar"><div><h2>\u4F7F\u7528\u5E2E\u52A9</h2>
      <div class="extra">\u67E5\u770B\u9996\u6B21\u4F7F\u7528\u8BF4\u660E</div></div></div>
    <div class="help-text">\u5982\u9700\u91CD\u65B0\u67E5\u770B\u7CFB\u7EDF\u4F7F\u7528\u8BF4\u660E\uFF0C\u53EF\u70B9\u51FB\u4E0B\u65B9\u6309\u94AE\u3002</div>
    <button class="btn" data-action="show-onboarding">\u67E5\u770B\u4F7F\u7528\u8BF4\u660E</button></section>`;
  }
  function basicSection() {
    const st = S.settings;
    const years = Array.from({ length: 8 }, (_, i) => S.curY - i);
    const rates = st.fazhanRevenueRateByYearAndRoute || {};
    const rows = Object.keys(rates).sort().reverse().flatMap((year) => Object.keys(rates[year]).sort().map((route) => ({ year, route, rate: rates[year][route] })));
    const stations = st.stations.map((s) => s.name);
    return `<section class="card"><div class="toolbar"><div><h2>\u57FA\u7840\u8BBE\u7F6E</h2>
      <div class="extra">\u4FDD\u7559\u6700\u5C0F\u5FC5\u8981\u914D\u7F6E</div></div></div>
    ${fieldHtml("\u7AD9\u70B9\u540D\u79F0", `<input id="station-name" value="${esc(st.stationName)}">`)}
    <button class="btn primary" data-action="save-station-name">\u4FDD\u5B58\u7AD9\u70B9\u540D\u79F0</button>
    <div class="section-title">\u53D1\u7AD9\u5E94\u6536\u5165\u6BD4\u4F8B\uFF08\u6309\u5E74\u5EA6+\u7EBF\u8DEF\u914D\u7F6E\uFF0C%\uFF09</div>
    <label class="field">\u5E74\u4EFD<select id="rate-year">${years.map((y) => `<option value="${y}">${y}\u5E74</option>`).join("")}</select></label>
    <div class="two-col">
      <label class="field">\u53D1\u7AD9<select id="rate-dep"><option value="">\u8BF7\u9009\u62E9\u53D1\u7AD9</option>
        ${stations.map((s) => `<option>${esc(s)}</option>`).join("")}</select></label>
      <label class="field">\u5230\u7AD9<select id="rate-arr"><option value="">\u8BF7\u9009\u62E9\u5230\u7AD9</option>
        ${stations.map((s) => `<option>${esc(s)}</option>`).join("")}</select></label>
    </div>
    <div class="add-row"><input id="rate-value" inputmode="decimal" placeholder="\u4F8B\u5982\uFF1A60">
      <button class="btn primary small" data-action="rate-add">\u6DFB\u52A0</button></div>
    <div class="help-text">\u7528\u4E8E\u4EEA\u8868\u76D8\u201C\u53D1\u7AD9\u5E94\u603B\u6536\u5165 / \u5230\u7AD9\u5E94\u603B\u6536\u5165\u201D\u8BA1\u7B97\uFF1B\u672A\u914D\u7F6E\u7684\u5E74\u4EFD+\u7EBF\u8DEF\u9ED8\u8BA4\u6309 100% \u8BA1\u7B97\u3002</div>
    ${rows.length ? rows.map((r) => `<div class="list-row"><span>${r.year}\u5E74 ${esc(r.route)}\uFF1A${parseFloat((r.rate * 100).toFixed(2))}%</span>
        <button class="btn small danger" data-action="rate-del" data-year="${r.year}" data-route="${esc(r.route)}">\u5220</button></div>`).join("") : `<div class="help-text">\u5C1A\u672A\u914D\u7F6E\u4EFB\u4F55\u5E74\u5EA6+\u7EBF\u8DEF\u6BD4\u4F8B\u3002</div>`}
  </section>`;
  }
  function manageSection(kind) {
    const st = S.settings;
    if (kind === "stations") {
      return `<section class="card"><div class="toolbar"><h2>\u7AD9\u70B9\u7BA1\u7406</h2><span class="extra">${st.stations.length} \u4E2A</span></div>
      <div class="add-row"><input id="new-station" placeholder="\u65B0\u589E\u7AD9\u70B9\u540D\u79F0">
        <button class="btn primary small" data-action="station-add">\u6DFB\u52A0</button></div>
      ${st.stations.map((s) => `<div class="list-row"><div><div class="name">${esc(s.name)}</div>
          <div class="meta">${esc(s.status)}</div></div>
        <span><button class="chip" data-action="station-toggle" data-id="${esc(s.id)}">${s.status === "\u8FD0\u884C\u4E2D" ? "\u8BBE\u4E3A\u5DF2\u7EF4\u62A4" : "\u8BBE\u4E3A\u8FD0\u884C\u4E2D"}</button>
        <button class="btn small danger" data-action="station-del" data-id="${esc(s.id)}" data-name="${esc(s.name)}">\u5220</button></span></div>`).join("")}
    </section>`;
    }
    const isVehicle = kind === "vehicles";
    const items = isVehicle ? st.vehicles : st.tonnages;
    const label = isVehicle ? "\u8F66\u578B" : "\u5428\u4F4D";
    return `<section class="card"><div class="toolbar"><h2>${label}\u7BA1\u7406</h2><span class="extra">${items.length} \u4E2A</span></div>
    <div class="add-row"><input id="new-item" placeholder="\u65B0\u589E${label}">
      <button class="btn primary small" data-action="item-add" data-kind="${kind}">\u6DFB\u52A0</button></div>
    <div class="chip-row">${items.map((v) => `<button class="chip" data-action="item-del" data-kind="${kind}" data-v="${esc(v)}">${esc(v)}</button>`).join("")}</div>
    <div class="help-text">\u63D0\u793A\uFF1A\u70B9\u9009${label}\u5373\u53EF\u5220\u9664\u3002</div></section>`;
  }
  async function renderSettings(el) {
    const tab = S.settingsTab;
    let body = "";
    if (tab === "sync") body = syncSection();
    else if (tab === "basic") body = basicSection();
    else body = manageSection(tab);
    el.innerHTML = pageHead("\u8BBE\u7F6E", "\u540C\u6B65\u914D\u7F6E\u3001\u5907\u4EFD\u6062\u590D\u3001\u57FA\u7840\u9879\u7BA1\u7406") + settingsTabs() + body + `<div style="text-align:center;color:var(--muted);font-weight:600">-- \u7EC8\u7AEFID\uFF1A${esc((S.config.deviceId || "").slice(-8) || "\u751F\u6210\u4E2D...")} --</div>`;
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
    S.settings = await invoke("update_settings", { settings: S.settings });
    if (S.config.webdavUser && S.config.webdavPassword) {
      toast("\u6B63\u5728\u540C\u6B65\u5230\u4E91\u7AEF...", "info");
      const r = await invoke("sync_now");
      S.syncMessage = r.ok ? `\u540C\u6B65\u5B8C\u6210\uFF1A\u4E0A\u4F20 ${r.uploaded}\uFF0C\u4E0B\u8F7D ${r.downloaded}\uFF0C\u5408\u5E76 ${r.merged}` : r.error || "\u540C\u6B65\u5931\u8D25";
      toast(r.ok ? message : S.syncMessage, r.ok ? "success" : "error");
      await refreshBootstrap();
    } else {
      toast("\u5C1A\u672A\u914D\u7F6E WebDAV\uFF0C\u672C\u6B21\u4EC5\u4FDD\u5B58\u5230\u672C\u5730", "info");
    }
    render();
  }
  async function showOnboarding() {
    await modal({
      title: "\u6B22\u8FCE\u4F7F\u7528\u7269\u6D41\u7AD9\u70B9\u8D26\u672C\u7CFB\u7EDF",
      buttons: [{ label: "\u5F00\u59CB\u4F7F\u7528", cls: "primary", value: true }],
      bodyHtml: `<p style="text-align:center">\u9996\u6B21\u4F7F\u7528\u8BF4\u660E</p>
    <h3>\u{1F4F1} \u5173\u4E8E\u672C\u7CFB\u7EDF</h3><p>\u672C\u7CFB\u7EDF\u7528\u4E8E\u7BA1\u7406\u7269\u6D41\u7AD9\u70B9\u7684\u65E5\u5E38\u8D26\u76EE\uFF0C\u652F\u6301\u591A\u7EC8\u7AEF\u6570\u636E\u540C\u6B65\u3002</p>
    <h3>\u2601\uFE0F WebDAV \u914D\u7F6E\uFF08\u91CD\u8981\uFF09</h3>
    <p><strong>\u5FC5\u987B\u4F7F\u7528\u575A\u679C\u4E91\u914D\u7F6E\u7B2C\u4E09\u65B9 WebDAV \u5E94\u7528\uFF1A</strong></p>
    <ol><li>\u767B\u5F55\u575A\u679C\u4E91\u7F51\u9875\u7248\uFF0C\u8FDB\u5165"\u8D26\u6237\u4FE1\u606F"</li>
    <li>\u627E\u5230"\u5B89\u5168\u9009\u9879" \u2192 "\u7B2C\u4E09\u65B9\u5E94\u7528\u7BA1\u7406"</li>
    <li>\u6DFB\u52A0\u5E94\u7528\u5E76\u751F\u6210\u5E94\u7528\u5BC6\u7801</li>
    <li>\u5728\u672C\u7CFB\u7EDF"\u8BBE\u7F6E"\u9875\u9762\u586B\u5165\uFF1AWebDAV \u5730\u5740\uFF08\u9ED8\u8BA4\u5DF2\u586B\u5199\uFF09\u3001\u575A\u679C\u4E91\u8D26\u53F7\uFF08\u90AE\u7BB1\uFF09\u3001\u5E94\u7528\u5BC6\u7801\uFF08\u975E\u767B\u5F55\u5BC6\u7801\uFF09\u3001\u540C\u6B65\u8DEF\u5F84\uFF08\u9ED8\u8BA4 logistics_station_ledger\uFF09</li></ol>
    <h3>\u26A0\uFE0F \u91CD\u8981\u63D0\u9192</h3>
    <div class="warn-box"><strong>\u8BF7\u52FF\u968F\u610F\u4FEE\u6539</strong>\u540C\u6B65\u5230\u575A\u679C\u4E91\u4E0A\u7684 JSON \u6587\u4EF6\uFF01\u624B\u52A8\u4FEE\u6539\u53EF\u80FD\u5BFC\u81F4\u6570\u636E\u635F\u574F\u6216\u540C\u6B65\u5931\u8D25\u3002</div>
    <h3>\u2699\uFE0F \u81EA\u5B9A\u4E49\u914D\u7F6E</h3>
    <p>\u5728"\u8BBE\u7F6E"\u9875\u9762\u53EF\u4EE5\u914D\u7F6E\uFF1A\u7AD9\u70B9\u7BA1\u7406\u3001\u8F66\u578B\u7BA1\u7406\u3001\u5428\u4F4D\u7BA1\u7406\u3001\u53D1\u7AD9\u5E94\u6536\u5165\u6BD4\u4F8B\u3002</p>
    <h3>\u{1F504} \u591A\u7EC8\u7AEF\u540C\u6B65</h3>
    <p><strong>\u9ED8\u8BA4\u540C\u6B65\u95F4\u9694\uFF1A5 \u5206\u949F</strong>\u3002\u7CFB\u7EDF\u4F1A\u81EA\u52A8\u5728\u540E\u53F0\u540C\u6B65\u6570\u636E\uFF0C\u4E5F\u53EF\u4EE5\u5728"\u8BBE\u7F6E"\u9875\u9762\u624B\u52A8\u89E6\u53D1\u540C\u6B65\u3002</p>`
    });
    if (!S.config.hasSeenOnboarding) {
      S.config.hasSeenOnboarding = true;
      try {
        S.config = await invoke("update_local_config", { config: S.config });
      } catch {
      }
    }
  }
  const TABS = [["home", "\u9996\u9875", "\u2302"], ["dashboard", "\u4EEA\u8868\u76D8", "\u25D4"], ["entry", "\u5F55\u5165", "\uFF0B"], ["report", "\u62A5\u8868", "\u25A5"], ["settings", "\u8BBE\u7F6E", "\u2699"]];
  function renderTabbar() {
    $("#tabbar").innerHTML = TABS.map(([k, label, ico]) => `<button class="tab ${S.page === k ? "active" : ""}" data-action="nav" data-page="${k}">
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
      el.innerHTML = emptyState("\u52A0\u8F7D\u5931\u8D25", String(e));
    } finally {
      rendering = false;
      renderTabbar();
    }
  }
  async function refreshBootstrap() {
    const b = await invoke("get_bootstrap");
    S.config = b.config;
    S.settings = b.settings;
    S.recentPlates = b.recentPlates;
    S.today = b.today;
    S.curY = b.currentYear;
    S.curM = b.currentMonth;
  }
  let syncing = false;
  async function doSync(silent) {
    var _a, _b;
    if (syncing) return;
    if (!((_a = S.config) == null ? void 0 : _a.webdavUser) || !((_b = S.config) == null ? void 0 : _b.webdavPassword)) {
      if (!silent) toast("\u8BF7\u5148\u5B8C\u5584 WebDAV \u914D\u7F6E", "error");
      return;
    }
    syncing = true;
    S.syncMessage = "\u540C\u6B65\u4E2D...";
    try {
      const r = await invoke("sync_now");
      S.lastSyncAt = Date.now();
      S.syncMessage = r.ok ? `\u540C\u6B65\u5B8C\u6210\uFF1A\u4E0A\u4F20 ${r.uploaded}\uFF0C\u4E0B\u8F7D ${r.downloaded}\uFF0C\u5408\u5E76 ${r.merged}` : r.error || "\u540C\u6B65\u5931\u8D25";
      if (!silent || !r.ok) toast(r.ok ? "\u540C\u6B65\u5B8C\u6210" : S.syncMessage, r.ok ? "success" : "error");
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
    var _a;
    if (!((_a = S.config) == null ? void 0 : _a.autoSync)) return;
    if (!force && Date.now() - S.lastSyncAt < 5 * 60 * 1e3) return;
    doSync(true);
  }
  document.addEventListener("click", async (e) => {
    var _a;
    const btn = e.target.closest("[data-action]");
    if (!btn) return;
    const action = btn.dataset.action;
    try {
      switch (action) {
        case "nav":
          S.page = btn.dataset.page;
          window.scrollTo(0, 0);
          render();
          break;
        case "metric-help":
          e.stopPropagation();
          alertBox(btn.dataset.label, btn.dataset.help);
          break;
        case "home-year":
          S.homeYear = Number(btn.dataset.year);
          render();
          break;
        case "home-metric":
          if (!e.target.closest(".help")) {
            S.homeMetric = btn.dataset.metric;
            render();
          }
          break;
        case "dash-reset":
          Object.assign(S.dash, { year: S.curY, month: S.curM, dep: "", arr: "", plate: "", vehicle: "", sort: "date" });
          S.selectedRoute = null;
          render();
          break;
        case "report-reset":
          Object.assign(S.report, { year: S.curY, month: S.curM, dep: "", arr: "", plate: "", vehicle: "", sort: "date", page: 0, multi: false });
          S.report.selected.clear();
          S.selectedRoute = null;
          render();
          break;
        case "dash-adv":
          S.dash.adv = !S.dash.adv;
          render();
          break;
        case "report-adv":
          S.report.adv = !S.report.adv;
          render();
          break;
        case "dash-sort":
          S.dash.sort = btn.dataset.sort;
          render();
          break;
        case "report-sort":
          S.report.sort = btn.dataset.sort;
          S.report.page = 0;
          render();
          break;
        case "report-vehicle":
          S.report.vehicle = btn.dataset.v;
          S.report.page = 0;
          render();
          break;
        case "report-prev":
          S.report.page--;
          render();
          break;
        case "report-next":
          S.report.page++;
          render();
          break;
        case "report-multi":
          S.report.multi = !S.report.multi;
          S.report.selected.clear();
          render();
          break;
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
          if (!ids.length) {
            toast("\u8BF7\u5148\u9009\u62E9\u8BB0\u5F55", "info");
            break;
          }
          if (await confirmBox("\u5220\u9664\u9009\u4E2D\u8BB0\u5F55", `\u786E\u8BA4\u5220\u9664 ${ids.length} \u6761\u8BB0\u5F55\u5417\uFF1F\u5220\u9664\u540E\u4E0D\u53EF\u6062\u590D\u3002`, "\u5220\u9664")) {
            const n = await invoke("delete_trips", { ids });
            toast(`\u5DF2\u5220\u9664 ${n} \u6761\u5206\u5F55`, "success");
            S.report.selected.clear();
            S.report.multi = false;
            render();
          }
          break;
        }
        case "report-print": {
          if (!reportListCache.length) {
            toast("\u6682\u65E0\u6570\u636E\u53EF\u6253\u5370", "info");
            break;
          }
          const html = reportHtml(reportListCache);
          const choice = await modal({
            title: "PDF\u9884\u89C8",
            buttons: [
              { label: "\u53D6\u6D88", value: null },
              { label: "\u4FDD\u5B58\u6587\u4EF6", value: "save" },
              { label: "\u6253\u5370", cls: "primary", value: "print" }
            ],
            bodyHtml: `<iframe class="preview-frame" srcdoc="${esc(html)}"></iframe>`
          });
          if (choice === "save") {
            const path = await invoke("export_file", {
              fileName: `\u7269\u6D41\u7AD9\u70B9\u62A5\u8868-${S.report.year}-${pad2(S.report.month)}.html`,
              content: `<!doctype html><html><head><meta charset="utf-8"></head><body>${html}</body></html>`
            });
            toast("\u5DF2\u4FDD\u5B58\uFF1A" + path, "success");
          } else if (choice === "print") {
            $("#print-area").innerHTML = html;
            window.print();
          }
          break;
        }
        case "report-csv": {
          if (!reportListCache.length) {
            toast("\u6682\u65E0\u6570\u636E\u53EF\u5BFC\u51FA", "info");
            break;
          }
          const headers = ["\u65E5\u671F", "\u53D1\u7AD9", "\u5230\u7AD9", "\u8F66\u578B", "\u8F66\u724C", "\u5230\u7AD9\u6536\u5165", "\u53D1\u7AD9\u73B0\u4ED8", "\u8F66\u8D39", "\u5428\u4F4D", "\u9001\u8D27", "\u8D54\u507F", "\u53D1\u7AD9\u521D\u8BA1"];
          const cell = (v) => `"${String(v != null ? v : "").replace(/"/g, '""')}"`;
          const lines = [headers.join(","), ...reportListCache.map((t) => [
            t.date,
            t.departureStation,
            t.arrivalStation,
            t.vehicle,
            t.plate,
            t.arrivalIncome,
            t.departureCash,
            t.freight,
            t.tonnage,
            t.inKindCompensation,
            t.compensation,
            t.initialCalc
          ].map(cell).join(","))];
          const path = await invoke("export_file", {
            fileName: `\u7269\u6D41\u7AD9\u70B9\u62A5\u8868-${S.report.year}-${pad2(S.report.month)}.csv`,
            content: "\uFEFF" + lines.join("\n")
          });
          toast("\u5DF2\u5BFC\u51FA\uFF1A" + path, "success");
          break;
        }
        case "entry-save":
          await saveEntry();
          break;
        case "entry-clear":
          S.entry.form = null;
          S.entry.errors = {};
          S.entry.editingId = "";
          render();
          break;
        case "entry-exit":
          S.entry.editingId = "";
          S.entry.form = null;
          S.entry.errors = {};
          render();
          break;
        case "entry-delete": {
          if (await confirmBox("\u786E\u8BA4\u5220\u9664", "\u5220\u9664\u540E\u4E0D\u53EF\u6062\u590D", "\u5220\u9664")) {
            try {
              await invoke("delete_trips", { ids: [S.entry.editingId] });
              toast("\u5DF2\u5220\u9664", "success");
            } catch (err) {
              toast(String(err), "error");
            }
            S.entry.editingId = "";
            S.entry.form = null;
            render();
          }
          break;
        }
        case "settings-tab":
          S.settingsTab = btn.dataset.tab;
          render();
          break;
        case "show-onboarding":
          showOnboarding();
          break;
        case "sync-edit-toggle":
          S.editingSync = !S.editingSync;
          if (!S.editingSync) {
            S.syncForm = { ...S.config };
            S.syncResult = null;
          }
          render();
          break;
        case "sync-autosync":
          if (S.editingSync) {
            S.syncForm.autoSync = !S.syncForm.autoSync;
            render();
          }
          break;
        case "sync-test": {
          btn.disabled = true;
          btn.textContent = "\u6D4B\u8BD5\u4E2D...";
          const r = await invoke("test_webdav", { config: S.syncForm });
          S.syncResult = r;
          render();
          break;
        }
        case "sync-save": {
          let r = await invoke("save_webdav_config", { config: S.syncForm, confirmed: false });
          if (r.status === "need_confirm") {
            const ok = await confirmBox("\u786E\u8BA4\u66F4\u6362 WebDAV", r.message, "\u786E\u5B9A\u66F4\u6362");
            if (!ok) break;
            r = await invoke("save_webdav_config", { config: S.syncForm, confirmed: true });
          }
          if (r.status === "saved") {
            S.editingSync = false;
            S.backups = null;
            S.syncResult = { ok: true, message: r.message };
            if (r.syncMessage) S.syncMessage = r.syncMessage;
            await refreshBootstrap();
            S.syncForm = { ...S.config };
            toast(r.message, "success");
          } else {
            S.syncResult = { ok: false, message: r.message };
            toast(r.message, "error");
          }
          render();
          break;
        }
        case "sync-now":
          await doSync(false);
          break;
        case "sync-inspect": {
          const info = await invoke("inspect_remote_settings");
          alertBox(
            "\u4E91\u7AEF shared-settings.json",
            `\u7AD9\u70B9\u540D\u79F0\uFF1A${info.stationName}
\u7AD9\u70B9\u6570\uFF1A${info.stations}
\u8F66\u578B\u6570\uFF1A${info.vehicles}
\u5428\u4F4D\u6570\uFF1A${info.tonnages}
\u5E74\u5EA6\u6BD4\u4F8B\u6570\uFF1A${info.rateYears}`
          );
          break;
        }
        case "sync-pull": {
          if (await confirmBox("\u62C9\u53D6\u4E91\u7AEF\u8BBE\u7F6E", "\u5C06\u7528\u4E91\u7AEF\u5171\u4EAB\u8BBE\u7F6E\u8986\u76D6\u672C\u673A\u8BBE\u7F6E\uFF0C\u786E\u5B9A\u7EE7\u7EED\uFF1F", "\u62C9\u53D6")) {
            S.settings = await invoke("pull_remote_settings");
            toast("\u5DF2\u4ECE\u4E91\u7AEF\u62C9\u53D6\u5171\u4EAB\u8BBE\u7F6E\u5E76\u5199\u5165\u672C\u673A", "success");
            render();
          }
          break;
        }
        case "backup-refresh":
          S.backups = null;
          render();
          refreshBackups(true);
          break;
        case "backup-create": {
          const r = await invoke("create_backup");
          toast(r.message, "success");
          S.backups = null;
          render();
          refreshBackups(false);
          break;
        }
        case "backup-restore": {
          if (await confirmBox("\u6062\u590D\u5907\u4EFD", `\u786E\u8BA4\u6062\u590D ${btn.dataset.name}\uFF1F\u5F53\u524D\u6570\u636E\u5C06\u88AB\u8986\u76D6\u3002`, "\u6062\u590D")) {
            const r = await invoke("restore_backup", { path: btn.dataset.path });
            toast(r.message, "success");
            await refreshBootstrap();
            render();
          }
          break;
        }
        case "save-station-name": {
          S.settings.stationName = $("#station-name").value;
          await saveSettingsAndMaybeSync("\u7AD9\u70B9\u540D\u79F0\u5DF2\u4FDD\u5B58");
          break;
        }
        case "rate-add": {
          const year = $("#rate-year").value, dep = $("#rate-dep").value, arr = $("#rate-arr").value;
          const raw = $("#rate-value").value.trim();
          const pct = Number(raw);
          if (!raw || isNaN(pct) || pct < 0 || pct > 100) {
            toast("\u8BF7\u8F93\u5165 0-100 \u4E4B\u95F4\u7684\u6BD4\u4F8B\u503C\uFF08%\uFF09", "error");
            break;
          }
          if (!dep) {
            toast("\u8BF7\u9009\u62E9\u53D1\u7AD9", "error");
            break;
          }
          if (!arr) {
            toast("\u8BF7\u9009\u62E9\u5230\u7AD9", "error");
            break;
          }
          const route = `${dep}\u2192${arr}`;
          S.settings.fazhanRevenueRateByYearAndRoute = S.settings.fazhanRevenueRateByYearAndRoute || {};
          const byYear = S.settings.fazhanRevenueRateByYearAndRoute[year] = S.settings.fazhanRevenueRateByYearAndRoute[year] || {};
          if (byYear[route] != null) {
            toast(`${year}\u5E74 ${route} \u5DF2\u914D\u7F6E\uFF0C\u8BF7\u52FF\u91CD\u590D\u6DFB\u52A0`, "error");
            break;
          }
          byYear[route] = pct / 100;
          await saveSettingsAndMaybeSync("\u5DF2\u6DFB\u52A0\u5E74\u5EA6+\u7EBF\u8DEF\u6BD4\u4F8B\u5E76\u4FDD\u5B58");
          break;
        }
        case "rate-del": {
          const { year, route } = btn.dataset;
          if (await confirmBox("\u786E\u8BA4\u5220\u9664", `\u5220\u9664 ${year} \u5E74 ${route} \u6BD4\u4F8B\u914D\u7F6E`, "\u5220\u9664")) {
            const byYear = (_a = S.settings.fazhanRevenueRateByYearAndRoute) == null ? void 0 : _a[year];
            if (byYear) {
              delete byYear[route];
              if (!Object.keys(byYear).length) delete S.settings.fazhanRevenueRateByYearAndRoute[year];
            }
            await saveSettingsAndMaybeSync("\u5DF2\u5220\u9664\u5E74\u5EA6+\u7EBF\u8DEF\u6BD4\u4F8B\u5E76\u4FDD\u5B58");
          }
          break;
        }
        case "station-add": {
          const name = $("#new-station").value.trim();
          if (!name) break;
          S.settings.stations.push({ id: "st_" + Date.now().toString(36), name, status: "\u8FD0\u884C\u4E2D" });
          S.settings = await invoke("update_settings", { settings: S.settings });
          render();
          break;
        }
        case "station-toggle": {
          const s = S.settings.stations.find((x) => x.id === btn.dataset.id);
          if (s) s.status = s.status === "\u8FD0\u884C\u4E2D" ? "\u5DF2\u7EF4\u62A4" : "\u8FD0\u884C\u4E2D";
          S.settings = await invoke("update_settings", { settings: S.settings });
          render();
          break;
        }
        case "station-del": {
          if (await confirmBox("\u786E\u8BA4\u5220\u9664", `\u5220\u9664\u7AD9\u70B9\uFF1A${btn.dataset.name}`, "\u5220\u9664")) {
            S.settings.stations = S.settings.stations.filter((x) => x.id !== btn.dataset.id);
            S.settings = await invoke("update_settings", { settings: S.settings });
            render();
          }
          break;
        }
        case "item-add": {
          const v = $("#new-item").value.trim();
          if (!v) break;
          const list = btn.dataset.kind === "vehicles" ? S.settings.vehicles : S.settings.tonnages;
          if (!list.includes(v)) list.push(v);
          S.settings = await invoke("update_settings", { settings: S.settings });
          render();
          break;
        }
        case "item-del": {
          const kind = btn.dataset.kind, v = btn.dataset.v;
          const label = kind === "vehicles" ? "\u8F66\u578B" : "\u5428\u4F4D";
          if (await confirmBox("\u786E\u8BA4\u5220\u9664", `\u5220\u9664${label}\uFF1A${v}`, "\u5220\u9664")) {
            if (kind === "vehicles") S.settings.vehicles = S.settings.vehicles.filter((x) => x !== v);
            else S.settings.tonnages = S.settings.tonnages.filter((x) => x !== v);
            S.settings = await invoke("update_settings", { settings: S.settings });
            render();
          }
          break;
        }
      }
    } catch (err) {
      toast(String(err), "error");
    }
  });
  document.addEventListener("change", (e) => {
    const fEl = e.target.closest("[data-filter]");
    if (fEl) {
      const [kind, key] = fEl.dataset.filter.split(":");
      const f = kind === "dash" ? S.dash : S.report;
      if (key === "route") S.selectedRoute = fEl.value || null;
      else if (key === "year" || key === "month") f[key] = Number(fEl.value);
      else f[key] = fEl.value;
      if (kind === "report") {
        S.report.page = 0;
        S.report.selected.clear();
        S.report.multi = false;
      }
      render();
      return;
    }
    const entryEl = e.target.closest("[data-entry]");
    if (entryEl) {
      S.entry.form[entryEl.dataset.entry] = entryEl.value;
      delete S.entry.errors[entryEl.dataset.entry];
      if (["arrivalIncome", "departureCash", "freight", "inKindCompensation", "compensation"].includes(entryEl.dataset.entry)) render();
      return;
    }
    const syncEl = e.target.closest("[data-sync]");
    if (syncEl) S.syncForm[syncEl.dataset.sync] = syncEl.value;
  });
  document.addEventListener("input", (e) => {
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
  let bootTimerStarted = false;
  async function startApp() {
    window.__ledgerBooted = true;
    const appEl = $("#app");
    appEl.innerHTML = `<div class="loading"><div>\u52A0\u8F7D\u4E2D...</div>
    <div id="boot-status" style="margin-top:12px;font-size:14px;color:#666">\u6B63\u5728\u542F\u52A8...</div></div>`;
    try {
      bootStage(isTauriApp ? "\u6B63\u5728\u8BFB\u53D6\u672C\u5730\u6570\u636E..." : "\u6D4F\u89C8\u5668\u6A21\u62DF\u6A21\u5F0F\uFF0C\u6B63\u5728\u52A0\u8F7D\u6A21\u62DF\u6570\u636E...");
      await refreshBootstrap();
      bootStage("\u672C\u5730\u6570\u636E\u8BFB\u53D6\u5B8C\u6210\uFF0C\u6B63\u5728\u6253\u5F00\u9996\u9875...");
      S.homeYear = S.curY;
      S.dash.year = S.curY;
      S.dash.month = S.curM;
      S.report.year = S.curY;
      S.report.month = S.curM;
      S.editingSync = !S.config.webdavUser;
      await render();
      bootStage("\u9996\u9875\u6253\u5F00\u5B8C\u6210");
      if (!S.config.hasSeenOnboarding) showOnboarding();
      if (!bootTimerStarted) {
        bootTimerStarted = true;
        setInterval(() => maybeAutoSync(false), 60 * 1e3);
      }
      maybeAutoSync(false);
    } catch (e) {
      console.error("[boot] failed", e);
      appEl.innerHTML = `<div class="empty"><div class="t">\u542F\u52A8\u5931\u8D25</div>
      <div class="d">${esc(String(e && e.message ? e.message : e))}</div>
      <div style="margin-top:16px"><button class="btn primary" id="boot-retry">\u91CD\u8BD5</button></div></div>`;
      const retry = $("#boot-retry");
      if (retry) retry.onclick = () => startApp();
    }
  }
  startApp();
})();
