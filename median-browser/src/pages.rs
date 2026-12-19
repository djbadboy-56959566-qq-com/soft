//! Internal pages (home + feature panels) rendered by WebView2 itself.
//! Buttons post JSON to the host via window.chrome.webview.postMessage;
//! the host performs the action and re-renders the page with fresh data.
use crate::data::{now_secs, Store, VaultEntry};
use crate::logic::{
    darken, hex_color, history_day_label, history_time_label, html_escape as esc, host_of,
    incognito_palette, mix_white, onetab_group_label, parse_hex_color, theme_palette,
};
use std::cell::RefCell;

thread_local! {
    /// Current theme primary color "#rrggbb", set by the host before
    /// rendering any internal page (v1.1.0 换肤, CSS variables).
    static THEME: RefCell<String> = RefCell::new("#2f7de1".to_string());
}

pub fn set_theme(color: &str) {
    if parse_hex_color(color).is_some() {
        THEME.with(|t| *t.borrow_mut() = color.to_string());
    }
}

thread_local! {
    /// Incognito window: internal pages render whole-page dark
    /// (theme-tinted), matching the dark chrome (v1.3.1 bug 11).
    static PRIVATE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub fn set_private(private: bool) {
    PRIVATE.with(|c| c.set(private));
}

/// Dark override CSS for incognito internal pages: page background,
/// cards, search, shortcut tiles, chips and inputs all dark
/// theme-tinted, text light. Empty in normal windows.
fn private_css() -> String {
    if !PRIVATE.with(|c| c.get()) {
        return String::new();
    }
    let cur = THEME.with(|t| t.borrow().clone());
    let primary = parse_hex_color(&cur).unwrap_or((0x2f, 0x7d, 0xe1));
    let (bg, strip, hover, press, accent) = incognito_palette(primary);
    let card = darken(primary, 0.72);
    let border = darken(primary, 0.45);
    format!(
        "body{{background:{bg};color:#edf1f7}}         .card,.site,.chip,.search,.nav{{background:{card};border-color:{border};color:#edf1f7}}         .site b,.site.add b{{color:#edf1f7}}         .search input{{color:#edf1f7}}.search select{{color:{accent};background:{card}}}         input,select,textarea{{background:{strip};border-color:{border};color:#edf1f7}}         button{{background:{hover};border-color:{border};color:#edf1f7}}         button:hover{{background:{press}}}         .mut{{color:{muted}}}.row,details.bm-group{{border-color:{border}}}         .hist-day{{color:#edf1f7}}.msg{{background:{hover};border-color:{border};color:#edf1f7}}         .sc-item{{background:{card};border-color:{border}}}         .sc-matches{{background:{strip};border-color:{border}}}         .sc-search{{background:{strip}}}",
        bg = hex_color(bg), card = hex_color(card), border = hex_color(border),
        strip = hex_color(strip), hover = hex_color(hover), press = hex_color(press),
        accent = hex_color(accent), muted = hex_color(mix_white(primary, 0.55)),
    )
}

fn theme_css_vars() -> String {
    let cur = THEME.with(|t| t.borrow().clone());
    let primary = parse_hex_color(&cur).unwrap_or((0x2f, 0x7d, 0xe1));
    let (primary, accent, hover, press, strip) = theme_palette(primary);
    format!(
        ":root{{--color-primary:{};--color-accent:{};--color-hover:{};--color-press:{};--color-strip:{}}}",
        hex_color(primary), hex_color(accent), hex_color(hover), hex_color(press), hex_color(strip)
    )
}

const CSS: &str = "\
*{box-sizing:border-box}body{font-family:'Microsoft YaHei',sans-serif;margin:0;color:#222;background:#f5f7fa}\
a{color:var(--color-primary);text-decoration:none;cursor:pointer}button{cursor:pointer;border:1px solid #c9d4e0;background:#fff;border-radius:10px;padding:5px 12px;font-size:13px}\
button:hover{background:var(--color-hover)}button.primary{background:var(--color-primary);color:#fff;border-color:var(--color-primary)}\
input,select,textarea{border:1px solid #c9d4e0;border-radius:7px;padding:6px 9px;font-size:13px;font-family:inherit}\
textarea{width:100%}h2{font-size:17px;margin:4px 0 12px}.wrap{max-width:860px;margin:0 auto;padding:18px 16px 40px}\
.nav{display:flex;gap:14px;flex-wrap:wrap;padding:10px 16px;background:#fff;border-bottom:1px solid #dde5ee;font-size:13px}\
.card{background:#fff;border:1px solid #dde5ee;border-radius:18px;box-shadow:0 2px 10px rgba(30,50,90,.05);padding:14px;margin:12px 0}\
.row{display:flex;justify-content:space-between;align-items:center;gap:10px;padding:8px 2px;border-bottom:1px solid #eef2f7}\
.row:last-child{border-bottom:none}.mut{color:#7a8794;font-size:12px}.msg{background:#e8f4e8;border:1px solid #b7dcb7;border-radius:8px;padding:9px 12px;margin:10px 0;font-size:13px}\
.err{background:#fdecec;border-color:#f3b8b8}.bar{height:8px;background:#e6edf5;border-radius:99px;overflow:hidden;min-width:140px}\
.bar i{display:block;height:100%;background:var(--color-primary)}.logo{width:62px;height:62px;margin:26px auto 8px}.logo svg{display:block}\
.search{display:flex;align-items:center;max-width:560px;margin:18px auto;background:#fff;border:1px solid #d7dfe9;border-radius:99px;padding:4px 8px 4px 20px;box-shadow:0 2px 10px rgba(20,40,80,.06)}.search input{flex:1;border:none;outline:none;background:transparent;padding:9px 4px;font-size:15px;min-width:0}.search select{border:none;outline:none;background:transparent;color:#5b6a7a;font-size:13px;cursor:pointer;padding:6px 2px}\
.grid{display:grid;grid-template-columns:repeat(4,1fr);gap:12px;max-width:560px;margin:18px auto}\
.site{background:#fff;border:1px solid #dde5ee;border-radius:22px;box-shadow:0 2px 10px rgba(30,50,90,.05);padding:14px 4px;text-align:center;cursor:pointer;position:relative;font-size:13px}\
.site b{display:block;font-size:19px;color:#1c2330;font-weight:700;margin-bottom:4px}.site.add{color:#5b6a7a}.site.add b{color:#5b6a7a;font-weight:400}.site .del{position:absolute;top:3px;right:3px;width:26px;height:26px;padding:0;border:none;border-radius:50%;background:transparent;color:#98a6b5;font-size:17px;line-height:1;z-index:2}.site .del:hover{background:#fdecec;color:#c0392b}\
.chips{display:flex;gap:8px;justify-content:center;flex-wrap:wrap;font-size:12px}.chip{background:#fff;border:1px solid #dde5ee;border-radius:99px;padding:4px 12px}\
label{font-size:13px;display:block;margin:8px 0 3px}.flex{display:flex;gap:8px;flex-wrap:wrap;align-items:center}.dot{width:34px;height:34px;border-radius:50%;padding:0;border:2px solid #fff;box-shadow:0 1px 5px rgba(0,0,0,.18)}.dot.sel{outline:3px solid var(--color-primary);outline-offset:2px}\
mark{background:#ffe58a;padding:0 1px;border-radius:2px}details.bm-group{border-bottom:1px solid #eef2f7;padding:4px 0}details.bm-group:last-child{border-bottom:none}\
details.bm-group>summary{cursor:pointer;padding:8px 2px;font-size:14px;list-style-position:outside}details.bm-group>summary:hover{color:var(--color-primary)}\
.hist-day{font-weight:700;font-size:14px;margin:16px 0 2px;color:#3d4a59}.hist-group:first-child .hist-day{margin-top:2px}\
.sc-top{display:flex;gap:8px;align-items:center;flex-wrap:nowrap;margin-top:12px}\
.sc-search{flex:1;min-width:0;border-radius:99px;padding:7px 14px;outline:none;background:#fff}.sc-search:focus{border-color:var(--color-primary);box-shadow:0 0 0 3px var(--color-hover)}\
.sc-count{flex:none;white-space:nowrap}.sc-check-all{flex:none;border-radius:99px;padding:6px 13px;white-space:nowrap}\
.sc-grid{display:grid;grid-template-columns:1fr 1fr;gap:8px;align-items:start;margin-top:10px}\
.sc-item{background:#fff;border:1px solid #dde5ee;border-radius:14px;box-shadow:0 2px 10px rgba(30,50,90,.05);min-width:0;overflow:hidden}\
.sc-item.open{border-color:var(--color-primary);box-shadow:0 0 0 3px var(--color-hover)}\
.sc-item.off .sc-name{color:#7a8794}\
.sc-row{display:flex;align-items:center;gap:7px;min-width:0;padding:6px 8px 6px 12px;cursor:pointer;outline:none}\
.sc-row:hover,.sc-row:focus{background:var(--color-hover)}\
.sc-dot{flex:none;width:9px;height:9px;border-radius:50%;background:#c2ccd6}\
.sc-dot.on{background:var(--color-primary);box-shadow:0 0 0 3px var(--color-hover)}\
.sc-name{flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-size:13px}\
.sc-ver{flex:none;white-space:nowrap}\
.sc-acts{flex:none;display:flex;gap:2px;align-items:center}\
.sc-icon{flex:none;width:26px;height:26px;padding:0;border:none;border-radius:8px;background:transparent;color:#5b6a7a;font-size:14px;line-height:1}\
.sc-icon:hover{background:#fff;color:var(--color-primary)}\
.sc-icon.del:hover{background:#fdecec;color:#c0392b}\
.sc-chev{flex:none;color:#98a6b5;font-size:11px;transition:transform .15s}\
.sc-item.open .sc-chev{transform:rotate(180deg)}\
.sc-edit{border-top:1px solid #eef2f7;padding:4px 12px 12px}\
.sc-edit label{margin:7px 0 3px}.sc-edit textarea{font-family:Consolas,'Microsoft YaHei',monospace;font-size:12px;border-radius:10px}\
.sc-edit input{border-radius:10px}.sc-save{border-radius:99px;padding:5px 14px}\
.sc-edit details{margin-top:9px}.sc-edit summary{cursor:pointer;color:var(--color-primary);font-size:13px;padding:3px 0}\
.sc-edit summary:hover{text-decoration:underline}\
.sc-matches{margin:6px 0 2px;padding:8px 12px;background:#f5f7fa;border:1px solid #eef2f7;border-radius:12px;word-break:break-all}\
.sc-empty{grid-column:1/-1;margin:0;padding:10px 14px}.sc-install{margin:10px 0 0}\
@media (max-width:720px){.sc-grid{grid-template-columns:1fr}}";

// data-confirm is NOT handled with JS confirm() (system dialog):
// it rides along as o.confirm and the host asks with the unified
// rounded theme dialog before running the action (item 10).
const JS: &str = "\
function post(a,o){o=o||{};o.action=a;window.chrome.webview.postMessage(JSON.stringify(o));}\
document.addEventListener('click',function(e){var el=e.target.closest('[data-act]');if(!el)return;\
var o={};document.querySelectorAll('[data-field]').forEach(function(i){o[i.dataset.field]=i.value;});\
for(var k in el.dataset){if(k!=='act')o[k]=el.dataset[k];}\
if(el.dataset.act==='shortcut_del'){e.preventDefault();e.stopPropagation();var card=el.closest('.site');if(card)card.remove();}\
if(o.idx!==undefined&&el.dataset.act.indexOf('script')===0){['name','code','matches','url'].forEach(function(f){var x=document.getElementById(f+o.idx);if(x)o[f]=x.value;});}\
post(el.dataset.act,o);});";

fn shell(title: &str, body: &str, msg: &str, is_err: bool) -> String {
    let msg_html = if msg.is_empty() {
        String::new()
    } else {
        format!("<div class=\"msg{}\">{}</div>", if is_err { " err" } else { "" }, esc(msg))
    };
    format!(
        // v1.3.0: no text nav bar on internal pages any more; the
        // native bookmark bar sits above every page and all panel
        // entries live in the main menu (nothing was removed).
        "<!DOCTYPE html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\"><title>{}</title><style>{vars}{CSS}{private}</style></head><body>\
         <div class=\"wrap\">{msg_html}{body}</div><script>{JS}</script></body></html>",
        esc(title), vars = theme_css_vars(), private = private_css()
    )
}

fn engine_options(current: &str) -> String {
    [("baidu", "百度"), ("google", "Google"), ("bing", "Bing"), ("duckduckgo", "DuckDuckGo")]
        .iter()
        .map(|(v, n)| format!("<option value=\"{v}\"{}>{n}</option>", if *v == current { " selected" } else { "" }))
        .collect()
}

pub fn home(store: &Store, private: bool, msg: &str) -> String {
    let sites: String = store
        .shortcuts
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let first = s.name.chars().next().unwrap_or('站');
            format!(
                "<div class=\"site\" data-act=\"open_url\" data-url=\"{}\"><button type=\"button\" class=\"del\" data-act=\"shortcut_del\" data-idx=\"{i}\" data-url=\"{}\" data-name=\"{}\" title=\"删除\" aria-label=\"删除\">×</button><b>{}</b>{}</div>",
                esc(&s.url), esc(&s.url), esc(&s.name), esc(&first.to_string()), esc(&s.name)
            )
        })
        .collect();
    let body = format!(
        "<div class=\"logo\"><svg viewBox=\"0 0 108 108\" width=\"62\" height=\"62\" style=\"vertical-align:0\"><rect width=\"108\" height=\"108\" rx=\"26\" fill=\"#181A1F\"/><path d=\"M31 28 84 43 41 81Z\" fill=\"none\" stroke=\"#E7E9ED\" stroke-width=\"6.5\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/><path d=\"m31 28 31.5 34\" fill=\"none\" stroke=\"#7D8590\" stroke-width=\"5.5\" stroke-linecap=\"round\"/></svg></div><div style=\"text-align:center;font-weight:700;font-size:19px\">Median Browser{}</div>\
         <div style=\"text-align:center\" class=\"mut\">{}</div>\
         <div class=\"search\"><input id=\"q\" data-field=\"q\" placeholder=\"搜索或输入网址\" autofocus>\
         <select data-field=\"engine\">{}</select></div>\
         <div class=\"grid\">{sites}<div class=\"site add\" id=\"add-card\"><b>＋</b>添加</div></div>\
         <div class=\"chips\"><span class=\"chip\">广告过滤 {}</span><span class=\"chip\">脚本 {} 个</span>\
         <span class=\"chip\">下载 {} 条</span><span class=\"chip\">{}</span></div>\
         <div class=\"card\"><b>添加常用网站</b><div class=\"flex\" style=\"margin-top:8px\">\
         <input data-field=\"sc_name\" placeholder=\"名称\" style=\"width:130px\">\
         <input data-field=\"sc_url\" placeholder=\"网址，如 example.com\" style=\"flex:1;min-width:180px\">\
         <button data-act=\"shortcut_add\">添加</button></div></div>\
         <script>document.getElementById('q').addEventListener('keydown',function(e){{if(e.key==='Enter')\
         post('home_search',{{q:this.value,engine:document.querySelector('[data-field=engine]').value}});}});\
         document.getElementById('add-card').addEventListener('click',function(){{var i=document.querySelector('[data-field=sc_name]');i.scrollIntoView({{behavior:'smooth',block:'center'}});i.focus();}});</script>",
        if private { "（无痕窗口）" } else { "" },
        if private {
            "无痕模式：不保存历史与 Cookie，关闭窗口即清除"
        } else {
            "无限进步 · 无限优化 · 无限极速"
        },
        engine_options(&store.settings.engine),
        if store.settings.adblock { "开" } else { "关" },
        store.scripts.iter().filter(|s| s.enabled).count(),
        store.downloads.len(),
        if store.webdav.last_sync > 0 { "坚果云已同步" } else { "坚果云未同步" },
    );
    shell("主页", &body, msg, false)
}

