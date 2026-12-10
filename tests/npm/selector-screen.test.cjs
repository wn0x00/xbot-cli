const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('src/web/assets/selector-screen.js', 'utf8');

function fixture() {
  const properties = new Map(), root = {parentElement:null,scrollLeft:0,scrollTop:0,isConnected:true,
    hasAttribute:()=>false,getAttribute:()=>'',removeAttribute:()=>{},appendChild:()=>{},scrollTo:()=>{},getRootNode:()=>({}),
    style:{getPropertyValue:k=>properties.get(k)||'',getPropertyPriority:()=>'',setProperty:(k,v)=>properties.set(k,v),removeProperty:k=>properties.delete(k)}};
  let timer;
  const context = {scrollX:4,scrollY:8,innerWidth:800,innerHeight:600,clearTimeout:()=>{},
    setTimeout:fn=>(timer=fn,1),getComputedStyle:()=>({scrollbarGutter:'auto',visibility:'visible',display:'block'}),
    document:{documentElement:root,createElement:()=>({style:{setProperty(k,v){this[k]=v}},setAttribute(){},remove(){this.removed=true}})}};
  context.window=context;context.top=context;
  context.scrollTo=({left,top})=>{context.scrollX=left;context.scrollY=top};
  const target={isConnected:true,parentElement:root,scrollLeft:2,scrollTop:3,
    getBoundingClientRect:()=>({x:10,y:20,left:10,top:20,right:110,bottom:60,width:100,height:40}),
    scrollIntoView(){context.scrollX=99;context.scrollY=200;this.scrollTop=90},
    scrollTo({left,top}){this.scrollLeft=left;this.scrollTop=top}};
  const screen=vm.runInNewContext(source,context);
  return {context,target,screen,properties,watchdog:()=>timer()};
}

test('red overlays preserve the target style and restore scroll and scrollbar gutter',()=>{
  const f=fixture(),before=Object.keys(f.target);
  const rects=f.screen([f.target],'scroll','capture',[]);
  f.screen([],'overlay','capture',rects);
  const overlay=f.context.capture.overlays[0];
  assert.equal(overlay.style.border,'2px solid rgb(255, 0, 0)');
  assert.equal(overlay.style['pointer-events'],'none');
  assert.deepEqual(Object.keys(f.target),before);
  assert.equal(f.screen([],'cleanup','capture',[]),true);
  assert.equal(overlay.removed,true);
  assert.deepEqual([f.context.scrollX,f.context.scrollY,f.target.scrollTop],[4,8,3]);
  assert.equal(f.properties.has('scrollbar-gutter'),false);
});

test('cleanup removes overlays after a capture exception; watchdog handles process loss',()=>{
  for(const watchdog of [false,true]){
    const f=fixture();
    try {const r=f.screen([f.target],'begin','capture',[]);f.screen([],'overlay','capture',r);throw Error('capture failed')}
    catch(error) {assert.equal(error.message,'capture failed');if(watchdog)f.watchdog();else f.screen([],'cleanup','capture',[])}
    assert.equal(f.context.capture,undefined);
    assert.deepEqual([f.context.scrollX,f.context.scrollY],[4,8]);
  }
});

test('group coordinates are measured after reserving the scrollbar gutter',()=>{
  const f=fixture();
  const targets=[0,1,2].map(i=>({...f.target,getBoundingClientRect(){
    const x=100+i*(f.properties.get('scrollbar-gutter')==='stable'?200:215);
    return {x,y:20,left:x,top:20,right:x+80,bottom:60,width:80,height:40};
  }}));
  const rects=f.screen(targets,'begin','capture',[]);
  f.screen([],'overlay','capture',rects);
  assert.deepEqual(Array.from(f.context.capture.overlays,el=>el.style.left),['104px','304px','504px']);
  f.screen([],'cleanup','capture',[]);
  assert.equal(f.properties.has('scrollbar-gutter'),false);
});

const screenshotSource = fs.readFileSync('src/web/assets/selector-screenshot.js', 'utf8');
function backgroundCapture(failAt) {
  const calls = [], cleared = [];
  const screenshot = vm.runInNewContext(screenshotSource, {
    window: {debuggerManager: {get(tab) {
      assert.equal(tab, 123);
      return {async sendCommand({method, commandParam}) {
        calls.push({method, commandParam});
        if (method === failAt) throw Error('fixture ' + method);
        if (method === 'Page.captureScreenshot') {
          if (failAt === 'timeout') return new Promise(()=>{});
          return {data:'fixture-png'};
        }
        return {};
      }};
    }}},
    setTimeout(callback, delay) {
      assert.equal(delay, 15000);
      if (failAt === 'timeout') queueMicrotask(callback);
      return 7;
    },
    clearTimeout: timer=>cleared.push(timer)
  });
  return {screenshot, calls, cleared};
}

test('background screenshot renders without activating the tab and always stops its screencast', async()=>{
  const f=backgroundCapture(), clip={x:100,y:200,width:300,height:80,scale:1};
  assert.equal((await f.screenshot(123,clip)).data,'fixture-png');
  assert.deepEqual(f.calls.map(c=>c.method),['Page.startScreencast','Page.captureScreenshot','Page.stopScreencast']);
  assert.equal(f.calls[1].commandParam.clip,clip);
  assert.equal(f.calls[1].commandParam.captureBeyondViewport,true);
  assert.deepEqual(f.cleared,[7]);
});

