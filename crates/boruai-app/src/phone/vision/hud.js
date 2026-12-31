'use strict';
const $ = id => document.getElementById(id);
const secret = location.hash.slice(1) || sessionStorage.getItem('studio');
if (secret) {
  sessionStorage.setItem('studio',secret);
  history.replaceState(null,'',location.pathname);
}
let selection='window', lastRevision=-1, busy=false, points=null, pinch=false, request=0;
const hints = {
  window:['Sola yerleştir','Sağa yerleştir','Büyüt','Geri yükle'],
  files:['Önceki dosya','Sonraki dosya','Koleksiyona kopyala','İlk dosyaya dön']
};
function select(mode) {
  selection=mode;
  for (const name of Object.keys(hints)) $(name).setAttribute('aria-pressed',String(mode===name));
  $('choose').hidden=mode!=='window';
  $('inbox').hidden=mode!=='files';
  $('directions').replaceChildren(...hints[mode].map((label,i)=>{
    const li=document.createElement('li'), arrow=document.createElement('b');
    arrow.textContent=['←','→','↑','↓'][i];
    li.append(arrow,label);
    return li;
  }));
  $('error').textContent='';
}
async function send(op,extra={}) {
  const controller=new AbortController(),timer=setTimeout(()=>controller.abort(),5000);
  try {
    const response=await fetch('/visual/desktop',{method:'POST',signal:controller.signal,
      headers:{'Content-Type':'application/json',Authorization:'Bearer '+secret},body:JSON.stringify({op,...extra})});
    if(!response.ok) throw Error(({401:'PC terminalindeki panel bağlantısını kullan.',404:'Hedef bulunamadı. Listeyi yenile.',409:'Önce kamerayı aç.',422:'Gelen kutusu boş. Kumandadan bir dosya gönder.'})[response.status] || 'İşlem reddedildi.');
    return await response.json();
  } finally {clearTimeout(timer);}
}
function render(data) {
  const active=data.mode!=='preview';
  points=data.points;
  pinch=data.pinch;
  $('health').textContent='PC bağlı';
  $('health').classList.add('online');
  $('url').textContent=data.url;
  $('url').hidden=$('pin').hidden=!data.code;
  $('pin').textContent=data.code ? data.code.slice(0,4)+' '+data.code.slice(4) : '';
  $('connection').textContent=data.code?'Kamera bağlantısı':data.live?'Kamera açık':'Kamera eşleşti';
  $('help').textContent=data.code?'iPhone’da Safari ile bu adresi aç ve aşağıdaki kodu gir.':data.live?'Görüntü cihazda işleniyor.':'Telefondan kamerayı aç.';
  $('revoke').textContent=data.code?'Kodu yenile':'Kamera bağlantısını kes';
  if (active && data.mode!==selection) select(data.mode);
  $('active').textContent=active?'ETKİN  ·  '+data.remaining+' sn':'DENEME';
  $('active').classList.toggle('armed',active);
  $('target').textContent=data.target;
  $('stop').hidden=!active;
  $('arm').hidden=active;
  $('arm').disabled=!data.live || (selection==='window' && !$('windows').value);
  $('window').disabled=$('windows').disabled=$('refresh').disabled=active;
  $('files').disabled=active || !data.files;
  $('pose').textContent=!data.live?'Kamera bekleniyor':!points?'Elini kadraja getir':pinch?'Kaydır ve bırak':'El algılandı';
  $('readout').textContent=active?'Kontrol açık · '+(data.mode==='files'?'Dosyalar':'Pencere'):points?'21 nokta · Denemede işlem yapılmaz':'Deneme modunda işlem yapılmaz';
  if (data.revision!==lastRevision) {
    lastRevision=data.revision;
    $('events').replaceChildren(...(data.log.length?data.log:['Henüz hareket yok']).map(s=>{
      const li=document.createElement('li');li.textContent=s;return li;
    }));
  }
}
async function control(op,extra={}) {
  const id=++request;
  try {
    const state=await send(op,extra);
    if(id===request) render(state);
    if(op!=='status') $('error').textContent='';
  } catch(e) {
    $('error').textContent=e.message;
    if(op==='status') {
      $('health').classList.remove('online');
      $('health').textContent='Bağlantı yok';
      $('arm').disabled=true;
      points=null;
    }
  }
}
async function refresh() {
  $('windows').replaceChildren(new Option('Pencere seç',''));
  try {
    for (const w of (await send('targets')).windows) $('windows').add(new Option(w.name,w.id));
  } catch(e) { $('error').textContent=e.message; }
}
async function poll() {
  if(!busy) await control('status');
  setTimeout(poll,180);
}
$('window').onclick=()=>select('window');
$('files').onclick=()=>select('files');
$('refresh').onclick=refresh;
$('arm').onclick=async()=>{
  busy=true;
  try {await control(selection,selection==='window'?{hwnd:$('windows').value}:{});}
  finally {busy=false;}
};
$('stop').onclick=()=>control('stop');
$('revoke').onclick=()=>control('revoke');
window.addEventListener('keydown',e=>{if(e.key==='Escape')control('stop');});
window.addEventListener('pagehide',()=>fetch('/visual/desktop',{method:'POST',keepalive:true,headers:{
  'Content-Type':'application/json',Authorization:'Bearer '+secret},body:JSON.stringify({op:'stop'})}).catch(()=>{}));
