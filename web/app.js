'use strict';
const $ = id => document.getElementById(id);
const canvas = $('view'), keys = $('keys'), files = $('files');
function notice(text, action) {
  $('notice').hidden = !text;
  $('message').textContent = text || '';
  $('select').hidden = action !== 'pick';
  $('retry').hidden = action !== 'reload';
  $('dismiss').hidden = action !== 'dismiss' && action !== 'pick';
}
$('retry').onclick = () => location.reload();
$('dismiss').onclick = () => notice();
function renderer() {
  const gl = canvas.getContext('webgl2', {alpha:false, antialias:false, depth:false});
  if (!gl) throw Error('WebGL 2를 사용할 수 없습니다. 브라우저의 그래픽 가속을 켜 주세요.');
  const program = gl.createProgram();
  function shader(kind, source) {
    const s = gl.createShader(kind);
    gl.shaderSource(s, source);
    gl.compileShader(s);
    if (!gl.getShaderParameter(s,gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(s));
    gl.attachShader(program,s);
    gl.deleteShader(s);
  }
  shader(gl.VERTEX_SHADER, `#version 300 es
  layout(location=0) in vec2 pos;
  layout(location=1) in vec2 uv;
  layout(location=2) in vec4 color;
  uniform vec2 size;
  out vec2 coord;
  out vec4 tint;
  void main(){
    gl_Position=vec4(pos / size * vec2(2.,-2.) + vec2(-1.,1.),0.,1.);
    coord=uv; tint=color;
  }`);
  shader(gl.FRAGMENT_SHADER, `#version 300 es
  precision highp float;
  uniform sampler2D pixels;
  in vec2 coord;
  in vec4 tint;
  out vec4 outColor;
  void main(){outColor=tint*texture(pixels,coord);}`);
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program,gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(program));
  gl.useProgram(program);
  const size = gl.getUniformLocation(program,'size');
  gl.bindBuffer(gl.ARRAY_BUFFER,gl.createBuffer());
  gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER,gl.createBuffer());
  for (const i of [0,1,2]) gl.enableVertexAttribArray(i);
  gl.vertexAttribPointer(0,2,gl.FLOAT,false,20,0);
  gl.vertexAttribPointer(1,2,gl.FLOAT,false,20,8);
  gl.vertexAttribPointer(2,4,gl.UNSIGNED_BYTE,true,20,16);
  gl.enable(gl.BLEND);
  gl.blendFunc(gl.ONE,gl.ONE_MINUS_SRC_ALPHA);
  gl.enable(gl.SCISSOR_TEST);
  const textures = new Map();
  const decoder = new TextDecoder();
  return buffer => {
    const data = new DataView(buffer);
    let at = 0;
    function word() { const n = data.getUint32(at,true); at+=4; return n; }
    function float() { const n = data.getFloat32(at,true); at+=4; return n; }
    function bytes(length) { const b = new Uint8Array(buffer,at,length); at+=length; return b; }
    const meta = JSON.parse(decoder.decode(bytes(word())));
    const w = meta.width, h = meta.height;
    if (canvas.width !== w || canvas.height !== h) { canvas.width=w; canvas.height=h; }
    gl.viewport(0,0,w,h);
    gl.scissor(0,0,w,h);
    gl.clearColor(.07,.13,.21,1);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.uniform2f(size,w,h);
    for(let count=word();count>0;count--) {
      const id=word(), partial=word(), x=word(), y=word(), tw=word(), th=word();
      if (!textures.has(id)) textures.set(id,gl.createTexture());
      gl.bindTexture(gl.TEXTURE_2D,textures.get(id));
      const rgba=bytes(tw*th*4);
      if (partial) gl.texSubImage2D(gl.TEXTURE_2D,0,x,y,tw,th,gl.RGBA,gl.UNSIGNED_BYTE,rgba);
      else {
        gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);
        gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.LINEAR);
        gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);
        gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);
        gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,tw,th,0,gl.RGBA,gl.UNSIGNED_BYTE,rgba);
      }
    }
    while(at<buffer.byteLength) {
      const id=word(), x=Math.round(float()), y=Math.round(float()), right=Math.round(float()), bottom=Math.round(float());
      const nv=word(), ni=word();
      gl.scissor(x,h-bottom,Math.max(0,right-x),Math.max(0,bottom-y));
      gl.bindTexture(gl.TEXTURE_2D,textures.get(id));
      gl.bufferData(gl.ARRAY_BUFFER,bytes(nv*20),gl.STREAM_DRAW);
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER,bytes(ni*4),gl.STREAM_DRAW);
      gl.drawElements(gl.TRIANGLES,ni,gl.UNSIGNED_INT,0);
    }
    for (const id of meta.free) { gl.deleteTexture(textures.get(id)); textures.delete(id); }
    return meta;
  };
}

