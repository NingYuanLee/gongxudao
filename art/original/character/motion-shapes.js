//! 逐部件补间。对齐毛尖、转折和开口处的笔宽，再让底色、水彩和墨线共用运动中的轮廓。
(() => {
'use strict';
const X=window.XzMotion;
const {svg,set,mix,ease,round,point,det,mul,pivot,matrix,newId,Piece,I}=X;
const dot = (a,b) => a[0]*b[0]+a[1]*b[1];
const dist2 = (a,b) => (a[0]-b[0])**2+(a[1]-b[1])**2;
const len = (a,b) => Math.hypot(a[0]-b[0],a[1]-b[1]);
const sample = (a,b,t) => [mix(a[0],b[0],t),mix(a[1],b[1],t),mix(a[2],b[2],t),mix(a[3],b[3],t)];
function unit(p) {
  const r=p.pts.map(([x,y,w,offset])=>[(x-p.x)/p.w,(y-p.y)/p.h,w,offset]);
  let area=0;
  for(let j=0;j<r.length;j++) {
    const a=r[j], b=r[(j+1)%r.length];
    area+=a[0]*b[1]-b[0]*a[1];
  }
  if(area<0)r.reverse();
  return r;
}
function resample(r,n) {
  const arc=[0];
  for(let i=0;i<r.length;i++)arc.push(arc[i]+len(r[i],r[(i+1)%r.length]));
  const pts=[];
  let k=0;
  for(let j=0;j<n;j++){
    const d=arc.at(-1)*j/n;
    while(arc[k+1]<d)k++;
    pts.push(sample(r[k],r[(k+1)%r.length],(d-arc[k])/(arc[k+1]-arc[k]||1)));
  }
  return pts;
}
function tangent(pts,i) {
  const a=pts[(i+pts.length-1)%pts.length], b=pts[(i+1)%pts.length], d=len(a,b)||1;
  return [(b[0]-a[0])/d,(b[1]-a[1])/d];
}
const links=window.XzEmbedded?.cache(40)||new Map();
function correspond(first,second,numeric=false) {
  const k=p=>p.id+':'+p.m.slice(0,4).join(',');
  const key=k(first)+'/'+k(second);
  if(window.XzEmbedded){
    const packed=window.XzEmbedded.pairs(links,first,second,key,k(second)+'/'+k(first));
    if(numeric)return packed;
    return Array.from({length:packed.length/8},(_,i)=>[packed.subarray(8*i,8*i+4),packed.subarray(8*i+4,8*i+8)]);
  }
  if(links.has(key))return links.get(key);
  const n=Math.max(100,Math.min(336,Math.max(first.pts.length,second.pts.length)));
  const a=resample(unit(first),n), b=resample(unit(second),n);
  const tip=first.key.startsWith('ear')||first.key==='tuft';
  const w=n+1;
  // 先统一绕向和起点。比较的是画面中的轮廓，不能按原 SVG 的路径序号对齐。
  let shift=0,best=Infinity;
  for(let i=0;i<n;i++){
    let score=0;
    for(let j=0;j<n;j+=3)score+=dist2(a[j],b[(j+i)%n]);
    if(score<best){best=score;shift=i}
  }
  if(tip){
    // 主尖是造型锚点。左右翻转也要让前后的同一个毛尖相遇。
    for(const ring of [a,b]){
      const top=ring.reduce((k,p,i)=>p[1]<ring[k][1]?i:k,0);
      ring.push(...ring.splice(0,top));
    }
  }else b.push(...b.splice(0,shift));
  // 允许局部弧长比在 1:2 至 2:1 之间，惩罚切向和笔锋不匹配。
  const u=a.map((_,i)=>tangent(a,i)),v=b.map((_,i)=>tangent(b,i));
  const cost=new Float64Array(w*w).fill(Infinity);
  const step=new Uint8Array(w*w);
  cost[0]=0;
  const band=Math.ceil(n*.092);
  for(let i=1;i<=n;i++){
    for(let j=Math.max(1,i-band);j<=Math.min(n,i+band);j++){
      const d=i*w+j, qa=a[i-1],qb=b[j-1];
      const energy=dist2(qa,qb)+.016*(1-dot(u[i-1],v[j-1]))+.00022*(qa[2]-qb[2])**2;
      const straight=cost[d-w-1]+energy;
      const stretch=i>1?cost[d-w-w-1]+1.5*energy+.0013:Infinity;
      const short=j>1?cost[d-w-2]+1.5*energy+.0013:Infinity;
      cost[d]=Math.min(straight,stretch,short);
      step[d]=cost[d]===straight?0:cost[d]===stretch?1:2;
    }
  }
  const pairs=[];
  for(let i=n,j=n;i&&j;){
    const dir=step[i*w+j];
    pairs.push([a[i-1],b[j-1]]);
    if(dir===1)pairs.push([a[i-2],sample(b[j-1],b[(n+j-2)%n],.5)]);
    if(dir===2)pairs.push([sample(a[i-1],a[(n+i-2)%n],.5),b[j-2]]);
    i-=dir===1?2:1; j-=dir===2?2:1;
  }
  const result=pairs.reverse();
  links.set(key,result);
  links.set(k(second)+'/'+k(first),result.map(([u,v])=>[v,u]));
  return result;
}
const xy=(x,y)=>round(x)+' '+round(y);
function fit(p,r) {
  const a=r.w/p.w,d=r.h/p.h;
  return [a,0,0,d,r.x-p.x*a,r.y-p.y*d];
}
function rectangle(p) {
  const [a,b,c,d,e,f]=p.m, detM=a*d-b*c;
  return [[p.l,p.t],[p.r,p.t],[p.r,p.b],[p.l,p.b]].map(([u,v],i)=>{
    const x=u-e,y=v-f;
    return (i?'L':'M')+xy((d*x-c*y)/detM,(a*y-b*x)/detM);
  }).join('')+'Z';
}
function texture(parent,spec) {
  const part=new Piece(parent,spec), g=part.inline();
  for(const wrap of g.querySelectorAll('[data-boundary]'))wrap.removeAttribute('clip-path');
  const edge=g.querySelector('[data-ink]');
  // 内耳的细线与爪尖的趾缝是独立细节，不跟着外轮廓隐去。
  if(spec.key.startsWith('ear')&&edge.children.length===3){
    const last=edge.lastElementChild;
    if(last.getAttribute('d')?.length<120){edge.before(last);part.inside=last}
  }
  edge.remove();
  g.querySelector('[data-base]').setAttribute('d',rectangle(spec));
  return part;
}
// 羽化只作用于遮挡边缘，远侧肢体、耳廓和承重的掌面保持实色。
function sweep(parent,key,dx=0,dy=1){
  const gradient=newId(),id=newId();
  const paint=svg('linearGradient',{id:gradient,gradientUnits:'userSpaceOnUse'},parent);
  svg('stop',{offset:0,'stop-color':'black'},paint);
  svg('stop',{offset:1,'stop-color':'white'},paint);
  const mask=svg('mask',{id,maskUnits:'userSpaceOnUse',x:0,y:0,width:600,height:600},parent);
  svg('rect',{x:0,y:0,width:600,height:600,fill:'url(#'+gradient+')'},mask);
  set(key,'mask','url(#'+id+')');
  return (x,y,feather)=>{
    set(paint,'x1',x-feather*dx);set(paint,'x2',x+feather*dx);
    set(paint,'y1',y-feather*dy);set(paint,'y2',y+feather*dy);
  };
}
// 顺着颅顶的弧度揭开近耳。耳根分成两簇短毛，露出时没有一刀切的横边。
function earWindow(parent,ear,dir){
  const id=newId(),rim=svg('path',{},svg('clipPath',{id},parent));
  set(ear,'clip-path','url(#'+id+')');
  return (x,y,w,h,u)=>{
    const mid=y+h*(u*1.68-.84);
    const pt=(a,b)=>xy(x+dir*w*a,mid+h*b);
    set(rim,'d','M'+pt(-.84,-2)+'L'+pt(-.84,.22)+'Q'+pt(-.45,.19)+' '+pt(-.29,.112)+
      'L'+pt(-.315,.14)+'Q'+pt(-.22,.125)+' '+pt(-.072,.021)+'L'+pt(-.105,.069)+
      'Q'+pt(.047,.022)+' '+pt(.137,-.082)+'L'+pt(.113,-.038)+
      'Q'+pt(.3,-.21)+' '+pt(.84,-.25)+'L'+pt(.84,-2)+'Z');
  };
}
// 近耳从正面转到侧面时，乳白色耳毛和内耳墨线各沿一条连续轨迹走。
function lining(parent,a,b){
  if(!a.inside&&!b.inside)return;
  function measure(part){
    const p=part.p;
    if(!part.inside)return;
    const path=[...part.copy.querySelectorAll('path[fill^="url("]')].find(n=>!n.hasAttribute('data-base'));
    if(!path)return;
    const pts=X.sampleCurve(path.getAttribute('d'),104).map(([x,y])=>[...point(p.m,x,y),0]);
    const stroke=X.cubicData(part.inside.getAttribute('d'),p.m);
    const edge=stroke.map((n,i)=>i%2?(n-p.y)/p.h:(n-p.x)/p.w);
    return {...p,id:'white'+p.id,pts,path,edge};
  }
  const u=measure(a),v=measure(b);
  if(!(u||v)||(u&&u.edge.length!==14)||(v&&v.edge.length!==14))return;
  const pairs=u&&v?correspond(u,v):unit(u||v).map(p=>[p,p]);
  const blank=part=>svg('g',{},part.copy);
  const layer=X.coat(parent,a,b,u?.path||blank(a),v?.path||blank(b));
  const part=svg('g',{'data-detail':'lining'},layer.bed);
  const white=svg('path',{fill:(u||v).path.getAttribute('fill')},part);
  const line=svg('path',{fill:'#123b38'},parent);
  a.inside?.remove();b.inside?.remove();
  const dir=a.p.key==='earL'?1:-1;
  return (t,r)=>{
    layer.paint(t,r);
    // 转到背面时，内耳随耳廓转到轮廓外，不能把白毛和内耳线淡印在耳背上。
    const open=u&&v?1:ease(u?1-t:t,.25,.99);
    const project=x=>r.x+r.w*mix(dir*.535,x,open);
    if(!u||!v){
      const front=u?a:b;
      const moving={...r,x:project(0),w:r.w*open};
      front.pose(fit(front.p,moving),ease(open,.04,.62));
    }
    const d=pairs.map(([p,q],i)=>(i?'L':'M')+xy(project(mix(p[0],q[0],t)),r.y+r.h*mix(p[1],q[1],t)));
    set(white,'d',d.join('')+'Z');
    const e=(u||v).edge.map((z,i)=>{
      const v0=mix(z,(v||u).edge[i],t);
      return round(i%2?r.y+r.h*v0:project(v0));
    });
    set(line,'d','M'+e.slice(0,2).join(' ')+'C'+e.slice(2).join(' ')+'Z');
  };
}
class MovingShape {
  constructor(parent,a,b) {
    this.pairs=correspond(a,b,true);
    this.key=a.key;
    this.el=svg('g',{'data-shape':this.key},parent);
    const uid=newId();
    this.rim=svg('path',{},svg('clipPath',{id:uid},this.el));
    const fills=svg('g',{'clip-path':'url(#'+uid+')'},this.el);
    this.fills=fills;
    this.a=texture(fills,a);
    this.b=texture(fills,b);
    this.lining=lining(fills,this.a,this.b);
    if(this.lining)set(this.el,'data-part',this.key);
    this.stroke=svg('path',{fill:'#0b3535'},this.el);
    const count=window.XzEmbedded?(a.key==='head'?this.pairs.length/8:0):this.pairs.length;
    this.points=Array.from({length:count},()=>[0,0,0,0]);
  }
  sole(clip,a,b){
    // 掌面和趾缝跟随同一个支撑点，腿柱的伸屈只影响上半段。
    const el=svg('g',{'data-paw':'sole'},clip);
    const soften=sweep(clip,el);
    const pair=[texture(el,a),texture(el,b)];
    const paint=X.markingSurface({key:a.key,el,fills:el,a:pair[0],b:pair[1]},{},{});
    return (v,r)=>{
      const p=box(a,b,v),h=p.y+p.h*.03;
      soften(0,h,p.h*.24);
      if(paint)paint(v,p);
      else for(const [i,o] of pair.entries())o.pose(fit(o.p,p),i?v:1);
    };
  }
  paint(t,r) {
    if(this.surface)this.surface(t,r);
    else if(this.lining)this.lining(t,r);
    else{
      this.a.pose(fit(this.a.p,r));
      this.b.pose(fit(this.b.p,r),ease(t,.12,.88));
    }
    const plant=r.plant,sa=this.a.p,sb=this.b.p;
    if(plant!==undefined){
      if(!this.solePaint)this.solePaint=this.sole(this.fills,sa,sb);
      this.solePaint(plant,r);
    }
    if(window.XzEmbedded)return window.XzEmbedded.ink(this,t,r,sa,sb);
    const points=this.points;
    let line='',inner='',outer='',tips='';
    for(let i=0;i<points.length;i++){
      const [a,b]=this.pairs[i], p=points[i];
      p[0]=r.x+r.w*mix(a[0],b[0],t);
      p[1]=r.y+r.h*mix(a[1],b[1],t);
      p[2]=mix(a[2],b[2],t)*.5;
      p[3]=mix(a[3],b[3],t);
      if(plant!==undefined){
        const hold=ease(mix(a[1],b[1],t),-.27,.19);
        p[0]=mix(p[0],mix(sa.x+sa.w*a[0],sb.x+sb.w*b[0],plant),hold);
        p[1]=mix(p[1],mix(sa.y+sa.h*a[1],sb.y+sb.h*b[1],plant),hold);
        p[2]=mix(p[2],mix(a[2],b[2],plant)*.5,hold);
        p[3]=mix(p[3],mix(a[3],b[3],plant),hold);
      }
      line+=(i?'L':'M')+xy(p[0],p[1]);
    }
    for(let i=0;i<points.length;i++){
      const [x,y,w,offset]=points[i],[dx,dy]=tangent(points,i);
      // 笔心不必落在底色边的中间。按手稿保留两侧不同的厚度，换向时不让线条闪动。
      const shift=Math.max(-w,Math.min(w,offset)),inside=w+shift,outside=w-shift;
      inner=xy(x-dy*inside,y+dx*inside)+(i?'L':'')+inner;
      const prev=points[(i+points.length-1)%points.length],next=points[(i+1)%points.length];
      // 急转处补一个笔头的圆角，内外沿反向绕行，重叠的墨色不会相互挖空。
      if(w>.28&&(x-prev[0])*(next[0]-x)+(y-prev[1])*(next[1]-y)<.8*len(prev,[x,y])*len([x,y],next)){
        const d='a'+xy(w,w)+' 0 1 1 ';
        tips+='M'+xy(x-dy*shift-w,y+dx*shift)+d+xy(w*2,0)+d+xy(-w*2,0)+'Z';
      }
      outer+=(i?'L':'M')+xy(x+dy*outside,y-dx*outside);
    }
    set(this.rim,'d',line+'Z');
    if(this.innerRim)set(this.innerRim,'d','M'+inner+'Z');
    set(this.stroke,'d',outer+'ZM'+inner+'Z'+tips);
  }
}

// 竖耳与垂耳先转入各自的耳根坐标系，再插值耳形。直接对齐屏幕外框会把耳尖压平。
function earFrame(p){
  const flat=p.w>p.h;
  const [x,y]=flat?point(p.m,143,225):point(p.m,23,151);
  const side=p.key==='earL'?-1:1;
  const outline=X.points(p);
  const tip=outline.reduce((a,b)=>(flat?side*(b[0]-a[0])>0:b[1]<a[1])?b:a);
  const angle=Math.atan2(tip[0]-x,y-tip[1])*180/Math.PI;
  const m=pivot(x,y,-angle,1,1,-x,-y);
  const pts=outline.map(([u,v,width,offset])=>[...point(m,u,v),width,offset]);
  const pose={...p,m:mul(m,p.m),pts,...X.bounds(pts)};
  return {x,y,angle,pose};
}
class FoldingEar {
  constructor(parent,a,b){
    this.el=svg('g',{'data-shape':'fold'},parent);
    this.a=earFrame(a);this.b=earFrame(b);
    this.skin=new MovingShape(this.el,this.a.pose,this.b.pose);
  }
  paint(t){
    const {a,b}=this;
    const theta=mix(a.angle,b.angle,t);
    const x=mix(a.x,b.x,t),y=mix(a.y,b.y,t);
    set(this.el,'transform',matrix(pivot(0,0,theta,1,1,x,y)));
    const r=box(a.pose,b.pose,t);
    this.skin.paint(t,r);
  }
}
// 远侧五官缩进脸廓；被胸毛挡住的前肢从肩下折回，不能原地消失。
function tucked(key,p,other) {
  const dir=key.endsWith('L')?-1:1;
  if (/^(eye|spot)/.test(key)) {
    const y=key.startsWith('eye')?other.nose.y-34:other.nose.y-63;
    return {x:other.nose.x+dir*(key.startsWith('eye')?3:-20),y,w:1,h:p.h*.64};
  }
  if(key.startsWith('arm'))return {x:other.body.x+dir*21,y:other.body.y-16,w:p.w*.78,h:p.h*.87};
  if(key==='chest'||key==='bib'||key==='shoulder'){
    const d=Math.sign(other.nose.x-other.head.x);
    return {x:other.body.x+d*other.body.w*.23,y:other.body.y-7,w:p.w*.68,h:p.h*.84};
  }
  if(key.startsWith('tear'))return {...p,y:p.t+2,h:4,w:p.w*.64};
  if(key==='veil')return {...p,x:other.nose.x,y:other.nose.y+12};
  if(key==='root')return {...p,x:other.head.x,y:other.head.y};
  return p;
}
const visible=(el,on)=>{
  if(el.hiddenState===!on)return;
  el.hiddenState=!on;
  el.style.display=on?'':'none';
};
function box(a,b,t) {
  return {x:mix(a.x,b.x,t),y:mix(a.y,b.y,t),w:mix(a.w,b.w,t),h:mix(a.h,b.h,t)};
}
class Track {
  constructor(key,from,to) {
    this.key=key;
    this.mood=key==='mouth'&&from.head.id===to.head.id&&from.head.id===X.model(0).head.id;
    this.el=svg('g', {'data-track':key});
    const a=from[key], b=to[key];
    this.s=a||tucked(key,b,from);
    this.d=b||tucked(key,a,to);
    this.solo=a&&b&&a.id===b.id&&det(a.m)*det(b.m)>0;
    this.fixed=this.solo&&a.m.every((x,i)=>x===b.m[i]);
    const path=p=>p.art.el.querySelector('[data-base]')?.getAttribute('d');
    this.sameDrawing=!this.solo&&a&&b&&/^(ear[LR]|tuft)$/.test(key)&&
      det(a.m)*det(b.m)>0&&path(a)&&path(a)===path(b);
    if(a)this.a=new Piece(this.el,a);
    if(b&&!this.solo)this.b=new Piece(this.el,b);
    if(key==='mouth'&&!this.solo&&!this.mood){
      this.skin=new X.MouthMotion(this.el,a,b);
      visible(this.skin.el,false);
    }else if(key.startsWith('spot')&&a&&b&&!this.solo){
      this.skin=new X.BrowMotion(this.el,a,b);
      visible(this.skin.el,false);
    }else if(key.startsWith('eye')&&a&&b&&!this.solo){
      this.skin=X.regularEye(a)&&X.regularEye(b)?new X.EyeMotion(this.el,a,b):new X.MoodEye(this.el,a,b);
      visible(this.skin.el,false);
    }else if((key==='scarf'||key==='bell')&&a&&b&&!this.solo){
      this.skin=key==='scarf'?new X.Scarf(this.el,a,b):new X.Bell(this.el,a,b);
      visible(this.skin.el,false);
    }else if(!this.sameDrawing&&a?.pts.length&&b?.pts.length&&!this.solo) {
      const fold=key.startsWith('ear')&&(a.w>a.h||b.w>b.h)&&from.head.id===to.head.id;
      this.skin=fold?new FoldingEar(this.el,a,b):new MovingShape(this.el,a,b);
      if(!fold)this.skin.surface=X.markingSurface(this.skin,from,to);
      visible(this.skin.el,false);
    }
  }
  render(t,r) {
    const {s,d,el,a,b,key,skin}=this;
    if(r.angle||this.angle) {
      this.angle=r.angle||0;
      set(el,'transform','rotate('+[this.angle,r.px??r.x,r.py??r.y].join(' ')+')');
    }
    if(this.solo||this.sameDrawing){
      if(this.fixed&&r.x===s.x&&r.y===s.y&&r.w===s.w&&r.h===s.h){set(a.el,'transform',matrix(s.m));return}
      const m=s.m.map((x,i)=>mix(x,d.m[i],t));
      m[4]+=r.x-mix(s.x,d.x,t);
      m[5]+=r.y-mix(s.y,d.y,t);
      const scale=pivot(r.x,r.y,0,r.w/mix(s.w,d.w,t),r.h/mix(s.h,d.h,t));
      const tf=matrix(mul(scale,m));
      set(a.el,'transform',tf);
      if(this.sameDrawing){
        // 同一手稿的两个姿态只变局部坐标，内耳的白毛与细线不会重影。
        set(b.el,'transform',tf);
        visible(a.el,t<.5);visible(b.el,t>=.5);
      }
      return;
    }
    if(!a||!b){
      const part=a||b, u=a?1-t:t;
      // 远臂在胸毛下收回，遮挡由 Stack 的前后层裁切控制。转侧时远眼和眉斑随透视收窄。
      let alpha;
      if(key.startsWith('arm'))alpha=u>0?1:0;
      else if(/^(eye|spot)/.test(key)){
        const w=ease(u,.285,.624);
        r.w*=w;r.h*=.62+.38*w;alpha=w>.018?1:0;
      }else if(key==='bell'){
        const w=ease(u,.24,.98);r.w*=w;r.h*=.76+.24*w;
        r.x+=30*(1-w);alpha=w>.01?1:0;
      }else if(key==='chest'||key==='bib'){
        r.w*=ease(u,.012,.617);alpha=u>.02?1:0;
      }else alpha=key.startsWith('tear')?ease(u,.3,.97):ease(u,.05,.86);
      const turnEye=u<1&&key.startsWith('eye')&&X.regularEye(part.p);
      if(turnEye&&alpha>0){
        this.farEye ||= new X.EyeMotion(el,part.p);
        this.farEye.paint(t,r);
      }
      if(this.farEye)visible(this.farEye.el,turnEye&&alpha>0);
      visible(part.el,!turnEye&&alpha>0);
      if(!turnEye&&alpha>0)part.pose(fit(part.p,r),alpha);
      return;
    }
    if(this.mood&&key==='mouth')return X.emotionMouth(this,t,r);
    if(key==='accent'){
      a.pose(I,1-ease(t,.07,.43));
      b.pose(I,ease(t,.59,.96));
      return;
    }
    // 两端直接使用原画，中间只画一套变形轮廓。保留部件内部的水彩浓淡。
    const moving=!!skin&&t>0&&t<1;
    if(skin)visible(skin.el,moving);
    visible(a.el,!moving&&t<.5);
    visible(b.el,!moving&&t>=.5);
    if(moving)skin.paint(t,r);
    else{
      const part=t<.5?a:b;
      part.pose(fit(part.p,r));
    }
  }
}

// 全侧转身时，远眼与眉斑沿额头内侧收进轮廓，不能经过鼻头或跑到脸外。
function farSide(track,head,r){
  if((track.a&&track.b)||!head?.skin?.points||head.skin.el.hiddenState)return;
  const s=track.key.endsWith('L')?-1:1,ring=head.skin.points;
  const u=track.a?1-r.t:r.t;
  if(u<=.2||u>=.97)return;
  let target=s*r.x;
  for(const v of [-.38,-.21,0,.21,.38]){
    const y=r.y+v*r.h;
    let outside=-Infinity;
    for(let i=0;i<ring.length;i++){
      const [x1,y1]=ring[i],[x2,y2]=ring[(i+1)%ring.length];
      if((y1<y)===(y2<y))continue;
      outside=Math.max(outside,s*mix(x1,x2,(y-y1)/(y2-y1)));
    }
    if(Number.isFinite(outside)){
      const span=.5*r.w*Math.sqrt(1-4*v*v);
      target=Math.min(target,outside-span-4);
    }
  }
  r.x=mix(r.x,target*s,1-ease(u,.58,.97));
}
// 耳朵始终压住这条外缘。中间角度复用当前头形的上半段，避免把两端的墨线叠在一起。
function crownBehind(parent,head){
  if(!head || !(head.s.art.crown||head.d.art.crown))return;
  const layer=svg('g',{'data-part':'headRim'},parent),edge=X.crownStroke(layer,'');
  return ()=>{
    set(layer,'transform',head.el.getAttribute('transform')||'');
    if(head.skin&&!head.skin.el.hiddenState){
      const {points}=head.skin;
      const {y,h}=head.pose;
      let d='',draw=false;
      for(let i=0;i<=points.length;i++){
        const [x,v]=points[i%points.length];
        if(v>y-.095*h){draw=false;continue}
        d+=(draw?'L':'M')+xy(x,v);
        draw=true;
      }
      set(edge,'d',d);
      edge.removeAttribute('transform');
    }else{
      const piece=head.a.el.hiddenState?head.b:head.a;
      set(edge,'d',piece.p.art.crown||'');
      set(edge,'transform',piece.el.getAttribute('transform'));
    }
  };
}
// 在层次变化处让同一只爪子/耳朵从遮挡物后面移出，重用同一条运动轨迹。
class Stack {
  constructor(from,to) {
    this.el=svg('g',{'data-inbetween':''});
    this.tracks={};
    this.cover=[];
    const left=from.nose.x+to.nose.x<600;
    const order=side=>[side+(left?'L':'R'),side+(left?'R':'L')];
    const seq=[...new Set([...Object.keys(from),...Object.keys(to)])];
    for(const key of seq)this.tracks[key]=new Track(key,from,to);
    this.belly=X.turnBelly(this.tracks);
    const place=key=>{const part=this.tracks[key];if(part)this.el.append(part.el)};
    const overlap=(key,occluder)=>{
      const state=p=>{
        const keys=Object.keys(p);
        return !p[key]?false:keys.indexOf(key)>keys.indexOf(occluder);
      };
      const a=state(from), b=state(to);
      if(!a&&!b)return;
      const track=this.tracks[key];
      if(a===b||!from[occluder]||!to[occluder]){place(key);return}
      const id=newId();
      set(track.el,'id',id);
      const upper=svg('use',{href:'#'+id},this.el);
      const layer=svg('g');
      upper.replaceWith(layer);

      layer.append(upper);
      const path=occluder==='head'?earWindow(layer,upper,key.endsWith('L')?1:-1):
        key.startsWith('foot')?sweep(layer,upper):sweep(layer,upper,key.endsWith('L')?-1:1,0);
      this.cover.push({upper,key,a,occluder,path});
    };
    place('tail');place('nape');
    for(const k of order('foot'))place(k);
    for(const k of order('arm'))if(!from[k]||!to[k])place(k);
    place('body');
    for(const k of order('foot'))overlap(k,'body');
    for(const k of order('arm')){if(from[k]&&to[k])place(k);else overlap(k,'body')}
    place('shoulder');place('chest');place('bib');
    for(const k of order('arm'))if(from[k]&&to[k])overlap(k,'chest');
    place('scarf');place('bell');
    if(this.tracks.earL||this.tracks.earR)this.crown=crownBehind(this.el,this.tracks.head);
    for(const k of order('ear'))place(k);
    place('head');
    for(const k of order('ear'))overlap(k,'head');
    for(const k of ['root','tuft','accent','spotL','spotR','eyeL','eyeR','veil','nose','mouth','tearL','tearR'])place(k);
  }
  render(frame){
    for(const [key,track] of Object.entries(this.tracks)){
      const pose=frame(key,track.s,track.d);
      if(/^(spot|eye)/.test(key))farSide(track,this.tracks.head,pose);
      track.render(pose.t,pose);
      // 停在某个视角时仍使用同一组眼睑，停住偷看、抬头换气时也能正常眨眼。
      if(key.startsWith('eye')){
        for(const part of [track.a,track.b]){
          if(!part)continue;
          if(part.el.hiddenState)continue;
          if(pose.gaze)X.look(part,...pose.gaze);
          X.blinkEye(part,pose.close||0);
        }
      }
      track.t=pose.t;
      track.pose=pose;
    }
    this.crown?.();
    this.belly?.();
    for(const {upper,key,a,occluder,path} of this.cover){
      const track=this.tracks[key],t=track.t,q=a?1-t:t;
      const {x,y,w,h}=track.pose;
      // 毛尖扫过遮挡边缘时只有笔宽范围内的柔边，不能透出下方的整块五官或肢体。
      const u=key.startsWith('arm')&&occluder==='body'?ease(q,.53,.698):ease(q,.32,.76);
      visible(upper,u>0);
      if(!u)continue;
      if(occluder==='head'){
        // 从耳尖扫到耳根。近耳转到前面时，以耳根毛束盖住头线。
        path(x,y,w,h,u);
      }else if(key.startsWith('foot')){
        const v=y+h*(.72-1.45*u);
        path(0,v,1.5);
      }else{
        const dir=key.endsWith('L')?-1:1;
        const edge=x+dir*w*(.78-1.56*u);
        path(edge,0,1.8);
      }
    }
  }
}
Object.assign(X, {Track,Stack,box,fit,visible});
})();
