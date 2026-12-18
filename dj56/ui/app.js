"use strict";(()=>{try{var $t=document.querySelector("#boot-status");$t&&($t.textContent="\u9875\u9762\u811A\u672C\u5DF2\u5F00\u59CB\u6267\u884C\uFF0C\u6B63\u5728\u521D\u59CB\u5316...")}catch{}const b=(e,t)=>(t||document).querySelector(e),W=(e,t)=>[...(t||document).querySelectorAll(e)],d=e=>String(e!=null?e:"").replace(/[&<>"']/g,t=>({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"})[t]),m=e=>(Number(e)||0).toLocaleString("zh-CN",{minimumFractionDigits:2,maximumFractionDigits:2}),_=e=>(Number(e)||0).toLocaleString("zh-CN",{maximumFractionDigits:0}),M=e=>String(e).padStart(2,"0"),mt=(e,t)=>[`${e}-${M(t)}-01`,`${e}-${M(t)}-${M(new Date(e,t,0).getDate())}`],x=e=>Number(e)||0;let yt=null;function g(e,t="info"){const s=b("#toast");s.textContent=e,s.className="toast "+t,clearTimeout(yt),yt=setTimeout(()=>s.classList.add("hidden"),3200),s.onclick=()=>s.classList.add("hidden")}function J({title:e,bodyHtml:t,buttons:s}){return new Promise(n=>{const l=b("#modal-root");l.innerHTML=`<div class="modal-mask"><div class="modal">
      <div class="m-head"><h2>${d(e)}</h2></div>
      <div class="m-body">${t}</div>
      <div class="m-foot">${s.map((o,p)=>`<button class="btn ${o.cls||""}" data-i="${p}">${d(o.label)}</button>`).join("")}</div>
    </div></div>`,W("button[data-i]",l).forEach(o=>o.onclick=()=>{const p=s[Number(o.dataset.i)].value;l.innerHTML="",n(p)}),b(".modal-mask",l).addEventListener("click",o=>{o.target.classList.contains("modal-mask")&&(l.innerHTML="",n(null))})})}const pt=(e,t)=>J({title:e,bodyHtml:`<p style="white-space:pre-line">${d(t)}</p>`,buttons:[{label:"\u786E\u5B9A",cls:"primary",value:!0}]}),A=(e,t,s="\u786E\u5B9A")=>J({title:e,bodyHtml:`<p style="white-space:pre-line">${d(t)}</p>`,buttons:[{label:"\u53D6\u6D88",value:!1},{label:s,cls:"danger",value:!0}]}),xt=["\u65E5","\u4E00","\u4E8C","\u4E09","\u56DB","\u4E94","\u516D"],tt=e=>{const t=/^(\d{4})-(\d{2})-(\d{2})$/.exec(e||"");if(!t)return"\u8BF7\u9009\u62E9\u65E5\u671F";const s=new Date(+t[1],+t[2]-1,+t[3]);return`${+t[1]}\u5E74${+t[2]}\u6708${+t[3]}\u65E5 \u5468${xt[s.getDay()]}`};function Ht(e,t){const s=/^(\d{4})-(\d{2})-(\d{2})$/.exec(e.dataset.dateValue||""),n=new Date;let l=s?+s[1]:n.getFullYear(),o=s?+s[2]:n.getMonth()+1,p=s?e.dataset.dateValue:"";const f=b("#modal-root"),r=()=>{const u=new Date(l,o-1,1),i=new Date(l,o,0).getDate(),v=`${n.getFullYear()}-${M(n.getMonth()+1)}-${M(n.getDate())}`;let c=xt.map(h=>`<span class="cal-week">${h}</span>`).join("");for(let h=0;h<u.getDay();h++)c+="<span></span>";for(let h=1;h<=i;h++){const w=`${l}-${M(o)}-${M(h)}`;c+=`<button type="button" class="cal-day${w===p?" sel":""}${w===v?" today":""}" data-cal-day="${w}">${h}</button>`}f.innerHTML=`<div class="modal-mask"><div class="modal cal-modal">
      <div class="m-head"><h2>${p?tt(p):"\u8BF7\u9009\u62E9\u65E5\u671F"}</h2></div>
      <div class="m-body">
        <div class="cal-nav">
          <button type="button" class="btn small" data-cal-nav="-1">\u2039 \u4E0A\u6708</button>
          <b>${l}\u5E74${o}\u6708</b>
          <button type="button" class="btn small" data-cal-nav="1">\u4E0B\u6708 \u203A</button>
        </div>
        <div class="cal-grid">${c}</div>
      </div>
      <div class="m-foot">
        <button type="button" class="btn" data-cal-act="clear">\u6E05\u9664</button>
        <button type="button" class="btn" data-cal-act="cancel">\u53D6\u6D88</button>
        <button type="button" class="btn primary" data-cal-act="ok">\u786E\u5B9A</button>
      </div></div></div>`,f.querySelectorAll("[data-cal-day]").forEach(h=>h.onclick=()=>{p=h.dataset.calDay,r()}),f.querySelectorAll("[data-cal-nav]").forEach(h=>h.onclick=()=>{o+=+h.dataset.calNav,o<1&&(o=12,l--),o>12&&(o=1,l++),r()}),f.querySelectorAll("[data-cal-act]").forEach(h=>h.onclick=()=>{const w=h.dataset.calAct;f.innerHTML="",w==="ok"&&p?t(p):w==="clear"&&t("")}),f.querySelector(".modal-mask").addEventListener("click",h=>{h.target.classList.contains("modal-mask")&&(f.innerHTML="")})};r()}const Tt=!!(window.__TAURI__&&window.__TAURI__.core);function wt(e){console.log("[boot]",e);const t=document.querySelector("#boot-status");t&&(t.textContent=e)}const Ot={get_bootstrap:8e3,get_range_trips:2e4,get_month_trips:2e4,sync_now:24e4,create_backup:24e4,restore_backup:24e4,list_backups:6e4,test_webdav:6e4,save_webdav_config:24e4,confirm_cloud_settings:24e4,check_update:3e4,delete_backup:6e4,export_backup_local:12e4,import_backup_file:12e4};async function y(e,t={}){const s=Ot[e]||3e4,n=Tt?window.__TAURI__.core.invoke(e,t):Ut(e,t);let l=null;try{return await Promise.race([n,new Promise((o,p)=>{l=setTimeout(()=>p(new Error(`\u547D\u4EE4 ${e} \u8D85\u65F6\uFF08${Math.round(s/1e3)} \u79D2\u65E0\u54CD\u5E94\uFF09`)),s)})])}finally{clearTimeout(l)}}window.addEventListener("error",e=>{console.error("[window.onerror]",e.message,e.filename,e.lineno);const t=document.querySelector("#boot-status");t&&(t.textContent="\u9875\u9762\u811A\u672C\u51FA\u9519\uFF1A"+(e.message||"\u672A\u77E5\u9519\u8BEF"))});const Q={call(e,t){try{const s=window.Dj56Native;if(s&&typeof s[e]=="function")return t===void 0?s[e]():s[e](t)}catch(s){console.error("[native]",e,s)}return null}},Bt=(()=>{try{return JSON.parse(localStorage.getItem("dj56-mock")||"null")}catch{return null}})();let I=Bt||(()=>{const t={version:"1.0",stationName:"\u6606\u660E\u7AD9\uFF08\u6A21\u62DF\uFF09",stations:["\u6606\u660E","\u5E7F\u4E1C","\u666F\u6D2A","\u5927\u7406"].map((r,u)=>({id:"st_"+u,name:r,status:"\u8FD0\u884C\u4E2D"})),vehicles:["9.6\u680F","9.6\u67DC","9.6\u4E09\u6865","12\u67DC","13.7\u67DC","13.7\u5BBD","13.7\u4FA7","13.7\u5BBD\u4FA7","14\u5BBD\u4FA7","15\u67DC","15\u5BBD\u4FA7","13.7\u677F","16\u677F","17.5\u677F"],tonnages:["17T","27T","32T","34T"],defaultVehicle:"9.6\u67DC",defaultTonnage:"17T",defaultDepartureStation:"\u6606\u660E",defaultArrivalStation:"\u5E7F\u4E1C",fazhanRevenueRateByYear:{},fazhanRevenueRateByYearAndRoute:{},fazhanRate:.45,fixedRoutes:[{id:"r1",departureStation:"\u6606\u660E",arrivalStation:"\u5E7F\u4E1C"}],defaultRouteId:"r1",lastSyncTime:""},s={webdavUrl:"https://dav.jianguoyun.com/dav/",webdavUser:"",webdavPassword:"",webdavDir:"56",autoSync:!0,theme:"light",deviceId:"dev_mock1234",hasSeenOnboarding:!1,themeColor:null,terminalId:"dj56v01",deviceModel:"\u6A21\u62DF\u8BBE\u5907",androidVersion:"14",updateSources:null},n=[],l=new Date,o=l.getFullYear(),p=l.getMonth()+1,f=(r,u,i,v,c,h,w,P,H)=>({id:"mock-"+r+"-"+u,date:`${o}-${M(p)}-${M(r)}`,departureStation:"\u6606\u660E",arrivalStation:"\u5E7F\u4E1C",vehicle:"13.7\u67DC",plate:u,arrivalIncome:H,departureCash:h,freight:i,tempSurcharge:v,inKindCompensation:w,compensation:P,initialCalc:c,tonnage:"32T",createdAt:"",updatedAt:"",isDeleted:!1});return n.push(f(16,"\u6E58AC1111",2e3,0,5200,300,100,50,5e3)),n.push(f(15,"\u4E91A12345",2600,200,3e3,0,300,100,2e3)),n.push(f(17,"\u4E91C88888",1e3,0,4e3,0,0,0,4300)),{config:s,settings:t,trips:n,recentPlates:["\u6E58AC1111"]}})();function q(){try{localStorage.setItem("dj56-mock",JSON.stringify(I))}catch{}}async function Ut(e,t){const s=new Date;switch(e){case"get_bootstrap":return{config:I.config,settings:I.settings,recentPlates:I.recentPlates,today:`${s.getFullYear()}-${M(s.getMonth()+1)}-${M(s.getDate())}`,currentYear:s.getFullYear(),currentMonth:s.getMonth()+1,appVersion:"0.1.04",years:[s.getFullYear()],terminalDisplay:"\u7EC8\u7AEF\uFF1A\u6A21\u62DF\u8BBE\u5907\uFF08Android 14\uFF09\xB7 ID dj56v01",updateSources:["https://gh-proxy.com/","https://ghfast.top/",""]};case"get_month_trips":return I.trips.filter(n=>n.date.startsWith(`${t.year}-${M(t.month)}`));case"get_range_trips":return I.trips.filter(n=>n.date>=t.start&&n.date<=t.end);case"get_trip":return I.trips.find(n=>n.id===t.id&&!n.isDeleted)||null;case"save_trip":{const n=t.trip;if(t.editingId){const l=I.trips.findIndex(o=>o.id===t.editingId);if(l<0)throw"\u672A\u627E\u5230\u8981\u7F16\u8F91\u7684\u8BB0\u5F55";I.trips[l]={...n,id:t.editingId,isDeleted:!1}}else n.id="mock-"+Date.now(),I.trips.push({...n,isDeleted:!1});return q(),n}case"delete_trips":{let n=0;if(I.trips.forEach(l=>{t.ids.includes(l.id)&&!l.isDeleted&&(l.isDeleted=!0,n++)}),q(),!n)throw"\u5220\u9664\u5931\u8D25\uFF1A\u672A\u627E\u5230\u8981\u5220\u9664\u7684\u8BB0\u5F55\uFF08\u53EF\u80FD\u5DF2\u5220\u9664\uFF09";return n}case"update_settings":return I.settings=t.settings,q(),I.settings;case"update_local_config":return I.config=t.config,q(),I.config;case"test_webdav":return{ok:!1,message:"\u6D4F\u89C8\u5668\u6A21\u62DF\u6A21\u5F0F\u4E0D\u652F\u6301 WebDAV"};case"save_webdav_config":return{status:"error",message:"\u6D4F\u89C8\u5668\u6A21\u62DF\u6A21\u5F0F\u4E0D\u652F\u6301 WebDAV",syncMessage:null,cloudSettings:null};case"confirm_cloud_settings":return{status:"error",message:"\u6D4F\u89C8\u5668\u6A21\u62DF\u6A21\u5F0F\u4E0D\u652F\u6301",syncMessage:null,cloudSettings:null};case"sync_now":return{ok:!1,uploaded:0,downloaded:0,merged:0,error:"\u6D4F\u89C8\u5668\u6A21\u62DF\u6A21\u5F0F\u4E0D\u652F\u6301\u540C\u6B65"};case"list_backups":return[];case"create_backup":case"restore_backup":case"delete_backup":throw"\u6D4F\u89C8\u5668\u6A21\u62DF\u6A21\u5F0F\u4E0D\u652F\u6301\u5907\u4EFD";case"export_backup_local":return{message:"\uFF08\u6A21\u62DF\uFF09\u5907\u4EFD\u5DF2\u5BFC\u51FA",ledgers:1,trips:I.trips.length};case"list_import_files":return[];case"import_backup_file":throw"\u6D4F\u89C8\u5668\u6A21\u62DF\u6A21\u5F0F\u4E0D\u652F\u6301\u5BFC\u5165";case"set_device_info":return"\u7EC8\u7AEF\uFF1A\u6A21\u62DF\u8BBE\u5907\uFF08Android 14\uFF09\xB7 ID dj56v01";case"check_update":return null;case"start_update_download":return"\u5F00\u59CB\u4E0B\u8F7D";case"update_status":return{progress:{phase:"idle",source:"",downloaded:0,total:0,percent:0,message:""},filePath:"",running:!1};case"cancel_update":return null;case"export_file":return"\uFF08\u6A21\u62DF\uFF09"+t.fileName;default:throw"\u672A\u77E5\u547D\u4EE4 "+e}}const a={config:null,settings:null,recentPlates:[],today:"",curY:0,curM:0,appVersion:"0.1.04",years:[],terminalDisplay:"",updateSources:[],page:"home",syncMessage:"",lastSyncAt:0,homeYear:0,homeDay:null,dash:{routeId:"",dep:"",arr:"",year:0,month:0,plate:"",vehicle:"",sort:"date",onlyLoss:!1,expandId:"",page:1},report:{mode:"month",year:0,month:0,page:1},entry:{editingId:"",form:null,errors:{},saving:!1},settingsTab:"basic",lineOpen:{routes:!0,stations:!1,vehicles:!1,tonnages:!1},aboutFuncOpen:!1,syncForm:null,syncResult:null,backups:null,davOpen:!1,updateInfo:null,updatePoll:null},z=e=>{if(typeof e!="number"||isNaN(e))return null;const t=e>1&&e<=100?e/100:e;return Math.min(1,Math.max(0,t))};function Vt(e){var p,f,r,u,i,v,c,h;const t=(e.date||"").slice(0,4),s=(f=(p=a.settings)==null?void 0:p.fazhanRevenueRateByYearAndRoute)==null?void 0:f[t],n=`${e.departureStation}\u2192${e.arrivalStation}`;if(s&&s[n]!=null)return(r=z(s[n]))!=null?r:1;const l=z((i=(u=a.settings)==null?void 0:u.fazhanRevenueRateByYear)==null?void 0:i[t]);if(l!=null)return l;const o=(h=z((v=a.settings)==null?void 0:v.fazhanRate))!=null?h:z((c=a.settings)==null?void 0:c.fazhanRevenueRate);return o!=null?o:1}const j=e=>x(e.arrivalIncome)+x(e.departureCash)-x(e.inKindCompensation)-x(e.compensation)-x(e.freight)-x(e.tempSurcharge),et=e=>Math.max(x(e.initialCalc)-x(e.arrivalIncome),0),Ct=e=>Math.max(x(e.arrivalIncome)-x(e.initialCalc),0);function E(e){const t={totalTrips:0,totalProfit:0,arrivalIncome:0,departureCash:0,freight:0,freightBase:0,tempSurcharge:0,compensationAll:0,fazhanIncome:0,daozhanIncome:0,shuifen:0,lossTrips:0,lossTotal:0,overTrips:0,overTotal:0,overList:[],lossList:[]};for(const s of e){if(s.isDeleted)continue;const n=j(s),l=Vt(s),o=Ct(s);t.totalTrips++,t.totalProfit+=n,t.arrivalIncome+=x(s.arrivalIncome),t.departureCash+=x(s.departureCash),t.freight+=x(s.freight)+x(s.tempSurcharge),t.freightBase+=x(s.freight),t.tempSurcharge+=x(s.tempSurcharge),t.compensationAll+=x(s.inKindCompensation)+x(s.compensation),t.fazhanIncome+=n*l,t.daozhanIncome+=n*(1-l),t.shuifen+=et(s),n<0&&(t.lossTrips++,t.lossTotal+=-n,t.lossList.push(s)),o>0&&(t.overTrips++,t.overTotal+=o,t.overList.push(s))}return t}const It=()=>{var t,s,n,l;const e=(l=(n=z((t=a.settings)==null?void 0:t.fazhanRate))!=null?n:z((s=a.settings)==null?void 0:s.fazhanRevenueRate))!=null?l:1;return Math.min(100,Math.max(0,Math.round(e*1e4)/100))},K=e=>e&&Math.abs(e.totalProfit)>.005?Math.min(100,Math.max(0,Math.round(e.fazhanIncome/e.totalProfit*1e4)/100)):It(),X="#123a8f",Kt=[["\u9ED8\u8BA4\u84DD","#123a8f"],["\u9752","#0e7490"],["\u7EFF","#15803d"],["\u6A59","#ea580c"],["\u7EA2","#b91c1c"],["\u7D2B","#6d28d9"],["\u7C89","#be185d"],["\u9ED1","#1f2937"]];function Z(e,t){const s=parseInt(e.slice(1),16);let n=s>>16&255,l=s>>8&255,o=s&255;const p=t<0?0:255,f=Math.abs(t);return n=Math.round(n+(p-n)*f),l=Math.round(l+(p-l)*f),o=Math.round(o+(p-o)*f),"#"+[n,l,o].map(r=>r.toString(16).padStart(2,"0")).join("")}function Mt(e){const t=/^#[0-9a-fA-F]{6}$/.test(e||"")?e:X,s=document.documentElement.style;return s.setProperty("--primary",t),s.setProperty("--primary-dark",Z(t,-.25)),s.setProperty("--primary-light",Z(t,.45)),s.setProperty("--primary-soft",Z(t,.88)),s.setProperty("--primary-bg",Z(t,.94)),t}async function st(e){Mt(e),a.config.themeColor=e;try{a.config=await y("update_local_config",{config:a.config})}catch{}}function Dt(){const e=(a.config.themeColor||X).toLowerCase(),t=b("#modal-root");t.innerHTML=`<div class="modal-mask"><div class="modal">
    <div class="m-head"><h2>\u4E3B\u9898\u8272 Theme Color</h2></div>
    <div class="m-body">
      <p>\u70B9\u4E00\u4E2A\u989C\u8272\uFF0C\u5168\u8F6F\u4EF6\u4E3B\u8272\u8DDF\u7740\u53D8\uFF1B\u4E5F\u53EF\u4EE5\u81EA\u5DF1\u8C03\u3002\u6539\u5B8C\u81EA\u52A8\u4FDD\u5B58\u3002</p>
      <div class="swatches">${Kt.map(([n,l])=>`<button class="swatch ${l===e?"sel":""}" data-theme="${l}" title="${n}" style="background:${l}"></button>`).join("")}</div>
      <div class="theme-custom">
        <input type="color" id="theme-custom" value="${e}">
        <span>\u81EA\u5B9A\u4E49\u989C\u8272 <b id="theme-hex">${e.toUpperCase()}</b></span>
        <button class="btn small" id="theme-reset">\u6062\u590D\u9ED8\u8BA4</button>
      </div>
    </div>
    <div class="m-foot"><button class="btn primary" id="theme-done">\u5B8C\u6210</button></div>
  </div></div>`;const s=()=>{t.innerHTML=""};W("[data-theme]",t).forEach(n=>n.onclick=async()=>{await st(n.dataset.theme),W("[data-theme]",t).forEach(l=>l.classList.toggle("sel",l===n)),b("#theme-custom").value=n.dataset.theme,b("#theme-hex").textContent=n.dataset.theme.toUpperCase()}),b("#theme-custom").addEventListener("input",async n=>{b("#theme-hex").textContent=n.target.value.toUpperCase(),await st(n.target.value)}),b("#theme-reset").onclick=async()=>{await st(X),Dt()},b("#theme-done").onclick=s,b(".modal-mask",t).addEventListener("click",n=>{n.target.classList.contains("modal-mask")&&s()})}function ut(e,t){return`<div class="empty"><div class="t">${d(e)}</div>${t?`<div class="d">${d(t)}</div>`:""}</div>`}function T(e,t,s={}){const n=s.tone||"",l=s.money===!1?d(t):`<span class="yen">\xA5</span>${m(t)}`;return`<div class="stat ${n}">
    ${s.help?`<button class="help" data-action="metric-help" data-label="${d(e)}" data-help="${d(s.help)}">?</button>`:""}
    <div class="label">${d(e)}</div><div class="value">${l}</div>
    ${s.sub?`<div class="sub">${d(s.sub)}</div>`:""}</div>`}function At(e){const t=K(e);return`<div class="grid3">
    ${T("\u603B\u8F66\u6B21",e.totalTrips,{money:!1,help:"\u7B5B\u9009\u8303\u56F4\u5185\u8F66\u6B21\u6761\u6570\uFF0C\u5DF2\u5220\u9664\u4E0D\u7B97\u3002"})}
    ${T("\u603B\u6536\u5165\u5229\u6DA6",e.totalProfit,{tone:"primary",help:"\u6BCF\u8F66\u5229\u6DA6 = \u5230\u7AD9\u6536\u5165 + \u53D1\u7AD9\u73B0\u4ED8 \u2212 \u9001\u8D27 \u2212 \u8D54\u507F \u2212 \u8F66\u8FD0\u4EF7 \u2212 \u4E34\u65F6\u52A0\u4EF7\uFF0C\u9010\u8F66\u76F8\u52A0\uFF0C\u4E8F\u635F\u7167\u5E38\u6263\u3002"})}
    ${T("\u4E8F\u635F\u8F66\u6B21",e.lossTrips,{money:!1,tone:e.lossTrips?"error":"",sub:e.lossTrips?`\u4E8F\u635F\u5408\u8BA1 \xA5${m(e.lossTotal)}`:"",help:"\u5229\u6DA6\u4E3A\u8D1F\u7684\u8F66\u6B21\uFF0C\u6C47\u603B\u5DF2\u6263\u4E8F\u635F\u3002"})}
    ${T("\u8F66\u8FD0\u4EF7",e.freight,{tone:"error",sub:`\u6B63\u5E38 \xA5${_(e.freightBase)} + \u4E34\u65F6\u52A0\u4EF7 \xA5${_(e.tempSurcharge)}`,help:"\u03A3(\u8F66\u8FD0\u4EF7 + \u4E34\u65F6\u52A0\u4EF7)\uFF0C\u660E\u7EC6\u5206\u5F00\u663E\u793A\u3002"})}
    ${T("\u9001\u8D27\u8D54\u507F",e.compensationAll,{tone:"error",help:"\u03A3(\u9001\u8D27 + \u8D54\u507F)\u3002"})}
    ${T("\u53D1\u7AD9\u603B\u73B0\u4ED8",e.departureCash,{tone:"secondary",help:"\u03A3\u53D1\u7AD9\u73B0\u4ED8\u3002"})}
    ${T("\u6C34\u5206",e.shuifen,{tone:"secondary",help:"\u6BCF\u8F66\u6C34\u5206 = \u53D1\u7AD9\u521D\u8BA1 \u2212 \u5230\u7AD9\u6536\u5165\uFF1B\u5230\u7AD9\u8D85\u521D\u8BA1\u6309\u591A\u7684\u7B97\u3001\u6C34\u5206\u8BB00\u4E0D\u62B5\u6263\u3002\u6BCF\u6708\u76F8\u52A0\uFF0C\u5E74\u5EA6\u7D2F\u79EF\u3002"})}
    ${T(`\u53D1\u7AD9\u5E94\u603B\u6536\u5165\u5229\u6DA6\uFF08${t}%\uFF09`,e.fazhanIncome,{tone:"secondary",help:"\u03A3(\u6BCF\u8F66\u5229\u6DA6 \xD7 \u53D1\u7AD9\u6BD4\u4F8B)\uFF0C\u4E8F\u635F\u540C\u6BD4\u4F8B\u5206\u62C5\u3002\u53EF\u6309\u5E74\u5EA6+\u7EBF\u8DEF\u5355\u72EC\u914D\u3002"})}
    ${T(`\u5230\u7AD9\u5E94\u603B\u6536\u5165\u5229\u6DA6\uFF08${100-t}%\uFF09`,e.daozhanIncome,{tone:"primary",help:"\u03A3(\u6BCF\u8F66\u5229\u6DA6 \xD7 (1 \u2212 \u53D1\u7AD9\u6BD4\u4F8B))\uFF0C\u4E8F\u635F\u540C\u6BD4\u4F8B\u5206\u62C5\u3002"})}
  </div>`}function Rt(e){const t=[];if(e.overTrips){const s=e.overList.map(n=>`${n.plate||"\u672A\u586B\u8F66\u724C"} \u8D85 \xA5${m(Ct(n))}`).join("\u3001");t.push(`\u26A0 ${e.overTrips} \u8F66\u5230\u7AD9\u6536\u5165\u8D85\u53D1\u7AD9\u521D\u8BA1\uFF0C\u8D85\u51FA\u5408\u8BA1 \xA5${m(e.overTotal)}\uFF08${s}\uFF09\uFF0C\u5DF2\u6309\u5230\u7AD9\u6536\u5165\u7B97\u5229\u6DA6\uFF0C\u6C34\u5206\u8BB0 0\u3002`)}if(e.lossTrips){const s=e.lossList.map(n=>`${n.plate||"\u672A\u586B\u8F66\u724C"} \u4E8F\u635F \xA5${m(-j(n))}`).join("\u3001");t.push(`\u{1F534} ${e.lossTrips} \u8F66\u4E8F\u635F\uFF0C\u4E8F\u635F\u5408\u8BA1 \xA5${m(e.lossTotal)}\uFF08${s}\uFF09\uFF0C\u6C47\u603B\u5DF2\u6263\u3002`)}return t.length?`<div class="warn-box">${t.map(d).join("<br>")}</div>`:""}const ht=["\u65E5\u671F","\u53D1\u7AD9","\u5230\u7AD9","\u8F66\u724C","\u8F66\u578B","\u8F66\u8FD0\u4EF7","\u4E34\u65F6\u52A0\u4EF7","\u53D1\u7AD9\u521D\u8BA1","\u53D1\u7AD9\u73B0\u4ED8","\u9001\u8D27","\u8D54\u507F","\u5230\u7AD9\u6536\u5165","\u5229\u6DA6","\u6C34\u5206"];function Wt(e,t){const s=j(e);return`<tr data-action="${t}" data-id="${d(e.id)}" class="${s<0?"loss-row":""}">
    <td>${d(e.date.slice(5))}</td><td>${d(e.departureStation)}</td><td>${d(e.arrivalStation)}</td>
    <td>${d(e.plate)}</td><td>${d(e.vehicle)}</td>
    <td class="r">${_(e.freight)}</td><td class="r">${_(e.tempSurcharge)}</td>
    <td class="r">${_(e.initialCalc)}</td><td class="r">${_(e.departureCash)}</td>
    <td class="r">${_(e.inKindCompensation)}</td><td class="r">${_(e.compensation)}</td>
    <td class="r">${_(e.arrivalIncome)}</td>
    <td class="r ${s<0?"neg":"pos"}">${s<0?"\u4E8F\u635F ":""}${_(s)}</td>
    <td class="r">${_(et(e))}</td></tr>`}const nt=10;function Lt(e,t,s,n){const l=E(e),o=Math.max(1,Math.ceil(e.length/nt)),p=n==="report"?a.report:a.dash;p.page>o&&(p.page=o),p.page<1&&(p.page=1);const r=e.slice((p.page-1)*nt,p.page*nt).map(i=>Wt(i,t)+(s?s(i):"")).join(""),u=o>1?`<div class="pager">
      <button class="btn small" data-action="pager-prev" data-key="${n}" ${p.page<=1?"disabled":""}>\u4E0A\u4E00\u9875</button>
      <span>\u7B2C ${p.page} / ${o} \u9875 \xB7 \u5171 ${e.length} \u8F66</span>
      <button class="btn small" data-action="pager-next" data-key="${n}" ${p.page>=o?"disabled":""}>\u4E0B\u4E00\u9875</button>
    </div>`:`<div class="pager"><span>\u5171 ${e.length} \u8F66</span></div>`;return`<div class="table-wrap"><table class="trips">
    <thead><tr>${ht.map(i=>`<th>${i}</th>`).join("")}</tr></thead>
    <tbody>${r||'<tr><td colspan="14" class="empty-cell">\u6682\u65E0\u8BB0\u5F55</td></tr>'}</tbody>
    <tfoot><tr><td colspan="5">\u5408\u8BA1\uFF08\u5168\u90E8 ${l.totalTrips} \u8F66\uFF09</td>
      <td class="r">${_(l.freightBase)}</td><td class="r">${_(l.tempSurcharge)}</td>
      <td class="r">${_(e.filter(i=>!i.isDeleted).reduce((i,v)=>i+x(v.initialCalc),0))}</td>
      <td class="r">${_(l.departureCash)}</td>
      <td class="r">${_(e.filter(i=>!i.isDeleted).reduce((i,v)=>i+x(v.inKindCompensation),0))}</td>
      <td class="r">${_(e.filter(i=>!i.isDeleted).reduce((i,v)=>i+x(v.compensation),0))}</td>
      <td class="r">${_(l.arrivalIncome)}</td>
      <td class="r ${l.totalProfit<0?"neg":"pos"}">${_(l.totalProfit)}</td>
      <td class="r">${_(l.shuifen)}</td></tr></tfoot>
  </table></div>${u}`}function it(e,t,s){return`<option value="">${d(s)}</option>`+e.map(n=>`<option value="${d(n)}" ${n===t?"selected":""}>${d(n)}</option>`).join("")}const R=()=>a.settings.stations.map(e=>e.name),F=()=>a.settings.fixedRoutes||[],jt=()=>F().find(e=>e.id===a.settings.defaultRouteId)||F()[0]||null;async function qt(e){const t=(a.settings.stationName||"").trim()||"\u672A\u8BBE\u7F6E\u7AD9\u70B9\uFF08\u5230\u8BBE\u7F6E-\u57FA\u7840\u586B\u5199\uFF09",[s,n]=mt(a.curY,a.curM),l=(await y("get_range_trips",{start:s,end:n})).filter(S=>!S.isDeleted),o=E(l),p=new Date(a.curY,a.curM,0).getDate(),f=Array.from({length:p},()=>({profit:0,trips:0}));for(const S of l){const D=Number(S.date.slice(8,10))-1;f[D]&&(f[D].profit+=j(S),f[D].trips++)}const r=Math.max(1,...f.map(S=>Math.abs(S.profit))),u=f.map((S,D)=>{const V=S.trips?Math.max(6,Math.abs(S.profit)/r*100):3,at=S.profit<0?"bar loss":S.trips?"bar":"bar zero";return`<div class="day-col" data-action="home-day" data-day="${D+1}" title="${D+1}\u65E5">
      <span class="${at}" style="height:${V}%"></span></div>`}).join(""),i=a.homeYear||a.curY,v=(await y("get_range_trips",{start:`${i}-01-01`,end:`${i}-12-31`})).filter(S=>!S.isDeleted),c=E(v),h=It(),w=Array.from({length:12},(S,D)=>E(v.filter(V=>Number(V.date.slice(5,7))===D+1))),P=Math.max(1,...w.map(S=>Math.abs(S.totalProfit))),H=w.map((S,D)=>{const V=Math.max(4,Math.abs(S.totalProfit)/P*100),at=S.totalProfit<0?"bar loss":i===a.curY&&D+1===a.curM?"bar cur":"bar light";return`<div class="day-col" title="${D+1}\u6708 \xA5${m(S.totalProfit)}"><span class="${at}" style="height:${V}%"></span></div>`}).join(""),Yt=[...new Set([...a.years,a.curY])].sort((S,D)=>D-S),Ft=a.homeDay?`<div class="help-text">${a.curM}\u6708${a.homeDay}\u65E5\uFF1A${f[a.homeDay-1].trips} \u8F66\uFF0C\u5229\u6DA6 \xA5${m(f[a.homeDay-1].profit)}</div>`:"";e.innerHTML=`
    <div class="page-head">
      <div><h1>\u9996\u9875</h1><div class="sub">${d(t)} \xB7 ${a.curY}\u5E74${a.curM}\u6708</div></div>
      <button class="btn small primary" data-action="theme-open">\u{1F3A8} \u4E3B\u9898\u8272</button>
    </div>
    <section class="card">
      <div class="toolbar"><h2>\u603B\u6536\u5165\u5229\u6DA6\u8D8B\u52BF\uFF08\u672C\u6708\uFF09</h2><span class="extra">${a.curM}\u6708\u5F55\u5165\u60C5\u51B5</span></div>
      <div class="home-month-line">
        <span>\u672C\u6708\u5229\u6DA6 <b class="pos">\xA5${m(o.totalProfit)}</b></span>
        <span>\u8F66\u6B21 <b>${o.totalTrips}</b></span>
        <span class="${o.lossTrips?"neg":""}">\u4E8F\u635F <b>${o.lossTrips}\u8F66</b></span>
        <span>\u6C34\u5206 <b class="green">\xA5${_(o.shuifen)}</b></span>
      </div>
      <div class="bars">${u}</div>
      <div class="bars-axis"><span>1\u65E5</span><span>\u70B9\u67F1\u770B\u5F53\u5929 \xB7 \u7EA2\u67F1\u4E8F\u635F</span><span>${p}\u65E5</span></div>
      ${Ft}
      <div class="grid3">
        ${T(`\u53D1\u7AD9\u5E94\u5F97\uFF08${K(o)}%\uFF09`,o.fazhanIncome,{tone:"secondary"})}
        ${T(`\u5230\u7AD9\u5E94\u5F97\uFF08${100-K(o)}%\uFF09`,o.daozhanIncome,{tone:"primary"})}
        ${T("\u9001\u8D27\u8D54\u507F",o.compensationAll,{tone:"error"})}
      </div>
    </section>
    <section class="card grow">
      <div class="toolbar"><h2>\u5E74\u5EA6\u6982\u89C8</h2>
        <div class="chip-row scroll">${Yt.map(S=>`<button class="chip ${S===i?"active":""}" data-action="home-year" data-year="${S}">${S}</button>`).join("")}</div>
      </div>
      <div class="grid2">
        ${T("\u603B\u8F66\u6B21",c.totalTrips,{money:!1,sub:`\u6708\u5747 ${(c.totalTrips/12).toFixed(1)} \u6B21`,help:"\u5168\u5E74\u8F66\u6B21\u603B\u6570\uFF0C\u6708\u5747 = \u603B\u8F66\u6B21 \xF7 12\u3002"})}
        ${T("\u603B\u6536\u5165\u5229\u6DA6",c.totalProfit,{tone:"primary",sub:`\u6708\u5747 \xA5${m(c.totalProfit/12)}`,help:"\u6BCF\u8F66\u5229\u6DA6 = \u5230\u7AD9\u6536\u5165 + \u53D1\u7AD9\u73B0\u4ED8 \u2212 \u9001\u8D27 \u2212 \u8D54\u507F \u2212 \u8F66\u8FD0\u4EF7 \u2212 \u4E34\u65F6\u52A0\u4EF7\uFF0C\u5168\u5E74\u76F8\u52A0\u3002"})}
        ${T(`\u53D1\u7AD9\u5E94\u6536\u5165\u5229\u6DA6\uFF08${K(c)}%\uFF09`,c.fazhanIncome,{tone:"secondary",sub:`\u6708\u5747 \xA5${m(c.fazhanIncome/12)}`,help:"\u603B\u6536\u5165\u5229\u6DA6\u6309\u53D1\u7AD9\u6BD4\u4F8B\u5206\uFF0C\u4E8F\u635F\u540C\u6BD4\u4F8B\u5206\u62C5\uFF1B\u53EF\u6309\u5E74\u5EA6+\u7EBF\u8DEF\u5355\u72EC\u914D\u3002"})}
        ${T(`\u5230\u7AD9\u5E94\u6536\u5165\u5229\u6DA6\uFF08${100-K(c)}%\uFF09`,c.daozhanIncome,{tone:"primary",sub:`\u6708\u5747 \xA5${m(c.daozhanIncome/12)}`,help:"\u603B\u6536\u5165\u5229\u6DA6\u6309\u5230\u7AD9\u6BD4\u4F8B\u5206\uFF0C\u4E8F\u635F\u540C\u6BD4\u4F8B\u5206\u62C5\u3002"})}
        ${T("\u603B\u6C34\u5206",c.shuifen,{tone:"secondary",sub:`\u6708\u5747 \xA5${m(c.shuifen/12)}`,help:"\u6BCF\u8F66\u6C34\u5206 = \u53D1\u7AD9\u521D\u8BA1 \u2212 \u5230\u7AD9\u6536\u5165\uFF0C\u5230\u7AD9\u8D85\u521D\u8BA1\u8BB00\uFF1B\u6BCF\u6708\u76F8\u52A0\uFF0C\u5E74\u5EA6\u7D2F\u79EF\u3002"})}
        ${T("\u7D2F\u8BA1\u8D54\u507F",c.compensationAll,{tone:"error",sub:`\u6708\u5747 \xA5${m(c.compensationAll/12)}`,help:"\u03A3(\u9001\u8D27 + \u8D54\u507F)\uFF0C\u5168\u5E74\u76F8\u52A0\u3002"})}
      </div>
      <div class="help-text">\u6BCF\u6708\u5229\u6DA6</div>
      <div class="bars small">${H}</div>
      <div class="bars-axis"><span>1\u6708</span><span>6\u6708</span><span>12\u6708</span></div>
    </section>`}const Zt=[["\u4EAC","\u5317\u4EAC","b"],["\u6D25","\u5929\u6D25","tj"],["\u5180","\u6CB3\u5317","hj"],["\u664B","\u5C71\u897F","sj"],["\u8499","\u5185\u8499\u53E4","nm"],["\u8FBD","\u8FBD\u5B81","l"],["\u5409","\u5409\u6797","j"],["\u9ED1","\u9ED1\u9F99\u6C5F","h"],["\u6CAA","\u4E0A\u6D77","sh"],["\u82CF","\u6C5F\u82CF","js"],["\u6D59","\u6D59\u6C5F","z"],["\u7696","\u5B89\u5FBD","aw"],["\u95FD","\u798F\u5EFA","fm"],["\u8D63","\u6C5F\u897F","jg"],["\u9C81","\u5C71\u4E1C","sl"],["\u8C6B","\u6CB3\u5357","hy"],["\u9102","\u6E56\u5317","hey"],["\u6E58","\u6E56\u5357","hx"],["\u7CA4","\u5E7F\u4E1C","gy"],["\u6842","\u5E7F\u897F","g"],["\u743C","\u6D77\u5357","hq"],["\u6E1D","\u91CD\u5E86","cy"],["\u5DDD","\u56DB\u5DDD","sc"],["\u8D35","\u8D35\u5DDE","g"],["\u4E91","\u4E91\u5357","y"],["\u85CF","\u897F\u85CF","xz"],["\u9655","\u9655\u897F","s"],["\u7518","\u7518\u8083","g"],["\u9752","\u9752\u6D77","q"],["\u5B81","\u5B81\u590F","n"],["\u65B0","\u65B0\u7586","x"],["\u6E2F","\u9999\u6E2F","xg"],["\u6FB3","\u6FB3\u95E8","a"],["\u53F0","\u53F0\u6E7E","t"]],Gt="ABCDEFGHIJKLMNOPQRSTUVWXYZ".split("");function Et(e){const t=String(e||"").toUpperCase().replace(/[^\u4e00-\u9fa5A-Z0-9]/g,""),s=t.match(/^([\u4e00-\u9fa5][A-Z])([A-Z0-9]*)$/);return s?{seg1:s[1],seg2:s[2]}:{seg1:"",seg2:t}}const Jt=e=>((e.plateSeg1||"").trim()+(e.plateSeg2||"").trim()).toUpperCase();function O(){const e=a.settings,t=a.config,s=R(),n=o=>s.includes(o)?o:"",l=jt();return{date:t.lastEntryDate||a.today,departureStation:n((l==null?void 0:l.departureStation)||t.lastEntryDepartureStation||e.defaultDepartureStation||""),arrivalStation:n((l==null?void 0:l.arrivalStation)||t.lastEntryArrivalStation||e.defaultArrivalStation||""),plateSeg1:Et(a.recentPlates[0]).seg1||"",plateSeg2:"",vehicle:e.defaultVehicle||"",tonnage:e.defaultTonnage||"",arrivalIncome:"",departureCash:"",freight:"",tempSurcharge:"",inKindCompensation:"",compensation:"",initialCalc:""}}const Qt=()=>({date:"",departureStation:"",arrivalStation:"",plateSeg1:"",plateSeg2:"",vehicle:"",tonnage:"",arrivalIncome:"",departureCash:"",freight:"",tempSurcharge:"",inKindCompensation:"",compensation:"",initialCalc:""}),Xt=/^\d+(\.\d{0,2})?$/,k=e=>{const t=Number(String(e!=null?e:"").replace(/[^\d.]/g,""));return isNaN(t)?0:t};function te(e){const t={};(!e.date||e.date.length!==10)&&(t.date="\u65E5\u671F\u683C\u5F0F\u5EFA\u8BAE\u4E3A YYYY-MM-DD"),e.departureStation.trim()||(t.departureStation="\u8BF7\u9009\u62E9\u53D1\u7AD9\uFF08\u5148\u5230\u8BBE\u7F6E-\u7AD9\u70B9\u5EFA\u597D\uFF09"),e.arrivalStation.trim()||(t.arrivalStation="\u8BF7\u9009\u62E9\u5230\u7AD9\uFF08\u5148\u5230\u8BBE\u7F6E-\u7AD9\u70B9\u5EFA\u597D\uFF09"),e.vehicle.trim()||(t.vehicle="\u8BF7\u586B\u5199\u8F66\u578B"),!(e.plateSeg1||"").trim()&&!(e.plateSeg2||"").trim()?t.plate="\u8BF7\u586B\u5199\u8F66\u724C":(!/^[\u4e00-\u9fa5][A-Za-z]$/.test((e.plateSeg1||"").trim())||!/^[A-Za-z0-9]{3,6}$/.test((e.plateSeg2||"").trim()))&&(t.plate="\u8F66\u724C\u683C\u5F0F\u4E0D\u6B63\u786E\uFF0C\u7B2C\u4E00\u6BB5\u5982\u4E91A\uFF0C\u7B2C\u4E8C\u6BB5\u5B57\u6BCD+\u6570\u5B57");const s=(n,l,o)=>{var f;const p=String((f=e[n])!=null?f:"").trim();l&&!p?t[n]=o:p&&!Xt.test(p)&&(t[n]="\u91D1\u989D\u683C\u5F0F\u5E94\u4E3A\u6570\u5B57\uFF0C\u6700\u591A\u4FDD\u7559\u4E24\u4F4D\u5C0F\u6570")};return s("arrivalIncome",!0,"\u8BF7\u586B\u5199\u5230\u7AD9\u6536\u5165"),s("freight",!0,"\u8BF7\u586B\u5199\u8F66\u8FD0\u4EF7"),s("tempSurcharge",!1),s("departureCash",!1),s("inKindCompensation",!1),s("compensation",!1),s("initialCalc",!1),e.tonnage.trim()||(t.tonnage="\u8BF7\u586B\u5199\u5428\u4F4D"),t}function C(e,t,s,n){return`<label class="field">${d(e)}${t}
    ${s?`<span class="err-text">${d(s)}</span>`:n?`<span class="help-text">${d(n)}</span>`:""}</label>`}function gt(e){const t=k(e.arrivalIncome)+k(e.departureCash)-k(e.inKindCompensation)-k(e.compensation)-k(e.freight)-k(e.tempSurcharge),s=String(e.initialCalc).trim()?k(e.initialCalc):t,n=Math.max(s-k(e.arrivalIncome),0);return{profit:t,suggested:t,shuifen:n}}async function ee(e){const t=a.entry;t.form||(t.form=O());const s=t.form,n=t.errors,l=R(),o=(i,v,c,h)=>`<select data-entry="${i}" class="${n[i]?"err":""}">
      <option value="">${d(h)}</option>
      ${v.map(w=>`<option value="${d(w)}" ${w===c?"selected":""}>${d(w)}</option>`).join("")}</select>`,p=(i,v)=>`<input data-entry="${i}" inputmode="decimal" placeholder="${v}" value="${d(s[i])}" class="${n[i]?"err":""}">`,f=gt(s);let r=[];try{const i=a.today?new Date(a.today+"T00:00:00"):new Date,v=w=>`${w.getFullYear()}-${M(w.getMonth()+1)}-${M(w.getDate())}`,c=new Date(i);c.setDate(c.getDate()-120);const h=new Date(i);h.setDate(h.getDate()+31),r=(await y("get_range_trips",{start:v(c),end:v(h)})).filter(w=>!w.isDeleted).sort((w,P)=>P.date.localeCompare(w.date)||String(P.updatedAt||"").localeCompare(String(w.updatedAt||""))).slice(0,12)}catch{r=[]}const u=r.map(i=>{const v=j(i);return`<div class="recent-row" data-action="entry-recent" data-id="${d(i.id)}">
      <span class="recent-main">${d(i.date.slice(5))}&ensp;${d(i.plate)}&ensp;${d(i.departureStation)}\u2192${d(i.arrivalStation)}</span>
      <b class="${v<0?"neg":"pos"}">\xA5${m(v)}</b></div>`}).join("");e.innerHTML=`
    <div class="page-head"><div><h1>\u5F55\u5165</h1>
      <div class="sub">${t.editingId?"\u6B63\u5728\u4FEE\u6539\u4E00\u8F66":"\u8BB0\u6BCF\u8F66"} \xB7 ${a.curY}\u5E74${a.curM}\u6708</div></div></div>
    <section class="card entry-card">
      <div class="two-col entry-top">
        ${C("\u65E5\u671F",`<input type="text" readonly data-datepick="entry" data-date-value="${d(s.date)}" value="${d(tt(s.date))}" class="${n.date?"err":""}">`,n.date)}
        <div class="field">\u8F66\u724C\uFF08\u5206\u4E24\u6BB5\uFF09
          <div class="plate-row">
            <div class="plate-seg1-wrap">
              <input data-entry="plateSeg1" placeholder="\u4E91A" value="${d(s.plateSeg1)}"
                class="plate-seg1 ${n.plate?"err":""}" autocomplete="off">
              <div id="plate-pop" class="plate-pop hidden"></div>
            </div>
            <span class="plate-dot">\xB7</span>
            <input data-entry="plateSeg2" placeholder="\u5B57\u6BCD+\u6570\u5B57" value="${d(s.plateSeg2)}"
              class="plate-seg2 ${n.plate?"err":""}" autocomplete="off">
          </div>
          ${n.plate?`<span class="err-text">${d(n.plate)}</span>`:`<span class="plate-prev" id="plate-prev">\u8F66\u724C\uFF1A${d(s.plateSeg1||"\uFF1F")}\xB7${d((s.plateSeg2||"\uFF1F").toUpperCase())}</span>`}
        </div>
      </div>
      <div class="two-col">
        ${C("\u53D1\u7AD9",o("departureStation",l,s.departureStation,"\u8BF7\u9009\u62E9\u53D1\u7AD9"),n.departureStation)}
        ${C("\u5230\u7AD9",o("arrivalStation",l,s.arrivalStation,"\u8BF7\u9009\u62E9\u5230\u7AD9"),n.arrivalStation)}
      </div>
      <div class="two-col">
        ${C("\u8F66\u578B",o("vehicle",a.settings.vehicles,s.vehicle,"\u8BF7\u9009\u62E9\u8F66\u578B"),n.vehicle)}
        ${C("\u5428\u4F4D",o("tonnage",a.settings.tonnages,s.tonnage,"\u8BF7\u9009\u62E9\u5428\u4F4D"),n.tonnage)}
      </div>
      <div class="two-col">
        ${C("\u8F66\u8FD0\u4EF7",p("freight","\u8BF7\u8F93\u5165\u8F66\u8FD0\u4EF7"),n.freight)}
        ${C("\u4E34\u65F6\u52A0\u4EF7\uFF08\u9009\u586B\uFF09",p("tempSurcharge","\u8D85\u91CD/\u4E34\u65F6\u52A0\u8FD0\u8D39"),n.tempSurcharge)}
      </div>
      <div class="two-col">
        ${C("\u53D1\u7AD9\u521D\u8BA1\uFF08\u53D1\u7AD9\u7EDF\u8BA1\u6BDB\u5229\uFF09",p("initialCalc","\u9009\u586B\uFF0C\u7559\u7A7A=\u5EFA\u8BAE\u503C"),n.initialCalc)}
        ${C("\u53D1\u7AD9\u73B0\u4ED8",p("departureCash","\u9009\u586B"),n.departureCash)}
      </div>
      <div class="two-col">
        ${C("\u9001\u8D27",p("inKindCompensation","\u8BF7\u8F93\u5165\u9001\u8D27"),n.inKindCompensation)}
        ${C("\u8D54\u507F",p("compensation","\u8BF7\u8F93\u5165\u8D54\u507F"),n.compensation)}
      </div>
      ${C("\u5230\u7AD9\u6536\u5165\uFF08\u6536\u5230\u7684\u5B9E\u6BDB\u5229\uFF09",p("arrivalIncome","\u8BF7\u8F93\u5165\u5230\u7AD9\u6536\u5165"),n.arrivalIncome)}
      <div class="entry-preview" id="entry-preview">
        \u672C\u8F66\u5229\u6DA6 <b class="${f.profit<0?"neg":"pos"}">\xA5${m(f.profit)}</b>
        \xB7 \u6C34\u5206 <b class="green">\xA5${m(f.shuifen)}</b>
      </div>
      <div class="btn-row">
        <button class="btn primary" data-action="entry-save" ${t.saving?"disabled":""}>${t.saving?"\u4FDD\u5B58\u4E2D...":t.editingId?"\u4FDD\u5B58\u4FEE\u6539":"\u4FDD\u5B58\u8BB0\u5F55"}</button>
        <button class="btn green" data-action="entry-new">\u65B0\u589E</button>
        <button class="btn" data-action="entry-clear">\u6E05\u7A7A</button>
      </div>
      ${t.editingId?`<div class="entry-link-row">
        <button class="link-btn danger" data-action="entry-delete">\u5220\u9664\u8BB0\u5F55</button>
        <button class="link-btn" data-action="entry-exit">\u9000\u51FA\u7F16\u8F91</button></div>`:""}
    </section>
    <section class="card grow recent-card">
      <div class="toolbar"><h2>\u6700\u8FD1\u5F55\u5165</h2><span class="extra">${r.length} \u6761 \xB7 \u70B9\u4E00\u6761\u8FDB\u7F16\u8F91</span></div>
      <div class="recent-list" id="recent-list">${u||'<div class="recent-empty">\u6682\u65E0\u6700\u8FD1\u5F55\u5165\uFF0C\u4FDD\u5B58\u4E00\u8F66\u540E\u663E\u793A\u5728\u8FD9\u91CC</div>'}</div>
    </section>`,requestAnimationFrame(ft),[120,500,1200].forEach(i=>setTimeout(ft,i))}function ft(){const e=document.getElementById("recent-list");if(!e)return;const t=[...e.querySelectorAll(".recent-row")];if(!t.length)return;const n=Math.max(1,Math.min(t.length,Math.floor(e.clientHeight/40)));t.forEach((l,o)=>{l.style.display=o<n?"":"none"})}window.addEventListener("resize",ft);async function ae(e){var l,o,p,f,r;const t=await y("get_trip",{id:e});if(!t){g("\u672A\u627E\u5230\u8981\u7F16\u8F91\u7684\u8BB0\u5F55\uFF0C\u53EF\u80FD\u5DF2\u88AB\u5220\u9664","error");return}const s=R(),n=Et(t.plate);a.entry.editingId=e,a.entry.errors={},a.entry.form={date:t.date,departureStation:(s.includes(t.departureStation),t.departureStation),arrivalStation:(s.includes(t.arrivalStation),t.arrivalStation),plateSeg1:n.seg1,plateSeg2:n.seg2,vehicle:t.vehicle,tonnage:t.tonnage,arrivalIncome:String((l=t.arrivalIncome)!=null?l:""),departureCash:String((o=t.departureCash)!=null?o:""),freight:String((p=t.freight)!=null?p:""),tempSurcharge:t.tempSurcharge?String(t.tempSurcharge):"",inKindCompensation:String((f=t.inKindCompensation)!=null?f:""),compensation:String((r=t.compensation)!=null?r:""),initialCalc:t.initialCalc?String(t.initialCalc):""},a.page="entry",$()}async function se(){const e=a.entry,t=e.form;if(e.errors=te(t),Object.keys(e.errors).length){g("\u4FDD\u5B58\u5931\u8D25\uFF0C\u8BF7\u5148\u8865\u5168\u5FC5\u586B\u9879\u5E76\u4FEE\u6B63\u8F93\u5165\u683C\u5F0F","error"),$();return}if(e.saving)return;e.saving=!0,$();const s=gt(t),n={id:e.editingId||"",date:t.date,departureStation:t.departureStation,arrivalStation:t.arrivalStation,vehicle:t.vehicle,plate:Jt(t),arrivalIncome:k(t.arrivalIncome),departureCash:k(t.departureCash),freight:k(t.freight),tempSurcharge:k(t.tempSurcharge),inKindCompensation:k(t.inKindCompensation),compensation:k(t.compensation),initialCalc:String(t.initialCalc).trim()?k(t.initialCalc):s.suggested,tonnage:t.tonnage,createdAt:"",updatedAt:"",isDeleted:!1};try{const l=await y("save_trip",{trip:n,editingId:e.editingId}),o=!!e.editingId;e.editingId=l&&l.id||e.editingId,e.errors={},await Y(),g(a.config.webdavUser&&a.config.webdavPassword?o?"\u5DF2\u4FDD\u5B58\u4FEE\u6539":"\u8BB0\u5F55\u4FDD\u5B58\u6210\u529F":"\u5DF2\u4FDD\u5B58\u5230\u672C\u5730\uFF08\u672A\u914D\u7F6E WebDAV\uFF0C\u6682\u65E0\u6CD5\u540C\u6B65\uFF09","success"),B(!0)}catch(l){g("\u4FDD\u5B58\u5931\u8D25\uFF1A"+l,"error")}finally{e.saving=!1,$()}}async function ne(e){const t=a.dash,[s,n]=mt(t.year,t.month);let o=[...(await y("get_range_trips",{start:s,end:n})).filter(i=>!i.isDeleted)];t.dep&&(o=o.filter(i=>i.departureStation===t.dep)),t.arr&&(o=o.filter(i=>i.arrivalStation===t.arr)),t.vehicle&&(o=o.filter(i=>i.vehicle===t.vehicle)),t.plate&&(o=o.filter(i=>(i.plate||"").toUpperCase().includes(t.plate.toUpperCase()))),t.onlyLoss&&(o=o.filter(i=>j(i)<0)),o.sort((i,v)=>t.sort==="profit"?j(v)-j(i):v.date.localeCompare(i.date)||String(v.updatedAt||"").localeCompare(String(i.updatedAt||"")));const p=E(o),f=[...new Set([...a.years,a.curY])].sort((i,v)=>v-i),r='<option value="">\u5168\u90E8\u7EBF\u8DEF</option>'+F().map(i=>`<option value="${d(i.id)}" ${i.id===t.routeId?"selected":""}>${d(i.departureStation)}\u2192${d(i.arrivalStation)}</option>`).join(""),u=i=>{if(a.dash.expandId!==i.id)return"";const v=(h,w)=>`<input data-edit="${h}" inputmode="decimal" value="${d(w)}">`,c=(h,w,P)=>`<select data-edit="${h}">${w.map(H=>`<option value="${d(H)}" ${H===P?"selected":""}>${d(H)}</option>`).join("")}</select>`;return`<tr class="edit-row"><td colspan="14">
      <div class="edit-grid">
        <label class="field">\u65E5\u671F<input type="text" readonly data-datepick="edit" data-edit="date" data-date-value="${d(i.date)}" value="${d(tt(i.date))}"></label>
        <label class="field">\u53D1\u7AD9${c("departureStation",R(),i.departureStation)}</label>
        <label class="field">\u5230\u7AD9${c("arrivalStation",R(),i.arrivalStation)}</label>
        <label class="field">\u8F66\u724C<input data-edit="plate" value="${d(i.plate)}"></label>
        <label class="field">\u8F66\u578B${c("vehicle",a.settings.vehicles,i.vehicle)}</label>
        <label class="field">\u5428\u4F4D${c("tonnage",a.settings.tonnages,i.tonnage)}</label>
        <label class="field">\u8F66\u8FD0\u4EF7${v("freight",i.freight)}</label>
        <label class="field">\u4E34\u65F6\u52A0\u4EF7${v("tempSurcharge",i.tempSurcharge||0)}</label>
        <label class="field">\u53D1\u7AD9\u521D\u8BA1${v("initialCalc",i.initialCalc)}</label>
        <label class="field">\u53D1\u7AD9\u73B0\u4ED8${v("departureCash",i.departureCash)}</label>
        <label class="field">\u9001\u8D27${v("inKindCompensation",i.inKindCompensation)}</label>
        <label class="field">\u8D54\u507F${v("compensation",i.compensation)}</label>
        <label class="field">\u5230\u7AD9\u6536\u5165${v("arrivalIncome",i.arrivalIncome)}</label>
      </div>
      <div class="btn-row">
        <button class="btn primary small" data-action="dash-edit-save" data-id="${d(i.id)}">\u4FDD\u5B58\u4FEE\u6539</button>
        <button class="btn danger small" data-action="dash-edit-delete" data-id="${d(i.id)}">\u5220\u9664</button>
        <button class="btn small" data-action="dash-edit-cancel">\u53D6\u6D88</button>
      </div>
      <div class="help-text">\u4FDD\u5B58\u540E\u8BE5\u8F66\u5229\u6DA6\u3001\u6C34\u5206\u4E0E\u62A5\u8868\u6C47\u603B\u81EA\u52A8\u91CD\u7B97\uFF08\u540C\u4E00\u4EFD\u6570\u636E\uFF09\u3002</div>
    </td></tr>`};e.innerHTML=`
    <div class="page-head"><div><h1>\u4EEA\u8868\u76D8</h1><div class="sub">\u67E5\u6BCF\u8F66/\u6BCF\u6708\u6D41\u6C34\uFF0C\u70B9\u4E00\u884C\u5C55\u5F00\u4FEE\u6539</div></div></div>
    <section class="card filter-card">
      <div class="filter-grid">
        <label class="field">\u7EBF\u8DEF<select data-dash="routeId">${r}</select></label>
        <label class="field">\u53D1\u7AD9<select data-dash="dep">${it(R(),t.dep,"\u5168\u90E8\u53D1\u7AD9")}</select></label>
        <label class="field">\u5230\u7AD9<select data-dash="arr">${it(R(),t.arr,"\u5168\u90E8\u5230\u7AD9")}</select></label>
        <label class="field">\u5E74\u4EFD<select data-dash="year">${f.map(i=>`<option value="${i}" ${i===t.year?"selected":""}>${i}\u5E74</option>`).join("")}</select></label>
        <label class="field">\u6708\u4EFD<select data-dash="month">${Array.from({length:12},(i,v)=>v+1).map(i=>`<option value="${i}" ${i===t.month?"selected":""}>${M(i)}\u6708</option>`).join("")}</select></label>
        <label class="field">\u8F66\u578B<select data-dash="vehicle">${it(a.settings.vehicles,t.vehicle,"\u5168\u90E8\u8F66\u578B")}</select></label>
        <div class="filter-row2">
          <label class="field plate-field">\u8F66\u724C<input data-dash="plate" placeholder="\u8F66\u724C\u5173\u952E\u5B57" value="${d(t.plate)}"></label>
          <div class="field sort-field">\u6392\u5E8F
            <div class="chip-row nowrap">
              <button class="chip ${t.sort==="date"?"active":""}" data-action="dash-sort" data-sort="date">\u6309\u65E5\u671F</button>
              <button class="chip ${t.sort==="profit"?"active":""}" data-action="dash-sort" data-sort="profit">\u6309\u5229\u6DA6</button>
              <button class="chip ${t.onlyLoss?"active":""}" data-action="dash-only-loss">\u53EA\u770B\u4E8F\u635F</button>
            </div>
          </div>
        </div>
      </div>
    </section>
    <section class="card grow">
      <div class="toolbar"><h2>\u67E5\u8BE2\u7ED3\u679C\u6C47\u603B</h2><span class="extra">${t.year}\u5E74${t.month}\u6708 \xB7 ${p.totalTrips} \u8F66</span></div>
      ${At(p)}
      ${Rt(p)}
      <div class="scroll-y">${Lt(o,"dash-row",u,"dash")}</div>
    </section>`}let N={trips:[],mode:"month",year:0,month:0};async function ie(e){const t=a.report,s=t.mode==="year",[n,l]=s?[`${t.year}-01-01`,`${t.year}-12-31`]:mt(t.year,t.month),o=(await y("get_range_trips",{start:n,end:l})).filter(r=>!r.isDeleted).sort((r,u)=>r.date.localeCompare(u.date));N={trips:o,mode:t.mode,year:t.year,month:t.month};const p=E(o);let f="";if(s){let r=0;f=`<div class="help-text">\u6BCF\u6708\u660E\u7EC6</div>
      <div class="table-wrap"><table class="trips">
        <thead><tr><th>\u6708\u4EFD</th><th>\u8F66\u6B21</th><th>\u603B\u6536\u5165\u5229\u6DA6</th><th>\u5F53\u6708\u6C34\u5206</th><th>\u7D2F\u79EF\u6C34\u5206</th></tr></thead>
        <tbody>${Array.from({length:12},(i,v)=>{const c=E(o.filter(h=>Number(h.date.slice(5,7))===v+1));return r+=c.shuifen,`<tr><td>${v+1}\u6708</td><td class="r">${c.totalTrips}</td>
        <td class="r ${c.totalProfit<0?"neg":"pos"}">${m(c.totalProfit)}</td>
        <td class="r">${m(c.shuifen)}</td><td class="r">${m(r)}</td></tr>`}).join("")}</tbody>
        <tfoot><tr><td>\u5168\u5E74\u5408\u8BA1</td><td class="r">${p.totalTrips}</td>
          <td class="r ${p.totalProfit<0?"neg":"pos"}">${m(p.totalProfit)}</td>
          <td class="r">${m(p.shuifen)}</td><td class="r">${m(p.shuifen)}</td></tr></tfoot>
      </table></div>`}e.innerHTML=`
    <div class="page-head"><div><h1>\u62A5\u8868</h1><div class="sub">${s?`${t.year}\u5E74\u5168\u5E74`:`${t.year}\u5E74${t.month}\u6708`}</div></div>
      <div class="btn-row head-btns">
        <button class="btn small" data-action="report-print">\u6253\u5370</button>
        <button class="btn small" data-action="report-csv">\u5BFC\u51FACSV</button>
      </div>
    </div>
    <section class="card grow">
      <div class="report-switch">
        <button class="chip ${s?"":"active"}" data-action="report-mode" data-mode="month">\u6708\u5EA6\u62A5\u8868</button>
        <button class="chip ${s?"active":""}" data-action="report-mode" data-mode="year">\u5E74\u5EA6\u603B\u62A5\u8868</button>
        <span class="period-nav">
          <button class="btn small" data-action="report-prev">\u2039</button>
          <b>${s?t.year+"\u5E74":`${t.year}\u5E74${t.month}\u6708`}</b>
          <button class="btn small" data-action="report-next">\u203A</button>
        </span>
      </div>
      ${Rt(p)}
      ${At(p)}
      <div class="scroll-y">
        ${f}
        <div class="help-text">\u8BB0\u5F55\u660E\u7EC6\uFF08\u70B9\u4E00\u884C\u8FDB\u7F16\u8F91\uFF0C\u5DE6\u53F3\u6ED1\u52A8\u770B\u5168\uFF09</div>
        ${Lt(o,"report-row",null,"report")}
      </div>
    </section>`}function vt(){const{mode:e,year:t,month:s}=N;return e==="year"?`${t}\u5E74\u5E74\u5EA6\u603B\u62A5\u8868`:`${t}\u5E74${s}\u6708\u62A5\u8868`}function oe(){const e=N.trips,t=E(e),s=(o,p)=>`<td style="padding:5px 8px;border:1px solid #c5c5d3;${p?"text-align:right;":""}">${o}</td>`,n=e.map((o,p)=>{const f=j(o);return`<tr style="background:${p%2?"#f6f9ff":"#fff"}">
      ${s(d(o.date))}${s(d(o.departureStation))}${s(d(o.arrivalStation))}
      ${s(d(o.plate))}${s(d(o.vehicle))}
      ${s(m(o.freight),1)}${s(m(o.tempSurcharge),1)}${s(m(o.initialCalc),1)}
      ${s(m(o.departureCash),1)}${s(m(o.inKindCompensation),1)}${s(m(o.compensation),1)}
      ${s(m(o.arrivalIncome),1)}
      <td style="padding:5px 8px;border:1px solid #c5c5d3;text-align:right;color:${f<0?"#ba1a1a":"#123a8f"};font-weight:700">${f<0?"\u4E8F\u635F ":""}${m(f)}</td>
      ${s(m(et(o)),1)}</tr>`}).join("");let l="";if(N.mode==="year"){let o=0;const p=Array.from({length:12},(f,r)=>{const u=E(e.filter(i=>Number(i.date.slice(5,7))===r+1));return o+=u.shuifen,`<tr>${s(r+1+"\u6708")}${s(u.totalTrips,1)}${s(m(u.totalProfit),1)}${s(m(u.shuifen),1)}${s(m(o),1)}</tr>`}).join("");l=`<h2 style="font-size:15px">\u6BCF\u6708\u660E\u7EC6</h2>
      <table style="width:100%;border-collapse:collapse;font-size:12px">
      <thead><tr>${["\u6708\u4EFD","\u8F66\u6B21","\u603B\u6536\u5165\u5229\u6DA6","\u5F53\u6708\u6C34\u5206","\u7D2F\u79EF\u6C34\u5206"].map(f=>`<th style="background:#dce9ff;padding:5px 8px;border:1px solid #c5c5d3;text-align:left">${f}</th>`).join("")}</tr></thead>
      <tbody>${p}</tbody>
      <tfoot><tr>${s("\u5168\u5E74\u5408\u8BA1")}${s(t.totalTrips,1)}${s(m(t.totalProfit),1)}${s(m(t.shuifen),1)}${s(m(t.shuifen),1)}</tr></tfoot></table>`}return`<div style="font-family:-apple-system,'PingFang SC','Microsoft YaHei';padding:20px;color:#16233f">
    <h1 style="font-size:18px;text-align:center">\u7269\u6D41\u7AD9\u70B9\u8D26\u672C \xB7 ${vt()}</h1>
    <p style="font-size:12px;color:#666;text-align:center">${d(a.settings.stationName||"")} | \u751F\u6210\u65F6\u95F4\uFF1A${new Date().toLocaleString("zh-CN")}</p>
    <p style="font-size:13px">\u603B\u8F66\u6B21 ${t.totalTrips} \xB7 \u603B\u6536\u5165\u5229\u6DA6 \xA5${m(t.totalProfit)} \xB7
      \u8F66\u8FD0\u4EF7\uFF08\u542B\u4E34\u65F6\u52A0\u4EF7\uFF09\xA5${m(t.freight)} \xB7 \u9001\u8D27\u8D54\u507F \xA5${m(t.compensationAll)} \xB7
      \u53D1\u7AD9\u603B\u73B0\u4ED8 \xA5${m(t.departureCash)} \xB7 \u6C34\u5206 \xA5${m(t.shuifen)} \xB7
      \u53D1\u7AD9\u5E94 \xA5${m(t.fazhanIncome)} \xB7 \u5230\u7AD9\u5E94 \xA5${m(t.daozhanIncome)} \xB7
      \u4E8F\u635F ${t.lossTrips} \u8F66 \xA5${m(t.lossTotal)}</p>
    ${t.overTrips?`<p style="background:#fff8e1;border:1px solid #f59e0b;padding:8px">\u26A0 ${t.overTrips} \u8F66\u5230\u7AD9\u8D85\u521D\u8BA1\uFF0C\u8D85\u51FA\u5408\u8BA1 \xA5${m(t.overTotal)}</p>`:""}
    ${l}
    <h2 style="font-size:15px">\u8BB0\u5F55\u660E\u7EC6</h2>
    <table style="width:100%;border-collapse:collapse;font-size:12px">
      <thead><tr>${ht.map(o=>`<th style="background:#dce9ff;padding:5px 8px;border:1px solid #c5c5d3;text-align:left">${o}</th>`).join("")}</tr></thead>
      <tbody>${n}</tbody>
      <tfoot><tr>${s(`\u5408\u8BA1\uFF08${t.totalTrips}\u8F66\uFF09`)}${s("")}${s("")}${s("")}${s("")}
        ${s(m(t.freightBase),1)}${s(m(t.tempSurcharge),1)}${s("",1)}${s(m(t.departureCash),1)}
        ${s("",1)}${s("",1)}${s(m(t.arrivalIncome),1)}${s(m(t.totalProfit),1)}${s(m(t.shuifen),1)}</tr></tfoot>
    </table></div>`}const re=[["basic","\u57FA\u7840"],["lineStation","\u7EBF\u8DEF\u7AD9\u70B9"],["about","\u5173\u4E8E"]];function le(){return`<div class="chip-row scroll settings-tabs">${re.map(([e,t])=>`<button class="chip ${a.settingsTab===e?"active":""}" data-action="settings-tab" data-tab="${e}">${t}</button>`).join("")}</div>`}function ce(){var v;const e=a.settings,t=a.config;a.syncForm||(a.syncForm={...t});const s=a.syncForm,n=(v=z(e.fazhanRate))!=null?v:z(e.fazhanRevenueRate),l=n==null?"":Math.round(n*1e4)/100,o=Array.from({length:8},(c,h)=>a.curY-h),p=e.fazhanRevenueRateByYearAndRoute||{},f=[];Object.keys(p).sort().reverse().forEach(c=>Object.keys(p[c]).sort().forEach(h=>f.push({year:c,route:h,rate:p[c][h]})));const r=e.lastSyncTime?e.lastSyncTime.replace("T"," ").slice(0,19):"\u5C1A\u672A\u540C\u6B65",u=s.webdavUrl==="https://dav.jianguoyun.com/dav/"?"jianguoyun":s.webdavUrl==="https://dav.infini-cloud.net/dav/"?"infinicloud":"custom",i=a.backups;return`
  <section class="card">
    <div class="toolbar"><h2>\u57FA\u7840</h2></div>
    ${C("\u7AD9\u70B9\u540D\u79F0",`<input id="station-name" placeholder="\u8BF7\u8F93\u5165\u4F60\u7684\u7AD9\u70B9\u540D\u79F0" value="${d((e.stationName||"").trim()==="\u9ED8\u8BA4\u7AD9\u70B9"?"":e.stationName)}">`,"",(e.stationName||"").trim()?"":"\u9996\u6B21\u4F7F\u7528\u5148\u586B\u4F60\u81EA\u5DF1\u7684\u7AD9\u70B9\u540D\u79F0\uFF0C\u522B\u4EBA\u62FF\u53BB\u7528\u586B\u4ED6\u4EEC\u81EA\u5DF1\u7684\u3002")}
    <div class="field">\u53D1\u7AD9\u5E94\u6536\u5165\u6BD4\u4F8B\uFF08\u5230\u7AD9\u81EA\u52A8\u8865\u6EE1\uFF09
      <div class="add-row rate-row">
        <input id="global-rate" inputmode="decimal" placeholder="\u8BF7\u8F93\u5165\u53D1\u7AD9\u6BD4\u4F8B" value="${l}">
        <span class="rate-suffix">\u53D1\u7AD9 % \xB7 \u5230\u7AD9 <b id="daozhan-rate">${l===""?"\u2014":100-l}</b>%</span>
      </div>
      <span class="help-text">\u4E8F\u635F\u540C\u6BD4\u4F8B\u5206\u62C5\uFF1B\u6CA1\u914D\u5355\u72EC\u6BD4\u4F8B\u7684\u7EBF\u8DEF\u7528\u8FD9\u4E2A\u5168\u5C40\u6BD4\u4F8B\u515C\u5E95\u3002</span>
    </div>
    <div class="btn-row">
      <button class="btn primary small" data-action="save-basic">\u4FDD\u5B58\u7AD9\u70B9\u4E0E\u6BD4\u4F8B</button>
    </div>
    <div class="section-title">\u6309\u5E74\u5EA6+\u7EBF\u8DEF\u5355\u72EC\u914D\u6BD4\u4F8B\uFF08%\uFF09</div>
    <div class="help-text"><b>\u5355\u72EC\u6BD4\u4F8B\u4F18\u5148\uFF1A</b>\u914D\u4E86\u5E74\u5EA6+\u7EBF\u8DEF\u6BD4\u4F8B\u7684\uFF0C\u6309\u5355\u72EC\u6BD4\u4F8B\u7B97\uFF1B\u6CA1\u914D\u7684\uFF0C\u7528\u4E0A\u9762\u7684\u5168\u5C40\u6BD4\u4F8B\u515C\u5E95\u3002</div>
    <div class="filter-grid">
      <label class="field">\u5E74\u4EFD<select id="rate-year">${o.map(c=>`<option value="${c}">${c}\u5E74</option>`).join("")}</select></label>
      <label class="field">\u53D1\u7AD9<select id="rate-dep"><option value="">\u8BF7\u9009\u62E9</option>
        ${R().map(c=>`<option>${d(c)}</option>`).join("")}</select></label>
      <label class="field">\u5230\u7AD9<select id="rate-arr"><option value="">\u8BF7\u9009\u62E9</option>
        ${R().map(c=>`<option>${d(c)}</option>`).join("")}</select></label>
    </div>
    <label class="field">\u53D1\u7AD9\u6BD4\u4F8B%<div class="add-row rate-row">
      <input id="rate-value" inputmode="decimal" placeholder="\u8BF7\u8F93\u5165\u8BE5\u7EBF\u8DEF\u53D1\u7AD9\u6BD4\u4F8B">
      <button class="btn primary small" data-action="rate-add">\u6DFB\u52A0</button></div></label>
    ${f.length?f.map(c=>`<div class="list-row"><span>${c.year}\u5E74 ${d(c.route)}\uFF1A\u53D1\u7AD9 ${parseFloat((c.rate*100).toFixed(2))}% / \u5230\u7AD9 ${parseFloat(((1-c.rate)*100).toFixed(2))}%</span>
        <button class="btn small danger del-btn" data-action="rate-del" data-year="${c.year}" data-route="${d(c.route)}">\u5220\u9664</button></div>`).join(""):'<div class="help-text">\u6682\u672A\u5355\u72EC\u914D\u6BD4\u4F8B\uFF0C\u5168\u90E8\u7EBF\u8DEF\u7528\u4E0A\u9762\u7684\u5168\u5C40\u6BD4\u4F8B\u3002</div>'}
  </section>
  <section class="card">
    <div class="toolbar"><h2>\u540C\u6B65\u4E0E\u5907\u4EFD</h2><span class="extra">\u6700\u65B0\u540C\u6B65\uFF1A${d(r)}</span></div>
    <div class="switch-row"><span>\u81EA\u52A8\u540C\u6B65\uFF08\u524D\u53F0\u6BCF 5 \u5206\u949F\uFF09</span>
      <button class="switch ${t.autoSync?"on":""}" data-action="sync-autosync"></button></div>
    <div class="help-text">${d(a.syncMessage||"\u540C\u6B65\u7BA1\u591A\u8BBE\u5907\u4E00\u4EFD\u8D26\uFF1B\u4E91\u7AEF\u5FEB\u7167\u540C\u6B65\u524D\u81EA\u52A8\u7559\u4E00\u4EFD\u3001\u4FDD\u7559\u6700\u8FD1 5 \u4EFD\uFF1B\u672C\u5730\u5907\u4EFD\u6587\u4EF6\u79BB\u7EBF\u4FDD\u5E95\u3002")}</div>
    <div class="btn-row">
      <button class="btn primary small" data-action="sync-now">\u7ACB\u5373\u540C\u6B65</button>
      <button class="btn small" data-action="backup-export-local">\u5BFC\u51FA\u5907\u4EFD\u5230\u672C\u5730</button>
      <button class="btn small" data-action="backup-import-local">\u4ECE\u672C\u5730\u5BFC\u5165\u6062\u590D</button>
    </div>
    <div class="section-title">\u4E91\u7AEF\u5FEB\u7167\uFF0856-\u65F6\u95F4.zip\uFF09</div>
    ${i===null?'<div class="help-text">\u6B63\u5728\u8BFB\u53D6\u5FEB\u7167\u5217\u8868\u2026\uFF08\u672A\u914D\u7F6E WebDAV \u65F6\u4E3A\u7A7A\uFF09</div>':i.length===0?'<div class="help-text">\u6682\u65E0\u4E91\u7AEF\u5FEB\u7167\uFF0C\u540C\u6B65\u524D\u4F1A\u81EA\u52A8\u7559\u4E00\u4EFD\u3002</div>':i.map(c=>`<div class="list-row"><div><div class="name">${d(c.name)}</div>
          <div class="meta">${new Date(c.timeMs).toLocaleString("zh-CN")}</div></div>
          <span>
            <button class="btn small" data-action="backup-restore" data-path="${d(c.path)}" data-name="${d(c.name)}">\u6062\u590D</button>
            <button class="btn small danger" data-action="backup-delete" data-path="${d(c.path)}" data-name="${d(c.name)}">\u5220\u9664</button>
          </span></div>`).join("")}
    <div class="help-text">\u5907\u4EFD\u542B\u5168\u90E8\u5F55\u5165\u6570\u636E + \u8BBE\u7F6E\uFF0C\u4E0D\u542B WebDAV \u5BC6\u7801\u3002\u672C\u5730\u5907\u4EFD\u6587\u4EF6\u5728 Download/dj56\uFF0C\u5220\u9664\u53BB\u6587\u4EF6\u7BA1\u7406\u91CC\u5220\u3002</div>
  </section>
  <section class="card">
    <div class="dav-head" data-action="dav-toggle">
      <span><span class="dav-bar">\u258E</span><b>WebDAV \u914D\u7F6E\uFF08\u6269\u5C55\u6A21\u5F0F\uFF09</b></span>
      <span class="dav-arrow">${a.davOpen?"\u25BE":"\u25B8"}</span>
    </div>
    ${a.davOpen?`
    <div class="help-text">\u628A\u8D26\u672C\u540C\u6B65\u5230 WebDAV \u7F51\u76D8\u3002\u575A\u679C\u4E91\u5BC6\u7801\u8981\u7528\u300C\u5E94\u7528\u5BC6\u7801\u300D\uFF0C\u4E0D\u662F\u767B\u5F55\u5BC6\u7801\u3002</div>
    <label class="field">\u670D\u52A1\u5668<select id="dav-server">
      <option value="jianguoyun" ${u==="jianguoyun"?"selected":""}>\u575A\u679C\u4E91</option>
      <option value="infinicloud" ${u==="infinicloud"?"selected":""}>InfiniCLOUD</option>
      <option value="custom" ${u==="custom"?"selected":""}>\u81EA\u5B9A\u4E49</option>
    </select></label>
    ${C("WebDAV \u5730\u5740",`<input data-sync="webdavUrl" value="${d(s.webdavUrl)}">`)}
    ${C("\u8D26\u53F7\uFF08\u7528\u6237\u540D\uFF09",`<input data-sync="webdavUser" placeholder="\u8F93\u5165 WebDAV \u7528\u6237\u540D" value="${d(s.webdavUser)}">`)}
    ${C("\u5BC6\u7801",`<input type="password" data-sync="webdavPassword" placeholder="\u8F93\u5165\u5E94\u7528\u5BC6\u7801" value="${d(s.webdavPassword)}">`)}
    ${C("WebDAV \u76EE\u5F55",`<input data-sync="webdavDir" placeholder="56" value="${d(s.webdavDir||"56")}">`)}
    ${a.syncResult?`<div style="font-weight:700;color:${a.syncResult.ok?"var(--secondary)":"var(--error)"}">${d(a.syncResult.message)}</div>`:""}
    <div class="btn-row">
      <button class="btn small" data-action="sync-test">\u6D4B\u8BD5\u8FDE\u63A5</button>
      <button class="btn primary small" data-action="sync-save">\u4FDD\u5B58\u914D\u7F6E</button>
    </div>`:'<div class="help-text">\u9ED8\u8BA4\u6536\u7F29\uFF0C\u70B9\u6807\u9898\u5C55\u5F00\u586B\u8D26\u53F7\u5BC6\u7801\u3002</div>'}
  </section>`}function G(e,t,s,n){const l=!!a.lineOpen[e];return`<div class="line-block${l?" open":""}">
    <div class="dav-head line-head" data-action="line-toggle" data-key="${e}">
      <span><b>${t}</b> <span class="help-text">${s}</span></span>
      <span class="dav-arrow">${l?"\u25BE":"\u25B8"}</span>
    </div>
    ${l?`<div class="line-body">${n}</div>`:""}
  </div>`}function de(){const e=a.settings,t=F(),s=jt(),n=R().map(f=>`<option>${d(f)}</option>`).join(""),l=`
    <div class="help-text">\u5F55\u5165\u9ED8\u8BA4\u3001\u4EEA\u8868\u76D8\u7B5B\u9009\u90FD\u7528\u8FD9\u91CC\u7684\u7EBF\u8DEF\uFF1B\u8BBE\u4E00\u6761\u4E3A\u9ED8\u8BA4\uFF0C\u5F55\u5165\u4E0D\u624B\u52A8\u6362\u65F6\u53D1\u7AD9/\u5230\u7AD9\u8DDF\u7740\u9ED8\u8BA4\u7EBF\u8DEF\u8D70\u3002\u7AD9\u70B9\u5148\u5728\u300C\u7AD9\u70B9\u300D\u5757\u5EFA\u597D\u3002</div>
    <div class="two-col">
      <label class="field">\u53D1\u7AD9<select id="route-dep"><option value="">\u8BF7\u9009\u62E9\u53D1\u7AD9</option>${n}</select></label>
      <label class="field">\u5230\u7AD9<select id="route-arr"><option value="">\u8BF7\u9009\u62E9\u5230\u7AD9</option>${n}</select></label>
    </div>
    <button class="btn primary small" data-action="route-add">\u6DFB\u52A0\u7EBF\u8DEF</button>
    <div class="scroll-y line-list">
    ${t.length?t.map(f=>`<div class="list-row">
        <div><div class="name">${d(f.departureStation)} \u2192 ${d(f.arrivalStation)}</div>
        <div class="meta">${s&&f.id===s.id?"\u9ED8\u8BA4\u7EBF\u8DEF":""}</div></div>
        <span class="row-btns">
          ${s&&f.id===s.id?"":`<button class="btn small" data-action="route-default" data-id="${d(f.id)}">\u8BBE\u4E3A\u9ED8\u8BA4</button>`}
          <button class="btn small danger del-btn" data-action="route-del" data-id="${d(f.id)}">\u5220\u9664</button>
        </span></div>`).join(""):ut("\u8FD8\u6CA1\u6709\u56FA\u5B9A\u7EBF\u8DEF","\u5148\u5EFA\u7AD9\u70B9\uFF0C\u518D\u5728\u8FD9\u91CC\u6DFB\u52A0\u7EBF\u8DEF\u5E76\u8BBE\u9ED8\u8BA4\u3002")}
    </div>`,o=`
    <div class="help-text">\u7AD9\u70B9\u81EA\u5EFA\uFF0C\u5EFA\u597D\u540E\u5F55\u5165\u548C\u7EBF\u8DEF\u624D\u80FD\u9009\u3002\u5DF2\u6709\u7AD9\u70B9\u4E0D\u4F1A\u88AB\u6E05\u7A7A\u3002</div>
    <div class="add-row"><input id="new-station" placeholder="\u8BF7\u8F93\u5165\u7AD9\u70B9\u540D\u79F0">
      <button class="btn primary small" data-action="station-add">\u6DFB\u52A0</button></div>
    <div class="scroll-y line-list">
    ${e.stations.length?e.stations.map(f=>`<div class="list-row">
        <div class="name">${d(f.name)}</div>
        <button class="btn small danger del-btn" data-action="station-del" data-id="${d(f.id)}" data-name="${d(f.name)}">\u5220\u9664</button>
      </div>`).join(""):ut("\u8FD8\u6CA1\u6709\u7AD9\u70B9","\u5728\u4E0A\u65B9\u8F93\u5165\u4F60\u81EA\u5DF1\u7684\u7AD9\u70B9\u540D\u79F0\u6DFB\u52A0\uFF0C\u5F55\u5165\u548C\u7EBF\u8DEF\u624D\u80FD\u9009\u3002")}
    </div>`,p=(f,r,u)=>`
    <div class="add-row"><input id="new-${f}" placeholder="${u}">
      <button class="btn primary small" data-action="item-add" data-kind="${f}">\u6DFB\u52A0</button></div>
    <div class="scroll-y line-list">
      <div class="chip-row tag-row">${r.map(i=>`<button class="chip tag-chip" data-action="item-del" data-kind="${f}" data-v="${d(i)}">${d(i)} \u2715</button>`).join("")}</div>
      <div class="help-text">\u70B9\u6807\u7B7E\u5220\u9664\uFF0C\u4E0E\u5F55\u5165\u9875\u9009\u9879\u540C\u6B65\u3002</div>
    </div>`;return`<section class="card grow line-card">
    ${G("routes","\u56FA\u5B9A\u7EBF\u8DEF",t.length+" \u6761",l)}
    ${G("stations","\u7AD9\u70B9",e.stations.length+" \u4E2A",o)}
    ${G("vehicles","\u8F66\u578B",e.vehicles.length+" \u4E2A",p("vehicles",e.vehicles,"\u8BF7\u8F93\u5165\u8F66\u578B"))}
    ${G("tonnages","\u5428\u4F4D",e.tonnages.length+" \u4E2A",p("tonnages",e.tonnages,"\u8BF7\u8F93\u5165\u6570\u5B57\uFF0C\u81EA\u52A8\u52A0 T"))}
  </section>`}function pe(){const e=a.updateSources,t=s=>s?s.replace(/^https?:\/\//,"").replace(/\/$/,""):"GitHub \u76F4\u8FDE";return`<section class="card grow about-card">
    <div class="about-head">
      <img class="about-logo" src="logo.png" alt="dj56">
      <div class="about-name">\u7269\u6D41\u7AD9\u70B9\u8D26\u672C dj56</div>
      <div class="help-text">\u5F53\u524D\u7248\u672C <b id="about-version" title="\u53CC\u51FB\u6253\u5F00\u4ED3\u5E93">v${d(a.appVersion)}</b></div>
      <div id="update-area">
        ${a.updateInfo?`<div class="update-found">\u53D1\u73B0\u65B0\u7248\u672C <b>v${d(a.updateInfo.version)}</b>\uFF08${d(a.updateInfo.assetName)}\uFF09</div>
             <div class="btn-row">
               <button class="btn primary" data-action="update-install">\u4E00\u952E\u66F4\u65B0\u5B89\u88C5</button>
               <button class="btn" data-action="update-check">\u91CD\u65B0\u68C0\u67E5</button>
             </div>`:'<button class="btn primary" data-action="update-check">\u68C0\u67E5\u66F4\u65B0</button>'}
        <div id="update-progress"></div>
      </div>
    </div>
    <div class="line-block${a.aboutFuncOpen?" open":""}">
      <div class="dav-head line-head" data-action="about-func-toggle">
        <span><b>\u8F6F\u4EF6\u529F\u80FD</b></span>
        <span class="dav-arrow">${a.aboutFuncOpen?"\u25BE":"\u25B8"}</span>
      </div>
      ${a.aboutFuncOpen?`<div class="about-text about-func">
        \xB7 \u6BCF\u8F66\u5F55\u5165\uFF1A\u8F66\u724C\u4E24\u6BB5\u9009\u3001\u8F66\u8FD0\u4EF7\u3001\u4E34\u65F6\u52A0\u4EF7\u3001\u53D1\u7AD9\u521D\u8BA1\u3001\u5230\u7AD9\u6536\u5165<br>
        \xB7 \u5229\u6DA6\u81EA\u52A8\u7B97\uFF1A\u53D1\u7AD9/\u5230\u7AD9\u6309\u6BD4\u4F8B\u5206\uFF0C\u6C34\u5206\u3001\u4E8F\u635F\u81EA\u52A8\u63D0\u793A<br>
        \xB7 \u4EEA\u8868\u76D8\u67E5\u6D41\u6C34\u6539\u6D41\u6C34\uFF0C\u62A5\u8868\u6708\u5EA6/\u5E74\u5EA6\u6C47\u603B\u6253\u5370\u5BFC\u51FA<br>
        \xB7 WebDAV \u540C\u6B65\uFF08\u575A\u679C\u4E91\u7B49\uFF09\uFF0C\u591A\u8BBE\u5907\u4E00\u4EFD\u8D26\uFF0C\u4E91\u7AEF\u5FEB\u7167+\u672C\u5730\u5907\u4EFD<br>
        \xB7 \u4E3B\u9898\u8272\u81EA\u5B9A\u4E49\uFF0C\u6EE1\u5C4F\u4E00\u9875\u4E0D\u7528\u62D6\u62C9
      </div>`:""}
    </div>
    <div class="section-title">\u5728\u7EBF\u66F4\u65B0\u52A0\u901F\u7EBF\u8DEF</div>
    <div class="help-text">\u66F4\u65B0\u4E0B\u8F7D\u591A\u6E90\u7ADE\u901F\uFF1A\u5E76\u884C\u63A2\u6D4B\u4E0B\u9762\u7EBF\u8DEF\uFF0C\u54EA\u4E2A\u5FEB\u7528\u54EA\u4E2A\uFF0C\u4E2D\u9014\u5931\u8D25\u81EA\u52A8\u5207\u6E90\u5E76\u65AD\u70B9\u7EED\u4F20\uFF1BGitHub \u76F4\u8FDE\u515C\u5E95\u3002\u7EBF\u8DEF\u53EF\u589E\u5220\u3002</div>
    <div class="source-tags">${e.map((s,n)=>`<span class="source-tag">${d(t(s))}<button type="button" data-action="source-del" data-i="${n}" title="\u5220\u9664">\xD7</button></span>`).join("")}</div>
    <div class="add-row"><input id="new-source" placeholder="\u8BF7\u8F93\u5165\u52A0\u901F\u524D\u7F00">
      <button class="btn primary small" data-action="source-add">\u6DFB\u52A0</button>
      <button class="btn small" data-action="source-reset">\u6062\u590D\u9ED8\u8BA4</button></div>
    <div class="about-text about-release">\u53D1\u5E03\u5305\uFF1Adj56v-v${d(a.appVersion)}.apk<b>\u300C\u53CC\u51FB\u7248\u672C\u53F7\u6253\u5F00\u4ED3\u5E93\u300D</b></div>
    <div class="section-title">\u8054\u7CFB\u65B9\u5F0F</div>
    <div class="about-text">
      \u5FAE\u4FE1\uFF1A<b>adjleivs</b>\uFF08\u6697\u53F7 dj56\uFF09<br>
      Telegram\uFF1A<b>@djkyc</b><br>
      Email\uFF1A<b>aff@v.cd</b>
    </div>
    <div class="btn-row">
      <button class="btn small" data-action="show-welcome">\u67E5\u770B\u6B22\u8FCE\u63D0\u793A</button>
    </div>
  </section>`}async function ue(e){const t=a.settingsTab;let s="";const n=t==="basic"?ce():t==="lineStation"?de():pe();s=`<div class="scroll-y page-scroll" data-settings-tab="${t}">${n}</div>`,e.innerHTML=`
    <div class="page-head"><div><h1>\u8BBE\u7F6E</h1><div class="sub">${d(a.terminalDisplay)}</div></div></div>
    ${le()}${s}`,t==="basic"&&a.backups===null&&fe(!1)}async function fe(e){try{a.backups=await y("list_backups")}catch(t){a.backups=[],e&&g(String(t),"error")}a.page==="settings"&&a.settingsTab==="basic"&&$()}async function L(e){if(a.settings=await y("update_settings",{settings:a.settings}),a.config.webdavUser&&a.config.webdavPassword){g("\u6B63\u5728\u540C\u6B65\u5230\u4E91\u7AEF...","info");const t=await y("sync_now",{manual:!1});a.syncMessage=t.ok?`\u540C\u6B65\u5B8C\u6210\uFF1A\u4E0A\u4F20 ${t.uploaded}\uFF0C\u4E0B\u8F7D ${t.downloaded}\uFF0C\u5408\u5E76 ${t.merged}`:t.error||"\u540C\u6B65\u5931\u8D25",g(t.ok?e:a.syncMessage,t.ok?"success":"error"),await Y()}else g(e+"\uFF08\u672A\u914D\u7F6E WebDAV\uFF0C\u4EC5\u4FDD\u5B58\u5230\u672C\u5730\uFF09","success");$()}async function ot(){a.config.updateSources=a.updateSources,a.config=await y("update_local_config",{config:a.config}),$()}function Pt(){const e=b("#modal-root");e.innerHTML=`<div class="modal-mask"><div class="modal">
    <div class="m-head"><h2>\u6B22\u8FCE\u4F7F\u7528\u7269\u6D41\u7AD9\u70B9\u8D26\u672C</h2></div>
    <div class="m-body">
      <div class="welcome-list">
        1. \u5148\u5230\u300C\u8BBE\u7F6E\u300D\u5EFA\u7AD9\u70B9\u548C\u56FA\u5B9A\u7EBF\u8DEF<br>
        2. \u300C\u5F55\u5165\u300D\u8BB0\u6BCF\u8F66\uFF0C\u8F66\u724C\u5206\u4E24\u6BB5\u9009<br>
        3. \u300C\u4EEA\u8868\u76D8\u300D\u67E5\u6D41\u6C34\u3001\u6539\u4E34\u65F6\u52A0\u4EF7<br>
        4. \u300C\u62A5\u8868\u300D\u770B\u6708\u5EA6/\u5E74\u5EA6\u6C47\u603B\u548C\u6C34\u5206<br>
        5. \u8BBE\u7F6E\u91CC\u914D WebDAV \u53EF\u591A\u8BBE\u5907\u540C\u6B65\uFF08\u575A\u679C\u4E91\u7528\u5E94\u7528\u5BC6\u7801\uFF09
      </div>
      <label class="welcome-check">
        <input type="checkbox" id="welcome-no-show"> \u5DF2\u9605\u8BFB\uFF0C\u4E0B\u6B21\u4E0D\u518D\u663E\u793A
      </label>
      <div class="help-text">\u4E0D\u52FE\u9009\u7684\u8BDD\uFF0C\u6BCF\u6B21\u6253\u5F00\u90FD\u4F1A\u5F39\u51FA\u8FD9\u4E2A\u63D0\u793A</div>
    </div>
    <div class="m-foot"><button class="btn primary" id="welcome-ok">\u77E5\u9053\u4E86\uFF0C\u5F00\u59CB\u4F7F\u7528</button></div>
  </div></div>`,b("#welcome-ok").onclick=async()=>{const t=b("#welcome-no-show").checked;if(e.innerHTML="",t&&!a.config.hasSeenOnboarding){a.config.hasSeenOnboarding=!0;try{a.config=await y("update_local_config",{config:a.config})}catch{}}}}const St=[["home","\u9996\u9875","\u2302"],["entry","\u5F55\u5165","\uFF0B"],["dashboard","\u4EEA\u8868\u76D8","\u25D4"],["report","\u62A5\u8868","\u25A5"],["settings","\u8BBE\u7F6E","\u2699"]];function ve(){b("#app").innerHTML=St.map(([e])=>`<section class="page" id="page-${e}"></section>`).join(""),b("#tabbar").innerHTML=St.map(([e,t,s])=>`<button class="tab" data-action="nav" data-page="${e}">
      <span class="ico">${s}</span><span>${t}</span></button>`).join("")}let rt=!1,lt=!1;async function $(){if(rt){lt=!0;return}rt=!0,W("#tabbar .tab").forEach(t=>t.classList.toggle("active",t.dataset.page===a.page)),W(".page").forEach(t=>t.classList.toggle("active",t.id==="page-"+a.page));const e=b("#page-"+a.page);try{a.page==="home"?await qt(e):a.page==="entry"?await ee(e):a.page==="dashboard"?await ne(e):a.page==="report"?await ie(e):a.page==="settings"&&await ue(e)}catch(t){e.innerHTML=ut("\u52A0\u8F7D\u5931\u8D25",String(t&&t.message?t.message:t))}finally{rt=!1,lt&&(lt=!1,$())}}async function Y(){const e=await y("get_bootstrap");a.config=e.config,a.settings=e.settings,a.recentPlates=e.recentPlates,a.today=e.today,a.curY=e.currentYear,a.curM=e.currentMonth,a.appVersion=e.appVersion||a.appVersion,a.years=e.years||[a.curY],a.terminalDisplay=e.terminalDisplay||"",a.updateSources=(e.updateSources||[]).filter(t=>!/mirror\.ghproxy\.com|gh\.llkk\.cc/.test(t)),a.syncForm||(a.syncForm={...a.config})}let ct=!1;async function zt(e,t){var s,n;if(!ct){if(!((s=a.config)!=null&&s.webdavUser)||!((n=a.config)!=null&&n.webdavPassword)){e||g("\u8BF7\u5148\u5728\u8BBE\u7F6E-\u57FA\u7840\u5C55\u5F00 WebDAV \u914D\u7F6E\u586B\u8D26\u53F7\u5BC6\u7801","error");return}ct=!0,a.syncMessage="\u540C\u6B65\u4E2D...",a.page==="settings"&&$();try{const l=await y("sync_now",{manual:!!t});a.lastSyncAt=Date.now(),a.syncMessage=l.ok?`\u540C\u6B65\u5B8C\u6210\uFF1A\u4E0A\u4F20 ${l.uploaded}\uFF0C\u4E0B\u8F7D ${l.downloaded}\uFF0C\u5408\u5E76 ${l.merged}`:l.error||"\u540C\u6B65\u5931\u8D25",(!e||!l.ok)&&g(l.ok?"\u540C\u6B65\u5B8C\u6210":a.syncMessage,l.ok?"success":"error"),l.ok&&(a.backups=null,await Y())}catch(l){a.syncMessage=String(l),e||g(a.syncMessage,"error")}finally{ct=!1,$()}}}function B(e){var t;(t=a.config)!=null&&t.autoSync&&(!e&&Date.now()-a.lastSyncAt<300*1e3||zt(!0,!1))}async function me(){g("\u6B63\u5728\u68C0\u67E5\u66F4\u65B0\u2026","info");try{const e=await y("check_update");e?(a.updateInfo=e,g(`\u53D1\u73B0\u65B0\u7248\u672C v${e.version}`,"success")):(a.updateInfo=null,g(`\u5DF2\u662F\u6700\u65B0\u7248\u672C v${a.appVersion}\uFF08\u4ED3\u5E93\u6682\u65E0\u66F4\u65B0\u7684 dj56 \u53D1\u5E03\uFF09`,"success"))}catch(e){g(String(e),"error")}$()}async function he(){a.updateInfo&&(await y("start_update_download",{info:a.updateInfo}),clearInterval(a.updatePoll),a.updatePoll=setInterval(async()=>{try{const e=await y("update_status"),t=e.progress,s=b("#update-progress");s&&(s.innerHTML=`<div class="update-bar"><span style="width:${t.percent}%"></span></div>
          <div class="help-text">${d(t.message)}${t.total?`\uFF08${(t.downloaded/1048576).toFixed(1)}/${(t.total/1048576).toFixed(1)} MB \xB7 ${t.percent}%\uFF09`:""}</div>
          ${e.running?'<button class="btn small danger" data-action="update-cancel">\u53D6\u6D88\u4E0B\u8F7D</button>':""}`),e.running||(clearInterval(a.updatePoll),t.phase==="done"&&e.filePath?(g("\u4E0B\u8F7D\u5B8C\u6210\uFF0C\u6B63\u5728\u6253\u5F00\u5B89\u88C5\u2026","success"),Q.call("installApk",e.filePath)||await pt("\u4E0B\u8F7D\u5B8C\u6210",`\u66F4\u65B0\u5305\u5DF2\u4E0B\u8F7D\u5230\uFF1A
${e.filePath}
\u8BF7\u5728\u6587\u4EF6\u7BA1\u7406\u91CC\u70B9\u5B83\u5B89\u88C5\uFF08\u6570\u636E\u4FDD\u7559\uFF09\u3002`)):t.phase==="error"&&g(t.message,"error"),$())}catch{clearInterval(a.updatePoll)}},500))}let U=null;document.addEventListener("beforeinput",e=>{if(e.isComposing||e.inputType!=="insertText"||!e.data||e.data.length!==1)return;const t=e.target;if(!t||t.tagName!=="INPUT"&&t.tagName!=="TEXTAREA")return;const s=performance.now(),n=typeof t.selectionStart=="number"?t.selectionStart:-1;if(U&&U.el===t&&U.data===e.data&&s-U.time<40&&n===U.caret+1){e.preventDefault();return}U={el:t,data:e.data,time:s,caret:n}},!0);document.addEventListener("click",async e=>{var o,p,f;const t=e.target.closest("[data-datepick]");if(t){Ht(t,r=>{t.dataset.dateValue=r,t.value=tt(r),t.dataset.datepick==="entry"&&(a.entry.form||(a.entry.form=O()),a.entry.form.date=r,delete a.entry.errors.date)});return}const s=e.target.closest("[data-plate-seg1]");if(s&&window.__plateDragged){window.__plateDragged=!1;return}if(s){a.entry.form||(a.entry.form=O()),a.entry.form.plateSeg1=s.dataset.plateSeg1,delete a.entry.errors.plate;const r=b("[data-entry='plateSeg1']");r&&(r.value=s.dataset.plateSeg1);const u=b("#plate-pop");u&&(u.classList.add("hidden"),u.innerHTML="");const i=b("#plate-prev");i&&(i.textContent=`\u8F66\u724C\uFF1A${a.entry.form.plateSeg1}\xB7${(a.entry.form.plateSeg2||"\uFF1F").toUpperCase()}`);const v=b("[data-entry='plateSeg2']");v&&v.focus();return}const n=e.target.closest("[data-action]");if(!n)return;const l=n.dataset.action;try{switch(l){case"nav":a.page=n.dataset.page,$();break;case"metric-help":e.stopPropagation(),pt(n.dataset.label,n.dataset.help);break;case"theme-open":Dt();break;case"home-year":a.homeYear=Number(n.dataset.year),$();break;case"home-day":a.homeDay=Number(n.dataset.day),$();break;case"entry-save":await se();break;case"entry-new":a.entry.form=O(),a.entry.errors={},a.entry.editingId="",$(),g("\u5DF2\u65B0\u589E\u7A7A\u767D\u8868\u5355\uFF0C\u8BF7\u586B\u5199","success");break;case"entry-exit":a.entry.form=O(),a.entry.errors={},a.entry.editingId="",$(),g("\u5DF2\u9000\u51FA\u7F16\u8F91","info");break;case"entry-clear":{await A("\u6E05\u7A7A\u8868\u5355","\u6E05\u7A7A\u5F53\u524D\u8868\u5355\u5168\u90E8\u5185\u5BB9\uFF1F\u5DF2\u4FDD\u5B58\u7684\u8BB0\u5F55\u4E0D\u53D7\u5F71\u54CD\u3002","\u6E05\u7A7A")&&(a.entry.form=Qt(),a.entry.errors={},a.entry.editingId="",$(),g("\u5DF2\u6E05\u7A7A","success"));break}case"entry-delete":{if(await A("\u786E\u8BA4\u5220\u9664","\u5220\u9664\u540E\u4E0D\u53EF\u6062\u590D","\u5220\u9664")){try{await y("delete_trips",{ids:[a.entry.editingId]}),g("\u5DF2\u5220\u9664","success")}catch(r){g(String(r),"error")}a.entry.editingId="",a.entry.form=null,$(),B(!0)}break}case"dash-sort":a.dash.sort=n.dataset.sort,a.dash.page=1,$();break;case"pager-prev":case"pager-next":{const r=n.dataset.key==="report"?a.report:a.dash;r.page+=l==="pager-next"?1:-1,r.page<1&&(r.page=1),$();break}case"dash-only-loss":a.dash.onlyLoss=!a.dash.onlyLoss,a.dash.page=1,$();break;case"dash-row":{const r=n.dataset.id;a.dash.expandId=a.dash.expandId===r?"":r,$().then(()=>{const u=document.querySelector(".edit-row");u&&u.scrollIntoView({block:"nearest"})});break}case"dash-edit-cancel":a.dash.expandId="",$();break;case"dash-edit-delete":{await A("\u786E\u8BA4\u5220\u9664","\u5220\u9664\u8FD9\u4E00\u8F66\uFF1F\u5220\u9664\u540E\u4E0D\u53EF\u6062\u590D\u3002","\u5220\u9664")&&(await y("delete_trips",{ids:[n.dataset.id]}),a.dash.expandId="",g("\u5DF2\u5220\u9664","success"),$(),B(!0));break}case"dash-edit-save":{const r=n.dataset.id,u=await y("get_trip",{id:r});if(!u){g("\u672A\u627E\u5230\u8981\u4FEE\u6539\u7684\u8BB0\u5F55","error");break}const i=c=>{var h,w;return(w=(h=b(`[data-edit="${c}"]`))==null?void 0:h.value)!=null?w:""},v={...u,date:((o=b('[data-edit="date"]'))==null?void 0:o.dataset.dateValue)||u.date,departureStation:i("departureStation"),arrivalStation:i("arrivalStation"),plate:i("plate").toUpperCase(),vehicle:i("vehicle"),tonnage:i("tonnage"),freight:k(i("freight")),tempSurcharge:k(i("tempSurcharge")),initialCalc:k(i("initialCalc")),departureCash:k(i("departureCash")),inKindCompensation:k(i("inKindCompensation")),compensation:k(i("compensation")),arrivalIncome:k(i("arrivalIncome"))};await y("save_trip",{trip:v,editingId:r}),a.dash.expandId="",await Y(),g("\u5DF2\u4FDD\u5B58\uFF0C\u5229\u6DA6/\u6C34\u5206\u4E0E\u62A5\u8868\u5DF2\u91CD\u7B97","success"),$(),B(!0);break}case"report-mode":a.report.mode=n.dataset.mode,a.report.page=1,$();break;case"report-prev":case"report-next":{const r=l==="report-prev"?-1:1;a.report.mode==="year"?a.report.year+=r:(a.report.month+=r,a.report.month<1&&(a.report.month=12,a.report.year--),a.report.month>12&&(a.report.month=1,a.report.year++)),a.report.page=1,$();break}case"report-row":case"entry-recent":await ae(n.dataset.id);break;case"report-print":{if(!N.trips.length){g("\u6682\u65E0\u6570\u636E\u53EF\u6253\u5370","info");break}const r=oe(),u=await J({title:"\u62A5\u8868\u9884\u89C8",buttons:[{label:"\u53D6\u6D88",value:null},{label:"\u4FDD\u5B58\u6587\u4EF6",value:"save"},{label:"\u6253\u5370",cls:"primary",value:"print"}],bodyHtml:`<iframe class="preview-frame" srcdoc="${d(r)}"></iframe>`});if(u==="save"){const i=await y("export_file",{fileName:`\u7269\u6D41\u7AD9\u70B9\u8D26\u672C-${vt()}.html`,content:`<!doctype html><html><head><meta charset="utf-8"></head><body>${r}</body></html>`});g("\u5DF2\u4FDD\u5B58\uFF1A"+i,"success")}else u==="print"&&(b("#print-area").innerHTML=r,window.print());break}case"report-csv":{if(!N.trips.length){g("\u6682\u65E0\u6570\u636E\u53EF\u5BFC\u51FA","info");break}const r=c=>`"${String(c!=null?c:"").replace(/"/g,'""')}"`,u=[ht.join(",")];for(const c of N.trips)u.push([c.date,c.departureStation,c.arrivalStation,c.plate,c.vehicle,c.freight,c.tempSurcharge||0,c.initialCalc,c.departureCash,c.inKindCompensation,c.compensation,c.arrivalIncome,j(c).toFixed(2),et(c).toFixed(2)].map(r).join(","));const i=E(N.trips);u.push(["\u5408\u8BA1","","","",`${i.totalTrips}\u8F66`,i.freightBase,i.tempSurcharge,"",i.departureCash,"","",i.arrivalIncome,i.totalProfit.toFixed(2),i.shuifen.toFixed(2)].map(r).join(","));const v=await y("export_file",{fileName:`\u7269\u6D41\u7AD9\u70B9\u8D26\u672C-${vt()}.csv`,content:"\uFEFF"+u.join(`
`)});g("\u5DF2\u5BFC\u51FA\uFF1A"+v,"success");break}case"settings-tab":a.settingsTab=n.dataset.tab,$();break;case"dav-toggle":a.davOpen=!a.davOpen,$();break;case"line-toggle":{const r=n.dataset.key,u=!a.lineOpen[r];Object.keys(a.lineOpen).forEach(i=>a.lineOpen[i]=!1),a.lineOpen[r]=u,$();break}case"about-func-toggle":a.aboutFuncOpen=!a.aboutFuncOpen,$();break;case"show-welcome":Pt();break;case"save-basic":{const r=b("#station-name").value.trim(),u=b("#global-rate").value.trim(),i=Number(u);if(!u||isNaN(i)||i<0||i>100){g("\u53D1\u7AD9\u6BD4\u4F8B\u8BF7\u8F93\u5165 0-100","error");break}a.settings.stationName=r,a.settings.fazhanRate=i/100,await L("\u7AD9\u70B9\u4E0E\u6BD4\u4F8B\u5DF2\u4FDD\u5B58");break}case"rate-add":{const r=b("#rate-year").value,u=b("#rate-dep").value,i=b("#rate-arr").value,v=b("#rate-value").value.trim(),c=Number(v);if(!v||isNaN(c)||c<0||c>100){g("\u8BF7\u8F93\u5165 0-100 \u4E4B\u95F4\u7684\u6BD4\u4F8B\u503C\uFF08%\uFF09","error");break}if(!u||!i){g("\u8BF7\u9009\u62E9\u53D1\u7AD9\u548C\u5230\u7AD9","error");break}const h=`${u}\u2192${i}`;a.settings.fazhanRevenueRateByYearAndRoute=a.settings.fazhanRevenueRateByYearAndRoute||{};const w=a.settings.fazhanRevenueRateByYearAndRoute[r]=a.settings.fazhanRevenueRateByYearAndRoute[r]||{};w[h]=c/100,await L("\u5DF2\u4FDD\u5B58\u5E74\u5EA6+\u7EBF\u8DEF\u6BD4\u4F8B");break}case"rate-del":{const{year:r,route:u}=n.dataset;if(await A("\u786E\u8BA4\u5220\u9664",`\u5220\u9664 ${r} \u5E74 ${u} \u6BD4\u4F8B\u914D\u7F6E`,"\u5220\u9664")){const i=(p=a.settings.fazhanRevenueRateByYearAndRoute)==null?void 0:p[r];i&&(delete i[u],Object.keys(i).length||delete a.settings.fazhanRevenueRateByYearAndRoute[r]),await L("\u5DF2\u5220\u9664\u5E74\u5EA6+\u7EBF\u8DEF\u6BD4\u4F8B")}break}case"sync-autosync":{a.config.autoSync=!a.config.autoSync,a.config=await y("update_local_config",{config:a.config}),a.syncForm&&(a.syncForm.autoSync=a.config.autoSync),g(a.config.autoSync?"\u81EA\u52A8\u540C\u6B65\u5DF2\u5F00":"\u81EA\u52A8\u540C\u6B65\u5DF2\u5173","success"),$();break}case"sync-test":{n.disabled=!0,n.textContent="\u6D4B\u8BD5\u4E2D...";const r=await y("test_webdav",{config:a.syncForm});a.syncResult=r,$();break}case"sync-save":{let r=await y("save_webdav_config",{config:a.syncForm,confirmed:!1});if(r.status==="need_confirm"){if(!await A("\u786E\u8BA4\u66F4\u6362 WebDAV",r.message,"\u786E\u5B9A\u66F4\u6362"))break;r=await y("save_webdav_config",{config:a.syncForm,confirmed:!0})}if(r.status==="ask_cloud"){const u=r.cloudSettings,i=u?`
\u4E91\u7AEF\u7AD9\u70B9\uFF1A${u.stationName}\uFF0C\u7AD9\u70B9 ${u.stations} \u4E2A\uFF0C\u7EBF\u8DEF/\u8F66\u578B ${u.vehicles} \u4E2A\uFF0C\u5428\u4F4D ${u.tonnages} \u4E2A\u3002`:"",v=await A("\u62C9\u53D6\u4E91\u7AEF\u8BBE\u7F6E\uFF1F",r.message+i+`
\u9009\u300C\u62C9\u53D6\u300D\u7528\u4E91\u7AEF\u7AD9\u70B9/\u7EBF\u8DEF/\u6BD4\u4F8B\uFF1B\u9009\u300C\u53D6\u6D88\u300D\u4FDD\u7559\u672C\u673A\u8BBE\u7F6E\u5E76\u4E0A\u4F20\u8986\u76D6\u4E91\u7AEF\u3002\u8D26\u672C\u90FD\u4F1A\u5408\u5E76\u3002`,"\u62C9\u53D6");r=await y("confirm_cloud_settings",{pull:v})}r.status==="saved"?(a.backups=null,a.syncResult={ok:!0,message:r.message},r.syncMessage&&(a.syncMessage=r.syncMessage),await Y(),a.syncForm={...a.config},g(r.message,"success")):(a.syncResult={ok:!1,message:r.message},g(r.message,"error")),$();break}case"sync-now":await zt(!1,!0);break;case"backup-export-local":{const r=await y("export_backup_local");g(r.message,"success");break}case"backup-import-local":{const r=await y("list_import_files");if(!r.length){await pt("\u4ECE\u672C\u5730\u5BFC\u5165\u6062\u590D","\u6CA1\u627E\u5230\u672C\u5730\u5907\u4EFD\u6587\u4EF6\u3002\u5148\u300C\u5BFC\u51FA\u5907\u4EFD\u5230\u672C\u5730\u300D\uFF0C\u6216\u628A 56-\u65F6\u95F4.zip \u653E\u5230 Download/dj56 \u6587\u4EF6\u5939\u518D\u6765\u5BFC\u5165\u3002");break}const u=await J({title:"\u9009\u62E9\u672C\u5730\u5907\u4EFD\u6062\u590D",buttons:[{label:"\u53D6\u6D88",value:null}],bodyHtml:r.map((i,v)=>`<div class="list-row"><div><div class="name">${d(i.name)}</div>
             <div class="meta">${d(i.path)} \xB7 ${(i.size/1024).toFixed(0)} KB</div></div>
             <button class="btn small primary" data-import="${v}">\u6062\u590D</button></div>`).join("")});break}case"backup-restore":{if(await A("\u6062\u590D\u4E91\u7AEF\u5FEB\u7167",`\u786E\u8BA4\u6062\u590D ${n.dataset.name}\uFF1F\u5F53\u524D\u6570\u636E\u5C06\u88AB\u8986\u76D6\uFF08\u6062\u590D\u524D\u4F1A\u81EA\u52A8\u518D\u7559\u4E00\u4EFD\u5FEB\u7167\uFF09\u3002`,"\u6062\u590D")){const r=await y("restore_backup",{path:n.dataset.path});g(r.message,"success"),a.backups=null,await Y(),$()}break}case"backup-delete":{await A("\u5220\u9664\u5FEB\u7167",`\u5220\u9664\u4E91\u7AEF\u5FEB\u7167 ${n.dataset.name}\uFF1F`,"\u5220\u9664")&&(g(await y("delete_backup",{path:n.dataset.path}),"success"),a.backups=null,$());break}case"route-add":{const r=b("#route-dep").value,u=b("#route-arr").value;if(!r||!u){g("\u8BF7\u9009\u62E9\u53D1\u7AD9\u548C\u5230\u7AD9","error");break}if(a.settings.fixedRoutes=F(),a.settings.fixedRoutes.some(v=>v.departureStation===r&&v.arrivalStation===u)){g("\u8FD9\u6761\u7EBF\u8DEF\u5DF2\u5B58\u5728","info");break}const i={id:"r"+Date.now().toString(36),departureStation:r,arrivalStation:u};a.settings.fixedRoutes.push(i),a.settings.defaultRouteId||(a.settings.defaultRouteId=i.id),await L("\u7EBF\u8DEF\u5DF2\u6DFB\u52A0");break}case"route-default":a.settings.defaultRouteId=n.dataset.id,await L("\u5DF2\u8BBE\u4E3A\u9ED8\u8BA4\u7EBF\u8DEF");break;case"route-del":{await A("\u786E\u8BA4\u5220\u9664","\u5220\u9664\u8FD9\u6761\u56FA\u5B9A\u7EBF\u8DEF\uFF1F","\u5220\u9664")&&(a.settings.fixedRoutes=F().filter(r=>r.id!==n.dataset.id),a.settings.defaultRouteId===n.dataset.id&&(a.settings.defaultRouteId=((f=a.settings.fixedRoutes[0])==null?void 0:f.id)||null),await L("\u7EBF\u8DEF\u5DF2\u5220\u9664"));break}case"station-add":{const r=b("#new-station").value.trim();if(!r)break;if(R().includes(r)){g("\u7AD9\u70B9\u5DF2\u5B58\u5728","info");break}a.settings.stations.push({id:"st_"+Date.now().toString(36),name:r,status:"\u8FD0\u884C\u4E2D"}),await L("\u7AD9\u70B9\u5DF2\u6DFB\u52A0");break}case"station-del":{await A("\u786E\u8BA4\u5220\u9664",`\u5220\u9664\u7AD9\u70B9\uFF1A${n.dataset.name}\uFF08\u5DF2\u6709\u8BB0\u5F55\u4E0D\u53D7\u5F71\u54CD\uFF09`,"\u5220\u9664")&&(a.settings.stations=a.settings.stations.filter(r=>r.id!==n.dataset.id),await L("\u7AD9\u70B9\u5DF2\u5220\u9664"));break}case"item-add":{const r=n.dataset.kind;let u=b("#new-"+r).value.trim();if(r==="tonnages"&&/^\d+(\.\d+)?[tT]?$/.test(u)&&(u=u.replace(/[tT]$/,"")+"T"),!u)break;const i=r==="vehicles"?a.settings.vehicles:a.settings.tonnages;i.includes(u)||i.push(u),await L("\u5DF2\u6DFB\u52A0");break}case"item-del":{const r=n.dataset.kind,u=n.dataset.v;await A("\u786E\u8BA4\u5220\u9664",`\u5220\u9664${r==="vehicles"?"\u8F66\u578B":"\u5428\u4F4D"}\uFF1A${u}`,"\u5220\u9664")&&(r==="vehicles"?a.settings.vehicles=a.settings.vehicles.filter(v=>v!==u):a.settings.tonnages=a.settings.tonnages.filter(v=>v!==u),await L("\u5DF2\u5220\u9664"));break}case"update-check":await me();break;case"update-install":await he();break;case"update-cancel":await y("cancel_update");break;case"source-del":{a.updateSources.splice(Number(n.dataset.i),1),await ot();break}case"source-add":{let r=b("#new-source").value.trim();if(!r)break;r.endsWith("/")||(r+="/"),a.updateSources.includes(r)||a.updateSources.push(r),await ot(),g("\u52A0\u901F\u7EBF\u8DEF\u5DF2\u6DFB\u52A0","success");break}case"source-reset":{a.updateSources=["https://gh-proxy.com/","https://ghfast.top/","https://ghproxy.net/",""],await ot(),g("\u5DF2\u6062\u590D\u9ED8\u8BA4\u52A0\u901F\u7EBF\u8DEF","success");break}case"open-repo":e.preventDefault(),bt();break}}catch(r){g(String(r&&r.message?r.message:r),"error")}});document.addEventListener("click",async e=>{const t=e.target.closest("[data-import]");if(!t)return;const n=(await y("list_import_files"))[Number(t.dataset.import)];if(b("#modal-root").innerHTML="",!!n&&await A("\u5BFC\u5165\u6062\u590D",`\u786E\u8BA4\u4ECE ${n.name} \u6062\u590D\uFF1F\u5F53\u524D\u6570\u636E\u5C06\u88AB\u8986\u76D6\u3002`,"\u6062\u590D"))try{const l=await y("import_backup_file",{path:n.path});g(l.message,"success"),await Y(),$()}catch(l){g(String(l),"error")}});document.addEventListener("change",e=>{const t=e.target.closest("[data-dash]");if(t){const l=t.dataset.dash;if(l==="routeId"){a.dash.routeId=t.value;const o=F().find(p=>p.id===t.value);a.dash.dep=o?o.departureStation:"",a.dash.arr=o?o.arrivalStation:""}else if(l==="year"||l==="month")a.dash[l]=Number(t.value);else if(a.dash[l]=t.value,l==="dep"||l==="arr"){const o=F().find(p=>p.departureStation===a.dash.dep&&p.arrivalStation===a.dash.arr);a.dash.routeId=o?o.id:""}a.dash.expandId="",$();return}const s=e.target.closest("[data-entry]");if(s){a.entry.form||(a.entry.form=O()),a.entry.form[s.dataset.entry]=s.value,delete a.entry.errors[s.dataset.entry];return}const n=e.target.closest("[data-sync]");if(n){a.syncForm[n.dataset.sync]=n.value;return}if(e.target.id==="dav-server"){const l=e.target.value;l==="jianguoyun"?a.syncForm.webdavUrl="https://dav.jianguoyun.com/dav/":l==="infinicloud"?a.syncForm.webdavUrl="https://dav.infini-cloud.net/dav/":a.syncForm.webdavUrl="",$()}});document.addEventListener("input",e=>{const t=e.target.closest("[data-entry='plateSeg1']"),s=e.target.closest("[data-entry='plateSeg2']");if(t||s){a.entry.form||(a.entry.form=O());const o=a.entry.form;if(t&&(o.plateSeg1=t.value),s){const r=s.value.toUpperCase();r!==s.value&&(s.value=r),o.plateSeg2=r}delete a.entry.errors.plate;const p=b("#plate-prev");p&&(p.textContent=`\u8F66\u724C\uFF1A${o.plateSeg1||"\uFF1F"}\xB7${(o.plateSeg2||"\uFF1F").toUpperCase()}`);const f=b("#plate-pop");if(f&&t){const r=t.value.trim().toLowerCase();let u=r?Zt.filter(i=>/^[a-z]$/.test(r)&&i[2].includes(r)||i[0]===r[0]||i[1].includes(r)||/^[a-z][a-z0-9]?$/.test(r)&&i[2].includes(r[0])):[];if(r==="y"){const i=["\u4E91","\u6E1D","\u7CA4","\u8C6B","\u9102"];u=u.sort((v,c)=>i.indexOf(v[0])-i.indexOf(c[0]))}if(!u.length)f.classList.add("hidden"),f.innerHTML="";else{f.innerHTML=u.map(v=>`<div class="plate-pop-row"><div class="plate-pop-head"><b>${v[0]}</b><span class="plate-pop-name">${v[1]}</span></div><div class="plate-pop-btns">`+Gt.map(c=>`<button type="button" class="plate-pop-btn" data-plate-seg1="${v[0]}${c}">${v[0]}${c}</button>`).join("")+"</div></div>").join(""),f.classList.remove("hidden");const i=t.getBoundingClientRect();f.style.top=Math.round(i.bottom+6)+"px",f.style.maxHeight=Math.max(180,window.innerHeight-i.bottom-96)+"px"}}}const n=e.target.closest("[data-entry]");if(n&&a.page==="entry"&&a.entry.form){a.entry.form[n.dataset.entry]=n.value;const o=gt(a.entry.form),p=b("#entry-preview");p&&(p.innerHTML=`\u672C\u8F66\u5229\u6DA6 <b class="${o.profit<0?"neg":"pos"}">\xA5${m(o.profit)}</b> \xB7 \u6C34\u5206 <b class="green">\xA5${m(o.shuifen)}</b>`);const f=b("#entry-suggested");f&&(f.textContent=m(o.suggested))}const l=e.target.closest("[data-dash='plate']");if(l&&(a.dash.plate=l.value,clearTimeout(window.__plateTimer),window.__plateTimer=setTimeout(()=>{$().then(()=>{const o=b("[data-dash='plate']");o&&(o.focus(),o.setSelectionRange(o.value.length,o.value.length))})},450)),e.target.id==="new-tonnages"){const o=e.target,p=o.value.replace(/[tT]+$/,"");if(/^\d+(\.\d*)?$/.test(p)){const f=p+"T";if(o.value!==f){o.value=f;try{o.setSelectionRange(p.length,p.length)}catch{}}}else/^[tT]$/.test(o.value)&&(o.value="")}if(e.target.id==="global-rate"){const o=Number(e.target.value),p=b("#daozhan-rate");p&&!isNaN(o)&&(p.textContent=Math.round((100-o)*100)/100)}});let dt=0,kt=0;function bt(){const e=Date.now();if(e-kt<800)return;kt=e;const t="https://github.com/djbadboy-56959566-qq-com/soft";Q.call("openUrl",t)||g(t,"info")}document.addEventListener("dblclick",e=>{e.target.closest("#about-version")&&bt()});document.addEventListener("click",e=>{if(e.target.closest("#about-version")){const s=Date.now();s-dt<450?(dt=0,bt()):dt=s}const t=b("#plate-pop");t&&!t.classList.contains("hidden")&&!e.target.closest("#plate-pop")&&!e.target.closest("[data-entry='plateSeg1']")&&(t.classList.add("hidden"),t.innerHTML="")});document.addEventListener("visibilitychange",()=>{document.hidden||B(!1)});let _t=!1;async function Nt(){window.__ledgerBooted=!0;try{wt(Tt?"\u6B63\u5728\u8BFB\u53D6\u672C\u5730\u6570\u636E...":"\u6D4F\u89C8\u5668\u6A21\u62DF\u6A21\u5F0F\uFF0C\u6B63\u5728\u52A0\u8F7D\u6A21\u62DF\u6570\u636E..."),await Y(),Mt(a.config.themeColor||X),a.homeYear=a.curY,a.dash.year=a.curY,a.dash.month=a.curM,a.report.year=a.curY,a.report.month=a.curM,a.davOpen=!1,ve(),await $(),wt("\u9996\u9875\u6253\u5F00\u5B8C\u6210");for(let e=0;e<5;e++){let t=Q.call("deviceModel"),s=Q.call("androidVersion");if(!t||!s){const n=/Android ([\d.]+)(?:; ([^;)]+?)(?: Build\/|\)))?/.exec(navigator.userAgent||"");n&&(s=s||n[1],t=t||(n[2]||"").trim())}if(t||s){try{a.terminalDisplay=await y("set_device_info",{model:String(t||""),androidVersion:String(s||"")}),a.page==="settings"&&$()}catch{}break}await new Promise(n=>setTimeout(n,600))}a.config.hasSeenOnboarding||Pt(),_t||(_t=!0,setInterval(()=>B(!1),60*1e3)),B(!1)}catch(e){console.error("[boot] failed",e),b("#app").innerHTML=`<div class="empty"><div class="t">\u542F\u52A8\u5931\u8D25</div>
      <div class="d">${d(String(e&&e.message?e.message:e))}</div>
      <div style="margin-top:16px"><button class="btn primary" id="boot-retry">\u91CD\u8BD5</button></div></div>`;const t=b("#boot-retry");t&&(t.onclick=()=>Nt())}}Nt();document.addEventListener("touchstart",e=>{e.target.closest(".plate-pop")&&(window.__plateTouchY=e.touches[0].clientY)},{passive:!0});document.addEventListener("touchmove",e=>{window.__plateTouchY!=null&&Math.abs(e.touches[0].clientY-window.__plateTouchY)>12&&(window.__plateDragged=!0)},{passive:!0});})();
