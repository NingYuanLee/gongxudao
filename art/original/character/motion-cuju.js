//! 桌面蹴鞠。用正面角色的原始分层笔触把耳根、头颈、掌腕、足尖和尾巴依次收拢。
(() => {
'use strict';
const X=window.XzMotion;
const {svg,set,matrix,pivot,clamp,ease,arc,mix}=X;
function curledBack(rig){
  // 脊背从头后露出。用躯干原稿的青绿色毛流填充肩背轮廓，避开站姿颈口。
  const back=svg('g',{'data-part':'curled-back'}),id=X.newId();
  rig.parts.body.el.before(back);
  const shape='M142 332Q132 302 142 267L136 272Q143 222 186 185C211 162 252 142 294 139Q321 137 334 144L330 136Q347 138 365 151C418 170 450 221 458 263L464 254Q468 271 462 286C469 334 456 381 427 413L433 412Q401 453 334 463C276 475 224 451 193 423Q169 404 157 376L155 385Q142 368 142 332Z';
  svg('path',{d:shape},svg('clipPath',{id},back));
  const fur=svg('g',{'clip-path':'url(#'+id+')'},back);
  svg('path',{d:shape,fill:'#78b69a'},fur);
  const coat=new X.Piece(fur,rig.parts.body.p),p=coat.p;
  // 从腰线以上取样。连同反弹时的横向回弹都落在原有笔触的精度内，收身中途不用重建大笔刷。
  coat.pose(pivot(p.x,p.y,4,1.67,1.67,300-p.x,282-p.y));
  svg('path',{d:'M348 156Q402 166 434 232L416 213Q426 237 427 252Q392 199 348 156ZM439 333Q439 374 401 411L410 391Q397 403 379 407Q424 372 439 333Z',fill:'#d0ebbf',opacity:.28},fur);
  svg('path',{d:'M377 172Q408 185 426 221L410 205L417 218ZM455 292Q453 320 432 344L441 327L433 334Z',fill:'#216f60',opacity:.31},fur);
  svg('path',{d:shape,fill:'none',stroke:'#0b3936','stroke-width':5.1},back);
  return back;
}
function cuju(){
  const el=svg('g',{'data-cuju':'roll','stroke-linecap':'round','stroke-linejoin':'round'});
  const spin=svg('g',{'data-joint':'roll'},el);
  const rig=new X.Actor(0),p=rig.parts;
  spin.append(rig.el);
  const back=curledBack(rig);
  const head=svg('g',{'data-joint':'tuck'},rig.el);
  for(const [name,part] of Object.entries(p))if(X.face.test(name))head.append(part.el);
  const paw=side=>p[side<0?'armL':'armR'];
  const foot=side=>p[side<0?'footL':'footR'];
  const pose=(part,x,y,angle,sx,sy=sx)=>{
    const a=part.p;
    part.pose(pivot(a.x,a.y,angle,sx,sy,x-a.x,y-a.y));
  };
  let previous=-1;
  function render(t,live=[]){
    const [rotation=0,size=1,pressX=0,pressY=0]=live;
    // 压扁方向在屏幕坐标中，先滚转，再按碰撞边法线回弹。
    set(el,'transform',matrix(pivot(300,300,0,size*(1-pressX+.68*pressY),size*(1-pressY+.68*pressX))));
    set(spin,'transform',matrix(pivot(300,300,rotation)));
    const fold=clamp(t);
    if(fold===previous)return;
    previous=fold;
    const curl=ease(fold),knees=ease(fold,0,.68);
    const paws=ease(fold,.08,.85),cover=ease(fold,.31,1),dip=arc(fold,0,.78);
    const up=ease(fold,.08,.79);
    // 髋部上抬，后足向腹部收，肩膀把两只前爪环在脸边。
    const round=ease(fold,.32,.9);
    set(back,'transform',matrix(pivot(300,300,0,.49+.51*round,.52+.48*round,0,92*(1-round))));
    set(back,'opacity',fold>.26?1:0);
    pose(p.body,mix(p.body.p.x,296,curl),mix(p.body.p.y,325,curl)+7*dip,-5*round,1+.12*curl-.25*round,1+.10*curl-.20*round);
    pose(p.chest,mix(p.chest.p.x,295,curl),mix(p.chest.p.y,366,curl),-5*curl,1+.21*curl,1-.17*curl);
    for(const dir of [-1,1]){
      const leg=foot(dir),arm=paw(dir),ear=p[dir<0?'earL':'earR'];
      pose(leg,mix(leg.p.x,300+dir*71,knees),mix(leg.p.y,398,knees),dir*35*knees,1+.19*knees,1-.1*knees);
      pose(arm,mix(arm.p.x,293+dir*96,paws),mix(arm.p.y,364,paws),dir*53*paws,1+.12*paws,1-.2*paws);
      const f=ease(fold,.03,.68);
      ear.turn(-dir*24*f,.5,.8,-dir*18*f,19*f,1-.14*f,1-.28*f);
    }
    p.tuft.turn(-24*up,.5,.8,4*up,13*up,1-.14*up,1-.24*up);
    X.blinkEye(p.eyeL,ease(fold,.02,.63));
    X.blinkEye(p.eyeR,ease(fold,.02,.63));
    set(head,'transform',matrix(pivot(292,234,-9*up,1-.12*up,1-.115*up,-6*up,35*up+16*dip)));
    p.scarf.turn(-7*curl,.5,.5,-4*curl,15*curl,1-.055*curl,1-.12*curl);
    p.bell.turn(-11*curl+10*dip,.5,0,-4*curl,9*curl,.97+.03*(1-curl),1);
    // 尾根沿近侧臀线向前翻，尾尖后到，最后包住脚背。
    const tail=p.tail;
    if(fold>.34){
      if(rig.el.lastElementChild!==tail.el)rig.el.append(tail.el);
    }else if(rig.el.firstElementChild!==tail.el)rig.el.firstElementChild.before(tail.el);
    pose(tail,mix(tail.p.x,311,cover)+16*arc(fold,0,.65),mix(tail.p.y,425,curl)-39*arc(fold,0,.69),
      -95*cover-5*curl,1-.13*curl,1+.23*cover);
  }
  return {el,render};
}
function cujuRise(home=false){
  const el=svg('g',{'data-cuju':'rise'}),mask=X.newId();
  const aperture=svg('path',{},svg('clipPath',{id:mask},el));
  const root=svg('g',{'clip-path':'url(#'+mask+')'},el);
  const group=svg('g',{'data-joint':'peek-up'},root);
  const perched=X.perch(X.portrait(0),0,false);
  group.append(perched.el);
 function render(t,live=[]){
  if(home){
   const [tilt=0,sx=1,sy=1,dy=0]=live;
   const y=34.8+9.2*ease(t,.27,.54);
   set(aperture,'d','M0 0H44V'+y+'H0Z');
   set(group,'transform',matrix(pivot(22,30,tilt,sx,sy,0,dy)));
   const lift=arc(t,.11,.57),catchPaws=arc(t,.34,.78),settle=arc(t,.63,.97);
   perched.render(t,[0,0,1-ease(t,.23,.47),-13*lift+6*catchPaws-2*settle,12*lift-5*catchPaws+2*settle,0,-9*lift+6*settle,0,catchPaws,0,0,1]);
   return;
  }
    const a=ease(t,.04,.72),hop=arc(t,.45,.89),settle=arc(t,.76,1);
    const dy=29*(1-a)-1.25*hop+.38*settle;
    const y=34.8+9.2*ease(t,.46,.73);
    set(aperture,'d','M0 0H44V'+y+'H0Z');
    set(group,'transform',matrix(pivot(22,32,3.5*arc(t,0,.68),.9+.1*a,1-.15*(1-a),0,dy)));
    const k=arc(t,.45,.94);
    perched.render(t,[0,0,1-ease(t,.33,.56),-10*k,10*k,0,-8*k,0,k,0,0,1]);
  }
  return {el,render};
}
Object.assign(X,{cuju,cujuRise});
})();
