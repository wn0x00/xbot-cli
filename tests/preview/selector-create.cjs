"use strict";

// 从零生成元素库的独立测试站：设备预约工作台，含变动 DOM、同名干扰、嵌套 iframe / open Shadow DOM。
// node tests/preview/selector-create.cjs，仅监听 http://127.0.0.1:8878/；?layout=1/2/3 切换布局。
const http = require("node:http");
const crypto = require("node:crypto");
const port = 8878;
const esc = text => String(text).replaceAll("&", "&amp;").replaceAll('"', "&quot;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
const nonce = () => crypto.randomUUID().slice(0, 8);
const css = `*{box-sizing:border-box}body{margin:0;background:#101826;color:#e4edf9;font:14px/1.55 Segoe UI,Microsoft YaHei,sans-serif}a{color:#8ddbd0}h1,h2,h3,p{margin:0 0 10px}button,input{font:inherit;border-radius:7px;border:1px solid #54707c;padding:8px 13px}button{background:#90e2cf;color:#12322c;cursor:pointer}button:hover{background:#b8f2e4}input{background:#142637;color:#fff}header,section,aside,article{min-width:0}header{padding:22px 28px;border-bottom:1px solid #344155;display:flex;justify-content:space-between;gap:18px;align-items:center}header small{color:#a5b9cf}.shell{display:grid;grid-template-columns:200px 1fr;min-height:100vh}nav{padding:26px 18px;background:#0a101b;border-right:1px solid #344155}nav a{display:block;padding:12px 6px}main{padding:22px 28px}.controls{display:flex;gap:14px;align-items:center;flex-wrap:wrap;margin-bottom:20px}.catalog{display:flex;gap:14px;flex-wrap:wrap}.equipment{flex:1;min-width:180px;background:#1a293b;border:1px solid #3d5566;border-radius:12px;padding:18px}.code{color:#96e1d2;font-family:Consolas,monospace}.split{display:grid;grid-template-columns:1fr 1fr;gap:18px;margin-top:20px}.box{border:1px solid #3d5566;padding:16px;border-radius:12px;background:#152236}iframe{width:100%;height:220px;border:0;background:#182a3c;border-radius:8px}.wide{grid-column:1/-1}.frame{padding:15px}.frame iframe{height:88px}.frame h3{font-size:16px}.archive{opacity:.65;margin-top:20px}lab-console{display:block;padding:8px 0}output{display:block;color:#b9e8c4;padding:8px 0;min-height:32px}ol{padding-left:24px;max-height:150px;overflow:auto}li{padding:3px 0}span.tag{font-size:12px;background:#31485e;padding:3px 8px;border-radius:20px}@media(max-width:900px){.shell{grid-template-columns:1fr}nav{display:none}.split{grid-template-columns:1fr}}`;
const wrap = (html, layout) => Array.from({length: layout}, (_, index) => index).reduce(value => `<div class="wrap-${nonce()}" id="auto-${nonce()}">${value}</div>`, html);
const doc = (title, body) => `<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>${esc(title)}</title><style>${css}</style></head><body>${body}</body></html>`;

function childPage(kind, layout) {
  const room = kind === "north" ? "N" : "S";
  if (kind === "vault") return doc("独立安全舱", `<section class="frame" data-zone="vault">${wrap('<button data-op="unlock-vault">解除锁定</button>', layout)}<output>等待安全确认</output></section><script>document.querySelector('button').onclick=()=>{document.querySelector('output').textContent='安全舱已解锁';parent.postMessage({type:'lab-created-action',key:'vault'},location.origin)};</script>`);
  const shadow = kind === "south" ? `<lab-access aria-label="南区权限面板"></lab-access>` : "";
  const nested = kind === "north" ? `<iframe title="安全舱二级确认" src="/vault?layout=${layout}&token=${nonce()}"></iframe>` : "";
  return doc(`${room} 区门禁`, `<section class="frame" data-zone="gate"><h3>${room} 区设备领取</h3>${wrap(`<button data-op="confirm-gate" data-room="${room}"><span>确认领取</span></button>`, layout)}${shadow}${nested}<output>等待领取</output></section><script>
document.querySelector('button').onclick=()=>{document.querySelector('output').textContent='${room} 区领取成功';parent.postMessage({type:'lab-created-action',key:'gate-${room}'},location.origin)};
window.addEventListener('message',event=>{if(event.origin===location.origin&&event.source===document.querySelector('iframe')?.contentWindow&&event.data?.type==='lab-created-action')parent.postMessage(event.data,location.origin)});
${kind === "south" ? `const root=document.querySelector('lab-access').attachShadow({mode:'open'});root.innerHTML=${JSON.stringify(`<style>${css}</style><section data-zone="access">${wrap('<button data-op="grant-access">授权一次</button>', layout)}</section>`)};root.querySelector('button').onclick=()=>parent.postMessage({type:'lab-created-action',key:'frame-shadow'},location.origin);` : ""}
</script>`);
}

function mainPage(layout) {
  const devices = [{key:"LASER-02",name:"精密激光仪"},{key:"SCOPE-17",name:"共聚焦显微镜"},{key:"ROBOT-08",name:"协作机械臂"}];
  const order = layout === 2 ? [devices[2],devices[0],devices[1]] : layout === 3 ? [...devices].reverse() : devices;
  const cards = order.map(item=>`<article class="equipment card-${nonce()}" data-equipment="${item.key}"><span class="tag">可预约</span><h3>${item.name}</h3><p class="code">${item.key}</p>${wrap('<button data-op="reserve"><span>预约</span></button>',layout)}</article>`).join("");
  const nestedShadow = `<style>${css}</style><section data-zone="calibration"><h3>校准发布</h3>${wrap('<button aria-label="发布校准" data-op="publish-calibration"><span>发布</span></button>',layout)}<output>尚未发布</output></section>`;
  const outerShadow = `<style>${css}</style><article data-panel="calibration"><p>设备校准记录经双层组件审核。</p>${wrap('<lab-security aria-label="校准审批组件"></lab-security>',layout)}</article>`;
  return doc("星港实验室 · 预约工作台", `<div class="shell"><nav aria-label="实验室导航"><h2>STARPORT LAB</h2><a href="#equipment">设备预约</a><a href="#gates">门禁领取</a><a href="#calibration">校准发布</a><p>独立测试站<br>布局 ${layout}</p><a href="/?layout=${layout%3+1}">切换 DOM 布局</a></nav><div><header data-zone="workbench"><div><small>共享仪器 / 本地演练</small><h1>实验设备预约</h1></div>${wrap('<button aria-label="创建预约 &quot;快速&quot; &amp; 草稿" data-op="create-booking"><span>创建预约</span></button>',layout)}</header><main><div class="controls"><label>设备查询 <input name="equipment_query" aria-label="筛选设备" id="field-${nonce()}" value="全部设备"></label><span class="tag">动态 ID · 动态包装层 · 重排设备</span></div><section id="equipment" data-zone="available"><h2>本周可用设备</h2><div class="catalog">${cards}</div></section><div class="split" id="gates"><section class="box"><h2>北区领取台</h2><iframe title="北区领取台" id="gate-${nonce()}" src="/north?layout=${layout}&token=${nonce()}"></iframe></section><section class="box"><h2>南区领取台</h2><iframe title="南区领取台" id="gate-${nonce()}" src="/south?layout=${layout}&token=${nonce()}"></iframe></section><section class="box wide" id="calibration"><h2>组件内校准审批</h2><lab-console aria-label="实验室校准控制台" id="console-${nonce()}"></lab-console></section></div><aside class="archive" data-zone="archive"><h3>归档区（同名干扰）</h3><article data-equipment="LASER-02">停用设备 ${wrap('<button data-op="reserve">预约</button>',layout)}</article><button data-op="create-booking">创建预约</button></aside><section class="box" style="margin-top:20px"><h2>独立操作回执</h2><output id="last-event">尚无操作</output><ol id="events"></ol></section></main></div></div><script>
window.creationFixture={layout:${layout},nonce:${JSON.stringify(nonce())},actions:[]};
function record(key){window.creationFixture.actions.push(key);document.querySelector('#last-event').textContent=key;const li=document.createElement('li');li.textContent=key;document.querySelector('#events').prepend(li)}
document.querySelector('header button').onclick=()=>record('create-booking');
document.querySelector('[data-zone="available"]').onclick=event=>{const button=event.target.closest('button');if(button)record('reserve:'+button.closest('article').dataset.equipment)};
document.querySelector('[data-zone="archive"]').onclick=()=>record('WRONG-ARCHIVE');
window.addEventListener('message',event=>{const frames=[...document.querySelectorAll('iframe')];if(event.origin===location.origin&&frames.some(frame=>frame.contentWindow===event.source)&&event.data?.type==='lab-created-action')record(event.data.key)});
const outer=document.querySelector('lab-console').attachShadow({mode:'open'});outer.innerHTML=${JSON.stringify(outerShadow)};
const inner=outer.querySelector('lab-security').attachShadow({mode:'open'});inner.innerHTML=${JSON.stringify(nestedShadow)};
inner.querySelector('button').onclick=()=>{inner.querySelector('output').textContent='校准已发布';record('nested-shadow')};
</script>`);
}

const server = http.createServer((request,response)=>{
  const url = new URL(request.url,`http://127.0.0.1:${port}`);
  const layout = [1,2,3].includes(Number(url.searchParams.get("layout"))) ? Number(url.searchParams.get("layout")) : 1;
  response.setHeader("Cache-Control","no-store");
  if(url.pathname==="/favicon.ico"){response.writeHead(204).end();return;}
  if(!["/","/north","/south","/vault"].includes(url.pathname)){response.writeHead(404).end();return;}
  response.writeHead(200,{"Content-Type":"text/html; charset=utf-8"});
  response.end(url.pathname==="/"?mainPage(layout):childPage(url.pathname.slice(1),layout));
});
server.on("error",error=>{console.error(error.message);process.exitCode=1});
server.listen(port,"127.0.0.1",()=>console.log(`从零生成元素测试站：http://127.0.0.1:${port}/`));
