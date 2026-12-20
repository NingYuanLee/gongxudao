//! 五官在肖像内部单独过渡。眼白、上睑、虹膜与高光分别跟踪，转身时只保留一条眼线。
(() => {
'use strict';
const X=window.XzMotion;
const {set,svg,I,mix,mul,point,det,clamp,round,matrix,ease,newId}=X;
const lerp=(a,b,t)=>a.map((v,i)=>mix(v,b[i],t));
function through(node,root){
  let m=I;
  for(let g=node;g&&g!==root;g=g.parentNode){
    const w=g.transform?.baseVal.consolidate()?.matrix;
    if(w)m=mul([w.a,w.b,w.c,w.d,w.e,w.f],m);
  }
  return m;
}
// 乳白眉斑用椭圆本身取尺寸。皱眉线有时比眉斑大一倍，不能把它的外框当作眉斑的半径。
function browSource(parent,p){
  const root=X.artSource(p),e=root.querySelector('ellipse');
  const m=mul(p.m,through(e,root));
  const [x,y]=point(m,+e.getAttribute('cx'),+e.getAttribute('cy'));
  // 镜像先还原成同向的两根轴。角度和轴长分开变化，转头时椭圆不会被压扁。
  const h=Math.hypot(m[0],m[1]),sign=Math.sign(det(m));
  const a=Math.atan2(m[1]*sign,m[0]*sign),ry=+e.getAttribute('ry');
  const rx=h*+e.getAttribute('rx'),height=ry*Math.abs(det(m))/h;
  const skew=ry*(Math.cos(a)*m[2]+Math.sin(a)*m[3]);
  let crease;
  for(const path of root.querySelectorAll('path')){
    if(path.getAttribute('d')==='M0 0')continue;
    crease ||= svg('g',{'data-detail':'brow'},parent);
    const line=path.cloneNode(true);
    set(line,'transform',matrix(mul(p.m,through(path,root))));
    crease.append(line);
  }
  return {p,x,y,a,rx,height,skew,crease,fill:e.getAttribute('fill')};
}
class BrowMotion {
  constructor(parent,a,b){
    this.el=svg('g',{'data-shape':a.key},parent);
    this.mark=svg('ellipse',{rx:1,ry:1},this.el);
    this.a=browSource(this.el,a);this.b=browSource(this.el,b);
  }
  paint(t,r){
    const {a,b,mark}=this;
    const sx=r.w/mix(a.p.w,b.p.w,t),sy=r.h/mix(a.p.h,b.p.h,t);
    const x=r.x+mix(a.x-a.p.x,b.x-b.p.x,t)*sx,y=r.y+mix(a.y-a.p.y,b.y-b.p.y,t)*sy;
    const angle=mix(a.a,b.a,t),c=Math.cos(angle),s=Math.sin(angle);
    const u=mix(a.rx,b.rx,t),v=mix(a.height,b.height,t),w=mix(a.skew,b.skew,t);
    set(mark,'fill',t<.5?a.fill:b.fill);
    set(mark,'transform',matrix([sx*c*u,sy*s*u,sx*(w*c-v*s),sy*(w*s+v*c),x,y]));
    for(const z of [a,b]){
      if(!z.crease)continue;
      const strength=z===a?1-ease(t,.16,.5):ease(t,.5,.84);
      X.visible(z.crease,strength>0);
      if(!strength)continue;
      set(z.crease,'transform',matrix(X.pivot(z.x,z.y,0,sx,sy,x-z.x,y-z.y)));
      set(z.crease,'opacity',strength);
    }
  }
}
// 各方向的眼白、眼睑各有四段曲线。先还原眼角与眼峰的控制点，再放到共同坐标系。
function cubicData(d,m) {
  const flat=[];
  for(const [,cmd,raw] of d.matchAll(/([MCQ])([^MCQZ]+)/g)){
    const v=raw.trim().split(/[ ,]+/).map(Number);
    if(cmd==='Q'){
      const [x,y]=point(m,v[0],v[1]),[u,w]=point(m,v[2],v[3]);
      flat.push(mix(flat.at(-2),x,2/3),mix(flat.at(-1),y,2/3),mix(u,x,2/3),mix(w,y,2/3),u,w);
    }else for(let i=0;i<v.length;i+=2)flat.push(...point(m,v[i],v[i+1]));
  }
  return flat;
}
const cubic=p=>'M'+p.slice(0,2).map(round).join(' ')+'C'+p.slice(2).map(round).join(' ')+'Z';
function eyeSource(p,inside,trim){
  const root=X.artSource(p);
  const white=root.querySelector('[data-detail="white"] path');
  const lid=root.querySelector('[data-detail="lid"] path');
  const ball=root.querySelector('[data-detail="ball"]');
  const iris=ball.querySelector('ellipse');
  const place=e=>mul(p.m,through(e,root));
  const rim=cubicData(white.getAttribute('d'),place(white));
  const line=cubicData(lid.getAttribute('d'),place(lid));
  const lashM=place(lid);
  const hair=svg('g',{transform:matrix(lashM)},trim);
  for(let n=lid.nextElementSibling;n;n=n.nextElementSibling)hair.append(n.cloneNode(true));
  // 眼球单独转动。高光与虹膜共用同一个局部坐标系。
  const source=place(ball),group=svg('g',{},inside);
  for (const n of ball.parentNode.children)if(n.dataset.detail==='ball'){
    const q=n.cloneNode(true);
    q.removeAttribute('transform');
    group.append(q);
  }
  const rx=+iris.getAttribute('rx'),ry=+iris.getAttribute('ry');
  const axes=mul(source,[rx,0,0,ry,0,0]);
  const glints=[...group.querySelectorAll('ellipse[fill^="#ff"]')].map(el=>{
    const take=(attr,k)=>+el.getAttribute(attr)/k;
    const values=[take('cx',rx),take('cy',ry),take('rx',rx),take('ry',ry)];
    el.remove();return values;
  });
  return {rim,line,group,hair,axes,rx,ry,lashM,glints};
}
class EyeMotion{
  constructor(parent,a,b){
    this.el=svg('g',{'data-shape':a.key},parent);
    const id=newId();
    const g=svg('g',{},this.el);
    this.open=g;
    this.white=svg('path',{fill:'#fffaef'},g);
    const mask=svg('clipPath',{id},this.el);
    this.mask=svg('path',{},mask);
    const inside=svg('g',{'clip-path':'url(#'+id+')'},g);
    this.lash=svg('path',{fill:'#0c2423'},this.el);
    this.trim=svg('g',{},this.el);
    this.a=eyeSource(a,inside,this.trim);
    this.b=b?eyeSource(b,inside,this.trim):this.a;
    this.sparkle=svg('g',{},inside);
    this.lights=this.a.glints.map((_,i)=>svg('ellipse',{fill:i?'#fff3d6':'#fffef7'},this.sparkle));
    this.s=a;this.d=b||a;
  }
  paint(t,r){
    const {a,b,s,d}=this;
    if(a===b){
      // 远眼转出脸廓时，整个眼窝按透视收窄，睑线仍与近眼同步。
      set(this.el,'transform',matrix(X.fit(s,r)));
      r={...s,close:r.close,gaze:r.gaze};
      t=0;
    }
    const x=r.x-mix(s.x,d.x,t),y=r.y-mix(s.y,d.y,t);
    if(a!==b)set(this.el,'transform','translate('+x+' '+y+')');
    const q=Number(t>=.5),u=clamp(r.close||0);
    const rim=lerp(a.rim,b.rim,t);
    const line=lerp(a.line,b.line,t);
    const centerX=r.x-x,centerY=r.y-y;
    if(u>0){
      const k=Math.sign(det(a.axes));
      const left=centerX-k*r.w*.43,right=centerX+k*r.w*.43;
      const guide=centerY+r.h*.095;
      // 两段上眼缘随上睑落下，下眼缘略晚收拢。虹膜始终裁在同一条眼白曲线内。
      const lower=ease(u,.24,1);
      const coords=[0,0,.13,.55,.31,1,.5,1,.68,1,.9,.56,1,0,.87,.99,.7,1.85,.5,1.85,.3,1.85,.13,1,0,0];
      for(let i=0;i<line.length;i+=2){
        const x=mix(left,right,coords[i]),y=guide+coords[i+1]*r.h*.092;
        line[i]=mix(line[i],x,u);
        line[i+1]=mix(line[i+1],y,u);
        if(i>12)continue;
        rim[i]=mix(rim[i],x,u);
        rim[i+1]=mix(rim[i+1],y,u);
        if(i===12)continue;
        const j=24-i,v=i?lower:u;
        rim[j]=mix(rim[j],x,v);
        rim[j+1]=mix(rim[j+1],y,v);
      }
    }
    const white=cubic(rim);
    set(this.white,'d',white);set(this.mask,'d',white);
    set(this.open,'visibility',u>.985?'hidden':'visible');
    set(this.lash,'d',cubic(line));
    set(this.trim,'opacity',1-ease(u,0,.37));
    const m=lerp(a.axes,b.axes,t);
    if(r.gaze){m[4]+=r.gaze[0];m[5]+=r.gaze[1]}
    set(this.sparkle,'transform',matrix(m));
    this.lights.forEach((light,i)=>{
      const v=lerp(a.glints[i],b.glints[i]||a.glints[i],t);
      ['cx','cy','rx','ry'].forEach((attr,j)=>set(light,attr,v[j]));
    });
    for(const [p,alpha,pose] of a===b?[[a,1,s]]:[[a,1-q,s],[b,q,d]]){
      set(p.group,'transform',matrix(mul(m,[1/p.rx,0,0,1/p.ry,0,0])));
      set(p.group,'opacity',Math.min(1,alpha*2));
      set(p.hair,'opacity',alpha);
      set(p.hair,'transform',matrix(mul(X.fit(pose,{...r,x:centerX,y:centerY}),
        p.lashM)));
    }
  }
}
function regularEye(p){
  const commands=part=>p?.art.el.querySelector('[data-detail="'+part+'"] path')?.getAttribute('d').replace(/[^A-Za-z]/g,'');
  return commands('lid')==='MCCCCZ'&&/^M[CQ]{4}Z$/.test(commands('white'))&&p.art.el.querySelector('[data-detail="ball"] ellipse');
}
// 有角度的笑嘴不能直接让两条墨线互相淡化。在原曲线上取等弧长剖面，保留笔锋厚度。
function mouthLine(p){
  const el=p.art.el.querySelector('path');
  const m=mul(p.m,through(el,p.art.el));
  const pts=X.sampleCurve(el.getAttribute('d'),200).map(([x,y])=>point(m,x,y));
  pts.push(pts[0]);
  const {l,w}=X.bounds(pts);
  const top=[],bottom=[];
  for(let i=0;i<=36;i++){
    const x=l+w*(.001+.998*i/36);
    let low=Infinity,high=-Infinity;
    for(let j=0;j<pts.length;j++){
      const [x0,y0]=pts[j],[x1,y1]=pts[(j+1)%pts.length];
      if((x0<x)===(x1<x))continue;
      const y=mix(y0,y1,(x-x0)/(x1-x0));
      high=Math.max(high,y);low=Math.min(low,y);
    }
    const u=(x-p.x)/p.w;
    top.push([u,(low-p.y)/p.h]);bottom.push([u,(high-p.y)/p.h]);
  }
  return [...top,...bottom.reverse()];
}
class MouthMotion{
  constructor(parent,a,b){
    this.el=svg('g',{'data-shape':'mouth'},parent);
    this.path=svg('path',{fill:'#39241d'},this.el);
    this.a=mouthLine(a);this.b=mouthLine(b);
  }
  paint(t,r){
    let d='';
    for(let i=0;i<this.a.length;i++){
      const [x,y]=lerp(this.a[i],this.b[i],t);
      d+=(i?'L':'M')+round(r.x+x*r.w)+' '+round(r.y+y*r.h);
    }
    set(this.path,'d',d+'Z');
  }
}
function emotionMouth(track,t,r){
  const {el,a,b}=track,mid=ease(t,.24,.49)*(1-ease(t,.51,.79));
  const p=t<.5?a:b;
  X.visible(a.el,t<.5);
  X.visible(b.el,t>=.5);
  const h=mix(p.p.h,3,mid);
  p.pose(X.fit(p.p,{...r,h}),1-ease(mid,.76,.985));
  const line=track.lips ||= svg('path',{fill:'#40201d'},el);
  const x=r.x,y=r.y,w=r.w*.46;
  const corners=[x-w,y-1],tip=[x+w,y-1];
  set(line,'d','M'+corners.join(' ')+' Q'+x+' '+(y+1)+' '+tip.join(' ')+' Q'+x+' '+(y+8)+' '+corners.join(' ')+'Z');
  set(line,'opacity',ease(mid,.81,.98));
}
// 表情原画里的圆眼、斜睑与笑眼命令数不同。沿左右眼角拆成上下两条弧，
// 在眼窝坐标内收成同一条弯线。上睑本身随动，合眼时不再另加一条遮盖线。
const eyeSteps=44;
function splitLid(el,p,root){
  const m=mul(p.m,through(el,root));
  const pts=X.sampleCurve(el.getAttribute('d'),288).map(([x,y])=>{
    const [u,v]=point(m,x,y);
    return [(u-p.x)/p.w,(v-p.y)/p.h];
  });
  let area=0;
  for(let i=0;i<pts.length;i++){
    const [x,y]=pts[i],[u,v]=pts[(i+1)%pts.length];
    area+=x*v-y*u;
  }
  if(area<0)pts.reverse();
  const side=dir=>pts.reduce((k,v,i)=>dir*(v[0]-pts[k][0])>0?i:k,0);
  const left=side(-1),right=side(1);
  const half=(a,b)=>X.uniform(a<b?pts.slice(a,b+1):pts.slice(a).concat(pts.slice(0,b+1)),eyeSteps);
  return half(left,right).concat(half(right,left));
}
function expressionEye(parent,trim,p){
  const piece=new X.Piece(parent,p);
  const root=piece.inline();
  const rim=root.querySelector('[data-detail="white"] path');
  const line=root.querySelector('[data-detail="lid"] path');
  piece.closed=!rim;
  piece.line=splitLid(line,p,piece.el);
  piece.ink=line.getAttribute('fill');
  if(rim){
    piece.rim=splitLid(rim,p,piece.el);
    piece.white=rim.getAttribute('fill');
  }
  // 高光、瞳孔和虹膜保留原来的相对位置。细睫与眼下毛丝随眼角收起。
  piece.trim=svg('g',{},trim);
  for(const el of root.querySelectorAll('path')){
    if(el.closest('[data-detail="ball"]'))continue;
    if(el!==rim&&el!==line){
      set(el,'transform',matrix(mul(p.m,through(el,piece.el))));
      piece.trim.append(el);
    }else el.remove();
  }
  return piece;
}
function lidPath(points,r,q,isWhite,other){
  let path='';
  for(let i=0;i<points.length;i++){
    const [x,y]=points[i],f=i/eyeSteps;
    const u=f<=1?f:2-f,bow=4*u*(1-u);
    const end=other?other[i]:[(u-.5)*.89,.052+bow*(isWhite?.121:f<1?.064:.177)];
    const a=mix(x,end[0],q),b=mix(y,end[1],q);
    path+=(i?'L':'M')+round(r.x+a*r.w)+' '+round(r.y+b*r.h);
  }
  return path+'Z';
}
class MoodEye {
  constructor(parent,a,b){
    this.el=svg('g',{'data-shape':a.key},parent);
    const id=newId();
    this.open=svg('g',{},this.el);
    this.white=svg('path',{},this.open);
    this.mask=svg('path',{},svg('clipPath',{id},this.el));
    const inside=svg('g',{'clip-path':'url(#'+id+')'},this.open);
    this.lid=svg('path',{'data-lash':''},this.el);
    const trim=svg('g',{},this.el);
    this.a=expressionEye(inside,trim,a);
    this.b=b?expressionEye(inside,trim,b):this.a;
  }
  paint(t,r){
    const {a,b}=this,both=a.closed&&b.closed;
    const p=t<.5?a:b;
    const q=both?0:clamp(r.close??(a===b?0:ease(t,.21,.467)*(1-ease(t,.529,.79))));
    const fit=X.fit(p.p,r);
    for(const other of [a,b]){
      X.visible(other.el,other===p);
      X.visible(other.trim,other===p);
    }
    set(p.trim,'transform',matrix(fit));
    set(p.trim,'opacity',both?1-.92*X.arc(t):1-ease(q,.018,.41));
    set(this.open,'visibility',p.closed||q>=.978?'hidden':'visible');
    if(!p.closed&&q<.978){
      const d=lidPath(p.rim,r,q,true);
      set(this.white,'fill',p.white);set(this.white,'d',d);set(this.mask,'d',d);
      p.pose(fit);
      if(r.gaze)X.look(p,...r.gaze);
    }
    set(this.lid,'fill',p.ink);
    set(this.lid,'d',both?lidPath(a.line,r,t,false,b.line):lidPath(p.line,r,q,false));
  }
}
// 五官按当前视角的眼窝、眉斑、鼻尖和嘴缝配准。头部轮廓、耳位、配饰及颈下骨架保留原动作。
// 原画上不存在的远眼不会补出来，背面也不会带着正面泪痕或表情符号。
const projected=new WeakMap();
function projectFace(base,n){
  if(!base.nose||!base.mouth)return base;
  if(!projected.has(base))projected.set(base,[]);
  const cache=projected.get(base);
  if(cache[n])return cache[n];
  const front=X.baseModel(0),chosen=X.baseModel(n?'m'+n:0);
  const straight=base.head.id===front.head.id;
  const face={...base};
  delete face.accent;delete face.tearL;delete face.tearR;
  if(straight){
    for(const [key,part] of Object.entries(chosen)){
      if(/^(spot|eye|mouth|nose|accent|tear)/.test(key))face[key]=part;
    }
    return cache[n]=face;
  }
  if(!n)return base;
  // 在眼线方向量投影宽度。斜向外接矩形同时含眼高，直接拿矩形作缩放会把远眼放大。
  const {head,nose,mouth,eyeL,eyeR}=base;
  const side=!(eyeL&&eyeR);
  const dir=Math.sign(nose.x-head.x)||1;
  const yaw=clamp(Math.abs(nose.x-head.x)/(head.w*.30));
  const pitch=(nose.y-head.y)/head.h, down=clamp((pitch-.13)*5), up=clamp((.08-pitch)*4);
  const roll=side?Math.atan2(head.m[1]*Math.sign(head.m[0]),Math.abs(head.m[0])):
    Math.atan2(eyeR.y-eyeL.y,eyeR.x-eyeL.x);
  const cos=Math.cos(roll),sin=Math.sin(roll), angle=roll*180/Math.PI;
  function attach(k,x,y,sx,sy,turn=angle,p=chosen[k]){
    const m=X.pivot(p.x,p.y,turn,sx,sy,x-p.x,y-p.y);
    face[k]=X.describe(k,[p.id,...mul(m,p.m)]);
  }
  const outline=X.points(head);
  function jaw(x){
    let bottom=-Infinity;
    for(const [a,b] of outline)if(Math.abs(a-x)<5)bottom=Math.max(bottom,b);
    return Math.min(head.b,Number.isFinite(bottom)?bottom:head.b);
  }
  for(const s of ['L','R']){
    const eye='eye'+s,spot='spot'+s,tear='tear'+s,sign=s==='L'?-1:1;
    const anchor=base[eye];
    if(!anchor)continue;
    const far=sign===dir?yaw:0;
    const wide=n===5||n===6;
    const eyeW=anchor.w/(1+Math.abs(sin)*.55);
    const sx=Math.min(1.10,eyeW/front[eye].w)*(1-.07*far)*(wide?.94:1);
    const sy=Math.min(1.06,anchor.h/front[eye].h)*(1-.10*up-.09*far)*(wide?.92:1);
    const dx=(chosen[eye].x-front[eye].x)*sx*.60;
    const dy=(chosen[eye].y-front[eye].y)*sy*(.68-.38*up);
    attach(eye,anchor.x+cos*dx-sin*dy,anchor.y+sin*dx+cos*dy,sx,sy);
    // 眉斑以原画的近远关系为准，仰头时给上眼睑留空间。
    if(base[spot]){
      const b=base[spot];
      const bx=(chosen[spot].x-front[spot].x)*.57;
      const by=(chosen[spot].y-front[spot].y)*(.64-.24*up);
      attach(spot,b.x+cos*bx-sin*by,b.y+sin*bx+cos*by,
        Math.min(1,b.w/front[spot].w)*.94,Math.min(1,b.h/front[spot].h)*.94);
    }
    if(chosen[tear]){
      // 从眼角垂直下落。远眼靠脸廓处缩短泪痕，泪滴沿重力方向走，不跟着头歪出去。
      const closed=face[eye], ink=chosen[tear];
      const x=closed.x+sign*closed.w*(.32-.36*far);
      const y=closed.y+closed.h*.10+sin*(x-closed.x);
      const w=Math.min(.82,sx*.79)*(1-.34*far);
      const h=Math.max(.22,Math.min(.82,sy*.81,(jaw(x)-y+6)/(ink.h*1.1)))*(1-.25*far);
      attach(tear,x,y+ink.h*h*.5,w,h,angle*.12);
    }
  }
  if(chosen.accent){
    const near=dir>0?'L':'R',b=base['spot'+near],ear=base['ear'+near];
    if(n===2&&b){
      attach('accent',b.x-dir*32,b.y-6, -dir*.74,.74,angle);
    }else if(n===5&&ear){
      const x=head.x-dir*Math.min(head.w*.53,181);
      attach('accent',Math.max(29,Math.min(571,x)),ear.t+ear.h*.34,-dir*.72,.72,-dir*6);
    }
  }
  // 侧面的鼻尖在外轮廓上，不挪动。正面低趴时协调鼻头与下巴之间的张嘴空间。
  const lift=side?0:(chosen.nose.y-front.nose.y)*(.58+.12*down-.33*up)*(n===6?.36:1);
  if(lift)attach('nose',nose.x-sin*lift,nose.y+cos*lift,1,1,0,nose);
  const opening=chosen.mouth;
  const width=Math.min(opening.w*(side?.56:1-.12*yaw),side?33:62-10*yaw);
  const x=side?nose.x-dir*(8+width*.53):mouth.x+sin*2-dir*yaw*Math.max(0,width-mouth.w)*.20;
  const tilt=side?-dir*(10+up*5):angle*.86;
  const slope=Math.sin(tilt*Math.PI/180);
  // 逐点量两侧嘴角下方的真实留白，给动态张嘴和鼻尖轻嗅一起预留余量。
  let bottom=head.b;
  for(const q of [-.46,-.25,0,.25,.46]){
    const u=width*q;
    bottom=Math.min(bottom,jaw(x+u)-u*slope+Math.abs(q)*5);
  }
  const high=face.nose.b+(n===6?6:4.5)+Math.abs(slope)*Math.min(width*.2,8);
  const low=bottom-(side?7:8);
  const stretch=[1,1.26,1,1.48,1.18,1.18,1.1,1.15][n];
  const h=Math.max(4,Math.min(opening.h*(side?.62:.93),(low-high)/stretch));
  const y=Math.max(high+h/2,Math.min(low-h*(stretch-.5),mouth.y+lift*.62));
  attach('mouth',x,y,width/opening.w,h/opening.h,tilt);
  return cache[n]=face;
}
Object.assign(X,{projectFace,cubicData,through,BrowMotion,EyeMotion,MoodEye,regularEye,MouthMotion,emotionMouth});
})();