pub fn bookmarks(store: &Store, msg: &str) -> String {
    // Group by folder in first-appearance order; empty folder = 未分组.
    // First group expanded, the rest collapsed (details/summary).
    let body: String = if store.bookmarks.is_empty() {
        "<div class=\"mut\">还没有书签。浏览网页时点工具栏收藏星收藏，或点上面「导入书签」。</div>".into()
    } else {
        let mut groups: Vec<(String, Vec<&crate::data::Bookmark>)> = Vec::new();
        for b in &store.bookmarks {
            let name = if b.folder.trim().is_empty() {
                "未分组".to_string()
            } else {
                b.folder.clone()
            };
            match groups.iter_mut().find(|(n, _)| *n == name) {
                Some((_, items)) => items.push(b),
                None => groups.push((name, vec![b])),
            }
        }
        groups
            .iter()
            .enumerate()
            .map(|(gi, (name, items))| {
                let rows: String = items
                    .iter()
                    .map(|b| {
                        format!(
                            "<div class=\"row\"><span><a data-act=\"open_url\" data-url=\"{u}\">{t}</a>\
                             <div class=\"mut\">{u}</div></span>\
                             <span class=\"flex\"><button data-act=\"open_url_new\" data-url=\"{u}\">新标签打开</button>\
                             <button data-act=\"bookmark_del\" data-url=\"{u}\" data-confirm=\"删除这个书签？\">删除</button></span></div>",
                            u = esc(&b.url),
                            t = esc(&b.title)
                        )
                    })
                    .collect();
                format!(
                    "<details class=\"bm-group\"{}><summary><b>{}</b> <span class=\"mut\">{} 个</span></summary>{rows}</details>",
                    if gi == 0 { " open" } else { "" },
                    esc(name),
                    items.len()
                )
            })
            .collect()
    };
    let undo = if store.bookmark_group_undo.is_empty() {
        String::new()
    } else {
        "<button data-act=\"bookmark-group-undo\">撤销分组</button>".into()
    };
    shell("书签", &format!(
        "<h2>书签（{}）</h2><div class=\"flex\" style=\"margin-bottom:10px\">\
         <button data-act=\"bookmark_import\">导入书签</button>\
         <select data-field=\"bookmark_export_format\"><option value=\"html\">HTML</option><option value=\"json\">JSON</option></select>\
         <button data-act=\"bookmark_export\">导出书签</button>\
         <button class=\"primary\" data-act=\"bookmark-smart-group\">一键智能分组</button>{undo}</div>\
         <div class=\"flex\" style=\"margin-bottom:10px\">\
         <input name=\"group_name\" data-field=\"group_name\" placeholder=\"自定义分组名，如：工作\" style=\"width:200px\">\
         <button data-act=\"bookmark-custom-group\">自定义分组</button>\
         <span class=\"mut\">智能分组按 AI / 代码 / 购物 / 学习自动归类，点组名可展开/收缩。</span></div>\
         <div class=\"card\">{body}</div>", store.bookmarks.len()), msg, false)
}

