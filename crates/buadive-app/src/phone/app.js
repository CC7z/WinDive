'use strict';
const $ = id => document.getElementById(id);
let token, seq = 0, air = false, held, prev, dx = 0, dy = 0, moving = false;
const note = (text, error=false) => {
  $('msg').textContent = text;
  $('msg').classList.toggle('error', error);
};
function release() {
  held = prev = null;
  dx = dy = 0;
  $('pad').classList.remove('active');
}
function signedOut() {
  release();
  token = null;
  sessionStorage.removeItem('boru');
  localStorage.removeItem('boru');
  resetFile();
  stopRecording(true);
  $('apply').hidden = true;
  $('panel').hidden = $('disconnect').hidden = true;
  $('login').hidden = false;
  $('pin').value = '';
}
async function send(path, payload) {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), path === 'voice' ? 60000 : path === 'photo' ? 25000 : 4000);
  try {
    const headers = token ? {Authorization: 'Bearer ' + token} : {};
    if (!(payload instanceof Blob)) headers['Content-Type'] = 'application/json';
    const res = await fetch('/'+path, {
      headers, method:'POST', signal:controller.signal,
      body:payload instanceof Blob ? payload : JSON.stringify(payload)
    });
    if (res.status === 401) signedOut();
    if (!res.ok) {
      const errors = {401:'Oturum bitti. Yeni kodla eşleş.',403:'Eşleşme kodunu kontrol et.',
        423:'Kod kilitli veya kullanımda. Yeni kodu bekle.',413:'Dosya çok büyük.',400:'Kayıt sessiz veya çok kısa.',503:'PC’de Türkçe ses modelini kontrol et.',
        429:'İstek sınırına ulaşıldı.',422:'Bilgisayar bu işlemi gerçekleştiremedi.'};
      if (path === 'voice' && res.status === 422) throw Error('Ses profili eşleşmedi.');
      throw Error(errors[res.status] || 'İstek reddedildi.');
    }
    return res;
  } finally { clearTimeout(timer); }
}
function showPanel(result) {
  seq = result.seq || 0;
  $('pin').value = '';
  $('panel').hidden = $('disconnect').hidden = false;
  $('photos').hidden = !result.photos;
  $('speech').hidden = !result.voice;
  $('power').hidden = !result.power;
  $('media').hidden = !result.media;
  $('login').hidden = true;
  if (location.hash === '#panel') mode(false,true);
  note('Bağlandı');
}
token = localStorage.getItem('boru') || sessionStorage.getItem('boru');
if (token) {
  send('status',{}).then(r => r.json()).then(showPanel).catch(err => note(err.message,true));
}
document.querySelector('form').onsubmit = async e => {
  e.preventDefault();
  const button = e.currentTarget.querySelector('button');
  button.disabled = true;
  try {
    const res = await send('pair', {code:$('pin').value,remember:$('remember').checked});
    const result = await res.json();
    token = result.token;
    const keep = $('remember').checked && result.remember;
    (keep ? localStorage : sessionStorage).setItem('boru',token);
    showPanel(result);
    if ($('remember').checked && !keep) note('Geçici bağlantı · PC’de hatırlama kapalı.');
  } catch(err) { note(err.message, true); }
  finally { button.disabled = false; }
};
async function act(op, args={}) {
  if (!token) return;
  try {
    await send('event',{seq:++seq,action:{op,...args}});
    if (op === 'disconnect') { signedOut(); note('Bağlantı kesildi.'); }
    else if (op === 'media') note('Medya komutu iletildi.');
    else if (op === 'stop') note('Durdurma komutu iletildi.');
    else if (!['move','left','right','up','down'].includes(op)) note('Uygulama başlatıldı.');
  } catch(err) { release(); note(err.message, true); }
}
function command(op) {
  release();
  // Avoid overtaking the final pointer update. Stop never waits for the cursor.
  if (moving && !['stop','disconnect'].includes(op)) {
    moving.then(() => act(op));
  } else act(op);
}
$('disconnect').onclick = () => command('disconnect');
document.querySelectorAll('[data-op]').forEach(el => el.onclick = () => command(el.dataset.op));

document.querySelectorAll('[data-key]').forEach(el => el.onclick = () => act('media',{key:el.dataset.key}));

