const $ = (id) => document.getElementById(id);
let state = { enabled: false, mode: "auto", theme: "lake", whole: false };
// 节点区块、高级设置两层收起的开关, 只放内存 (刷新页面后恢复默认收起)。
let nodeOpen = false;
let advOpen = false;

async function api(path, method, body) {
  const res = await fetch(path, {
    method: method || "GET",
    headers: { "Content-Type": "application/json" },
    body: body ? JSON.stringify(body) : undefined
  });
  return res.json();
}

let toastTimer = null;
function toast(msg, isErr) {
  const t = $("toast");
  t.textContent = msg || "";
  t.classList.toggle("err", !!isErr);
  if (toastTimer) clearTimeout(toastTimer);
  // 轻提示自己消失, 不在状态区留常驻红字。
  if (msg) toastTimer = setTimeout(() => {
    t.textContent = "";
    t.classList.remove("err");
  }, 5000);
}

function applyTheme(theme) {
  state.theme = theme;
  document.documentElement.setAttribute("data-theme", theme === "dark" ? "dark" : "lake");
  $("themeBtn").textContent = theme === "dark" ? "切换湖蓝" : "切换深色";
}

function render(s) {
  const oldNotice = state.notice;
  state = { ...state, ...s };
  applyTheme(s.theme || "lake");
  $("light").classList.toggle("green", !!s.running);
  $("statusMsg").textContent = s.message || "";
  // 状态区最多两行: 一行大字状态, 一行小字详情 (节点 · 个数 · 内核版本)。
  // 内核版本取二进制的 core_version, 开关关了、核心没起来也能看到。
  // 开关关了: 只留一行小字节点数 + 内核版本, 旧的不通提示不再显示。
  const coreVer = "内核 sing-box " + (s.core_version || "未知");
  const sub = [];
  if (!s.enabled) {
    if (s.node_count > 0) sub.push("共 " + s.node_count + " 个节点");
    else sub.push("还没有节点");
    sub.push(coreVer);
  } else {
    if (s.current_node) sub.push(s.current_node);
    if (s.node_count > 0) sub.push(s.node_count + " 个节点");
    sub.push(coreVer);
  }
  $("statusSub").textContent = sub.join(" · ");
  const down = !!s.node_down && !!s.enabled;
  // 节点不通: 只留一行问题 + “怎么办”, 详情行藏起来。
  $("problemLine").hidden = !down;
  $("problemLine").textContent = down ? (s.notice || "") : "";
  $("helpBox").hidden = !down;
  if (s.notice !== oldNotice) $("helpBox").open = false;
  // 已转移的提示 (比如换到另一个香港节点) 只留一行, 详情行也藏起来。
  // 某一路两个 DNS 都不通时, 这行显示 DNS 的人话提示 (优先于转移提示)。
  const dnsMsg = s.dns_notice || "";
  const showNotice = !down && !!s.enabled && !!(dnsMsg || s.notice);
  $("noticeLine").hidden = !showNotice;
  $("noticeLine").textContent = showNotice ? (dnsMsg || s.notice) : "";
  $("statusSub").hidden = (down || showNotice) && !!s.enabled;
  // 高级里的内核版本与更新结果。
  $("coreVerLine").textContent = "sing-box " + (s.core_version || "未知");
  const cu = s.core_update || {};
  $("coreUpdateBtn").disabled = !!cu.running;
  $("coreUpdateMsg").hidden = !cu.message;
  $("coreUpdateMsg").textContent = cu.message || "";
  $("toggleBtn").classList.toggle("on", !!s.enabled);
  $("wholeBtn").classList.toggle("on", !!s.whole);
  $("subAccelBtn").classList.toggle("on", s.sub_accel !== false);
  document.querySelectorAll("#modeRow button").forEach((b) => {
    b.classList.toggle("on", b.dataset.mode === s.mode);
  });
  if (s.subscription_url) $("subUrl").value = s.subscription_url;
  // 节点标题行带个数, 展开状态按内存里的开关同步。
  $("nodeTitle").textContent = "节点 · 共 " + (s.node_count || 0) + " 个节点";
  syncNodeBlock();
  const info = [];
  if (s.updated_at) info.push("订阅更新于 " + s.updated_at);
  info.push("模式：" + (s.mode_label || ""));
  $("infoLine").textContent = info.join("　");
}

async function refresh() {
  try {
    const s = await api("/api/status");
    if (s.ok) render(s);
  } catch (e) {
    $("statusMsg").textContent = "控制台没连上，请稍后再打开";
  }
  refreshNodes();
}

