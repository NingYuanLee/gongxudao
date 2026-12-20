//! 情景的角色、手持物、穿戴物、前后景与接触点。所有动作按绝对进度求值，拖动时不积累状态。
(() => {
'use strict';
const X=window.XzMotion;
const {svg,set,arc,mix,ease,clamp,pivot,move,mul,matrix,keys,point,visible}=X;
const group=(parent,tag)=>svg('g',{'data-zone':tag},parent);
const pose=(el,m)=>set(el,'transform',matrix(m));
const place=(x,y,deg=0,w=1,h=w)=>pivot(0,0,deg,w,h,x,y);
const hold=(t,a,b,c,d)=>ease(t,a,b)*(1-ease(t,c,d));
const wave=(t,n=1,offset=0)=>Math.sin(Math.PI*2*(t*n+offset))*hold(t,0,.13,.87,1);
const bounce=(t,n=1)=>(1-Math.cos(Math.PI*2*t*n))*.5;
const lerpPoint=(a,b,u)=>[mix(a[0],b[0],u),mix(a[1],b[1],u)];
const item=(parent,key)=>{
  const art=new X.Piece(parent,X.prop('scene-'+key));
  return (x,y,deg=0,w=1,h=w,opacity=1)=>{
    art.pose(place(x,y,deg,w,h),clamp(opacity));
  };
};
// 手掌中心是弯曲前臂 43 单位处的点。用肘和握点确定腕部切线，避免物件跟手分开。
function hand(p,side,x,y,ex,ey,pad=0,sx=side==='L'?223:369){
  const left=side==='L';
  // 握点固定。肘先按表演轨迹取位，再在掌心、肩头之间均分投影长度的偏差。
  for(let i=0;i<4;i++){
    const fore=Math.hypot(ex-x,ey-y),upper=Math.hypot(ex-sx,ey-357);
    const pull=d=>Math.min(1,Math.max(-.85,1-Math.min(56,Math.max(35,d))/Math.max(d,.1)));
    const a=pull(fore)*.56,b=pull(upper)*.56;
    ex+=(x-ex)*a+(sx-ex)*b;
    ey+=(y-ey)*a+(357-ey)*b;
  }
  const dx=left?ex-x:x-ex,dy=y-ey;
  p[side]=[left?ex:592-ex,ey,Math.atan2(dx,dy)*180/Math.PI,Math.hypot(dx,dy),pad];
}
// 同一物件的两个握点一起变换。物件和两只前爪共用肩部坐标。
function holdBoth(p,x,y,deg,r,offset=0,span=0){
  const m=place(x,y,deg);
  for(const sign of [-1,1]){
    const [u,v]=point(m,sign*r,offset);
    const h=ease(400-v,0,103);
    const ex=r>88?296+sign*(105+span+8*h):u+sign*41,gap=Math.abs(u-ex);
    // 宽箱、书脊会遮住肘弯，露出的仍是一只自然弯曲的腕爪。
    const dy=Math.sqrt(Math.max(12*12,45*45-gap*gap));
    hand(p,sign===-1?'L':'R',u,v,ex,r>88?Math.min(403,v-dy):Math.min(421,v+dy));
  }
}
function stance(){
  return Object.assign(X.moodPose(0),{travel:0,lift:0,gazeX:0,gazeY:0,blink:0,squint:0,
    earL:0,earR:0,chew:0,stepX:0,sit:0,lounge:0,tapL:0,tapR:0,squeeze:0,cheer:0});
}
// 一步只有一只脚移动。身体在两只脚的落点之间交接，回程沿下一组脚印走回。
function walkFeet(p,dist,t,n=4){
  const v=clamp(t)*n,i=Math.min(n-1,Math.floor(v)),u=v-i;
  const k=dist/(n-1),foot=ease(u),f=arc(u);
  const prev=Math.max(0,i-1),next=Math.min(n-1,i+1);
  const x=k*mix(prev,next,foot),other=k*i;
  const left=Boolean(i%2)!==(dist<0);
  const L=left?x:other,R=left?other:x;
  p.travel+=(L+R)*.5;p.stance+=(R-L)*.5;
  p[left?'left':'right']+=f*15;
  p[left?'rollL':'rollR']+=f*(u-.4)*18;
  p.dip-=4*f;p.shoulder-=2*f;
  return (left?1:-1)*f;
}
function stroll(p,range,t,n=4){
  if(t<.5)return walkFeet(p,range,t*2,n);
  p.travel+=range;
  return walkFeet(p,-range,t*2-1,n);
}
// 角色的位移、跳跃和肩带动的旋转只算一次。把地面接触点换到双爪的坐标系。
function coordinates(p){
  const {arms}=X.feelingMatrices(p);
  const x=arms[4]+p.travel,y=arms[5]-p.jump-p.lift;
  const [a,b]=arms;
  return {
    stage:(u,v)=>[a*u-b*v+x,b*u+a*v+y],
    grip:(u,v)=>[a*(u-x)+b*(v-y),a*(v-y)-b*(u-x)]
  };
}
const layers={
  far:'远景',panel:'前肢后方',ground:'地面道具',body:'随身配件',head:'头戴物',grip:'握持物',top:'手前细节',
  cradle:'抱持物',cuff:'越过物件的肘缘',near:'近景',spark:'局部动效',lips:'开合口型'
};
const shows={};
class Stage {
  constructor(a,b,desk){
    this.el=svg('g',{'data-scene':a.key+'-'+b.key});
    this.far=group(this.el,'far');
    this.root=group(this.el,'actor');
    const has=key=>a.key===key||b.key===key;
    this.celebrate=a===b&&has('game');
    const rig=this.rig=new X.FeelingRig(a.face,this.celebrate?1:b.face,false);
    if(has('study')||has('game'))this.seat=new X.Seat(rig,has('study'),has('game'));
    this.root.append(rig.el);
    this.ground=group(this.el,'ground');
    this.spark=group(this.el,'spark');
    this.body=group(null,'body');rig.sleeves.before(this.body);
    this.desk=desk;
    this.head=group(rig.head,'head');
    // 画架和握杆位于完整手臂之后。抱书和握手柄时肘留在物件外侧，爪尖环抱到正面。
    this.panel=group(null,'panel');rig.sleeves.before(this.panel);
    this.grip=group(null,'grip');rig.sleeves.before(this.grip);
    this.cradle=group(null,'cradle');rig.hands.prepend(this.cradle);
    this.top=group(rig.hands,'top');
    this.near=group(rig.figure,'near');
  }
  // 环抱的物件会夹在上臂和腕爪之间。取物件的实形作裁切，
  // 仅在它挡住肘缝的位置补全圆弧，其余位置沿用开放的肩肘笔触。
  overEdge(container,key){
    const source=X.artSource(X.prop('scene-'+key)).firstElementChild;
    const uid=X.newId(),mask=svg('clipPath',{id:uid});
    const edge=source.firstElementChild.cloneNode(true);
    for(const name of ['stroke','stroke-width','fill','transform'])edge.removeAttribute(name);
    mask.append(edge);
    const cover=group(null,'cuff');this.cradle.after(cover);cover.append(mask);
    const paint=svg('g',{'clip-path':'url(#'+uid+')'},cover);
    const elbows=this.rig.arms.map(arm=>{
      const joint=svg('g',{},paint);
      svg('circle',{r:29,stroke:'#0b3535','stroke-width':5.35,fill:arm.mitt.base.getAttribute('fill')},joint);
      svg('path',{fill:'#ceecb6',opacity:.42,d:'M-21 -10Q-10 -26 9 -21L-5 -18L1 -16L-9 -15L-7 -13L-19 -6Z'},joint);
      return joint;
    });
    const state={matrix:X.I,opacity:1};
    (this.contacts ||= []).push(p=>{
      const shade=state.opacity*(container.getAttribute('opacity')??1);
      visible(cover,shade>0);
      if(shade<=0)return;
      set(cover,'opacity',shade);
      const m=container.transform.baseVal.numberOfItems&&container.transform.baseVal.getItem(0).matrix;
      pose(edge,m?mul([m.a,m.b,m.c,m.d,m.e,m.f],state.matrix):state.matrix);
      pose(elbows[0],move(p.L[0],p.L[1]));
      pose(elbows[1],move(592-p.R[0],p.R[1]));
    });
    const render=item(container,key);
    return (x,y,a=0,w=1,h=w,opacity=1)=>{
      state.matrix=place(x,y,a,w,h);state.opacity=opacity;
      render(x,y,a,w,h,opacity);
    };
  }
  draw(p,t){
    pose(this.root,move(p.travel,-p.lift));
    const rig=this.rig;
    rig.draw(p,this.celebrate?p.cheer:t);
    this.seat?.draw(p);
    if(this.contacts)for(const draw of this.contacts)draw(p);
    set(this.grip,'transform',rig.hands.getAttribute('transform'));
    for(const side of ['L','R']){
      const eye='eye'+side,parts=rig.face.parts;
      if(parts){
        if(parts[eye]?.p.art.el.querySelector('[data-detail="white"]')){
          X.look(parts[eye],p.gazeX,p.gazeY);
          X.blinkEye(parts[eye],Math.max(p.blink,side==='L'?p.squint:0));
        }
        X.rotateEar(parts['ear'+side],p['ear'+side]);
      }else{
        const track=rig.face.stack.tracks[eye];
        if(track)for(const piece of [track.a,track.b,track.skin?.a,track.skin?.b]){
          if(piece?.p?.art.el.querySelector('[data-detail="white"]'))X.look(piece,p.gazeX,p.gazeY);
        }
      }
    }
    rig.face.parts?.mouth?.turn(0,.5,.47,0,p.chew*.9,1+p.chew*.07,1+p.chew*.34);
  }
}
class SetPieces {
  constructor(stage,spec){
    this.stage=stage;this.spec=spec;this.zones={};
    this.direct=shows[spec.key](this);
  }
  zone(name){
    return this.zones[name] ||= svg('g',{'data-set':this.spec.key},this.stage[name]);
  }
  art(zone,key){
    if(key==='table'&&this.stage.desk)return (...args)=>{this.stage.desk.bored=args};
    if(zone==='cradle')return this.stage.overEdge(this.zone(zone),key);
    return item(this.zone(zone),key);
  }
  // 握杆留在掌心后，夹在两侧的护边单独盖到爪前。源稿只保存一组图形。
  handle(key){
    const base=new X.Piece(this.zone('grip'),X.prop('scene-'+key));
    const upper=base.inline().querySelector('[data-front]');
    if(!upper)throw Error('缺少握持前层 '+key);
    const cap=svg('g',{'data-part':'scene-'+key+'-front'},this.zone('top'));
    cap.append(upper);
    return (x,y,a=0,w=1,h=w)=>{
      const m=place(x,y,a,w,h);
      base.pose(m);pose(cap,m);
    };
  }
  // 含住吸管、吹气和进食时用同一张脸的嘴心定位。道具用腕爪坐标，嘴型留在头部。
  lips(small=false){
    const part=this.stage.rig.face.parts?.mouth;
    const mouth=X.baseModel(this.spec.face?'m'+this.spec.face:0).mouth;
    const layer=group(this.zone('head'),'lips');
    const lip=svg('path',{fill:'#662e26',stroke:'#422220','stroke-width':2.1},layer);
    const tongue=svg('path',{fill:'#f98477'},layer);
    return (p,u)=>{
      const {arms,at}=X.feelingMatrices(p);
      const head=at(294,311,p.lean+p.tilt,p.hx,p.nod+p.shoulder*.24);
      const w=mix(mouth.w/2,small?10.3:20,u),h=small?11:22;
      const q=mix(-3,1,u),top=mix(-3.8,-3,u),curve=mix(8,-3,u);
      const low=mix(1,h,u),bend=mix(11,h,u);
      visible(layer,u>0);
      if(part)visible(part.el,u===0);
      if(u>0){
        pose(layer,move(mouth.x,mouth.y));
        set(lip,'d','M'+[-w,q]+'Q'+[-w*.64,curve,0,top,w*.64,curve,w,q]+
          'C'+[w*.8,bend,w*.46,mix(9,h,u),0,low,-w*.46,mix(9,h,u),-w*.8,bend,-w,q]+'Z');
        visible(tongue,!small&&u>.32);
        if(!small&&u>.32){
          set(tongue,'d','M-12 14Q-4 8 0 11Q6 9 12 14Q8 20 0 20Q-8 20 -12 14');
          pose(tongue,pivot(0,0,0,.97*u,u,0,1-u));
        }
      }
      const [x,y]=point(head,mouth.x,mouth.y+(small?5.1:8.6));
      const dx=x-arms[4],dy=y-arms[5];
      return [arms[0]*dx+arms[1]*dy,arms[2]*dx+arms[3]*dy];
    };
  }
  path(zone,name,attrs){
    return svg('path',{'data-drawing':name,fill:'none',...attrs},this.zone(zone));
  }
  frame(t,second){
    const p=stance();
    if(this.spec.face===3)p.drape=1;
    p.blink=X.wink(t,.19,.256);
    p.breath=.46*arc(t);p.tail+=4*wave(t);p.bell=2.5*wave(t);
    p.earL=2.8*arc(t,.52,.71);p.earR=2*arc(t,.68,.94);
    this.direct(p,t,second);
    return p;
  }
  // 松爪前，腕爪与握持物共用一段小幅下放行程。场地、头戴物另走各自的轨迹。
  change(p,q){
    const drop=18*q;
    const grip=move(0,drop);
    for(const [name,g] of Object.entries(this.zones)){
      const head=name==='head',floor=['ground','far','body','panel','near'].includes(name);
      const scale=1-(head?.13:floor?.04:.18)*q;
      const ty=(head?-83:floor?25:0)*q;
      const held=name==='grip'||name==='cradle'||name==='top'&&this.zones.grip;
      pose(g,held?grip:pivot(296,head?160:floor?556:415,0,scale,scale,0,ty));
      set(g,'opacity',1-ease(q,.19,.93));
      visible(g,q<1);
    }
    if(!(this.zones.grip||this.zones.cradle)||!drop)return p;
    const out={...p};
    for(const side of ['L','R']){
      out[side]=[...p[side]];
      out[side][1]+=drop;
    }
    return out;
  }
}
function merge(a,b,t){
  if(t===0)return a;
  if(t===1)return b;
  const p=stance(),u=ease(t,.094,.91);
  for(const key in p){
    if(key==='L'||key==='R')continue;
    p[key]=mix(a[key],b[key],u);
  }
  const bow=arc(t,.06,.55),settle=arc(t,.58,.95);
  p.curl+=7*bow+3*settle;p.dip+=4*bow+1.5*settle;
  p.tilt=mix(a.tilt,b.tilt,ease(t,.035,.76));p.nod+=4*bow;
  p.tail=mix(a.tail,b.tail,ease(t,.21,.98))+7*wave(t);
  p.drape=mix(a.drape,b.drape,ease(t,.22,.85));
  p.bell+=keys(t,.28,-5,.63,9,.866,-4);
  for(const side of ['L','R']){
    const lag=side==='L'?0:.037;
    p[side]=X.morphArm(a[side],b[side],ease(t,.224+lag,.702+lag),ease(t,.26+lag,.74+lag),8);
    p[side][1]+=4*arc(t,.258+lag,.698+lag);
  }
  const l=ease(t,.08,.484),r=ease(t,.49,.92);
  const left=mix(a.travel-a.stance,b.travel-b.stance,l);
  const right=mix(a.travel+a.stance,b.travel+b.stance,r);
  p.travel=(left+right)*.5;p.stance=(right-left)*.5;
  const d=Math.abs(b.travel-a.travel)+Math.abs(b.stance-a.stance);
  p.left+=Math.min(15,d)*arc(t,.08,.484);p.right+=Math.min(13,d)*arc(t,.49,.92);
  return p;
}
const plain={key:'standing',face:0};
function front(a,b,clip,desk){
  const same=a===b,stage=new Stage(a,b,desk);
  const start=a===plain?null:new SetPieces(stage,a),end=same||b===plain?null:new SetPieces(stage,b);
  const poseA=start?start.frame(0,false):stance(),poseB=end?end.frame(0,false):stance();
  const alternate=clip===a.clips?.[1].id;
  return {el:stage.el,render(t){
    if(same)return stage.draw(start.frame(t,alternate),0);
    const before=start?start.change(poseA,ease(t,.024,.306)):poseA;
    const after=end?end.change(poseB,1-ease(t,.695,.977)):poseB;
    const p=merge(before,after,t);
    if(desk)desk.at(stage.body,p.travel);
    if(a.face===b.face)p.blink=Math.max(p.blink,X.wink(t,.35,.61));
    stage.draw(p,ease(t,.087,.9));
  }};
}
// 从侧坐工作转到托腮时，桌子只换一次视角。桌腿始终落在同一条地面线上。
function sharedDesk(){
  const layer=group(null,'body'),table=item(layer,'table');
  return {at(parent,travel){
    if(layer.parentElement!==parent)parent.prepend(layer);
    const args=this.bored.map((v,i)=>mix(v,this.work[i],this.t));
    args[0]-=travel;table(...args);
  }};
}
const special=s=>!!X.sceneJobs[s.key]||['walk','run','sleep'].includes(s.key);
const sceneView='-84 -96 768 728';
function scene(start,end,clip){
  const a=X.scenes[start],b=X.scenes[end];
  // 点播和中断时经过共同的正面站姿，物件沿场内同一条轨迹收放。
  if(start===-1||end===-1){
    const subject=a||b;
    if(!special(subject))return front(a||plain,b||plain,clip);
    const part=X.sceneJobs[subject.key]?X.sceneTask(subject,null,true):X.sceneTurn(subject);
    return a?part:{el:part.el,render:t=>part.render(1-t)};
  }
  if(!special(a)&&!special(b))return front(a,b,clip);
  if(a===b)return X.sceneJobs[a.key]?X.sceneTask(a,clip):X.sceneTravel(a,clip);
  const pair=[a.key,b.key];
  if(pair.every(k=>k==='walk'||k==='run'))return X.scenePace(a,b);
  const desk=pair.includes('work')&&pair.includes('bored')?sharedDesk():null;
  const turn=s=>X.sceneJobs[s.key]?X.sceneTask(s,null,true,desk):X.sceneTurn(s);
  // 侧身和伏卧先收回道具，沿已有的转身、屈膝路线接到面前，再拿起下一件道具。
  const el=svg('g',{'data-scene':a.key+'-'+b.key});
  const leave=special(a)?turn(a):front(a,plain,null,desk);
  const enter=special(b)?turn(b):front(plain,b,null,desk);
  el.append(leave.el,enter.el);
  const middle=special(a)===special(b)?.5:special(a)?.604:.396;
  return {el,render(t){
    if(desk)desk.t=ease(a.key==='work'?1-t:t,.16,.84);
    const first=t<middle;
    visible(leave.el,first);visible(enter.el,!first);
    if(first)leave.render(t/middle);
    else enter.render(special(b)?(1-t)/(1-middle):(t-middle)/(1-middle));
  }};
}
function scenePose(n){
  const clip=scene(n,n,X.scenes[n].clips[0].id);
  clip.render(0);
  return clip.el;
}
Object.assign(X,{scene,scenePose,sceneView,sceneLayers:layers,
  sceneArt:{stance,coordinates,shows,group,pose,place,item,hand,holdBoth,hold,wave,bounce,stroll,lerpPoint}});
})();