/// Live history filter/sort script: typing filters title+URL
/// (case-insensitive), highlights hits with <mark> (HTML-escaped first),
/// shows 找到 N 条, clearing the box restores everything. The sort
/// select flips day-group and row order in place.
const HISTORY_JS: &str = r#"<script>(function(){
var q=document.getElementById('hist-q');if(!q)return;
var list=document.getElementById('hist-list'),cnt=document.getElementById('hist-count');
var rows=[].slice.call(list.querySelectorAll('.hist-row'));
rows.forEach(function(r){r.querySelectorAll('.hist-title,.hist-url').forEach(function(el){el.dataset.orig=el.textContent;});});
function escH(s){return s.replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/>/g,'&gt;').replace(/"/g,'&quot;');}
function hi(text,query){if(!query)return escH(text);var low=text.toLowerCase(),out='',i=0,j;
while((j=low.indexOf(query,i))>=0){out+=escH(text.slice(i,j))+'<mark>'+escH(text.slice(j,j+query.length))+'</mark>';i=j+query.length;}
return out+escH(text.slice(i));}
q.addEventListener('input',function(){
var query=q.value.trim().toLowerCase(),n=0;
rows.forEach(function(r){
var t=r.querySelector('.hist-title'),u=r.querySelector('.hist-url');
var hit=!query||t.dataset.orig.toLowerCase().indexOf(query)>=0||u.dataset.orig.toLowerCase().indexOf(query)>=0;
r.style.display=hit?'':'none';
t.innerHTML=hi(t.dataset.orig,query);u.innerHTML=hi(u.dataset.orig,query);
if(hit)n++;});
list.querySelectorAll('.hist-group').forEach(function(g){
var any=[].some.call(g.querySelectorAll('.hist-row'),function(r){return r.style.display!=='none';});
g.style.display=any?'':'none';});
cnt.textContent=query?('找到 '+n+' 条'):'';});
var sort=document.getElementById('hist-sort'),dir='desc';
sort.addEventListener('change',function(){
if(sort.value===dir)return;dir=sort.value;
[].slice.call(list.querySelectorAll('.hist-group')).reverse().forEach(function(g){
[].slice.call(g.querySelectorAll('.hist-row')).reverse().forEach(function(r){g.appendChild(r);});
list.appendChild(g);});});
})();</script>"#;

pub fn history(store: &Store, msg: &str) -> String {
    let tz = crate::net::local_tz_offset_minutes();
    let now = now_secs();
    // Newest first (old time=0 records sink to 更早）, at most 300 shown.
    let mut items: Vec<&crate::data::HistoryItem> = store.history.iter().collect();
    items.sort_by(|a, b| b.time.cmp(&a.time));
    items.truncate(300);
    let body: String = if items.is_empty() {
        "<div class=\"mut\">暂无历史记录。</div>".into()
    } else {
        let mut out = String::new();
        let mut cur_label = String::new();
        for h in items {
            let label = history_day_label(h.time, now, tz);
            if label != cur_label {
                if !cur_label.is_empty() {
                    out.push_str("</div>");
                }
                out.push_str(&format!(
                    "<div class=\"hist-group\"><div class=\"hist-day\">{}</div>",
                    esc(&label)
                ));
                cur_label = label;
            }
            let time = history_time_label(h.time, tz);
            let meta = match (time.is_empty(), h.count > 1) {
                (false, true) => format!("{time} · {} 次", h.count),
                (false, false) => time,
                (true, true) => format!("{} 次", h.count),
                (true, false) => String::new(),
            };
            out.push_str(&format!(
                "<div class=\"row hist-row\"><span style=\"flex:1;min-width:200px\">\
                 <a class=\"hist-title\" data-act=\"open_url\" data-url=\"{u}\">{t}</a> \
                 <span class=\"mut\">{meta}</span><div class=\"mut hist-url\">{u}</div></span>\
                 <button data-act=\"history_del\" data-url=\"{u}\">删除</button></div>",
                u = esc(&h.url),
                t = esc(if h.title.is_empty() { &h.url } else { &h.title }),
                meta = esc(&meta)
            ));
        }
        if !cur_label.is_empty() {
            out.push_str("</div>");
        }
        out
    };
    shell("历史", &format!(
        "<h2>历史记录</h2><div class=\"flex\" style=\"margin-bottom:10px\">\
         <button data-act=\"history_clear\" data-confirm=\"清空全部历史记录？\">清空历史</button>\
         <select id=\"hist-sort\" title=\"按时间排序\">\
         <option value=\"desc\" selected>按时间：新到旧</option>\
         <option value=\"asc\">按时间：旧到新</option></select>\
         <input id=\"hist-q\" placeholder=\"搜索历史…\" style=\"flex:1;min-width:180px\">\
         <span id=\"hist-count\" class=\"mut\"></span></div>\
         <div class=\"card\" id=\"hist-list\">{body}</div>{HISTORY_JS}"), msg, false)
}

/// One saved offline page shown in the download center (item 11):
/// files in the download folder plus legacy AppData offline files.
pub struct OfflineFile {
    pub name: String,
    pub path: String,
    pub size: i64,
    pub modified: u64,
    pub legacy: bool,
}

pub fn downloads(store: &Store, offline: &[OfflineFile], offline_dir: &str,
                 tz_offset: i32, msg: &str) -> String {
    let any_active = store.downloads.iter().any(|d| d.state == "进行中");
    let rows: String = if store.downloads.is_empty() {
        "<div class=\"mut\">暂无下载记录。网页里点下载链接会自动进入这里。</div>".into()
    } else {
        store.downloads.iter().rev().map(|d| {
            let pct = if d.total > 0 { (d.received * 100 / d.total).clamp(0, 100) } else { 0 };
            let name = d.path.rsplit(['\\', '/']).next().unwrap_or(&d.path);
            let speed = if d.speed > 0 {
                format!(" · {}/s", fmt_bytes(d.speed))
            } else {
                String::new()
            };
            let multi = if d.multithread { " · 多线程加速" } else { "" };
            format!(
                "<div class=\"row\"><span style=\"flex:1;min-width:200px\"><b>{}</b> <span class=\"mut\">{}</span>\
                 <div class=\"bar\"><i style=\"width:{pct}%\"></i></div>\
                 <div class=\"mut\">{} / {} · {pct}%{speed}{multi}</div><div class=\"mut\">{}</div></span>\
                 <span class=\"flex\">\
                 <button data-act=\"dl_pause\" data-id=\"{id}\">暂停</button>\
                 <button data-act=\"dl_resume\" data-id=\"{id}\">继续</button>\
                 <button data-act=\"dl_cancel\" data-id=\"{id}\">取消</button>\
                 <button data-act=\"dl_open\" data-id=\"{id}\">打开</button>\
                 <button data-act=\"dl_folder\" data-id=\"{id}\">文件夹</button>\
                 <button data-act=\"dl_remove\" data-id=\"{id}\">移除记录</button></span></div>",
                esc(name), esc(&d.state),
                fmt_bytes(d.received), if d.total > 0 { fmt_bytes(d.total) } else { "未知大小".into() },
                esc(&d.path), id = d.id)
        }).collect()
    };
    let refresh = if any_active {
        "<script>setTimeout(function(){post('refresh_panel',{});},1500);</script>"
    } else { "" };
    // Offline pages (item 11): saved into the download folder;
    // legacy AppData offline files are listed too, never deleted.
    let offline_rows: String = if offline.is_empty() {
        "<div class=\"mut\">暂无离线页面。网页里点主菜单「离线保存」，页面会存到下载目录并出现在这里。</div>".into()
    } else {
        offline.iter().map(|f| format!(
            "<div class=\"row\"><span style=\"flex:1;min-width:200px\"><b>{}</b> \
             <span class=\"mut\">{} · {} · {}</span><div class=\"mut\">{}</div></span>\
             <span class=\"flex\">\
             <button data-act=\"offline_open\" data-path=\"{path}\">打开</button>\
             <button data-act=\"offline_folder\" data-path=\"{path}\">文件夹</button></span></div>",
            esc(&f.name),
            if f.legacy { "旧离线目录" } else { "下载目录" },
            fmt_bytes(f.size),
            if f.modified > 0 {
                onetab_group_label(f.modified, now_secs(), tz_offset)
            } else { String::new() },
            esc(&f.path), path = esc(&f.path))).collect()
    };
    shell("下载中心", &format!(
        "<h2>下载中心</h2><div class=\"card\">{rows}</div>\
         <div class=\"card\"><b>离线页面（{}）</b>\
         <div class=\"mut\" style=\"margin-top:4px\">离线保存存到下载目录：{}（跟随下载目录设置，默认 D:\\Downloads，无 D 盘回退系统下载目录）。旧版存在 AppData offline 里的离线页也会列在这里，不会删除。</div>\
         {offline_rows}</div>{refresh}",
        offline.len(), esc(offline_dir)), msg, false)
}