// 展开中的组、点过“展开全部”的组, 记在内存里, 列表刷新后还保持展开,
// 不用刷新页面也不会自己收起来。
let openGroups = new Set();
let showAllGroups = new Set();

// 节点区块收起/展开同步: 标题行指示符 ⌄ 收起、⌃ 展开。
function syncNodeBlock() {
  $("nodeBody").hidden = !nodeOpen;
  $("nodeChev").textContent = nodeOpen ? "⌃" : "⌄";
}

// 高级设置收起/展开同步: 指示符样式和节点分组一致。
function syncAdvBlock() {
  $("advBody").hidden = !advOpen;
  $("advChev").textContent = advOpen ? "⌃" : "⌄";
}

function nodeRow(n) {
  const b = document.createElement("button");
  b.type = "button";
  b.className = "node-row" + (n.pinned ? " pinned" : "");
  const name = document.createElement("span");
  name.className = "node-name";
  name.textContent = n.name;
  const right = document.createElement("span");
  right.className = "node-right";
  const delay = document.createElement("span");
  delay.className = "node-delay";
  delay.textContent = n.delay >= 0 ? n.delay + "ms" : "未测";
  right.appendChild(delay);
  if (n.pinned) {
    const badge = document.createElement("span");
    badge.className = "pin-badge";
    badge.textContent = "已固定";
    right.appendChild(badge);
  }
  b.appendChild(name);
  b.appendChild(right);
  b.addEventListener("click", async () => {
    toast(n.pinned ? "正在取消固定…" : "正在固定到「" + n.name + "」…");
    try {
      const r = await api("/api/pin", "POST", { name: n.name });
      if (!r.ok) toast(r.error || "没成功，请重试", true);
      else toast(r.message || "好了");
    } catch (e) { toast("没成功，请重试", true); }
    refresh();
  });
  return b;
}

// 延迟从低到高排, 没测过的排最后 (按名字排, 顺序稳定)。
function nodeDelaySort(a, b) {
  const da = a.delay >= 0 ? a.delay : Infinity;
  const db = b.delay >= 0 ? b.delay : Infinity;
  if (da !== db) return da - db;
  return a.name < b.name ? -1 : a.name > b.name ? 1 : 0;
}

async function refreshNodes() {
  try {
    const d = await api("/api/nodes");
    if (!d.ok) return;
    const list = $("nodeList");
    list.innerHTML = "";
    const nodes = d.nodes || [];
    $("nodeEmpty").hidden = nodes.length > 0;
    // 按地区分组, 组按最快延迟排, 没测过的组排后面。
    const groups = new Map();
    nodes.forEach((n) => {
      const key = n.region || "其他";
      if (!groups.has(key)) groups.set(key, { region: key, name: n.region_name || key, items: [] });
      groups.get(key).items.push(n);
    });
    const groupBest = (g) => {
      const ds = g.items.filter((x) => x.delay >= 0).map((x) => x.delay);
      return ds.length ? Math.min.apply(null, ds) : Infinity;
    };
    const arr = Array.from(groups.values());
    arr.sort((a, b) => {
      const d1 = groupBest(a), d2 = groupBest(b);
      if (d1 !== d2) return d1 - d2;
      return a.region < b.region ? -1 : 1;
    });
    arr.forEach((g) => {
      const best = groupBest(g);
      const open = openGroups.has(g.region);
      const head = document.createElement("button");
      head.type = "button";
      head.className = "group-head";
      head.textContent = g.name + " · " + g.items.length + " 个节点 · " +
        (best !== Infinity ? "最快 " + best + "ms" : "未测") + (open ? " ⌃" : " ⌄");
      head.addEventListener("click", () => {
        if (openGroups.has(g.region)) openGroups.delete(g.region);
        else openGroups.add(g.region);
        refreshNodes();
      });
      const body = document.createElement("div");
      body.className = "group-body";
      body.hidden = !open;
      if (open) {
        // 每组最多显示 8 个最好的 (延迟从低到高), 固定了的节点不管排第几
        // 都必须在里面 (顶掉第 8 个), 剩下的收在“展开全部”后面。
        const sorted = g.items.slice().sort(nodeDelaySort);
        let visible = sorted.slice(0, 8);
        const pinned = sorted.find((x) => x.pinned);
        if (pinned && visible.indexOf(pinned) < 0) {
          visible = visible.slice(0, 7).concat([pinned]).sort(nodeDelaySort);
        }
        const rest = sorted.filter((x) => visible.indexOf(x) < 0);
        visible.forEach((n) => body.appendChild(nodeRow(n)));
        if (rest.length > 0) {
          const all = showAllGroups.has(g.region);
          if (all) rest.forEach((n) => body.appendChild(nodeRow(n)));
          const btn = document.createElement("button");
          btn.type = "button";
          btn.className = "show-all";
          btn.textContent = all ? "收起" : "展开全部（还有 " + rest.length + " 个）";
          btn.addEventListener("click", () => {
            if (showAllGroups.has(g.region)) showAllGroups.delete(g.region);
            else showAllGroups.add(g.region);
            refreshNodes();
          });
          body.appendChild(btn);
        }
      }
      list.appendChild(head);
      list.appendChild(body);
    });
  } catch (e) {}
}