let session, paint, modifiers=0, dirty=true, sending=false, timer, scheduled=false;
let events=[], active=false, textFocus=false, storageWarning=false;
const cursors={PointingHand:'pointer',Text:'text',Grab:'grab',Grabbing:'grabbing',Crosshair:'crosshair',ResizeHorizontal:'ew-resize',ResizeVertical:'ns-resize',NotAllowed:'not-allowed'};
function mods(e) {return +e.altKey + 2*e.ctrlKey + 4*e.shiftKey + 8*e.metaKey;}
function viewport(){
  return {w:Math.min(canvas.clientWidth,2560),h:Math.min(canvas.clientHeight,1600)};
}
function point(e) {
  const r=canvas.getBoundingClientRect(), s=viewport();
  return {x:(e.clientX-r.left)*s.w/r.width,y:(e.clientY-r.top)*s.h/r.height};
}
async function post(route,body=null,headers={},id=session){
  const r=await fetch('api/'+route,{method:'POST',headers:{'X-ShipCAD':id,...headers},body});
  if(!r.ok) throw Error(({410:'설계 연결이 만료되었습니다.',413:'파일 크기가 제한을 초과했습니다.',429:'사용 중인 작업 창이 너무 많습니다.'})[r.status] || '서버 요청 실패 ('+r.status+')');
  return r;
}
function fail(e){active=false; clearTimeout(timer); notice(e.message || '서버 연결을 확인하세요.', 'reload');}
function request(evt){
  if(evt){
    if(evt.t==='move' && events.at(-1)?.t==='move') events.pop();
    events.push(evt);
  }
  dirty=true;
  if(!active || sending || scheduled) return;
  clearTimeout(timer);
  scheduled=true;
  requestAnimationFrame(frame);
}
const resource=$('resource');
let pendingDrop=[], pickerRole;
function chooseResource(dropped=[]){
  if(!active || resource.open)return;
  pendingDrop=dropped;
  $('resource-text').textContent=(dropped.length ? '파일 '+dropped.length+'개' : '추가할 파일')+'의 설계 용도를 선택하세요.';
  resource.showModal();
}
$('cancel').onclick=()=>{pendingDrop=[];resource.close();};
resource.oncancel=()=>{pendingDrop=[];};
for(const role of ['Hull','Outfit']){
  $(role.toLowerCase()).onclick=()=>{
    resource.close();
    if(pendingDrop.length){upload(pendingDrop,role);pendingDrop=[];}
    else pick(role);
  };
}
function pick(role){
  if(!role){chooseResource();return;}
  pickerRole=role;
  if(navigator.userActivation?.isActive) {
    try { files.showPicker(); return; } catch {}
  }
  notice(role+' · RVM 또는 REV 파일을 고르세요.','pick');
}
async function downloadRvm(){
  let url;
  try {
    const response=await post('rvm/export');
    url=URL.createObjectURL(await response.blob());
    const a=document.createElement('a');
    a.download='ShipCAD.rvm';
    a.href=url;
    document.body.append(a);
    a.click();
    a.remove();
  }catch{
    notice('다운로드에 실패했습니다. 내보내기를 다시 시도해 주세요.','dismiss');
  }finally{
    if(url)setTimeout(()=>URL.revokeObjectURL(url),60000);
  }
}
async function frame(){
  scheduled=false;
  if(!active || sending) return;
  dirty=false; sending=true;
  try {
    const input={...viewport(),events:events.splice(0,1024),m:modifiers,focused:document.hasFocus()};
    const response=await post('frame',JSON.stringify(input),{'Content-Type':'application/json'});
    const meta=paint(await response.arrayBuffer());
    canvas.dataset.view=meta.view;
    canvas.dataset.status=meta.status;
    canvas.style.cursor=cursors[meta.cursor]||'default';
    document.title='ShipCAD.ai · '+meta.view;
    if(!canvas.dataset.ready){
      canvas.dataset.ready='true';
      if(storageWarning)notice('브라우저 저장소가 꺼져 있어 이 창을 닫으면 저장한 설계에 다시 접근할 수 없습니다.','dismiss');
      else notice();
    }
    if(meta.ime!==textFocus) {
      textFocus=meta.ime;
      if (document.hasFocus()) (textFocus?keys:canvas).focus({preventScroll:true});
    }
    if(meta.pick) pick(meta.role);
    if(meta.download) await downloadRvm();
    if(meta.copy) {
      try { await navigator.clipboard.writeText(meta.copy); }
      catch { prompt('아래 내용을 복사하세요.',meta.copy); }
    }
    if(meta.paste){
      try{request({t:'paste',text:await navigator.clipboard.readText()});}
      catch{notice('Ctrl 또는 ⌘ 키와 V를 눌러 붙여넣으세요.','dismiss');}
    }
    if(active)timer=setTimeout(()=>request(), Math.max(8,meta.delay));
  } catch(e){fail(e);}
  finally {sending=false;if(dirty||events.length)request();}
}
canvas.addEventListener('contextmenu',e=>e.preventDefault());
canvas.addEventListener('pointermove',e=>{modifiers=mods(e);request({t:'move',...point(e)});});
canvas.addEventListener('pointerleave',()=>request({t:'leave'}));
function button(e,down) {
  e.preventDefault(); modifiers=mods(e);
  if(down){
    canvas.setPointerCapture(e.pointerId);
    (textFocus?keys:canvas).focus({preventScroll:true});
    request({t:'move',...point(e)});
  }
  request({t:'button',button:e.button,down,m:modifiers,...point(e)});
}
canvas.onpointerdown=e=>button(e,true);
canvas.onpointerup=e=>button(e,false);
canvas.onpointercancel=e=>{button(e,false);request({t:'leave'});};
canvas.addEventListener('wheel',e=>{
  e.preventDefault();
  const unit=[1,16,480][e.deltaMode]||1;
  request({t:'move',...point(e)});
  request({t:'wheel',x:-e.deltaX*unit,y:-e.deltaY*unit,m:mods(e)});
},{passive:false});
window.onresize=()=>request();
window.onblur=()=>{modifiers=0;request({t:'focus',down:false});};
window.onfocus=()=>request({t:'focus',down:true});
for(const type of ['keydown','keyup']) addEventListener(type,e=>{
  if (resource.open || e.isComposing || e.key==='Process') return;
  const down=type==='keydown';
  modifiers=mods(e);
  if((e.ctrlKey||e.metaKey) && ['v','c','x'].includes(e.key.toLowerCase()))return;
  if((e.ctrlKey||e.metaKey) && e.key.toLowerCase()==='i'){
    e.preventDefault(); if(down) chooseResource(); return;
  }
  request({t:'key',key:e.key,down,repeat:e.repeat,m:modifiers});
  if(e.key==='Tab'||e.key==='Enter'||((e.ctrlKey||e.metaKey)&&['a','e'].includes(e.key.toLowerCase())))e.preventDefault();
  if(down && e.key.length===1 && !e.ctrlKey && !e.metaKey && document.activeElement!==keys)request({t:'text',text:e.key});
});
keys.oninput=e=>{
  if(e.isComposing)return;
  if(keys.value)request({t:'text',text:keys.value});
  keys.value='';
};
keys.oncompositionend=()=>{if(keys.value)request({t:'text',text:keys.value});keys.value='';};
addEventListener('paste',e=>{e.preventDefault();request({t:'paste',text:e.clipboardData.getData('text/plain')});});
for(const t of ['copy','cut'])addEventListener(t,e=>{e.preventDefault();request({t});});
let uploading=Promise.resolve();
function upload(selected,role) {
  uploading=uploading.then(async()=>{
    const errors=[];
    for(const f of selected) {
      if(!/\.(rvm|rev)$/i.test(f.name)||f.size>256*1024*1024){errors.push(f.name);continue;}
      notice(role+' 리소스 분석 중 · '+f.name);
      try {
        const name=btoa(String.fromCharCode(...new TextEncoder().encode(f.name)));
        const result=await (await post('rvm',f,{'X-Filename':name,'X-Resource':role})).json();
        if(result.status.includes('실패'))errors.push(f.name);
        request();
      }catch{errors.push(f.name);}
    }
    if(errors.length)notice('가져오지 못한 파일 · '+errors.join(', '),'dismiss');else notice();
  });
}
files.onchange=()=>{upload(Array.from(files.files),pickerRole);files.value='';};
window.ondragover=e=>e.preventDefault();
window.ondrop=e=>{e.preventDefault();if(active&&e.dataTransfer.files.length)chooseResource(Array.from(e.dataTransfer.files));};
canvas.onwebglcontextlost=()=>fail(Error('그래픽 연결이 끊겼습니다.'));
window.onpagehide=e=>{
  if(session && !e.persisted)fetch('api/close',{method:'POST',headers:{'X-ShipCAD':session},keepalive:true}).catch(()=>{});
};
async function start(){
  paint=renderer();
  let workspace;
  try { workspace=localStorage.getItem('shipcad.workspace'); } catch {}
  const result=await (await post('start',null,{},workspace||'new')).json();
  session=result.session;
  try {localStorage.setItem('shipcad.workspace',result.workspace);}catch{storageWarning=true;}
  active=true;
  request();
}
start().catch(fail);