pub fn fmt_bytes(n: i64) -> String {
    if n < 1024 {
        format!("{n} B")
    } else if n < 1024 * 1024 {
        format!("{:.1} KB", n as f64 / 1024.0)
    } else if n < 1024 * 1024 * 1024 {
        format!("{:.1} MB", n as f64 / 1048576.0)
    } else {
        format!("{:.2} GB", n as f64 / 1073741824.0)
    }
}

pub fn adblock(store: &Store, current_host: &str, builtin_count: usize, total_count: usize, msg: &str, is_err: bool) -> String {
    let site_off = store.adblock_off_sites.iter().any(|h| h == current_host);
    let subs: String = store.subscriptions.iter().enumerate().map(|(i, s)| format!(
        "<div class=\"row\"><span><b>{}</b> <span class=\"mut\">{}</span><div class=\"mut\">规则 {} 条{}</div></span>\
         <span class=\"flex\"><button data-act=\"sub_toggle\" data-idx=\"{i}\">{}</button>\
         <button data-act=\"sub_update\" data-idx=\"{i}\">更新</button>\
         <button data-act=\"sub_del\" data-idx=\"{i}\" data-confirm=\"删除这个订阅？\">删除</button></span></div>",
        esc(&s.name), esc(&s.url), s.rule_count,
        if s.updated > 0 { " · 已下载" } else { " · 未下载" },
        if s.enabled { "已启用（点停用）" } else { "已停用（点启用）" })).collect();
    shell("广告过滤", &format!(
        "<h2>广告过滤</h2><div class=\"card\">\
         <div class=\"row\"><span>总开关 <span class=\"mut\">内置规则 {builtin_count} 条，当前生效共 {total_count} 条</span></span>\
         <button data-act=\"adblock_toggle\">{}</button></div>\
         <div class=\"row\"><span>当前网站 <b>{}</b> <span class=\"mut\">{}</span></span>\
         <button data-act=\"adblock_site_toggle\">在此站{}</button></div>\
         <div class=\"mut\">支持 ABP 的 ||域名^、hosts、##元素隐藏规则；@@ 例外规则暂不处理。订阅更新后对新打开的页面生效。</div></div>\
         <div class=\"card\"><b>规则订阅</b>{subs}\
         <div class=\"flex\" style=\"margin-top:10px\"><input data-field=\"sub_name\" placeholder=\"订阅名称\" style=\"width:150px\">\
         <input data-field=\"sub_url\" placeholder=\"规则文件网址 https://...\" style=\"flex:1;min-width:220px\">\
         <button data-act=\"sub_add\">添加并更新</button></div></div>\
         <div class=\"card\"><b>自定义规则</b><div class=\"mut\">一行一条，如 ||ads.example.com^ 或 example.com##.ad</div>\
         <textarea data-field=\"custom_rules\" rows=\"6\">{}</textarea>\
         <div style=\"margin-top:8px\"><button class=\"primary\" data-act=\"custom_rules_save\">保存规则</button></div></div>",
        if store.settings.adblock { "开（点关闭）" } else { "关（点开启）" },
        esc(if current_host.is_empty() { "（无）" } else { current_host }),
        if site_off { "已停用过滤" } else { "过滤中" },
        if site_off { "启用" } else { "停用" },
        esc(&store.custom_rules)), msg, is_err)
}

/// Userscripts page (v1.3.0 item 9, compact layout): two columns
/// of one-line script rows (one column on narrow windows). Each row
/// shows the enabled dot, the name (ellipsis-truncated, full name
/// on hover), the version, and small icon buttons with hover titles
/// for check-update / disable-or-enable / delete. Clicking a row
/// expands that script's edit area (name / match rules / code /
/// save, plus author/description/update-source/GM notes and the
/// collapsed match sites); clicking it again collapses it, keeping
/// unsaved edits in the DOM. Icon buttons never toggle the row.
/// The search box and "全部检查更新" share one line on top; search
/// filters rows live by name / match site. The install area stays
/// collapsed at the page bottom. Original actions are unchanged
/// (script_toggle / script_del / script_save / script_add /
/// script_install_url) plus script_check_update / script_check_all
/// for online update; GM values in the store are never touched by
/// this page.
const SCRIPTS_JS: &str = r#"<script>(function(){
var items=[].slice.call(document.querySelectorAll('.sc-item'));
var none=document.getElementById('script-none');
var cnt=document.getElementById('script-count');
var q=document.getElementById('script-q');
if(q)q.addEventListener('input',function(){
var query=q.value.trim().toLowerCase(),n=0;
items.forEach(function(c){
var hit=!query||c.dataset.search.indexOf(query)>=0;
c.style.display=hit?'':'none';
if(hit)n++;});
if(none)none.style.display=n?'none':'';
if(cnt)cnt.textContent=query?('找到 '+n+' 个脚本'):('共 '+items.length+' 个脚本');});
function toggleRow(row){
var item=row.parentNode,edit=item.querySelector('.sc-edit');
var open=item.classList.toggle('open');
edit.style.display=open?'':'none';
row.setAttribute('aria-expanded',open?'true':'false');}
document.querySelectorAll('.sc-row').forEach(function(row){
row.addEventListener('click',function(e){
if(e.target.closest('[data-act]'))return;
toggleRow(row);});
row.addEventListener('keydown',function(e){
if(e.target!==row)return;
if(e.key==='Enter'||e.key===' '){e.preventDefault();toggleRow(row);}});});
var head=document.getElementById('sc-install-head'),body=document.getElementById('sc-install-body'),
arrow=document.getElementById('sc-install-arrow');
if(head&&body)head.addEventListener('click',function(){
var open=body.style.display!=='none';
body.style.display=open?'none':'';
arrow.textContent=open?'展开 ▾':'收缩 ▴';});
})();</script>"#;

