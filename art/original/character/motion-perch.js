//! 主岛小窗。窗框、承重的窗台、探出的上身和前爪共用 44 DIP 的局部坐标。
(() => {
'use strict';
const X=window.XzMotion;
const {Piece,prop,svg,set,arc,clamp,mul,matrix,pivot,move,newId,baseModel}=X;
const transform=(node,m)=>set(node,'transform',matrix(m));
const group=(parent,name)=>svg('g',{'data-joint':name},parent);
const limit=v=>Math.min(1,Math.max(-1,v));

// 爪背贴着窗台，重心移到近侧时掌部横向压展。爪尖的高度不随颈部升降。
function grip(parent,side){
  const shadow=svg('ellipse',{cy:36.23,rx:4.41,ry:1.18,fill:'#542c23',opacity:.36},group(parent,'pawShadow'));
  const paw=group(parent,side<0?'pawL':'pawR');
  new Piece(paw,prop('ledgeGrip'));
  const draw=(lean,down,press,tilt)=>{
    const near=-side*lean;
    const x=22+side*(8.03+.18*near)+.78*lean;
    const dy=.2*near+.12*down+.11*press+side*.09;
    const sx=.097*(1+.08*near+.05*press+.02*down);
    const sy=.095*(1+.032*near-.045*press);
    transform(paw,mul(move(x,35.56+dy),pivot(0,0,side*3+3*lean+tilt,side*sx,sy)));
    set(shadow,'cx',x);
    set(shadow,'rx',4.35+.37*near);
    return {x,y:35.56+dy,sx,sy,angle:side*3+3*lean+tilt};
  };
  return {draw,paw,shadow};
}

// 与主岛 curtain.rs 的控制点一致。按布面横向距离和离窗楣的高度给褶皱、绣纹和帘脚错相。
function curtain(parent){
  const cloth=new Piece(parent,prop('window-curtain',[.1,0,0,.1,0,0]));
  const paths=[...cloth.inline().querySelectorAll('[data-wing] path')].map(node=>{
    const edge=node.closest('[data-wing]').getAttribute('data-wing')==='left'?65:374;
    const tokens=node.getAttribute('d').match(/[MLQCZ]|[-+]?(?:\d*\.)?\d+/g);
    const points=[];
    for(let i=0;i<tokens.length;){
      if(/[MLQCZ]/.test(tokens[i])){points.push(tokens[i++]);continue}
      const x=+tokens[i++],y=+tokens[i++],at=(x-220)/145;
      const t=X.ease(y,136,309),gather=.87*X.ease(y,112,234)-.15*X.ease(y,232,300);
      points.push({x,y,at,t,dx:(edge-x)*gather,dy:-(13+at*3)*gather});
    }
    return {node,points};
  });
  let key;
  function render(pull,seconds=0){
    const open=Math.round(40*clamp(pull))/40,phase=open>=.9?0:Math.round(seconds*15)%60*Math.PI/30;
    const now=open+'/'+phase;
    if(key===now)return;
    key=now;set(cloth.el,'data-open',open);
    for(const {node,points} of paths) {
      let d='';
      for(const point of points){
        if(typeof point==='string'){d+=point;continue}
        const {x,y,at,t,dx,dy}=point,angle=phase-.84*t;
        const sway=t*Math.max(0,1-open/.9);
        const wind=Math.sin(angle+.46*at)+.25*Math.sin(phase*2+at);
        const wave=Math.sin(angle+at*1.96+.64)+.27*Math.sin(2*angle-at);
        d+=X.round(x+dx*open+10.8*wind*sway)+' '+X.round(y+dy*open+8.2*wave*sway)+' ';
      }
      set(node,'d',d);
    }
  }
  render(.9);
  return render;
}
function woodenHome(parent){
  const wood=key=>new Piece(parent,prop('window-'+key,[.1,0,0,.1,0,0]));
  wood('frame');
  const draw=curtain(parent);
  wood('sprig');wood('sill');
  return draw;
}

function perch(clip,id,withWindow=true){
  const el=svg('g',{'data-perch':'','stroke-linejoin':'round','stroke-linecap':'round'});
  const wood=key=>new Piece(el,prop('window-'+key,[.1,0,0,.1,0,0]));
  // 桌面上固定道具由主岛绘制，空窗可直接拖动主岛。审稿和导出时装回同一组原画。
  if(withWindow){wood('frame');curtain(el);wood('sprig')}
  const ref=baseModel(id),front=baseModel(0);
  const aperture=newId();
  const opening=svg('path',{d:'M6 34.79L6 26Q6 13 22 13Q38 13 38 26L38 34.69Q22 35.05 6 34.79Z'},
    svg('clipPath',{id:aperture},el));
  const back=svg('g',{'clip-path':'url(#'+aperture+')'},el);
  const chest=group(back,'shoulders');
  new Piece(chest,front.body);
  const belly=new Piece(chest,front.chest);
  const collar=group(back,'collar');
  const bib=new Piece(collar,front.scarf);
  if(withWindow)wood('sill');
  const bell=new Piece(el,front.bell);
  const left=grip(el,-1),right=grip(el,1);
  const portrait=group(el,'portrait');
  portrait.append(clip.el);

  // 每帧读取当前颊毛、鼻头、耳朵的实际位置。偷看、折返与换脸沿同一条路径。
  const part=k=>clip.stack?.tracks[k]?.pose||ref[k];
  function render(t,live=[]){
    clip.render(t,live);
    const h=part('head'),nose=part('nose'),chin=h.y+h.h*.5;
    const ear=k=>part(k).y-part(k).h*.5;
    const crown=Math.min(ear('earL'),ear('earR'),ear('tuft'));
    const s=Math.min(.0855,25.45/(chin-crown),29.6/h.w);
    const offset=(nose.x-h.x)*s;
    const yaw=limit(Math.sign(offset)*Math.max(0,Math.abs(offset)-.5)/9.65);
    const pitch=limit(((nose.y-h.y)*s-3.15)/3.1);
    const [gx=0,gy=0]=live;
    const breath=live[9]||0,cloth=live[8]||0,touch=live[11]||0;
    const press=arc(touch,0,.31)-.34*arc(touch,.28,.76)+.11*arc(touch,.64,1);
    const tilt=limit(gx/6)*1.25+.8*yaw-2.6*arc(touch,.17,.82);
    const x=22+2.26*yaw+.21*limit(gx/6);
    const y=20.04+.14*pitch+.12*limit(gy/5)-.18*breath+1.12*press;
    const center=move(-h.x,-(crown+chin)/2);
    transform(portrait,mul(pivot(0,0,tilt,s,s,x,y),center));

    const lean=limit(yaw+.033*gx);
    const neckX=22+.97*lean,neckY=30.58+.26*pitch-.14*breath+.65*press;
    transform(chest,mul(pivot(0,0,lean*4,.092,.087,neckX,neckY-1.31),move(-294,-306)));
    const roll=3.8*lean+cloth*1.1-.85*press;
    const scarf=mul(pivot(0,0,roll,.094,.081,neckX,neckY),move(-293,-306));
    transform(collar,scarf);
    bell.pose(mul(scarf,pivot(280,340,cloth*5-lean*7+4*press,1,1.12,0,-8)));
    const arms=[left.draw(lean,pitch,press,tilt),right.draw(lean,pitch,press,tilt)];
    return {x,y,s,tilt,center,neckX,neckY,roll,lean,arms};
  }
  return {el,render,joints:{back,opening,chest,belly,collar,bib,bell,portrait,grips:[left,right]}};
}
// 桌宠和动作台共用头部的局部关节，避免把眨眼、耳尖转动做成整张肖像的缩放。
function driveHead(p,live){
  const [x,y,blink,l,r,,tuft,breeze,,,nose]=live;
  for(const eye of [p.eyeL,p.eyeR])if(eye){X.look(eye,x,y);X.blinkEye(eye,blink)}
  if(p.earL)X.rotateEar(p.earL,-l);
  if(p.earR)X.rotateEar(p.earR,r);
  p.tuft.turn(tuft,.5,.82);
  p.nose?.turn(nose*.4,.45,.8,0,-nose,1+nose*.021,1+nose*.013);
  p.mouth?.turn(-nose*.14,.5,.12,0,-nose*.23);
  X.whiskerTrack(p.head,0,breeze);
}

function portrait(id,expr=-1){
  const rig=new X.Actor(id);
  for(const [key,part] of Object.entries(rig.parts))if(!X.face.test(key))part.el.remove();
  return {el:rig.el,render(t,live){driveHead(rig.parts,live);if(expr>0)X.expression(rig,t,expr,live)}};
}

// 跟随的完整身体和小窗共用一套五官。眼珠、颊毛、胡须与鼻头各自保留局部关节。
function followRig(id,tuck,expr){
  if(tuck)return X.portrait(id,expr);
  const rig=new X.Actor(id),p=rig.parts;
  return {el:rig.el,render(t,live){
    if(!live)return;
    X.driveHead(p,live);
    if(expr>0)X.expression(rig,t,expr,live);
    const tail=live[5],cloth=live[8],breath=live[9];
    X.turnTail(p,tail);
    if(p.chest)p.chest.turn(0,.5,.91,0,-1.7*breath,1+.038*breath,1+.021*breath);
    else p.body.detail('belly',matrix(pivot(1127,485,0,1+.05*breath,1+.03*breath,2*breath,-2*breath)));
    p.bib?.turn(0,.5,.75,0,-1.5*breath,1+.03*breath,1+.017*breath);
    p.scarf.detail('tie','rotate('+(cloth*11)+' -64 15)');
    p.scarf.detail('bib','rotate('+(cloth*3)+' 0 12)');
    p.scarf.turn(0,.5,.12,0,-1.4*breath,1+.012*breath,1+.009*breath);
    p.bell?.turn(cloth*4+breath,.5,0,cloth*2,-breath*1.4);
  }};
}

// 预览一段轻点回应。桌宠由实际手势和当前倍速驱动。
function perchDemo(id){
  const clip=perch(portrait(id),id);
  const el=svg('g',{transform:'scale('+(600/44)+')'});
  el.append(clip.el);
  return {el,render(t){
    const breath=Math.sin(t*2*Math.PI),pat=clamp((t-.28)*2.45);
    const look=arc(t,.03,.39)-.6*arc(t,.58,.98);
    clip.render(t,[4*look,-2*look,X.wink(t,.288,.402),6*arc(t,.37,.57),8*arc(t,.43,.69),
      0,-6*arc(t,.41,.69),1.25*look,breath*.85,breath,1.1*arc(t,.11,.29),pat]);
  }};
}
Object.assign(X,{perch,portrait,perchDemo,driveHead,followRig,woodenHome});
})();
