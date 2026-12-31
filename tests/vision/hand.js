// A synthetic camera source. No photographs, camera, or real hand data.
navigator.mediaDevices.getUserMedia = async () => {
  const canvas=document.createElement('canvas');
  canvas.width=640; canvas.height=480;
  const c=canvas.getContext('2d');
  const skin=c.createLinearGradient(184,175,444,180);
  skin.addColorStop(0,'#be795e');
  skin.addColorStop(0.28,'#f7bd99');
  skin.addColorStop(0.7,'#efa982');
  skin.addColorStop(1,'#cc825e');
  function render() {
    c.fillStyle=window.background||'#a4bcc8';c.fillRect(0,0,640,480);
    c.save();
    c.translate(320,240);
    c.scale(window.scale||0.8,window.scale||0.8);
    c.rotate(window.angle||0);
    c.translate(-310,-220);
    c.fillStyle=skin;
    c.shadowColor='#172732';c.shadowBlur=19;c.shadowOffsetX=6;
    c.fill(new Path2D('M259 488 Q279 392 244 361 L170 255 Q147 221 164 215 Q182 205 222 253 Q245 283 245 240 L226 100 Q223 79 240 76 Q257 73 261 96 L284 207 L280 60 Q280 39 298 38 Q316 38 318 60 L326 200 L345 78 Q349 56 366 60 Q382 63 379 87 L367 210 L406 139 Q417 120 431 128 Q444 137 435 157 L402 247 Q397 344 368 385 L392 790 L237 790Z'));
    c.shadowBlur=c.shadowOffsetX=0;
    for(const [x,y,a,len,w] of [[242,93,-.14,125,16],[299,58,-.04,150,18],[362,76,.11,140,16],[419,142,.48,105,14],[165,228,-.69,120,16]]) {
      c.save();
      c.translate(x,y);c.rotate(a);
      const shade=c.createLinearGradient(-w,0,w,0);
      shade.addColorStop(0,'#9d4a30');shade.addColorStop(.34,'#e9916c');
      shade.addColorStop(.62,'#f4b594');shade.addColorStop(1,'#b76547');
      c.strokeStyle=shade;c.lineCap='round';c.lineWidth=w*2;
      c.beginPath();c.moveTo(0,0);c.lineTo(0,len);c.stroke();
      c.restore();
    }
    c.lineWidth=3;c.strokeStyle='#b75e4955';c.lineCap='round';
    for (const path of ['M236 260Q300 273 283 352','M386 242Q331 238 272 268','M263 231Q305 216 333 230','M237 125L255 122M243 161L265 159','M289 92L310 91M292 135L311 133','M349 111L369 115M346 155L365 158','M401 165L418 174','M280 392Q316 387 355 394']) c.stroke(new Path2D(path));
    c.restore();
  }
  render();
  const stream=canvas.captureStream(15);
  const ticker=setInterval(()=>stream.active ? render() : clearInterval(ticker),65);
  return stream;
};