pub fn scripts(store: &Store, msg: &str, is_err: bool) -> String {
    let total = store.scripts.len();
    let rows: String = store.scripts.iter().enumerate().map(|(i, s)| {
        let meta = crate::logic::parse_userscript_meta(&s.code).ok();
        let author = meta.as_ref().map(|m| m.author.trim()).filter(|a| !a.is_empty())
            .unwrap_or("未标注");
        let desc = meta.as_ref().map(|m| m.description.trim()).filter(|d| !d.is_empty())
            .map(|d| format!("<div class=\"mut\" style=\"margin-top:4px\">{}</div>", esc(d)))
            .unwrap_or_default();
        let update_url = meta.as_ref()
            .map(|m| if !m.update_url.trim().is_empty() { m.update_url.trim() } else { m.download_url.trim() })
            .unwrap_or("");
        let update_note = if update_url.is_empty() {
            String::new()
        } else {
            format!("<div class=\"mut\" style=\"margin-top:4px\">在线更新源：{}</div>",
                    esc(&host_of(update_url)))
        };
        let gm_note = if s.values.trim().is_empty() || s.values.trim() == "{}" {
            String::new()
        } else {
            "<div class=\"mut\" style=\"margin-top:4px\">已保存 GM 数据（GM_getValue/GM_setValue），编辑保存和在线更新都不会清除。</div>".into()
        };
        let match_list: String = if s.matches.is_empty() {
            "<div class=\"mut\">未标注匹配规则</div>".to_string()
        } else {
            s.matches.iter().map(|m| format!("<div class=\"mut\">{}</div>", esc(m))).collect()
        };
        let search = format!("{} {} {} {}", s.name, s.version, author, s.matches.join(" "))
            .to_lowercase();
        format!(
            "<div class=\"sc-item{off}\" data-idx=\"{i}\" data-search=\"{search}\">\
             <div class=\"sc-row\" tabindex=\"0\" role=\"button\" aria-expanded=\"false\" title=\"点击展开/收缩编辑\">\
             <span class=\"sc-dot{on}\" title=\"{state}\"></span>\
             <b class=\"sc-name\" title=\"{name}\">{name}</b>\
             <span class=\"mut sc-ver\" title=\"版本\">{ver}</span>\
             <span class=\"sc-acts\">\
             <button type=\"button\" class=\"sc-icon\" data-act=\"script_check_update\" data-idx=\"{i}\" title=\"检查更新（按脚本头 @updateURL/@downloadURL 拉新版）\" aria-label=\"检查更新\">↻</button>\
             <button type=\"button\" class=\"sc-icon\" data-act=\"script_toggle\" data-idx=\"{i}\" title=\"{toggle}脚本\" aria-label=\"{toggle}脚本\">{toggle_icon}</button>\
             <button type=\"button\" class=\"sc-icon del\" data-act=\"script_del\" data-idx=\"{i}\" data-confirm=\"删除这个脚本？\" title=\"删除脚本\" aria-label=\"删除脚本\">✕</button></span>\
             <span class=\"sc-chev\">▾</span></div>\
             <div class=\"sc-edit\" style=\"display:none\">\
             <div class=\"mut\" style=\"margin-top:6px\">作者：{author} · {state}</div>{desc}{update_note}{gm_note}\
             <label>名称</label><input id=\"name{i}\" value=\"{name}\" style=\"width:100%\">\
             <label>匹配规则（一行一条）</label><textarea id=\"matches{i}\" rows=\"2\">{matches}</textarea>\
             <label>代码</label><textarea id=\"code{i}\" rows=\"9\">{code}</textarea>\
             <div style=\"margin-top:8px\"><button type=\"button\" class=\"primary sc-save\" data-act=\"script_save\" data-idx=\"{i}\">保存修改</button></div>\
             <details><summary>匹配站点（{nmatch} 个）— 点展开看匹配规则</summary>\
             <div class=\"sc-matches\">{match_list}</div></details></div></div>",
            off = if s.enabled { "" } else { " off" },
            search = esc(&search),
            name = esc(&s.name),
            ver = if s.version.is_empty() { "—".to_string() } else { format!("v{}", esc(&s.version)) },
            on = if s.enabled { " on" } else { "" },
            state = if s.enabled { "启用中" } else { "已停用" },
            author = esc(author),
            toggle = if s.enabled { "停用" } else { "启用" },
            toggle_icon = if s.enabled { "⏸" } else { "▶" },
            nmatch = s.matches.len(),
            matches = esc(&s.matches.join("\n")),
            code = esc(&s.code),
        )
    }).collect();
    let grid_body = if total == 0 {
        "<div class=\"card mut sc-empty\">还没有用户脚本。点页面底部「安装脚本」展开粘贴代码安装，或填脚本网址安装；网页里点 .user.js 安装链接也会自动弹出安装确认。</div>".to_string()
    } else {
        format!("{rows}<div id=\"script-none\" class=\"card mut sc-empty\" style=\"display:none\">没有找到匹配的脚本，换个关键词试试，清空搜索框恢复全部。</div>")
    };
    shell("用户脚本", &format!(
        "<h2>用户脚本（{total}）</h2><div class=\"mut\">支持常用 GM API（GM_getValue / GM_setValue / GM_deleteValue / GM_xmlhttpRequest / GM_registerMenuCommand / GM_addStyle / GM_log），按 @match 注入，新增或修改后新开标签页生效。网页里点 .user.js 安装链接会自动弹出安装确认。点任意一行展开编辑，再点收缩；行尾图标依次是检查更新、停用/启用、删除（悬停看说明）。检查更新按脚本头 @updateURL/@downloadURL 拉新版比对版本，确认后覆盖安装并保留启用状态与 GM 数据，没有更新地址的脚本不支持在线更新。只安装可信来源的脚本。</div>\
         <div class=\"sc-top\"><input id=\"script-q\" class=\"sc-search\" placeholder=\"搜索脚本（名字/匹配站点）…\">\
         <span id=\"script-count\" class=\"mut sc-count\">共 {total} 个脚本</span>\
         <button type=\"button\" class=\"sc-check-all\" data-act=\"script_check_all\" title=\"逐个检查全部脚本的在线更新并汇总\">全部检查更新</button></div>\
         <div class=\"sc-grid\">{grid_body}</div>\
         <div class=\"card sc-install\"><div class=\"row\" id=\"sc-install-head\" style=\"cursor:pointer;border:none\" title=\"点击展开/收缩\">\
         <span><b>安装脚本（粘贴代码 / 网址）</b> <span class=\"mut\">点开才展开</span></span>\
         <span id=\"sc-install-arrow\">展开 ▾</span></div>\
         <div id=\"sc-install-body\" style=\"display:none\">\
         <textarea data-field=\"new_code\" rows=\"8\" placeholder=\"// ==UserScript==&#10;// @name 我的脚本&#10;// @match *://*.example.com/*&#10;// ==/UserScript==\"></textarea>\
         <div style=\"margin-top:8px\"><button class=\"primary\" data-act=\"script_add\">安装</button></div>\
         <label>或从网址安装（.user.js 直链）</label><div class=\"flex\">\
         <input data-field=\"script_url\" placeholder=\"https://.../xxx.user.js\" style=\"flex:1;min-width:220px\">\
         <button data-act=\"script_install_url\">下载安装</button></div></div></div>{SCRIPTS_JS}"), msg, is_err)
}
pub fn passwords(entries: &[VaultEntry], vault_locked: bool, msg: &str, is_err: bool) -> String {
    let rows: String = if vault_locked {
        "<div class=\"mut\">密码库已加密但当前 Windows 用户无法解密（DPAPI 绑定本机账户）。可用加密备份导入恢复。</div>".into()
    } else if entries.is_empty() {
        "<div class=\"mut\">密码库为空。在下面手动添加，或在登录页用主菜单「保存当前页密码」。</div>".into()
    } else {
        entries.iter().enumerate().map(|(i, e)| format!(
            "<div class=\"row\"><span><b>{}</b> <span class=\"mut\">{}</span>\
             <div class=\"mut\">账号 {} · 密码 <span id=\"pw{i}\">••••••</span> {}</div></span>\
             <span class=\"flex\"><button onclick=\"var x=document.getElementById('pw{i}');x.textContent=x.textContent==='••••••'?this.dataset.p:'••••••';\" data-p=\"{}\">显示/隐藏</button>\
             <button data-act=\"pw_autofill\" data-idx=\"{i}\">填充到当前页</button>\
             <button data-act=\"pw_del\" data-idx=\"{i}\" data-confirm=\"删除这条密码？\">删除</button></span></div>",
            esc(&e.site), esc(&e.note), esc(&e.user), "", esc(&e.pass))).collect()
    };
    shell("本地密码库", &format!(
        "<h2>本地密码库</h2><div class=\"mut\">密码用 Windows DPAPI 加密保存在本机数据文件里，不上传。自动填充只填当前打开的网页表单。</div>\
         <div class=\"card\">{rows}</div>\
         <div class=\"card\"><b>添加密码</b>\
         <label>网站（域名或网址）</label><input data-field=\"pw_site\" style=\"width:100%\" placeholder=\"example.com\">\
         <label>账号</label><input data-field=\"pw_user\" style=\"width:100%\">\
         <label>密码</label><input data-field=\"pw_pass\" type=\"password\" style=\"width:100%\">\
         <label>备注</label><input data-field=\"pw_note\" style=\"width:100%\">\
         <div style=\"margin-top:10px\"><button class=\"primary\" data-act=\"pw_add\">保存</button></div></div>\
         <div class=\"card\"><b>加密备份</b><div class=\"mut\">导出文件用你设置的口令加密（ChaCha20 + 口令派生），口令丢失无法恢复。</div>\
         <label>备份口令</label><input data-field=\"backup_pass\" type=\"password\" style=\"width:100%\">\
         <div class=\"flex\" style=\"margin-top:10px\"><button data-act=\"pw_export\">导出加密备份</button>\
         <button data-act=\"pw_import\">导入加密备份（合并）</button></div></div>"), msg, is_err)
}

fn webdav_status_text(store: &Store) -> String {
    let wd = &store.webdav;
    if wd.server.trim().is_empty() || wd.user.trim().is_empty() {
        return "自动同步已开，填好服务器、账号和应用密码后生效。".into();
    }
    if wd.last_sync == 0 {
        return "尚未同步。".into();
    }
    let offset = crate::net::local_tz_offset_minutes();
    format!("上次同步：{}", onetab_group_label(wd.last_sync, now_secs(), offset))
}

/// Cloud backup versions as shown in settings: (file name, size bytes).
pub struct CloudBackups<'a> {
    pub expanded: bool,
    pub loaded: bool,
    pub busy: bool,
    pub items: &'a [(String, u64)],
}

fn cloud_size_text(size: u64) -> String {
    if size == 0 {
        String::new()
    } else if size < 1024 {
        format!("{size} B")
    } else if size < 1024 * 1024 {
        format!("{:.0} KB", size as f64 / 1024.0)
    } else {
        format!("{:.1} MB", size as f64 / 1048576.0)
    }
}