$("themeBtn").addEventListener("click", async () => {
  const next = state.theme === "dark" ? "lake" : "dark";
  applyTheme(next);
  try { await api("/api/settings", "POST", { theme: next }); } catch (e) {}
});

$("toggleBtn").addEventListener("click", async () => {
  const next = !state.enabled;
  $("toggleBtn").disabled = true;
  toast(next ? "正在打开…" : "正在关闭…");
  try {
    const r = await api("/api/toggle", "POST", { enabled: next });
    if (!r.ok) { toast(r.error || "没成功，请重试", true); }
    // 关开关时状态区自己会显示“已关闭”, 不再单独冒一行“已关闭”。
    else if (next) { toast("已打开"); }
    else { toast(""); }
  } catch (e) { toast("没成功，请重试", true); }
  $("toggleBtn").disabled = false;
  refresh();
});

document.querySelectorAll("#modeRow button").forEach((b) => {
  b.addEventListener("click", async () => {
    toast("正在切换模式…");
    try {
      const r = await api("/api/mode", "POST", { mode: b.dataset.mode });
      if (!r.ok) toast(r.error || "没成功，请重试", true);
      else toast("已切到" + (r.mode_label || ""));
    } catch (e) { toast("没成功，请重试", true); }
    refresh();
  });
});

$("subBtn").addEventListener("click", async () => {
  const url = $("subUrl").value.trim();
  if (!url) { toast("请先粘贴订阅链接", true); return; }
  $("subBtn").disabled = true;
  toast("正在拉订阅…");
  try {
    const r = await api("/api/subscription", "POST", { url });
    if (!r.ok) toast(r.error || "订阅更新失败", true);
    else toast(r.message || "订阅更新好了");
  } catch (e) { toast("订阅更新失败，请检查网络", true); }
  $("subBtn").disabled = false;
  refresh();
});