function mode(value,deck=false) {
  $('pointer').hidden = deck;
  $('deckTab').setAttribute('aria-pressed',String(deck));
  $('panel').classList.toggle('deck',deck);
  release();
  air = value;
  $('airTab').setAttribute('aria-pressed',String(air));
  $('padTab').setAttribute('aria-pressed',String(!air && !deck));
  $('pad').querySelector('span').textContent = air ? 'Basılı tut ve telefonu çevir' : 'İmleci kaydır';
}
$('deckTab').onclick = () => { mode(false,true); note(''); };
$('padTab').onclick = () => { mode(false); note(''); };
$('airTab').onclick = async () => {
  try {
    if (!window.isSecureContext || !window.DeviceOrientationEvent) throw Error();
    if (typeof DeviceOrientationEvent.requestPermission === 'function' &&
        await DeviceOrientationEvent.requestPermission() !== 'granted') throw Error();
    mode(true);
    note('Telefonu dik tut. Parmağını kaldırınca hareket durur.');
  } catch {
    mode(false); note('Sensör izni veya güvenli bağlantı gerekli. Dokunmatik mod açık.',true);
  }
};

function add(x,y) {
  const gain = Number($('gain').value);
  dx = Math.max(-240,Math.min(240,dx+x*gain));
  dy = Math.max(-240,Math.min(240,dy+y*gain));
  if (!moving) requestAnimationFrame(flush);
}
function flush() {
  if (moving || !token) return;
  const x = Math.round(dx), y = Math.round(dy);
  if (!x && !y) return;
  dx -= x; dy -= y;
  moving = act('move',{dx:x,dy:y}).finally(() => {
    moving = false;
    if (held != null) requestAnimationFrame(flush);
  });
}
const pad = $('pad');
pad.oncontextmenu = e => e.preventDefault();
pad.onpointerdown = e => {
  if (held != null) return;
  held = e.pointerId;
  pad.setPointerCapture(held);
  pad.classList.add('active');
  prev = air ? null : [e.clientX,e.clientY];
};
pad.onpointermove = e => {
  if (held !== e.pointerId || air) return;
  add(e.clientX-prev[0],e.clientY-prev[1]);
  prev = [e.clientX,e.clientY];
};
pad.onpointerup = pad.onpointercancel = pad.onlostpointercapture = e => {
  if (held === e.pointerId) release();
};
window.addEventListener('blur',release);
document.addEventListener('visibilitychange',release);
window.addEventListener('deviceorientation',e => {
  if (!air || held == null || !Number.isFinite(e.alpha) || !Number.isFinite(e.beta)) return;
  if (prev) {
    const yaw = (e.alpha-prev[0]+540)%360-180, pitch = e.beta-prev[1];
    if (Math.abs(yaw)<25 && Math.abs(pitch)<25) {
      const settle = v => Math.abs(v)<0.07 ? 0 : v*8;
      add(-settle(yaw),settle(pitch));
    }
  }
  prev = [e.alpha,e.beta];
});
$('send').onclick = () => $('file').click();
let swipeStart;
function resetFile() {
  $('file').value = '';
  $('transfer').hidden = true;
  $('send').hidden = false;
  swipeStart = null;
}
$('cancel').onclick = resetFile;
$('file').onchange = () => {
  const file = $('file').files[0];
  if (!file) return;
  $('send').hidden = true;
  $('transfer').hidden = false;
  $('filename').textContent = file.name;
  note('JPEG, PNG veya UTF-8 TXT · en fazla 8 MB');
};
$('swipe').onpointerdown = e => {
  $('swipe').setPointerCapture(e.pointerId);
  swipeStart = e.clientY;
};
$('swipe').onpointercancel = () => { swipeStart = null; };
$('swipe').onpointerup = e => {
  if (swipeStart != null && swipeStart-e.clientY > 55) $('upload').click();
  swipeStart = null;
};
$('upload').onclick = async () => {
  const file = $('file').files[0];
  if (!file || $('upload').disabled) return;
  $('upload').disabled = $('cancel').disabled = true;
  try {
    let data = /\.txt$/i.test(file.name) ? new Blob([file],{type:'text/plain'}) : file;
    if (file.type === 'image/jpeg' || file.type === 'image/png') {
      const img = new Image();
      img.src = URL.createObjectURL(file);
      try {
        await img.decode();
        if (file.size > 8388608 || Math.max(img.width,img.height) > 6000) {
          const scale = Math.min(1, 3000 / Math.max(img.width,img.height));
          const canvas = document.createElement('canvas');
          canvas.width = Math.max(1,Math.round(img.width * scale));
          canvas.height = Math.max(1,Math.round(img.height * scale));
          canvas.getContext('2d').drawImage(img,0,0,canvas.width,canvas.height);
          data = await new Promise(resolve => canvas.toBlob(resolve,'image/jpeg',0.90));
        }
      } finally { URL.revokeObjectURL(img.src); }
    }
    if (!data || data.size > 8388608) throw Error('Dosya 8 MB sınırını aşıyor.');
    note('Gönderiliyor…');
    const res = await send('photo',data);
    note('Kaydedildi · '+await res.text());
    resetFile();
  } catch(err) { note(err.message,true); }
  finally { $('upload').disabled = $('cancel').disabled = false; }
};
$('shutdown').onclick = async () => {
  try {
    const id = await (await send('arm',{})).text();
    if (confirm('Bilgisayar şimdi kapatılsın mı? Önce çalışmalarını kaydet. Onay için 20 saniyen var.')) {
      await send('event',{seq:++seq,action:{op:'shutdown',id}});
      note('Kapatma isteği iletildi.');
    }
  } catch(err) { note(err.message,true); }
};

