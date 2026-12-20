//! 原地动作和表情节奏。所有轨道按绝对进度采样，可逐帧回拖或反放。
(() => {
'use strict';
const X = window.XzMotion;
const {svg, set, Actor, pivot, matrix, det, clamp, ease, arc, newId, round} = X;
const sides = ['L','R'];
const face = /^(ear[LR]|root|head|headRim|tuft|eye[LR]|spot[LR]|veil|nose|mouth|accent|tear[LR])$/;
function keys(t, ...points) {
  let x=0, y=0;
  for (let i=0; i<points.length; i+=2) {
    if (t<points[i]) return y+(points[i+1]-y)*ease(t,x,points[i]);
    x=points[i]; y=points[i+1];
  }
  return y*(1-ease(t,x,1));
}
function wink(t,start=.15,end=.84) {
  const u=clamp((t-start)/(end-start));
  return ease(u,0,.39)*(1-ease(u,.48,1));
}
function rotateEar(piece, degrees) {
  const p=piece.p, left=p.key==='earL';
  // 全侧近耳叠在脸上，旋转中心放在耳廓底部，收小抖动范围。
  const covered = p.art.svg.includes('data-boundary') && p.h>120 && p.w<80;
  const amount = (left?-1:1)*degrees*(covered?.72:1);
  const u = left ? .61 : .39;
  piece.turn(amount,u,.82,0,0,1,1-Math.abs(degrees)*.002);
}
function turnTail(pieces, value) {
  const tail=pieces.tail, p=tail.p, torso=pieces.body.p;
  const dir = p.x>torso.x ? 1 : -1;
  const hinge = Math.max(p.l+p.w*.1, Math.min(p.r-p.w*.1, torso.x+dir*torso.w*.29));
  const y=Math.min(torso.y+torso.h*.25, p.b-p.h*.095);
  // 长尾在画布上缘和外侧都留有余量，不能把尾尖甩出相邻格。
  const degrees=dir*value*(p.h>240?.73:1);
  let m=pivot(hinge,y,degrees,1,1);
  const border = () => ArrayBuffer.isView(p.pts)?
    window.XzEmbedded.outside(p.pts,m,[6,6,594,566]):p.pts.some(([x,y])=>{
    const [u,v]=X.point(m,x,y);return u<6||u>594||v<6||v>566;
  });
  let d=degrees;
  for(let j=0;j<8 && border();j++) m=pivot(hinge,y,d*=.82);
  tail.pose(m);
}
function blinkEye(piece,amount){
  if(piece.closed===undefined)piece.closed=!piece.p.art.el.querySelector('[data-detail="white"]');
  if(piece.closed)return;
  if(amount<=.00001){
    if(piece.lid){
      X.visible(piece.lid.local,false);
      X.visible(piece.copy,true);
    }
    return;
  }
  const p=piece.p;
  if(!piece.lid){
    piece.inline();
    const local=svg('g',{'data-eyelid':p.key,transform:new DOMMatrix(p.m).inverse()},piece.el);
    const Eye=X.regularEye(p)?X.EyeMotion:X.MoodEye;
    piece.lid={local,shape:new Eye(local,p)};
  }
  X.visible(piece.copy,false);
  X.visible(piece.lid.local,true);
  piece.lid.shape.paint(0,{...p,gaze:piece.gaze,close:amount});
}
function look(piece, dx, dy) {
  if (!piece.balls) {
    const balls=piece.details('ball');
    // 移动的是虹膜、瞳孔和高光。上眼线与眼白留在原位。
    const mask=piece.copy.querySelector('[data-detail="white"] path');
    if(mask && balls.length && !balls[0].closest('[clip-path]')){
      const id=newId(),clip=svg('clipPath',{id},balls[0].parentNode);
      clip.append(mask.cloneNode(true));
      for(const ball of balls){
        const g=svg('g',{'data-mask':'url(#'+id+')'});
        ball.replaceWith(g);
        g.append(ball);
      }
    }
    piece.balls=balls.map(ball=>{
      let flip=det(piece.p.m)<0;
      for(let n=ball.parentNode;n&&n!==piece.el;n=n.parentNode) {
        const m=n.transform?.baseVal.consolidate()?.matrix;
        if(m&&m.a*m.d-m.b*m.c<0)flip=!flip;
      }
      return [ball,flip?-1:1];
    });
    if(piece.balls.length){
      const [ball,sign]=piece.balls[0];
      const [a,b,c,d]=X.mul(piece.p.m,X.through(ball.parentNode,piece.el));
      piece.gazeAxes=[a*sign,b*sign,c,d,0,0];
    }
  }
  if(piece.gazeAxes)piece.gaze=X.point(piece.gazeAxes,dx,dy);
  for(const [ball,sign] of piece.balls) {
    const shift='translate('+round(sign*dx)+' '+round(dy)+')';
    set(ball, 'transform', shift);
    const {mask} = ball.parentNode.dataset;
    if(mask) {
      if(dx||dy) set(ball.parentNode,'clip-path',mask);
      else ball.parentNode.removeAttribute('clip-path');
    }
  }
}
// 每束胡须都挂在原画的腮红坐标里，镜像和远侧收窄沿用本姿态的变换。根部固定，只摆动毛尖。
function whiskerTrack(piece, t, wind) {
  if(!piece.whiskers){
    if(wind===0)return;
    piece.whiskers=[];
    for(const name of ['blushL','blushR']){
      const source=X.artSource(piece.p);
      for(const g of source.querySelectorAll('[data-detail="'+name+'"]')){
        // 只读根部坐标。胡须单独挂载，头部整层仍可复用原画，开关时也不会重新采样毛色。
        const root=svg('g',{'data-feature':'whiskers',fill:'#965937',transform:matrix(X.through(g,source))},piece.el);
        const strands=[0,1,2].map(i=>{
          const x=4-2*i,y=-2+5*i,u=x-42+i*3,v=y-9+8*i;
          const d='M'+x+' '+y+'Q-14 '+(v-4)+' '+u+' '+v+'Q-16 '+(v-1.6)+' '+x+' '+(y+2.2)+'Z';
          return [svg('path',{d},root),x,y,11-i*2];
        });
        piece.whiskers.push({root,strands,delay:name==='blushR'?.09:0});
      }
    }
  }
  for(const {root,strands,delay} of piece.whiskers){
    const v=wind===undefined?keys(t,.24+delay,1,.48+delay,-.55,.7+delay,.29):wind*(delay?-.82:1);
    set(root,'opacity',wind===undefined?.54*arc(t):.55*ease(Math.abs(v),0,.51));
    for(const [stroke,x,y,arc] of strands)set(stroke,'transform','rotate('+round(v*arc)+' '+x+' '+y+')');
  }
}
// 桌宠把同一拍五官动作叠到当前视角，保留跟随中的视线、身体、耳位和遮挡顺序。
function expression(actor,t,n=+actor.id.slice(1),live=null) {
  const p=actor.parts;
  if(live&&(!p.mouth||!p.nose))return;
  const swell=arc(t,.03,.97), bounce=arc(t,.06,.5)+.54*arc(t,.48,.94);
  let lift=0, nod=0, squeeze=0, ears=0, smile=0, breath=0;
  switch(n) {
    case 1: // 喜：颊毛先抬，笑眼随后弯起
      lift=-3.6*swell; nod=2.25*swell; squeeze=-.22*swell; smile=.28*bounce;
      ears=keys(t,.2,-6,.42,3,.62,-2); break;
    case 2: // 怒：收眉、眯眼、抿嘴
      nod=-1.4*swell; squeeze=.31*swell; lift=4*swell; ears=5*swell; smile=-.24*swell;
      p.accent?.turn(7*bounce,.5,.5,0,-2*swell,1+.21*bounce,1+.21*bounce); break;
    case 3: // 哀：先吸气，低头呼出
      breath=keys(t,.22,1,.7,-1); lift=keys(t,.22,-3,.71,7);
      nod=2.2*swell; squeeze=.37*swell; smile=.57*arc(t,.25,.85); ears=4*swell; break;
    case 4: // 乐：两拍，第二拍收小
      lift=-6*bounce; smile=.18*bounce; squeeze=-.26*bounce; ears=-5*bounce;
      p.mouth.detail('tongue','translate(0 '+(-3*bounce)+')'); break;
    case 5:
      lift=-4*swell; ears=keys(t,.18,-9,.37,5,.54,-3); smile=.18*swell;
      p.accent?.turn(-6*bounce,.2,.9,4*swell,-5*swell,1+.12*bounce,1+.12*bounce); break;
    case 6:
      nod=1.1*swell; lift=5*swell; ears=6*swell; smile=.11*swell;
      break;
    case 7:
      lift=3.6*bounce; squeeze=-.2*bounce; ears=3.1*swell; smile=.15*bounce; break;
  }
  const shiver=n===6 ? Math.sin(t*Math.PI*12)*swell*2.2 : 0;
  for(const s of sides){
    const dir=s==='L'?-1:1, eye=p['eye'+s];
    const ear=p['ear'+s], slot=dir<0?3:4;
    if(ear&&(!live||live[slot+10]!==0))rotateEar(ear,ears+dir*(shiver*.8+(live?.[slot]||0)));
    eye?.turn(n===2?-dir*swell*7:dir*squeeze*6,.5,.57,0,squeeze*3+shiver*.25,1+.04*swell,1-squeeze);
    p['spot'+s]?.turn(dir*(n===2?10:3)*swell,.5,.5,dir*(n===2?-4:1)*swell,(n===2?4:-1.5)*swell);
    if(n===7&&p['tear'+s]){
      const tear=p['tear'+s], v=arc(t,s==='L'?.06:.22,s==='L'?.78:.97);
      tear.turn(1.6*dir*v,.5,0,dir*1.5*v,0,1-.06*v,1+.21*v);
      const u=clamp((t-(s==='L'?.22:.38))/.55);
      const drop=actor['drop'+s] ||= svg('path',{'data-drop':s,fill:'#87cdce',stroke:'#398484','stroke-width':1.9,
        d:'M0 -9C-3 -4 -6 -1 -5 3Q0 11 5 3C6 0 4 -4 0 -9Z'},actor.el);
      const size=live?Math.min(1,tear.p.w/50):1;
      const dx=dir*(13+6*u)*size;
      const dy=live?tear.p.h*(.13*v-.08)+49*u*u:-6+59*u*u;
      set(drop,'transform','translate('+(tear.p.x+dx)+' '+(tear.p.b+dy)+') scale('+size+')');
      set(drop,'opacity',.9*ease(u,0,.23)*(1-ease(u,.7,1)));
    }
  }
  const sniff=live?.[10]||0;
  p.mouth.turn(shiver-sniff*.14,.5,.1,0,shiver-sniff*.23,1+.07*swell,1+smile);
  if(live){
    if(live[15]!==0)p.tuft?.turn(live[6]-ears*.82+shiver,.52,.87);
    return;
  }
  p.chest.turn(0,.5,.93,0,-2*breath,1+.03*breath,1+.026*breath);
  p.tuft.turn(-ears*.82+shiver,.52,.87);
  if(!actor.face){
    actor.face=svg('g',{'data-feature':'expression'},actor.el);
    for(const [k,v] of Object.entries(p)) if(face.test(k)) actor.face.append(v.el);
  }
  set(actor.face,'transform',matrix(pivot(p.head.p.x,p.head.p.b-26,nod,1,1,shiver,lift)));
}

function idle(id, clip) {
  const actor=new Actor(id), p=actor.parts;
  const eyes=[p.eyeL,p.eyeR].filter(Boolean);
  function render(t) {
    const sway=keys(t,.23,1,.58,-.69,.82,.22);
    if (clip==='emotion') return expression(actor,t);
    if (clip==='ear'||clip==='earR') {
      const s=clip==='ear'?'L':'R';
      rotateEar(p['ear'+s],keys(t,.21,9.6,.39,-4.2,.55,4,.71,-1.9,.86,.8));
      p.tuft.turn((s==='L'?-1:1)*keys(t,.12,0,.31,5,.47,-2.7,.68,1.4),.52,.84);
    }
    if (clip==='tail') turnTail(p,keys(t,.22,8,.43,4,.7,-7.6,.87,-2.9));
    if (clip==='tuft') p.tuft.turn(keys(t,.22,12,.4,-6.7,.58,4.3,.79,-2.4),.5,.83);
    if (clip==='blink') for(const eye of eyes) blinkEye(eye,wink(t));
    if (clip==='vertical'){
      const y=keys(t,.23,-5.5,.47,-5.5,.68,4.5,.82,4);
      for(const eye of eyes)look(eye,0,y);
    }
    if (clip==='glance') {
      const dx=(p.nose.p.x>p.head.p.x?1:-1)*keys(t,.18,-7,.47,-6,.71,1.8);
      const dy=keys(t,.18,2,.46,1.5,.73,-1);
      for(const eye of eyes) look(eye,dx,dy);
    }
    if (clip==='nose') {
      const q=keys(t,.19,1,.36,-.16,.52,.84,.7,-.12);
      p.nose.turn(2.1*q,.45,.8,.5*q,-3.25*q,1+.091*q,1+.067*q);
      p.mouth.turn(-.3*q,.48,.1,0,-.6*q);
    }
    if (clip==='whiskers') whiskerTrack(p.head,t);
    if (clip==='breath') {
      const q=keys(t,.39,1,.55,.95,.91,-.12);
      if(p.chest)p.chest.turn(0,.5,.91,0,-1.5*q,1+.045*q,1+.028*q);
      else p.body.detail('belly',matrix(pivot(1127,485,0,1+.06*q,1+.04*q,3*q,-2*q)));
      if(p.bib)p.bib.turn(0,.5,.75,0,-2*q,1+.04*q,1+.022*q);
      p.scarf.turn(0,.5,.12,0,-1.55*q,1+.016*q,1+.013*q);
      p.bell.turn(1.3*q,.5,0,0,-1.75*q);
    }
    if (clip==='ribbon') {
      const side=p.scarf.p.id!==X.model(0).scarf.id;
      p.scarf.detail('tie','rotate('+(sway*12)+' -64 15)');
      p.scarf.detail('bib','rotate('+(sway*4.8)+' 0 12)');
      p.scarf.detail('roll', 'rotate('+(sway*.8)+' 0 12)');
      p.bell.turn(sway*5,.5,.1,(side?2.2:3)*sway,-sway*1.2);
    }
  }
  return {el:actor.el, render};
}
Object.assign(X, {keys, wink, rotateEar, turnTail, blinkEye, look, idle, face, expression, whiskerTrack});
})();