// 粘贴框自动加加速: 粘的是单独一个订阅链接 (单行、http 开头) 时,
// 在框里直接显示加上加速地址后的样子, 导入时就按这个地址去拉;
// 粘的是多行内容或不是链接, 不动它, 直接按内容解析。
// 加速地址用哪个: 高级里填了自己的就用自己的, 没填用内置第 1 个。
function joinAcc(acc, url) {
  return acc.replace(/\/+$/, "") + "/" + url;
}
$("subContent").addEventListener("paste", (e) => {
  const text = (e.clipboardData || window.clipboardData).getData("text");
  const t = (text || "").trim();
  if (!t || t.indexOf("\n") >= 0 ||
      (t.indexOf("http://") !== 0 && t.indexOf("https://") !== 0)) return;
  const acc = state.accelerator_effective || "";
  if (!acc) return;
  // 已经带了加速前缀 (加速地址/原链接的形状, 不管是哪个加速) 就不再加一次。
  if (/^https?:\/\/[^/]+\/https?:\/\//.test(t)) return;
  e.preventDefault();
  const ta = $("subContent");
  const start = ta.selectionStart, end = ta.selectionEnd;
  const prefixed = joinAcc(acc, t);
  ta.value = ta.value.slice(0, start) + prefixed + ta.value.slice(end);
  ta.selectionStart = ta.selectionEnd = start + prefixed.length;
  toast("已自动加上加速地址");
});

// “怎么办”里的三条办法, 都能直接点。
$("helpUpdateBtn").addEventListener("click", async () => {
  const url = $("subUrl").value.trim();
  if (!url) {
    $("subCard").scrollIntoView({ behavior: "smooth" });
    toast("请先在订阅框里粘贴订阅链接", true);
    return;
  }
  toast("正在拉订阅…");
  try {
    const r = await api("/api/subscription", "POST", { url });
    if (!r.ok) toast(r.error || "订阅更新失败", true);
    else toast(r.message || "订阅更新好了");
  } catch (e) { toast("订阅更新失败，请检查网络", true); }
  refresh();
});
$("helpNodeBtn").addEventListener("click", () => {
  // 节点区块默认收起, 跳过去前先展开, 不然只能看到标题行。
  nodeOpen = true;
  syncNodeBlock();
  $("nodeCard").scrollIntoView({ behavior: "smooth" });
});
$("helpPasteBtn").addEventListener("click", () => {
  $("pasteBox").open = true;
  $("subCard").scrollIntoView({ behavior: "smooth" });
  $("subContent").focus();
});

$("pasteBtn").addEventListener("click", async () => {
  const content = $("subContent").value.trim();
  if (!content) { toast("请先粘贴订阅内容", true); return; }
  $("pasteBtn").disabled = true;
  toast("正在导入粘贴的内容…");
  try {
    const r = await api("/api/subscription-content", "POST", { content });
    if (!r.ok) toast(r.error || "导入没成功", true);
    else { toast(r.message || "导入好了"); $("subContent").value = ""; }
  } catch (e) { toast("导入没成功，请重试", true); }
  $("pasteBtn").disabled = false;
  refresh();
});

$("speedBtn").addEventListener("click", async () => {
  $("speedBtn").disabled = true;
  toast("正在测全部节点…");
  try {
    const r = await api("/api/speedtest", "POST", {});
    if (!r.ok) {
      // 节点不通时状态区已有问题行 +“怎么办”, 测速失败就不再重复报,
      // 连“正在测全部节点…”的进度提示也清掉。
      if (state.node_down) toast("");
      else toast(r.error || "测速没成功", true);
    } else toast(r.message || "已换成最快的节点");
  } catch (e) { if (state.node_down) toast(""); else toast("测速没成功，请稍后再试", true); }
  $("speedBtn").disabled = false;
  refresh();
});

$("rulesBtn").addEventListener("click", async () => {
  $("rulesBtn").disabled = true;
  toast("正在更新规则文件…");
  try {
    const r = await api("/api/update-rulesets", "POST", {});
    if (!r.ok) toast(r.error || "更新没成功", true);
    else toast(r.message || "规则文件已更新到最新");
  } catch (e) { toast("更新没成功，请检查网络", true); }
  $("rulesBtn").disabled = false;
  refresh();
});

// 更新内核: 后台跑, 结果显示在高级里的那行, 按钮在更新中变灰。
$("coreUpdateBtn").addEventListener("click", async () => {
  $("coreUpdateBtn").disabled = true;
  try {
    const r = await api("/api/update-core", "POST", {});
    if (!r.ok) toast(r.error || "更新没开始", true);
    else toast(r.message || "正在检查新版…");
  } catch (e) { toast("更新没开始，请重试", true); }
  refresh();
});

$("wholeBtn").addEventListener("click", async () => {
  const next = !state.whole;
  toast(next ? "正在打开全屋代理…" : "正在关闭全屋代理…");
  try {
    const r = await api("/api/settings", "POST", { whole: next });
    if (!r.ok) toast(r.error || "没成功，请重试", true);
    else toast(next ? "全屋代理已打开" : "全屋代理已关闭");
  } catch (e) { toast("没成功，请重试", true); }
  refresh();
});

// 订阅加速开关: 打开走加速地址拉订阅, 关掉只直连拉取。
// 只存设置, 不重启核心 (后端 handleSettings 里不触发 applyConfig)。
$("subAccelBtn").addEventListener("click", async () => {
  const next = !(state.sub_accel !== false);
  toast(next ? "正在打开订阅加速…" : "正在关闭订阅加速…");
  try {
    const r = await api("/api/settings", "POST", { sub_accel: next });
    if (!r.ok) toast(r.error || "没成功，请重试", true);
    else toast(next ? "订阅加速已打开" : "订阅加速已关闭，直接拉取");
  } catch (e) { toast("没成功，请重试", true); }
  refresh();
});

// 顶部代理地址自适应当前网络: 打开控制台用的地址就是代理地址,
// 端口永远是 17890 (混在入站端口, 写死在后端 config.go)。
$("proxyHost").textContent = (window.location && window.location.hostname) || "192.168.2.90";

// 节点区块、高级设置: 点标题行展开/收起, 默认收起。
$("nodeHead").addEventListener("click", () => {
  nodeOpen = !nodeOpen;
  syncNodeBlock();
});
$("advHead").addEventListener("click", () => {
  advOpen = !advOpen;
  syncAdvBlock();
});
// 加载时先同步一次收起状态 (再由 render 按内存里的开关同步)。
syncNodeBlock();
syncAdvBlock();

refresh();
setInterval(refresh, 10000);