let recording;
const record = $('record');
record.onclick = async () => {
  if (recording) return stopRecording(false);
  record.disabled = $('apply').hidden = true;
  let stream, ctx;
  const session = token;
  try {
    if (!navigator.mediaDevices) throw Error('Mikrofon için HTTPS bağlantısı gerekli.');
    stream = await navigator.mediaDevices.getUserMedia({audio:true});
    if (session !== token || document.hidden) throw Error('Kayıt iptal edildi.');
    ctx = new AudioContext();
    await ctx.resume();
    if (session !== token || document.hidden) throw Error('Kayıt iptal edildi.');
    const source = ctx.createMediaStreamSource(stream);
    // ScriptProcessor also works on older Android WebViews. Never send ambient audio continuously.
    const processor = ctx.createScriptProcessor(2048,1,1);
    const samples = [];
    processor.onaudioprocess = e => {
      if (samples.length < ctx.sampleRate*10) samples.push(...e.inputBuffer.getChannelData(0));
    };
    source.connect(processor);
    processor.connect(ctx.destination);
    recording = {stream,ctx,processor,samples,timer:setTimeout(() => stopRecording(false),9500)};
    record.textContent = '■  Bitir ve tanı';
    note('Dinliyorum · En fazla 10 saniye');
  } catch(err) {
    stream?.getTracks().forEach(t => t.stop());
    ctx?.close();
    note(err.message,true);
  } finally { record.disabled = false; }
};
async function stopRecording(discard) {
  if (!recording) return;
  const {stream,ctx,processor,samples,timer} = recording;
  recording = null;
  clearTimeout(timer);
  stream.getTracks().forEach(t => t.stop());
  processor.disconnect();
  ctx.close();
  record.textContent = '●  Türkçe komut söyle';
  if (discard) return note('Kayıt iptal edildi.');
  record.disabled = true;
  const session = token;
  try {
    const step = ctx.sampleRate/16000;
    const pcm = new DataView(new ArrayBuffer(2*Math.min(160000,Math.floor(samples.length/step))));
    for (let i=0; i<pcm.byteLength/2; i++) {
      const a = Math.floor(i*step), b = Math.max(a+1,Math.floor((i+1)*step));
      let sum = 0;
      for (let j=a; j<b; j++) sum += samples[j];
      pcm.setInt16(i*2,Math.max(-1,Math.min(1,sum/(b-a)))*32767,true);
    }
    note('PC’de tanınıyor…');
    const {text,op,result} = await (await send('voice',new Blob([pcm]))).json();
    if (session !== token) return;
    if (op === 'stop') return command(op);
    note(result ? text+' → '+result : op ? text : (text || 'Ses anlaşılmadı')+' · Kısayol bulunamadı.');
    if (op) {
      $('apply').hidden = false;
      $('apply').textContent = 'Uygula · '+document.querySelector('[data-op="'+op+'"]').textContent;
      $('apply').onclick = () => { $('apply').hidden = true; command(op); };
    }
  } catch(err) { note(err.message,true); }
  finally { record.disabled = false; }
}
document.addEventListener('visibilitychange', () => { if (document.hidden) stopRecording(true); });