test('capture failure and timeout stop background rendering without a foreground fallback', async()=>{
  for(const failure of ['Page.captureScreenshot','timeout']) {
    const f=backgroundCapture(failure);
    await assert.rejects(f.screenshot(123,{}),failure==='timeout'?/后台元素截图超时/:/fixture Page.captureScreenshot/);
    assert.deepEqual(f.calls.map(c=>c.method),['Page.startScreencast','Page.captureScreenshot','Page.stopScreencast']);
    assert.deepEqual(f.cleared,[7]);
  }
});

test('failed start does not stop a competing screencast; failed cleanup is reported', async()=>{
  const start=backgroundCapture('Page.startScreencast');
  await assert.rejects(start.screenshot(123,{}),/fixture Page.startScreencast/);
  assert.deepEqual(start.calls.map(c=>c.method),['Page.startScreencast']);
  const stop=backgroundCapture('Page.stopScreencast');
  await assert.rejects(stop.screenshot(123,{}),/fixture Page.stopScreencast/);
  assert.deepEqual(stop.cleared,[7]);
});

const captureSource = fs.readFileSync('src/web/assets/selector-capture.js', 'utf8');
function nativeCapture(attributes, matches, count=1, tag='a', poolCount=count) {
  const pool=Array.from({length:poolCount},()=>({isConnected:true,localName:tag,
    getAttribute:()=>null,setAttribute(){},removeAttribute(){},getRootNode:()=>({})}));
  const targets=pool.slice(0,count);
  const path=[{name:tag,selected:true,attributes:attributes.map(a=>({operator:'equal',required:false,...a})),
    toXPathNode(){return this.name+this.attributes.filter(a=>a.required).map(a=>
      a.operator==='contains'?`[contains(@${a.name}, "${a.value}")]`:
        `[${a.name==='innerText'?'normalize-space(.)':'@'+a.name}="${a.value}"]`).join('')}}];
  const context={CSS:{escape:x=>x},XPathResult:{ORDERED_NODE_SNAPSHOT_TYPE:7},
    document:{evaluate(xpath){const indices=matches(xpath);return {snapshotLength:indices.length,snapshotItem:i=>pool[indices[i]]}}}};
  context.window=context;
  const capture=vm.runInNewContext(captureSource,context);
  let preview;
  const result=capture(targets,()=>{context.uiaShadowElementCache=new Map();
    context.uiaDispatcher={invoke:()=>({status:'success',result:{path,xpathSegments:['stale-native-segment']}})};},
    matches=>{preview=matches;return matches.map((_,i)=>({x:i,y:0,width:1,height:1}));});
  return {result,targets,context,preview};
}

test('capture retains link text when the native generator considers a slash unique',()=>{
  const {result,context}=nativeCapture([
    {name:'href',value:'/',operator:'contains',required:true},
    {name:'innerText',value:'切换 DOM 布局'}],()=>[0]);
  assert.deepEqual(Array.from(result.xpath_segments),['//a[contains(@href, "/")][normalize-space(.)="切换 DOM 布局"]']);
  assert.equal(result.path[0].attributes.find(a=>a.name==='innerText').required,true);
  assert.equal(context.uiaDispatcher,undefined);
});

test('similar element capture must retain every selected object when adding semantics',()=>{
  const {result}=nativeCapture([{name:'id',value:'first-item'}, {name:'innerText',value:'预约'}],
    xpath=>xpath.includes('@id=')?[0]:[0,1,2],3,'button');
  assert.equal(result.path[0].attributes.find(a=>a.name==='id').required,false);
  assert.deepEqual(Array.from(result.xpath_segments),['//button[normalize-space(.)="预约"]']);
});

test('similar samples expand to the native group and preview all matches without narrowing it',()=>{
  const {result,preview}=nativeCapture([
    {name:'class',value:'mnav',operator:'contains',required:true},
    {name:'id',value:'sample-tab'},{name:'innerText',value:'贴吧'}],
    xpath=>xpath.includes('@id=')?[0,1]:xpath.includes('normalize-space')?[0]:[0,1,2,3],2,'a',4);
  assert.equal(result.count,4);
  assert.equal(result.sample_count,2);
  assert.equal(preview.length,4);
  assert.equal(result.rectangles.length,4);
  assert.deepEqual(Array.from(result.xpath_segments),['//a[contains(@class, "mnav")]']);
});

test('similar capture rejects a native group which misses one supplied sample',()=>{
  assert.throws(()=>nativeCapture([{name:'class',value:'mnav',required:true}],()=>[0,2,3],2,'a',4),
    /未覆盖全部样本/);
});

test('capture does not strengthen a frame with a generated DOM ID',()=>{
  for(const id of ['gate-eca92ae9','field-892adb73','radix-abc123','panel-123456','auto-ab12xy34']) {
    const {result}=nativeCapture([{name:'id',value:id},{name:'title',value:'北区领取台'}],()=>[0],1,'iframe');
    assert.equal(result.path[0].attributes.find(a=>a.name==='id').required,false,id);
    assert.deepEqual(Array.from(result.xpath_segments),['//iframe[@title="北区领取台"]']);
  }
});

test('capture rejects extra matches even when native selection reported success',()=>{
  assert.throws(()=>nativeCapture([{name:'innerText',value:'查询'}],()=>[0,0]),/未精确匹配/);
});
