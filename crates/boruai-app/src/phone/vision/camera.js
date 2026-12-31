'use strict';
const $ = id => document.getElementById(id);
const video = $('feed'), canvas = $('overlay'), ctx = canvas.getContext('2d');
let token, seq = 0, stream, model, front = true, generation = 0, sending = false;
const edges = [[0,1,2,3,4],[0,5,6,7,8],[5,9,10,11,12],[9,13,14,15,16],[13,17,18,19,20],[17,0]];
function message(text) { $('notice').textContent = text; }
async function post(op, args={}) {
  const abort = new AbortController();
  const timer = setTimeout(() => abort.abort(), 4500);
  try {
    const headers = {'Content-Type':'application/json'};
    if (token) headers.Authorization = 'Bearer '+token;
    const r = await fetch('/visual/camera', {method:'POST', headers, body:JSON.stringify({op,...args}), signal:abort.signal});
    if (r.status === 401) signOut();
    if (!r.ok) throw Error(({401:'Bağlantı kapatıldı.',403:'Kamera kodunu kontrol et.',423:'PC’den kamerayı sıfırla ve yeni kodu gir.'})[r.status] || 'Bağlantı kurulamadı.');
    return r.json();
  } finally { clearTimeout(timer); }
}
function signOut() {
  token = null;
  stop(false);
  $('capture').hidden = $('exit').hidden = true;
  $('pairing').hidden = false;
}
document.querySelector('form').onsubmit = async e => {
  e.preventDefault();
  const button = e.target.querySelector('button');
  button.disabled = true;
  try {
    const result = await post('pair',{code:$('code').value});
    token = result.token;
    seq = 0;
    $('code').value = '';
    $('pairing').hidden = true;
    $('capture').hidden = $('exit').hidden = false;
    message('Bağlandı. İlk açılışta el modeli PC’den yüklenir.');
  } catch(e) { message(e.message); }
  finally { button.disabled = false; }
};
function stop(notify=true) {
  generation++;
  if (stream) stream.getTracks().forEach(t => t.stop());
  stream = video.srcObject = null;
  ctx.clearRect(0,0,canvas.width,canvas.height);
  $('start').textContent = 'Kamerayı aç';
  $('label').textContent = 'Kamera kapalı';
  $('mode').textContent = 'DENEME';
  $('flip').disabled = false;
  if (notify && token) post('pause').catch(()=>{});
}
$('exit').onclick = async () => {
  stop(false);
  try { await post('disconnect'); }
  catch(e) { message(e.message); }
  signOut();
};
function draw(points) {
  ctx.clearRect(0,0,canvas.width,canvas.height);
  if (!points) return;
  ctx.strokeStyle = '#74f6de';
  ctx.fillStyle = '#fff';
  ctx.lineWidth = 3;
  ctx.beginPath();
  for (const edge of edges) edge.forEach((i,n) => {
    const [x,y] = points[i];
    ctx[n ? 'lineTo':'moveTo'](x*canvas.width,y*canvas.height);
  });
  ctx.stroke();
  for (const [x,y] of points) {
    ctx.beginPath();
    ctx.arc(x*canvas.width,y*canvas.height,4,0,Math.PI*2);
    ctx.fill();
  }
}
function results(data) {
  if (!stream) return;
  const points = data.multiHandLandmarks?.[0]?.map(p => [
    Math.round((front ? 1-p.x : p.x)*1000)/1000,Math.round(p.y*1000)/1000
  ]) || null;
  draw(points);
  if (sending) return;
  const session = generation;
  sending = true;
  post('frame',{seq:++seq,hand:points}).then(status => {
    if (session !== generation) return;
    $('label').textContent = !points ? 'El bekleniyor' : status.pinch ? 'Sürükle ve bırak' : 'El algılandı';
    $('mode').textContent = status.armed ? 'ETKİN' : 'DENEME';
  }).catch(e => { if (session === generation) { stop(); message(e.message); } })
    .finally(() => { sending = false; });
}
async function start() {
  const id = ++generation;
  $('start').disabled = $('flip').disabled = true;
  try {
    if (!navigator.mediaDevices || !window.Hands) throw Error('Güncel Safari ve HTTPS adresi gerekli.');
    const media = await navigator.mediaDevices.getUserMedia({
      audio:false,video:{facingMode:{ideal:front?'user':'environment'},width:{ideal:640},height:{ideal:480},frameRate:{ideal:20}}
    });
    if (id !== generation || document.hidden) {media.getTracks().forEach(t=>t.stop());return;}
    stream = video.srcObject = media;
    video.classList.toggle('mirror',front);
    await video.play();
    message('El modeli hazırlanıyor…');
    if (!model) {
      model = new Hands({locateFile:name => '/visual/lib/'+name});
      model.setOptions({modelComplexity:0,maxNumHands:1,minDetectionConfidence:0.65,minTrackingConfidence:0.6});
      model.onResults(results);
      await model.initialize();
    }
    if (id !== generation) return;
    $('start').textContent = 'Kamerayı durdur';
    $('start').disabled = false;
    message('');
    while (generation === id && stream) {
      if (video.readyState >= 2) {
        if (canvas.width !== video.videoWidth || canvas.height !== video.videoHeight) {
          canvas.width = video.videoWidth; canvas.height = video.videoHeight;
        }
        await model.send({image:video});
      }
      await new Promise(resolve => setTimeout(resolve,55));
    }
  } catch(e) {
    if (generation === id) {
      stop();
      message('Kamera başlatılamadı. Kamera iznini ve WebGL desteğini kontrol et. '+e.message);
      if (model) model.close().catch(()=>{});
      model = null;
    }
  } finally { $('start').disabled = false; }
}
$('start').onclick = () => stream ? stop() : start();
$('flip').onclick = () => {
  front = !front;
  $('flip').textContent = front ? 'Arka kameraya geç' : 'Ön kameraya geç';
};
document.addEventListener('visibilitychange',()=>{if(document.hidden) stop();});
window.addEventListener('pagehide',()=>{
  stop(false);
  if (token) fetch('/visual/camera',{method:'POST',keepalive:true,headers:{'Content-Type':'application/json',Authorization:'Bearer '+token},body:JSON.stringify({op:'disconnect'})}).catch(()=>{});
});
