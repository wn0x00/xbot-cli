"use strict";

// 影刀元素库编辑测试页：供人工捕获普通元素、相似元素、iframe 和 open Shadow DOM。
// 运行 node tests/preview/selector-editor.cjs，默认仅监听 http://127.0.0.1:8877。
// 初始版用于捕获；?version=2 只改变部分定位属性，供后续验证原元素的维护编辑。
const http = require("node:http");

const port = Number(process.env.XBOT_SELECTOR_TEST_PORT || 8877);
const style = `
*{box-sizing:border-box}body{margin:0;background:#f3f5f9;color:#1f2937;font:15px/1.5 "Segoe UI","Microsoft YaHei",sans-serif}
main{max-width:1240px;margin:auto;padding:24px}h1{font-size:26px;margin:0 0 6px}h2{font-size:18px;margin:0}
p{margin:6px 0 14px}.muted{color:#657084}.toolbar{display:flex;gap:12px;align-items:center;flex-wrap:wrap;margin:16px 0 22px}
.badge{font-size:12px;background:#eaf0ff;color:#2458ba;padding:4px 10px;border-radius:6px}.grid{display:grid;grid-template-columns:1fr 1fr;gap:18px}
.panel{background:white;border:1px solid #dde3ed;border-radius:12px;padding:20px;min-width:0}.panel-head{display:flex;align-items:center;justify-content:space-between;gap:10px;margin-bottom:8px}
.fields{display:grid;grid-template-columns:1fr 1fr;gap:12px;margin:14px 0}label{display:block;font-size:14px}
input:not([type=checkbox]),select{display:block;width:100%;margin-top:5px;border:1px solid #bac5d5;border-radius:6px;padding:8px;background:white;color:#1f2937;font:inherit}
input[type=checkbox]{margin:0 7px 0 0;accent-color:#3268d5}.check{display:flex;align-items:center;margin:12px 0}
button,.link{border:1px solid #bdc9db;border-radius:6px;background:white;padding:7px 13px;cursor:pointer;color:#24416c;font:inherit;text-decoration:none;display:inline-block}
button:hover,.link:hover{background:#edf3ff}button.primary{background:#3268d5;border-color:#3268d5;color:white}button:focus-visible,a:focus-visible,input:focus-visible,select:focus-visible{outline:3px solid #85adff;outline-offset:2px}
output{display:block;color:#176440;background:#eff8f2;padding:9px 11px;border-radius:6px;margin-top:14px;min-height:39px;font-size:14px}
table{width:100%;border-collapse:collapse;font-size:14px;margin-top:12px}th,td{text-align:left;padding:11px 5px;border-bottom:1px solid #e7ebf2;white-space:nowrap}th{color:#68768b;font-weight:500}td button{padding:4px 9px;font-size:13px}
iframe{display:block;width:100%;height:242px;border:1px dashed #a9bada;border-radius:8px;background:#fbfdff;margin-top:12px}
selector-profile{display:block;margin-top:12px}.log{margin-top:18px}.log ol{padding-left:24px;margin-bottom:0}.log li{padding:3px 0;font-size:14px}.frame-page{background:#fbfdff;padding:14px}.frame-page .fields{margin:10px 0}.frame-page p{font-size:13px}.frame-page output{margin-top:10px}
@media(max-width:900px){.grid{grid-template-columns:1fr}main{padding:16px}h1{font-size:23px}}`;

function document(title, body) {
  return `<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>${title}</title><style>${style}</style></head><body>${body}</body></html>`;
}

function framePage(version) {
  return document("iframe 配送信息 · Selector 测试", `
<section class="frame-page" aria-label="iframe 配送信息表单">
  <p class="muted">这是独立 iframe 文档，内部也有“保存”按钮。</p>
  <form id="shipping-form-v${version}" data-case="iframe-form">
    <div class="fields">
      <label for="shipping-city-v${version}">配送城市<input id="shipping-city-v${version}" name="city_v${version}" value="杭州市" data-field="city"></label>
      <label for="shipping-method-v${version}">配送方式<select id="shipping-method-v${version}" data-field="method"><option value="express">快递</option><option value="pickup">自提</option></select></label>
    </div>
    <button class="primary" type="submit" id="shipping-save-v${version}" data-action="save-shipping">保存</button>
    <output id="shipping-result" aria-live="polite">iframe：尚未保存</output>
  </form>
</section>
<script>
let saves = 0;
document.querySelector('form').addEventListener('submit', event => {
  event.preventDefault();
  const city = document.querySelector('[data-field="city"]').value;
  const method = document.querySelector('[data-field="method"]').selectedOptions[0].textContent;
  const text = 'iframe：已保存 ' + (++saves) + ' 次，' + city + ' / ' + method;
  document.querySelector('output').textContent = text;
  parent.postMessage({type:'selector-lab-action', scope:'iframe', text}, location.origin);
});
window.selectorFixture = {version:${version}, kind:'iframe'};
</script>`);
}