fn cloud_backup_section(store: &Store, cloud: &CloudBackups) -> String {
    let wd = &store.webdav;
    let configured = !wd.server.trim().is_empty() && !wd.user.trim().is_empty();
    let head_note = if !configured {
        "填好账号后可查看".to_string()
    } else if cloud.busy {
        "正在读取云端…".to_string()
    } else if cloud.loaded {
        match cloud.items.first() {
            Some((name, _)) => format!("共 {} 个版本 · 最新 {}", cloud.items.len(),
                crate::logic::cloud_backup_label(name)),
            None => "共 0 个版本".to_string(),
        }
    } else {
        "点展开查看云端版本".to_string()
    };
    let toggle = if cloud.expanded { "收缩 ▴" } else { "展开 ▾" };
    let mut out = format!(
        "<div class=\"row\" data-act=\"wd_backup_toggle\" style=\"cursor:pointer;margin-top:10px;border-top:1px solid #eef2f7\">\
         <span><b>云备份恢复</b> <span class=\"mut\">{}</span></span><span>{toggle}</span></div>",
        esc(&head_note));
    if cloud.expanded {
        if !configured {
            out.push_str("<div class=\"mut\" style=\"padding:8px 0\">先填好上面的服务器、账号和应用密码，再展开查看云备份。</div>");
        } else if cloud.busy {
            out.push_str("<div class=\"mut\" style=\"padding:8px 0\">正在读取云备份列表…</div>");
        } else if cloud.items.is_empty() {
            out.push_str("<div class=\"mut\" style=\"padding:8px 0\">云端还没有备份，点上面「上传云备份」留一份。</div>");
        } else {
            for (name, size) in cloud.items {
                let label = crate::logic::cloud_backup_label(name);
                out.push_str(&format!(
                    "<div class=\"row\"><span>{label}<br><span class=\"mut\">{} {}</span></span>\
                     <span class=\"flex\"><button class=\"primary\" data-act=\"wd_backup_restore\" data-name=\"{}\" \
                     data-confirm=\"恢复 {label} 这个版本？书签、历史、常用站、脚本、OneTab、设置合并恢复；当前数据会先自动上传一份云备份。\">恢复这个版本</button>\
                     <button data-act=\"wd_backup_delete\" data-name=\"{}\" \
                     data-confirm=\"删除云备份 {label}？删掉后不能恢复。\" style=\"color:#c0392b\">删除</button></span></div>",
                    esc(name), cloud_size_text(*size), esc(name), esc(name)));
            }
            out.push_str("<div class=\"mut\" style=\"padding:8px 0\">恢复前先自动留一份当前云备份，合并恢复不删除现有数据。云备份只在坚果云里管理。</div>");
        }
    }
    out
}

fn theme_card(store: &Store, is_default_browser: bool) -> String {
    let cur = store.settings.theme_color.to_lowercase();
    let presets: [(&str, &str); 8] = [
        ("#2f7de1", "蓝"), ("#22c55e", "绿"), ("#0d9488", "青"), ("#f97316", "橙"),
        ("#ef4444", "红"), ("#8b5cf6", "紫"), ("#ec4899", "粉"), ("#1c2330", "黑"),
    ];
    let dots: String = presets.iter().map(|(c, name)| format!(
        "<button type=\"button\" class=\"dot{sel}\" data-act=\"theme_set\" data-color=\"{c}\"          title=\"{name}\" aria-label=\"主题色{name}\" style=\"background:{c}\"></button>",
        sel = if cur == *c { " sel" } else { "" })).collect();
    // Default-browser switch sits right of the theme dots (v1.3.0).
    // Clicking opens the system default-apps settings for the user
    // to confirm; the switch itself only reflects registry state.
    let (sw_bg, sw_knob, sw_label) = if is_default_browser {
        ("var(--color-primary)", "right:3px", "已是默认浏览器")
    } else {
        ("#c9d4e0", "left:3px", "未设为默认，点开去设置")
    };
    format!(
        "<div class=\"card\"><b>主题色 Theme Color</b>\
         <div class=\"mut\">点哪个全软件主色跟着变（按钮、链接、选中、进度、工具栏和侧栏），强调色跟随，保存后重启保留。无痕窗口是深色版主题色，同样跟随这里的颜色。</div>\
         <div class=\"flex\" style=\"margin-top:12px;justify-content:space-between\">\
         <span class=\"flex\">{dots}</span>\
         <button type=\"button\" data-act=\"default_browser_open\" title=\"打开系统默认应用设置\" \
         style=\"display:flex;align-items:center;gap:9px;border:none;background:transparent;padding:2px 0;font-size:13px\">\
         <span>默认浏览器</span>\
         <span style=\"position:relative;display:inline-block;width:46px;height:26px;border-radius:99px;background:{sw_bg};flex:none\">\
         <span style=\"position:absolute;top:3px;{sw_knob};width:20px;height:20px;border-radius:50%;background:#fff;box-shadow:0 1px 4px rgba(0,0,0,.25)\"></span></span>\
         <span class=\"mut\">{sw_label}</span></button></div>\
         <div class=\"flex\" style=\"margin-top:12px\"><span class=\"mut\">自定义</span>\
         <input type=\"color\" data-field=\"theme_custom\" value=\"{cur}\" style=\"width:52px;height:34px;padding:2px\">\
         <button data-act=\"theme_custom_apply\">应用自定义色</button>\
         <button data-act=\"theme_set\" data-color=\"#2f7de1\">恢复默认蓝色</button></div></div>")
}

fn translate_card(store: &Store) -> String {
    let eng = &store.settings.translate_engine;
    let tgt = &store.settings.translate_target;
    let eng_opts: String = [("bing", "Bing 翻译（默认）"), ("edge", "Edge 翻译（备用）"),
                            ("google", "Google 翻译（需代理）")]
        .iter().map(|(v, n)| format!("<option value=\"{v}\"{}>{n}</option>",
            if eng == v { " selected" } else { "" })).collect();
    let tgt_opts: String = [("zh-Hans", "简体中文"), ("zh-Hant", "繁體中文"),
                            ("en", "English"), ("ja", "日本語"), ("ko", "한국어")]
        .iter().map(|(v, n)| format!("<option value=\"{v}\"{}>{n}</option>",
            if tgt == v { " selected" } else { "" })).collect();
    format!(
        "<div class=\"card\"><b>网页翻译</b>         <div class=\"mut\">右键「翻译此页 / 翻译选中文字」，或按 Alt+T 翻译整页；逐段翻译，原文可一键恢复。         国内实测 Bing、Edge 直连可用，Google 需开代理；当前引擎失败会自动切换备用，全部失败会明确提示。</div>         <label>翻译引擎</label><select data-field=\"translate_engine\">{eng_opts}</select>         <label>目标语言</label><select data-field=\"translate_target\">{tgt_opts}</select>         <label>快捷键</label><div>Alt+T 翻译整页</div>         <div class=\"mut\" style=\"margin-top:8px\">改完点上面「保存设置」生效。</div></div>")
}

fn perf_card(store: &Store, mem_text: &str) -> String {
    let st = &store.settings;
    let yn = |on: bool| if on { (" selected", "") } else { ("", " selected") };
    let (pre_y, pre_n) = yn(st.perf_preheat);
    let (lazy_y, lazy_n) = yn(st.perf_lazy_images);
    let (clr_y, clr_n) = yn(st.perf_clear_cache_on_exit);
    format!(
        "<div class=\"card\"><b>性能优化</b>         <label>启动预热（窗口先出，WebView2 内核随即后台加载）</label>         <select data-field=\"perf_preheat\"><option value=\"yes\"{pre_y}>开</option><option value=\"no\"{pre_n}>关</option></select>         <label>图片懒加载（滚到才加载，新开标签生效）</label>         <select data-field=\"perf_lazy_images\"><option value=\"yes\"{lazy_y}>开</option><option value=\"no\"{lazy_n}>关</option></select>         <label>退出清理缓存（只清网页缓存，不动书签/密码等数据）</label>         <select data-field=\"perf_clear_cache\"><option value=\"yes\"{clr_y}>开</option><option value=\"no\"{clr_n}>关</option></select>         <div class=\"row\" style=\"margin-top:8px\"><span>当前占用</span><b>{}</b></div>         <div class=\"flex\" style=\"margin-top:8px\"><button data-act=\"clear_cache_now\">立即清理缓存</button></div>         <div class=\"mut\" style=\"margin-top:8px\">改完点上面「保存设置」生效。后台标签挂起在上面「内存优化」里。</div></div>",
        esc(mem_text))
}

/// WebDAV card starts collapsed; clicking its title row toggles the
/// body (fields/buttons/cloud-backup) without posting to the host.
/// Hidden fields are still collected by the global [data-field] JS.
const WEBDAV_TOGGLE_JS: &str = r#"<script>(function(){
var head=document.getElementById('wd-head'),body=document.getElementById('wd-body'),
arrow=document.getElementById('wd-arrow');
if(!head||!body)return;
head.addEventListener('click',function(){
var open=body.style.display!=='none';
body.style.display=open?'none':'';
arrow.textContent=open?'展开 ▾':'收缩 ▴';});
})();</script>"#;

