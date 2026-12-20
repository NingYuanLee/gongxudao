//! 情景转身沿两侧、正面、半背与全背换向。头、胸腰、两脚和尾巴分别经过定稿。
(() => {
'use strict';
const X=window.XzMotion;
const {svg,set,model,box,Stack,clamp,arc,mix,ease,point,pivot,move,mul,visible}=X;
const {group,pose,hand}=X.sceneArt;
const ids=[25,9,0,1,17,'rear','back'];
const signs=[-1,1];
// 只缓存原画坐标。表情不会改变落脚点和尾巴的参考位置。
const anchors={};
const centers=key=>anchors[key]??=ids.map(id=>X.anchor(id,key));
const segment=yaw=>Math.min(ids.length-2,Math.max(0,Math.floor(yaw+2)));
function angleAt(yaw,marks){
  const i=segment(yaw);
  return mix(marks[i],marks[i+1],clamp(yaw+2-i));
}
// 分组不复制原画。仅在经过某一段角度时建立对应的轮廓补间。
class View {
  constructor(parent,tag,include){
    this.el=group(parent,tag);
    this.take=id=>{
      const full=model(id);
      const out=Object.fromEntries(Object.entries(full).filter(([key])=>include(key)));
      // Stack 用鼻尖、头和身体判断近侧与遮挡。参考点不参与该层绘制。
      for(const key of ['nose','head','body'])if(!out[key]){
        const ref=full[key]||{x:full.head.r,y:full.head.y};
        Object.defineProperty(out,key,{value:ref});
      }
      return out;
    };
    this.views=[];
  }
  draw(yaw,m,p){
    const i=segment(yaw),u=clamp(yaw+2-i);
    // 停留、全侧走步和缩略图只装配当前原画，不创建永远不会显示的中间笔触。
    const still=u===0||u===1,index=still?ids.length+i+u:i;
    const start=ids[still?i+u:i];
    const view=this.views[index] ||= X.sceneArt.turnView(this.take(start),this.take(still?start:ids[i+1]));
    if(this.current!==view){
      this.el.replaceChildren(view.el);
      this.current=view;
    }
    pose(this.el,m);
    view.render((key,a,b)=>{
      const r=box(a,b,u);
      r.t=u;
      if(key.startsWith('eye')){
        r.gaze=[p.gazeX,p.gazeY];r.close=p.blink;
      }else if(key.startsWith('ear')){
        r.angle=(key==='earL'?p.earL:p.earR);
        r.py=r.y+r.h*.33;
      }else if(key==='bell'){
        r.angle=p.bell;r.py=r.y-r.h*.4;
      }
      return r;
    });
    view.details?.(u);
    return view;
  }
}
// 每一步记录落脚的世界坐标和该脚的方向。支撑腿保持上一次落点，另一只脚经过身体再落地。
function steps(p,t,start,end,count,first=0){
  const f=clamp(t)*count,i=Math.min(count-1,Math.floor(f)),v=f-i;
  const swinging=(first+i)%2,u=ease(v);
  const up=start[0]===end[0]&&start[1]===end[1]?0:arc(v);
  const progress=signs.map((_,k)=>k!==swinging?i/(count-1):
    mix(Math.max(0,i-1),Math.min(count-1,i+1),u)/(count-1));
  const along=(progress[0]+progress[1])/2;
  p.travel=mix(start[0],end[0],along);
  const angle=w=>mix(start[1],end[1],ease(w));
  p.yaw=angle(t);
  // 头稍先行、尾根随后，分别只缓动一次，经过正面时保持可读的转速。
  p.headYaw=mix(start[1],end[1],ease(t,0,.922));
  const lag=ease(t,.078,1);
  p.tailYaw=mix(start[1],end[1],lag);
  if(start[1]*end[1]<0){
    // 左右半侧的定稿各自把尾巴摆到了好看的一侧。连续调头只从腰后扫过一次。
    const marks=centers('tail');
    const left=angleAt(start[1],marks),right=angleAt(end[1],marks);
    const sweep=mix(left,right,lag)+(300-(left+right)*.5)*arc(lag);
    p.tailOffset=sweep-angleAt(p.tailYaw,marks);
  }else p.tailOffset=0;
  p.feet=progress.map((q,k)=>({
    x:mix(start[0],end[0],q)-p.travel,yaw:angle(q),
    lift:k===swinging?15*up:0,roll:k===swinging?(v-.5)*up*31:0
  }));
  const stride=up*(swinging?1:-1);
  p.dip-=up*4;p.tilt-=1.7*stride;p.bell+=7*stride;p.tail-=7*stride;
  return stride;
}
// 把正收回的近膝翻到腹毛后面。前后层共用一个绘制坐标，只有一条弧线经过交界处。
function kneeCover(actor,slot){
  const front=slot.parentNode;
  let edge,cover;
  return (tuck,x,y)=>{
    if(tuck<=0){
      if(slot.parentNode!==front)front.prepend(slot);
      if(cover)visible(cover,false);
      return;
    }
    if(!cover){
      const id=X.newId(),leg=X.newId();
      set(slot,'id',leg);
      edge=svg('path',{},svg('clipPath',{id},front));
      cover=svg('use',{href:'#'+leg,'clip-path':'url(#'+id+')'},front);
    }
    if(slot.parentNode!==actor.backLeg)actor.backLeg.append(slot);
    visible(cover,tuck<1);
    const cut=y+mix(-235,58,tuck);
    set(edge,'d','M'+[x-309,cut-136]+'Q'+[x-42,cut+138,x+170,cut-93]+'v490h-479Z');
  };
}
// 起身时脚背先从腹毛下露出，最后翻出脚底。两块互补裁切共用一条毛边和一个脚跟。
function unfoldToe(slot,art,i){
  const back=X.newId(),sole=X.newId();
  const body=svg('path',{},svg('clipPath',{id:back},slot));
  // 在笔锋下面压住一单位，消除两侧裁切同时抗锯齿留下的透底细缝。
  const toe=svg('path',{transform:'translate(0 1)'},svg('clipPath',{id:sole},slot));
  const layer=svg('g',{'clip-path':'url(#'+sole+')'},slot);
  const paw=new X.Piece(layer,model(17)[i?'footR':'footL']);
  return (u,x,y,angle)=>{
    visible(layer,u>0);visible(art,u<1);
    if(u===0){art.removeAttribute('clip-path');return}
    const cx=paw.p.x;
    paw.pose(pivot(cx,564,angle,1,1,x-cx,y-564));
    if(u>=1){layer.removeAttribute('clip-path');return}
    set(layer,'clip-path','url(#'+sole+')');set(art,'clip-path','url(#'+back+')');
    const v=y+mix(-94,23,u);
    const seam='M'+[x-234,v+24]+'Q'+[x-64,v+2,x-24,v+2]+'l12 -4 4 3 9 -4 8 3 7 -3 8 4 6 -3 7 3h178';
    set(body,'d',seam+'v212h-469Z');
    set(toe,'d',seam+'v-320h-469Z');
  };
}
// 从躺椅、凳沿或座圈起身。先收膝，然后以同宽的侧脚掌接住脚跟，最后才转动脚尖。
function seatedLeg(actor,i,key='bentLeg'){
  const straight=key==='reclineLeg';
  const slot=svg('g',{'data-seated-foot':i?'footR':'footL'},i?actor.backLeg:actor.leg);
  const art=svg('g',{},slot),part=new X.Piece(art,X.prop('scene-'+key));
  let unfold;
  const ax=straight?153:47,ay=straight?-21:71;
  const cover=!i&&kneeCover(actor,slot);
  return (p,x,y,angle=0,w=1,h=w)=>{
    const end=i?.513:.563,u=ease(p.exit,i?.153:.191,end);
    (p.toeTurn ||= [])[i]=ease(p.exit,end,end+.168);
    visible(slot,u<1);
    if(!i&&u===1)cover(1,0,0);
    if(u>=1)return;
    (p.seated ||= [])[i]=(cx,cy,roll,width)=>{
      const start=X.sceneArt.place(x,y,angle,w,h);
      if(!u){
        if(!i)cover(0);
        unfold?.(0);
        part.pose(start);return;
      }
      const [sx,sy]=point(start,ax,ay);
      const tx=mix(sx,cx,u)+(straight?19:7)*arc(u);
      const ty=mix(sy-p.seatDip,cy-p.dip,u)+p.dip-(straight?0:5)*arc(u);
      const a=mix(angle,roll+(straight?87:0),u);
      const scale=width/84;
      const m=X.sceneArt.place(tx,ty,a,mix(w,straight?.78:scale,u),mix(h,straight?scale:.97,u));
      part.pose(mul(m,move(-ax,-ay)));
      if(!i)cover(ease(u,.16,.84),tx,ty);
      const flip=ease(u,.54,.993);
      if(flip&&!unfold)unfold=unfoldToe(slot,art,i);
      unfold?.(flip,tx,ty,a-(straight?87:0));
    };
  };
}
// 远爪从胸腹后面绕出。露出的部分和后层共用一只前肢，遮挡边随肩、肘、爪尖一起移动。
function armLayer(actor,limb,p,i,shoulder,arms,hand,last){
  const {node}=limb,order=p.order[i];
  const upper=order==='shoulder'?actor.leg:actor.front;
  const lower=order==='under'?actor.behind:actor.rear;
  const amount=p.expose?.[i]??(order==='back'||order==='under'?ease(p.exit,.488,.731):1);
  const holder=amount>=1?upper:lower;
  if(node.parentNode!==holder||last&&holder.lastChild!==node)holder.append(node);
  pose(node,arms);
  const crossing=amount>0&&amount<1;
  if(limb.over)visible(limb.over,crossing);
  if(!crossing)return;
  if(!limb.over){
    const id=X.newId(),ref=X.newId();
    set(node,'id',ref);
    limb.edge=svg('path',{},svg('clipPath',{id},actor.el));
    limb.over=svg('use',{href:'#'+ref,'clip-path':'url(#'+id+')'});
  }
  if(limb.over.parentNode!==upper||last&&upper.lastChild!==limb.over)upper.append(limb.over);
  const sign=i?1:-1;
  const ex=i?592-hand[0]:hand[0],ey=hand[1],a=hand[2]*Math.PI/180;
  const [x,y]=point(arms,ex,ey),[u]=point(arms,shoulder,357);
  const [w]=point(arms,ex+sign*hand[3]*Math.sin(a),ey+hand[3]*Math.cos(a));
  const at=mix(Math.max(sign*x,sign*u,sign*w)+58,Math.min(sign*x,sign*u,sign*w)-68,amount)*sign;
  set(limb.edge,'d','M'+[at+sign*25,y-210]+'Q'+[at-sign*52,y+14,at+sign*23,y+204]+
    'h'+(sign*470)+'v-414Z');
}
class TaskActor {
  constructor(parent){
    this.el=group(parent,'actor');
    const floor=this.floor=group(this.el,'contact');
    this.shades=signs.map(()=>svg('ellipse',{cy:563,rx:32,ry:5,fill:'#24574d'},floor));
    this.tail=new View(this.el,'behind',key=>key==='tail');
    this.seat=group(this.el,'seat');
    this.feet=['footL','footR'].map(name=>new View(this.el,name,k=>k===name));
    this.backLeg=group(this.el,'backLeg');
    this.rear=group(this.el,'otherArm');
    this.torso=new View(this.el,'torso',k=>['body','chest','shoulder','bib'].includes(k));
    this.leg=group(this.el,'bentLeg');
    this.neck=new View(this.el,'neck',k=>['scarf','bell'].includes(k));
    this.face=new View(this.el,'expression',k=>X.face.test(k)||k==='cheek');
    this.desk=group(this.el,'tabletop');
    this.behind=group(this.el,'forearm');
    this.load=group(this.el,'grip');
    this.front=group(this.el,'hands');
    this.near=group(this.el,'near');
    this.limbs=signs.map((sign,i)=>{
      const node=group(this.front,i?'armR':'armL');
      const arm=new X.Arm(null,node,node,-sign);
      return {node,arm};
    });
  }
  draw(p){
    const {yaw,headYaw,tailYaw}=p;
    const {at,body,arms}=X.feelingMatrices(p);
    pose(this.el,move(p.travel,-p.jump));
    pose(this.floor,move(0,p.jump));
    const hip=angleAt(tailYaw,[369,237,393,360,231,241,268]);
    const onTop=tailYaw>=2.51;
    if(!!this.onTop!==onTop){
      if(onTop)this.face.el.after(this.tail.el);else this.seat.before(this.tail.el);
      this.onTop=onTop;
    }
    this.tail.draw(tailYaw,p.tailPose||at(hip,472,p.tail,p.tailOffset||0,-p.chair*12),p);
    const side=yaw>=0?0:1;
    // 近脚在前。抬脚只改变离地的那一只，不能让两脚随胸腰摆动。
    const raised=p.shin>.13;
    if(this.frontFoot!==side||raised!==this.raised){
      this.backLeg.before(this.feet[1-side].el,this.feet[side].el);
      if(raised)this.leg.before(this.feet[0].el);
      this.frontFoot=side;this.raised=raised;
    }
    for(const [i,foot] of this.feet.entries()){
      const f=p.feet?.[i]||{x:0,yaw,lift:0,roll:0},name=i?'footR':'footL';
      const cx=angleAt(f.yaw,centers(name));
      const shade=this.shades[i];
      set(shade,'cx',f.x+cx);set(shade,'opacity',.148*clamp(1-f.lift/30)*(1-p.chair)*(1-clamp(p.jump/82)));
      const fold=p.seated?.[i],stand=!(fold||p.hideFeet);
      visible(foot.el,stand);
      // 离开躺椅时腰还斜着。两侧胯高不同，脚跟先跟髋部走，承重后再贴地。
      const slant=p.toeTurn?(cx+f.x-296-p.dx)*Math.sin(p.lean*Math.PI/180)*(1-ease(p.exit,.61,.82)):0;
      const lift=f.lift+Math.max(0,-p.dip-slant);
      if(fold)fold(cx+f.x,564-lift,f.roll,model(17)[name].w);
      if(stand){
        const turn=p.toeTurn?mix(2,f.yaw,p.toeTurn[i]):f.yaw;
        const heel=turn===f.yaw?cx:angleAt(turn,centers(name));
        foot.draw(turn,pivot(heel,564,f.roll,1,1,f.x+cx-heel,-lift),p);
      }
    }
    this.torso.draw(yaw,body,p);
    this.neck.draw(yaw,at(294,312,p.lean*.82,0,p.shoulder*.3),p);
    const portrait=this.face.draw(headYaw,at(294,311,p.lean+p.tilt,p.hx,p.nod+p.shoulder*.24),p);
    this.afterFace?.(portrait,p);
    for(const i of [1-side,side]){
      const limb=this.limbs[i],hand=p[i?'R':'L'];
      const shoulder=shoulderAt(p,i);
      if(!hand)throw Error('需要给两只前爪指定支点');
      armLayer(this,limb,p,i,shoulder,arms,hand,i===side);
      limb.arm.draw(shoulder,hand,body,arms);
    }
  }
}
function shoulderAt(p,i){
  return angleAt(p.yaw,i?[306,337,369,373,341,371,380-(p.insetR||0)]:[259,227,223,263,294,282,216]);
}
// 手持物都在角色横移后的局部舞台。反算到肩坐标，手和道具在倾身、起坐时仍共享一个握点。
function reach(p,i,x,y,bendX,bendY,pad=0){
  const {arms}=X.feelingMatrices(p);
  const dx=x-arms[4],dy=y-arms[5];
  const u=arms[0]*dx+arms[1]*dy,v=arms[2]*dx+arms[3]*dy;
  const sx=shoulderAt(p,i);
  hand(p,i?'R':'L',u,v,(sx+u)/2+bendX,(357+v)/2+bendY,pad,sx);
}
Object.assign(X.sceneLayers,{behind:'尾巴',backLeg:'远侧后腿',bentLeg:'近侧后腿',otherArm:'远侧前肢',
  tabletop:'桌面与键盘',forearm:'物件后方的前肢'});
Object.assign(X.sceneArt,{TaskActor,reach,steps,shoulderAt,angleAt,seatedLeg,kneeCover,unfoldToe});
})();