function mainPage(version) {
  const orders = [
    {id:"SO1001", customer:"客户甲", product:"蓝色笔记本"},
    {id:"SO1002", customer:"客户乙", product:"无线鼠标"},
    {id:"SO1003", customer:"客户丙", product:"桌面台灯"},
  ];
  const shadowMarkup = `
<style>${style}:host{display:block;background:#fbfdff;border:1px dashed #a9bada;border-radius:8px;padding:14px}form{margin:0}</style>
<form id="profile-form-v${version}" aria-label="Shadow Root 联系人表单" data-case="shadow-form">
  <p class="muted">按钮与输入框位于 #shadow-root (open) 内。</p>
  <div class="fields">
    <label for="shadow-name-v${version}">联系人<input id="shadow-name-v${version}" name="contact_v${version}" value="李四" data-field="contact"></label>
    <label for="shadow-channel-v${version}">通知渠道<select id="shadow-channel-v${version}" data-field="channel"><option value="email">邮件</option><option value="sms">短信</option></select></label>
  </div>
  <button class="primary" type="submit" id="shadow-save-v${version}" data-action="save-contact">保存</button>
  <output id="shadow-result" aria-live="polite">Shadow Root：尚未保存</output>
</form>`;

  return document("影刀 Selector 元素捕获测试台", `
<main>
  <header>
    <h1>影刀 Selector 元素捕获测试台</h1>
    <p class="muted">四类元素均可独立操作；只使用本地数据，刷新后恢复初始状态。</p>
    <div class="toolbar">
      <strong class="badge" id="fixture-version">${version === 1 ? "初始版 V1 · 请在此版本捕获" : "变更版 V2 · 用于编辑验证"}</strong>
      <a class="link" id="switch-version" href="/?version=${version === 1 ? 2 : 1}">${version === 1 ? "切换至变更版 V2" : "返回初始版 V1"}</a>
      <button id="reset-actions" type="button">重置交互</button>
      <span class="muted">变更版修改部分 id / name / class，业务对象保持一致。</span>
    </div>
  </header>
  <div class="grid">
    <section class="panel" id="normal-elements" aria-labelledby="normal-heading" data-case="normal">
      <div class="panel-head"><h2 id="normal-heading">01 普通元素</h2><span class="badge">主文档</span></div>
      <p class="muted">建议捕获“姓名”输入框、“客户类型”下拉框和“保存”按钮。</p>
      <form id="customer-form-v${version}">
        <div class="fields">
          <label for="normal-name-v${version}">姓名<input id="normal-name-v${version}" name="customer_v${version}" value="张三" data-field="customer"></label>
          <label for="normal-type-v${version}">客户类型<select id="normal-type-v${version}" data-field="customer-type"><option value="personal">个人客户</option><option value="company">企业客户</option></select></label>
        </div>
        <label class="check"><input type="checkbox" id="normal-enabled-v${version}" data-field="enabled" checked>启用通知</label>
        <button class="primary customer-submit-v${version}" id="normal-save-v${version}" type="submit" data-action="save-customer">保存</button>
        <output id="normal-result" aria-live="polite">普通元素：尚未保存</output>
      </form>
    </section>
    <section class="panel" id="similar-elements" aria-labelledby="similar-heading" data-case="similar">
      <div class="panel-head"><h2 id="similar-heading">02 相似元素组</h2><span class="badge">3 条固定订单</span></div>
      <p class="muted">建议捕获整组“处理”按钮，并单独捕获 SO1002 的“处理”。</p>
      <table aria-label="待处理订单"><thead><tr><th>订单号</th><th>客户 / 商品</th><th>操作</th></tr></thead>
        <tbody>${orders.map(order => `<tr class="order-record-v${version}" data-order-id="${order.id}" id="order-${order.id}-v${version}"><td>${order.id}</td><td>${order.customer}<br><span class="muted">${order.product}</span></td><td><button type="button" data-action="view-order">查看</button> <button type="button" class="order-process-v${version}" data-action="process-order">处理</button></td></tr>`).join("")}</tbody>
      </table>
      <output id="similar-result" aria-live="polite">相似元素组：尚未操作</output>
    </section>
    <section class="panel" id="iframe-elements" aria-labelledby="iframe-heading" data-case="iframe">
      <div class="panel-head"><h2 id="iframe-heading">03 iframe 元素</h2><span class="badge">独立同源文档</span></div>
      <p class="muted">建议捕获 iframe 内的“配送城市”及“保存”按钮。</p>
      <iframe id="shipping-frame-v${version}" name="shipping_frame_v${version}" title="配送信息 iframe" src="/frame?version=${version}"></iframe>
    </section>
    <section class="panel" id="shadow-elements" aria-labelledby="shadow-heading" data-case="shadow">
      <div class="panel-head"><h2 id="shadow-heading">04 Shadow Root 元素</h2><span class="badge">mode: open</span></div>
      <p class="muted">建议捕获 Shadow Root 内的“联系人”及“保存”按钮。</p>
      <selector-profile id="contact-host-v${version}" data-component="contact-profile"></selector-profile>
    </section>
  </div>
  <section class="panel log" aria-labelledby="log-heading"><div class="panel-head"><h2 id="log-heading">操作记录</h2><span class="muted">显示最近 8 次操作</span></div><ol id="action-log" aria-live="polite"><li data-empty>尚未操作，请先捕获上方元素。</li></ol></section>
</main>
<script>
window.selectorFixture = {version:${version}, kind:'main', actions:[]};
function record(scope, text) {
  window.selectorFixture.actions.push({scope,text});
  const log = document.querySelector('#action-log');
  log.querySelector('[data-empty]')?.remove();
  const item = document.createElement('li');
  item.textContent = text;
  log.prepend(item);
  while (log.children.length > 8) log.lastElementChild.remove();
}
document.querySelector('#reset-actions').addEventListener('click', () => location.reload());
let normalSaves = 0;
document.querySelector('#normal-elements form').addEventListener('submit', event => {
  event.preventDefault();
  const name = document.querySelector('[data-field="customer"]').value;
  const type = document.querySelector('[data-field="customer-type"]').selectedOptions[0].textContent;
  const enabled = document.querySelector('[data-field="enabled"]').checked;
  const text = '普通元素：已保存 ' + (++normalSaves) + ' 次，' + name + ' / ' + type + ' / 通知' + (enabled ? '开启' : '关闭');
  document.querySelector('#normal-result').textContent = text;
  record('normal', text);
});
document.querySelector('#similar-elements tbody').addEventListener('click', event => {
  const button = event.target.closest('button');
  if (!button) return;
  const row = button.closest('[data-order-id]');
  const text = '相似元素组：' + row.dataset.orderId + ' / ' + button.textContent;
  document.querySelector('#similar-result').textContent = text;
  record('similar', text);
});
const shadow = document.querySelector('selector-profile').attachShadow({mode:'open'});
shadow.innerHTML = ${JSON.stringify(shadowMarkup)};
let shadowSaves = 0;
shadow.querySelector('form').addEventListener('submit', event => {
  event.preventDefault();
  const name = shadow.querySelector('[data-field="contact"]').value;
  const channel = shadow.querySelector('[data-field="channel"]').selectedOptions[0].textContent;
  const text = 'Shadow Root：已保存 ' + (++shadowSaves) + ' 次，' + name + ' / ' + channel;
  shadow.querySelector('output').textContent = text;
  record('shadow', text);
});
window.addEventListener('message', event => {
  const frame = document.querySelector('iframe');
  if (event.origin !== location.origin || event.source !== frame.contentWindow || event.data?.type !== 'selector-lab-action') return;
  record('iframe', event.data.text);
});
</script>`);
}

const server = http.createServer((req, res) => {
  const url = new URL(req.url, `http://127.0.0.1:${port}`);
  const version = url.searchParams.get("version") === "2" ? 2 : 1;
  res.setHeader("Cache-Control", "no-store");
  if (url.pathname === "/favicon.ico") {
    res.writeHead(204).end();
    return;
  }
  if (url.pathname !== "/" && url.pathname !== "/frame") {
    res.writeHead(404, {"Content-Type":"text/plain; charset=utf-8"}).end("未找到测试页面");
    return;
  }
  res.writeHead(200, {"Content-Type":"text/html; charset=utf-8"});
  res.end(url.pathname === "/frame" ? framePage(version) : mainPage(version));
});
server.on("error", error => { console.error(error.message); process.exitCode = 1; });
server.listen(port, "127.0.0.1", () => console.log(`Selector 捕获测试台：http://127.0.0.1:${port}/`));