pub fn settings(store: &Store, data_path: &str, mem_text: &str, cloud: &CloudBackups,
                msg: &str, is_err: bool) -> String {
    let wd = &store.webdav;
    let st = &store.settings;
    let wd_summary = {
        let auto = if wd.auto_sync { "自动同步开" } else { "自动同步关" };
        let tail = if wd.server.trim().is_empty() || wd.user.trim().is_empty() {
            "未填账号".to_string()
        } else if wd.last_sync > 0 {
            format!(
                "上次同步 {}",
                onetab_group_label(wd.last_sync, now_secs(), crate::net::local_tz_offset_minutes())
            )
        } else {
            "尚未同步".to_string()
        };
        format!("{auto} · {tail}")
    };
    let minutes_options: String = [1u32, 5, 15, 30]
        .iter()
        .map(|m| {
            format!(
                "<option value=\"{m}\"{}>{m} 分钟</option>",
                if *m == st.suspend_minutes { " selected" } else { "" }
            )
        })
        .collect();
    let memory_card = format!(
        "<div class=\"card\"><b>内存优化</b>\
         <div class=\"mut\">后台标签长时间不用会自动挂起释放内存，切回时自动恢复；当前标签、分屏两侧、正在播放声音或有进行中下载的标签不会挂起。挂起的标签在左侧边栏变淡并带月亮标记。</div>\
         <label>后台标签挂起</label><select data-field=\"suspend_enabled\">\
         <option value=\"yes\"{}>开</option><option value=\"no\"{}>关</option></select>\
         <label>挂起时间（后台标签多久不用后挂起）</label><select data-field=\"suspend_minutes\">{minutes_options}</select>\
         <label>限制渲染进程数量（最多 4 个，省内存；重启浏览器后生效）</label><select data-field=\"limit_renderer\">\
         <option value=\"yes\"{}>开</option><option value=\"no\"{}>关</option></select>\
         <div class=\"row\" style=\"margin-top:8px\"><span>当前占用</span><b>{}</b></div>\
         <div class=\"mut\">改完点上面「保存设置」生效（限制渲染进程需重启）。也可以点工具栏蓝色漏斗把全部网页标签收进 OneTab 立即释放内存。</div></div>",
        if st.suspend_enabled { " selected" } else { "" },
        if st.suspend_enabled { "" } else { " selected" },
        if st.limit_renderer { " selected" } else { "" },
        if st.limit_renderer { "" } else { " selected" },
        esc(mem_text),
    );
    shell("设置同步", &format!(
        "<h2>设置</h2><div class=\"card\">\
         <label>默认搜索引擎</label><select data-field=\"engine\">{}</select>\
         <label>下载保存文件夹</label><input name=\"download_dir\" data-field=\"download_dir\" value=\"{}\" placeholder=\"D:\\Downloads\" style=\"width:100%\">\
         <div class=\"mut\">留空时默认 D:\\Downloads，无 D 盘回退系统下载目录。离线保存也存到这个目录，下载中心「离线页面」可列出打开。</div>\
         <label>每次下载询问保存位置</label><select name=\"download_ask\" data-field=\"download_ask\">\
         <option value=\"1\"{dl_ask_on}>开</option><option value=\"0\"{dl_ask_off}>关</option></select>\
         <label>多线程加速下载（大文件分段并行，服务器不支持时自动单线程）</label><select name=\"download_multithread\" data-field=\"download_multithread\">\
         <option value=\"1\"{dl_mt_on}>开</option><option value=\"0\"{dl_mt_off}>关</option></select>\
         <label>启动时打开（home=主页，或填网址）</label><input data-field=\"homepage\" value=\"{}\" style=\"width:100%\">\
         <label>恢复上次标签</label><select data-field=\"restore_tabs\"><option value=\"no\"{}>否</option><option value=\"yes\"{}>是</option></select>\
         <div style=\"margin-top:12px\"><button class=\"primary\" data-act=\"settings_save\">保存设置</button></div>\
         <div class=\"mut\" style=\"margin-top:8px\">数据文件夹（系统目录，exe 旁边不产生文件）：{}</div></div>{translate_card}{memory_card}{perf_card}\
         <div class=\"card\"><div class=\"row\" id=\"wd-head\" style=\"cursor:pointer;border:none\" title=\"点击展开/收缩\">\
         <span><b>坚果云 WebDAV 同步</b> <span class=\"mut\">{wd_summary}</span></span>\
         <span id=\"wd-arrow\">展开 ▾</span></div>\
         <div id=\"wd-body\" style=\"display:none\">\
         <div class=\"mut\">同步书签、用户脚本、常用网站和设置。账号密码只存本机（密码 DPAPI 加密）。坚果云请用应用密码（坚果云网页版→账户信息→安全选项→第三方应用管理）。上传前会先下载合并，不会覆盖丢数据。</div>\
         <label>服务器</label><input data-field=\"wd_server\" value=\"{}\" style=\"width:100%\">\
         <label>目录</label><input data-field=\"wd_dir\" value=\"{}\" style=\"width:100%\">\
         <label>账号</label><input data-field=\"wd_user\" value=\"{}\" style=\"width:100%\">\
         <label>应用密码（留空表示不修改已保存的）</label><input data-field=\"wd_pass\" type=\"password\" style=\"width:100%\">\
         <label>自动同步（填好账号后，启动时和数据变更后自动同步合并）</label><select data-field=\"wd_auto\">\
         <option value=\"yes\"{wd_auto_yes}>开</option><option value=\"no\"{wd_auto_no}>关</option></select>\
         <div class=\"mut\" style=\"margin-top:6px\">{wd_status}</div>\
         <div class=\"flex\" style=\"margin-top:12px\"><button data-act=\"wd_test\">测试连接</button>\
         <button data-act=\"wd_upload\">上传同步</button><button data-act=\"wd_download\">下载合并</button>\
         <button class=\"primary\" data-act=\"wd_backup_upload\">上传云备份</button></div>{cloud_section}</div></div>{wd_toggle_js}\
         <div class=\"card\"><b>导入书签</b><div class=\"mut\">选择其他浏览器导出的书签文件，合并导入（重复网址自动跳过，不会删现有书签）。</div>\
         <div class=\"flex\" style=\"margin-top:8px\"><button data-act=\"bookmark_import\">导入书签</button></div>\
         <label>或粘贴书签文件内容</label><textarea data-field=\"import_html\" rows=\"4\"></textarea>\
         <div style=\"margin-top:8px\"><button data-act=\"import_bookmarks_text\">粘贴导入</button></div></div>\
         <div class=\"card\"><b>数据与关于</b><div class=\"mut\">导出备份含书签、历史、常用站、脚本、OneTab 和设置，密码库加密导出，WebDAV 密码不导出；导入为合并恢复，不会删现有数据。</div>\
         <div class=\"flex\" style=\"margin-top:8px\">\
         <button data-act=\"backup_export\">导出数据到本地</button>\
         <button data-act=\"backup_import\">从本地导入恢复</button>\
         <button data-act=\"clear_history\" data-confirm=\"清空全部历史记录？\">清除历史</button>\
         <button data-act=\"clear_cookies\" data-confirm=\"清除全部 Cookie（各网站会退出登录）？\">清除 Cookie</button>\
         <button data-act=\"about\">关于 Median Browser</button></div></div>",
        engine_options(&store.settings.engine),
        esc(&store.settings.download_dir),
        esc(&store.settings.homepage),
        if store.settings.restore_tabs { "" } else { " selected" },
        if store.settings.restore_tabs { " selected" } else { "" },
        esc(data_path),
        esc(&wd.server), esc(&wd.dir), esc(&wd.user),
        cloud_section = cloud_backup_section(store, cloud),
        wd_auto_yes = if wd.auto_sync { " selected" } else { "" },
        wd_auto_no = if wd.auto_sync { "" } else { " selected" },
        wd_status = esc(&webdav_status_text(store)),
        wd_summary = esc(&wd_summary),
        wd_toggle_js = WEBDAV_TOGGLE_JS,
        dl_ask_on = if st.download_ask { " selected" } else { "" },
        dl_ask_off = if st.download_ask { "" } else { " selected" },
        dl_mt_on = if st.download_multithread { " selected" } else { "" },
        dl_mt_off = if st.download_multithread { "" } else { " selected" },
        translate_card = translate_card(store),
        perf_card = perf_card(store, mem_text)), msg, is_err)
}

pub fn onetab(store: &Store, tz_offset_minutes: i32, msg: &str, is_err: bool) -> String {
    let total: usize = store.onetab.iter().map(|g| g.items.len()).sum();
    let now = now_secs();
    let groups: String = if store.onetab.is_empty() {
        "<div class=\"card\"><div class=\"mut\">OneTab 列表是空的。点工具栏蓝色漏斗按钮，可以把全部普通网页标签收进这里并关闭，立即释放内存；需要时再整组或单个还原。列表保存在本机，重启浏览器还在。</div></div>".into()
    } else {
        store
            .onetab
            .iter()
            .enumerate()
            .rev()
            .map(|(gidx, g)| {
                let items: String = g
                    .items
                    .iter()
                    .enumerate()
                    .map(|(iidx, item)| {
                        format!(
                            "<div class=\"row\"><span style=\"flex:1;min-width:200px\">\
                             <a data-act=\"onetab_restore_one\" data-gidx=\"{gidx}\" data-iidx=\"{iidx}\">{}</a>\
                             <div class=\"mut\">{}</div></span>\
                             <button data-act=\"onetab_del_one\" data-gidx=\"{gidx}\" data-iidx=\"{iidx}\" title=\"删除这一条\" aria-label=\"删除这一条\">×</button></div>",
                            esc(&item.title),
                            esc(&host_of(&item.url)),
                        )
                    })
                    .collect();
                format!(
                    "<div class=\"card\"><div class=\"row\" style=\"border-bottom:1px solid #dde5ee\">\
                     <span><b>{}</b> <span class=\"mut\">{} 个标签</span></span>\
                     <span class=\"flex\"><button class=\"primary\" data-act=\"onetab_restore_group\" data-gidx=\"{gidx}\">在此窗口中还原</button>\
                     <button data-act=\"onetab_del_group\" data-gidx=\"{gidx}\" data-confirm=\"删除这一组全部标签？\">删除全部</button></span></div>{items}</div>",
                    esc(&onetab_group_label(g.time, now, tz_offset_minutes)),
                    g.items.len(),
                )
            })
            .collect()
    };
    shell(
        "OneTab",
        &format!(
            "<h2>OneTab（共 {total} 个标签）</h2>\
             <div class=\"mut\">点标题还原单个标签，点「在此窗口中还原」整组打开；还原后该条会从列表移除。收起新标签：点工具栏蓝色漏斗。</div>{groups}"
        ),
        msg,
        is_err,
    )
}