select('window');
refresh();
poll();

const c=$('radar').getContext('2d');
const tau=Math.PI*2;
const edges=[[0,1,2,3,4],[0,5,6,7,8],[5,9,10,11,12],[9,13,14,15,16],[13,17,18,19,20],[17,0]];
function circle(r,color,width=2,start=0,end=tau) {
  c.beginPath();c.arc(0,0,r,start,end);c.lineWidth=width;c.strokeStyle=color;c.stroke();
}
const calm=matchMedia('(prefers-reduced-motion: reduce)').matches;
function paint(ms) {
  c.setTransform(1,0,0,1,425,425);
  c.clearRect(-425,-425,850,850);
  const angle=calm?0:ms*0.00025;
  const mint=pinch?'#ffd094':'#65f6dd';
  for(const r of [100,184,268,342,372]) circle(r,'#193b50',1.5);
  for(let i=0;i<120;i++) {
    const a=tau*i/120;
    circle(387,i%5?'#225169':'#76bfce',i%5?9:22,a,a+0.004);
  }
  for(let i=0;i<4;i++){
    const a=Math.PI/2*i;
    circle(343,'#357286',5,a-0.49,a+0.49);
    circle(366,mint,4,a+angle,a+angle+0.32);
  }
  c.strokeStyle='#234459'; c.lineWidth=1;
  c.beginPath();c.moveTo(0,-342);c.lineTo(0,342);c.moveTo(-342,0);c.lineTo(342,0);c.stroke();
  if (points) {
    c.shadowColor=mint;c.shadowBlur=14;
    const hand=points.map(([x,y])=>[(x-0.5)*640,(y-0.5)*640]);
    c.strokeStyle=mint;c.lineWidth=5;c.lineJoin='round';c.beginPath();
    for (const edge of edges) edge.forEach((p,j)=>c[j?'lineTo':'moveTo'](...hand[p]));
    c.stroke();
    hand.forEach(([x,y],i)=>{
      c.beginPath();c.arc(x,y,(i===4||i===8)?13:8,0,tau);
      c.fillStyle=i%4?'#0c2739':'#fcffff';c.fill();c.lineWidth=3;c.stroke();
    });
    c.shadowBlur=0;
  } else {
    circle(82,'#246070',2);circle(61,'#296874',4);
    circle(70,mint,3,-angle*3,1.2-angle*3);
    c.save();c.scale(1.9,1.9);c.translate(-20,-20);
    c.strokeStyle=mint;c.lineWidth=2;c.lineJoin='round';
    c.stroke(new Path2D('M4 5 15 12 25 12 36 5 33 24 20 36 7 24Z M7 15 17 23 20 32 23 23 33 15 M15 28H25'));c.restore();
  }
  setTimeout(()=>requestAnimationFrame(paint),points?55:90);
}
requestAnimationFrame(paint);