/// About page with one-click update. `busy` is "", "checking" or
/// "downloading"; while busy the page auto-refreshes to show progress.
#[allow(clippy::too_many_arguments)]
pub fn about(
    store: &Store,
    is_default_browser: bool,
    version: &str,
    new_version: &str,
    busy: &str,
    progress_pct: u32,
    progress_line: &str,
    msg: &str,
    is_err: bool,
) -> String {
    let update_area = if busy == "checking" {
        "<div class=\"mut\">正在检查更新（依次尝试加速线路与直连）…</div>".to_string()
    } else if busy == "downloading" {
        format!(
            "<div>正在下载新版本 v{}（{}）… <b>{progress_pct}%</b></div>\
             <div class=\"bar\" style=\"margin-top:8px\"><i style=\"width:{progress_pct}%\"></i></div>\
             <div class=\"mut\">下载完会自动校验并重启浏览器，数据文件夹不动。</div>",
            esc(new_version),
            esc(progress_line),
        )
    } else if !new_version.is_empty() {
        format!(
            "<div>发现新版本 <b>v{}</b>（当前 v{}）。</div>\
             <div class=\"flex\" style=\"margin-top:10px\">\
             <button class=\"primary\" data-act=\"install_update\">一键更新安装</button>\
             <button data-act=\"check_update\">重新检查</button></div>\
             <div class=\"mut\">更新会下载新版 exe、校验 SHA256 后替换当前程序并自动重启；书签/密码等数据在系统目录 %LOCALAPPDATA%\\MedianBrowser 里，不受影响。</div>",
            esc(new_version),
            esc(version),
        )
    } else {
        format!(
            "<div class=\"flex\"><button class=\"primary\" data-act=\"check_update\">检查更新</button></div>\
             <div class=\"mut\">当前版本 v{}。检查更新会依次尝试三条加速线路和直连。</div>",
            esc(version),
        )
    };
    let refresh = if busy.is_empty() {
        ""
    } else {
        "<script>setTimeout(function(){post('refresh_panel',{});},900);</script>"
    };
    shell(
        "关于",
        &format!(
            "<div class=\"logo\"><svg viewBox=\"0 0 108 108\" width=\"62\" height=\"62\"><rect width=\"108\" height=\"108\" rx=\"26\" fill=\"#181A1F\"/><path d=\"M31 28 84 43 41 81Z\" fill=\"none\" stroke=\"#E7E9ED\" stroke-width=\"6.5\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/><path d=\"m31 28 31.5 34\" fill=\"none\" stroke=\"#7D8590\" stroke-width=\"5.5\" stroke-linecap=\"round\"/></svg></div>\
             <div style=\"text-align:center;font-weight:700;font-size:19px\">Median Browser</div>\
             <div style=\"text-align:center\" class=\"mut\">版本 v{} · Windows 版（非官方）</div>\
             <div class=\"card\"><b>在线更新</b><div style=\"margin-top:8px\">{update_area}</div></div>{theme_card}\
             <div class=\"card\"><b>关于本程序</b>\
             <div class=\"mut\" style=\"margin-top:6px\">原生 Win32 + 系统 WebView2，单 exe 无伴随 DLL。功能：左侧竖排标签、分屏、多标签、主页常用站、书签/历史、下载中心、广告过滤（订阅+元素隐藏）、用户脚本（GM API）、本地密码库、无痕窗口（Ctrl+Shift+N）、阅读模式、离线保存、页内查找、网页翻译、书签栏（文件夹+单个书签混排、拖拽收藏）、鼠标手势、用户脚本一键安装、默认浏览器设置、Via 书签导入、坚果云 WebDAV 同步、后台标签挂起与 OneTab 内存优化。名字与功能对齐开源项目 bi-box/Median（GPL-3.0），本程序为本地构建，不是官方版；已嵌入官方图标。数据存在系统目录 %LOCALAPPDATA%\\MedianBrowser，exe 旁边不产生文件；旧版 exe 旁边的 MedianBrowser.data 首次运行会自动复制迁移过去，旧文件夹可手动删除。</div></div>\
             <div class=\"card\" style=\"padding:11px 13px\"><div style=\"border:1px solid #f2d5a0;background:#fff8ea;border-radius:10px;padding:10px 13px;color:#7a5a12;text-align:center\">声明：仅供个人学习使用，禁止商用。</div></div>{refresh}",
            esc(version),
            theme_card = theme_card(store, is_default_browser),
        ),
        msg,
        is_err,
    )
}

pub fn reading(title: &str, text: &str, url: &str) -> String {
    let paras: String = text
        .split("\n\n")
        .filter(|p| !p.trim().is_empty())
        .map(|p| format!("<p>{}</p>", esc(p.trim()).replace('\n', "<br>")))
        .collect();
    format!(
        "<!DOCTYPE html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\"><title>{}（阅读模式）</title>\
         <style>body{{font-family:'Microsoft YaHei',serif;background:#faf8f2;color:#2b2b2b;margin:0}}\
         .wrap{{max-width:720px;margin:0 auto;padding:34px 22px 60px}}h1{{font-size:25px;line-height:1.4}}\
         p{{font-size:17px;line-height:1.9}}.mut{{color:#8a8378;font-size:12px;word-break:break-all}}</style></head>\
         <body><div class=\"wrap\"><h1>{}</h1><div class=\"mut\">{}</div>{}</div></body></html>",
        esc(title), esc(title), esc(url), paras
    )
}

/// 快捷键与手势 internal page (v1.3.0). Every shortcut listed here is
/// really implemented (accelerator handler + native message loop).
pub fn shortcuts(store: &Store, msg: &str, is_err: bool) -> String {
    let keys: [(&str, &str); 13] = [
        ("Ctrl + T", "新建标签页"),
        ("Ctrl + W", "关闭当前标签页"),
        ("Ctrl + N", "新建窗口"),
        ("Ctrl + Shift + N", "无痕窗口"),
        ("Ctrl + L", "选中地址栏（输入网址或搜索）"),
        ("Ctrl + F", "页内查找"),
        ("Ctrl + D", "收藏此页（选分组）"),
        ("Ctrl + R", "刷新当前页"),
        ("Ctrl + Tab / Ctrl + Shift + Tab", "切换到下一个 / 上一个标签"),
        ("Ctrl + + / Ctrl + −", "放大 / 缩小页面"),
        ("Ctrl + 0", "缩放恢复 100%"),
        ("Alt + T", "网页翻译（整页）"),
        ("地址栏回车", "打开网址或搜索"),
    ];
    let key_rows: String = keys
        .iter()
        .map(|(k, what)| format!(
            "<div class=\"row\"><span><b style=\"font-family:Consolas,monospace\">{}</b></span><span>{}</span></div>",
            esc(k), esc(what)))
        .collect();
    let gestures_on = store.settings.mouse_gestures;
    let gesture_rows: String = [
        ("← 左划", "后退"),
        ("→ 右划", "前进"),
        ("↑ 上划", "回到页面顶部"),
        ("↓ 下划", "刷新"),
        ("↓ → L 形（先下后右）", "关闭当前标签页"),
    ]
    .iter()
    .map(|(g, what)| format!(
        "<div class=\"row\"><span><b>{}</b></span><span>{}</span></div>",
        esc(g), esc(what)))
    .collect();
    shell("快捷键与手势", &format!(
        "<h2>快捷键与手势</h2>\
         <div class=\"card\"><b>键盘快捷键</b>{key_rows}</div>\
         <div class=\"card\"><div class=\"row\" style=\"border:none\">\
         <span><b>鼠标手势</b><div class=\"mut\">在网页区按住右键拖动，松开执行；拖动时显示轨迹线和动作名。\
         拖动距离很短时松开仍是普通右键菜单，不影响网页右键。开关对新打开的标签立即生效，已打开页面同步更新。</div></span>\
         <button data-act=\"gesture_toggle\" class=\"{}\">{}</button></div>{gesture_rows}</div>",
        if gestures_on { "primary" } else { "" },
        if gestures_on { "开（点关闭）" } else { "关（点开启）" },
    ), msg, is_err)
}
