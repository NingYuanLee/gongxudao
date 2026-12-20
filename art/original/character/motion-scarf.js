//! 领巾独立补间。把翻领与三角巾的折点分别对应，转身时始终只有一条下缘、一个巾尖。
(() => {
'use strict';
const X=window.XzMotion;
const {mix,round,mul,det,svg,set,matrix,ease,newId}=X;
const reflect=[-1,0,0,1,0,0];
function curve(p,tag){
  const group=X.artSource(p).querySelector('[data-detail="'+tag+'"]');
  if(!group)return null;
  const primary=group.firstElementChild.querySelector('path');
  const sign=Math.sign(det(p.m));
  let prev, segments=[];
  // 每段统一为三阶曲线，保留原始折点和两侧切向。
  for(const [,op,nums] of primary.getAttribute('d').matchAll(/([MCQL])([^MCQLZ]+)/g)){
    const q=nums.trim().split(/[ ,]+/).map(Number);
    for(let i=0;i<q.length;i+=2)q[i]*=sign;
    if(op==='Q'){
      const [x,y,u,v]=q;
      segments.push([...prev,mix(prev[0],x,2/3),mix(prev[1],y,2/3),mix(u,x,2/3),mix(v,y,2/3),u,v]);
    }else if(op==='C')segments.push([...prev,...q]);
    else if(op==='L')segments.push([...prev,...prev,...q,...q]);
    prev=q.slice(-2);
  }
  // 正面上沿有两段折线。侧面的一条长弧在中间断开，与之配对。
  if(tag==='bib'&&segments.length===4){
    const c=segments.shift();
    const mid=(a,b)=>a.map((v,i)=>(v+b[i])/2);
    const a=c.slice(0,2),b=c.slice(2,4),d=c.slice(4,6),e=c.slice(6);
    const m=mid(b,d),l=mid(mid(a,b),m),r=mid(mid(d,e),m),t=mid(l,r);
    segments.unshift([...a,...mid(a,b),...l,...t],[...t,...r,...mid(d,e),...e]);
  }
  const start=segments[0].slice(0,2);
  if(tag==='roll'&&segments.length===6)segments.push([...prev,...prev,...start,...start]);
  // 巾尖处有一小段圆角，反向时仍放在第 4 段。
  if(sign<0){
    const reverse=arr=>arr.reverse().map(([a,b,c,d,e,f,g,h])=>[g,h,e,f,c,d,a,b]);
    segments=[...reverse(segments.slice(0,2)),...reverse(segments.slice(2))];
  }
  return {pts:[...segments[0].slice(0,2),...segments.flatMap(c=>c.slice(2))],group,
    fill:primary.getAttribute('fill'),sign};
}
class Cloth {
  constructor(parent,a,b,key){
    this.a=curve(a,key);
    this.b=curve(b,key);
    // 绕到背面时三角巾收进翻领，后颈一侧只留一条红边。
    const folded=c=>({...c,pts:c.pts.map((v,i)=>i%2?28:64)});
    if(!this.a)this.a=folded(this.b);
    if(!this.b)this.b=folded(this.a);
    const n=Math.max(this.a.pts.length,this.b.pts.length);
    for(const c of [this.a,this.b])while(c.pts.length<n){
      const v=c.pts.slice(-2);
      c.pts.push(...v,...v,...v);
    }
    const clip=newId();
    const g=svg('g',{'data-fold':key},parent);
    this.shape=svg('path',{fill:this.a.fill},g);
    this.line=svg('path',{},svg('clipPath',{id:clip},g));
    const mask=svg('g',{'clip-path':'url(#'+clip+')'},g);
    const shading=({group,sign})=>{
      const e=group.children[1].cloneNode(true);
      e.removeAttribute('clip-path');
      set(e,'transform','scale('+sign+' 1)');
      mask.append(e);
      return e;
    };
    this.wash1=shading(this.a);this.wash2=shading(this.b);
    this.ink=svg('path',{stroke:'#193534','stroke-width':3.5,fill:'none'},g);
  }
  paint(t){
    const a=this.a.pts, b=this.b.pts;
    const p=a.map((v,i)=>round(mix(v,b[i],t)));
    const d='M'+p[0]+' '+p[1]+'C'+p.slice(2).join(' ')+'Z';
    for(const e of [this.shape,this.ink,this.line])set(e,'d',d);
    const g=ease(t,.1,.9);
    set(this.wash1,'opacity',1-g);set(this.wash2,'opacity',g);
  }
}
function collar(p){
  const g=X.artSource(p).firstElementChild;
  const band=g.querySelector('g:not([data-detail])');
  const neck=[...g.children].find(el=>!el.hasAttribute('data-detail'))||band;
  const tie=g.querySelector('[data-detail="tie"]');
  const side=det(p.m)<0?-1:1;
  return {neck,tie,side,m:side>0?p.m:mul(p.m,reflect),
    open:tie.style.display!=='none',over:g.lastElementChild===tie,
    width:neck.transform.baseVal.getItem(0).matrix.a};
}
class Scarf {
  constructor(parent,a,b) {
    this.el=svg('g',{'data-shape':'scarf'},parent);
    this.a=collar(a);this.b=collar(b);
    this.neck=this.a.neck.cloneNode(true);
    this.el.append(this.neck);
    this.bib=new Cloth(this.el,a,b,'bib');
    this.roll=new Cloth(this.el,a,b,'roll');
    const attach=t=>{
      if(!t.open)return null;
      const g=svg('g');
      g.append(t.tie.cloneNode(true));
      t.over?this.el.append(g):this.el.prepend(g);
      return g;
    };
    if(this.a.open&&this.b.open&&this.a.over&&this.b.over&&this.a.side===this.b.side){
      // 侧面、半背、全背的结头都在翻领前。位置、结心和两片带尾各自连续转动。
      const from=this.a.tie.cloneNode(true),to=this.b.tie.cloneNode(true);
      const root=svg('g',{transform:'scale('+this.a.side+' 1)'},this.el);
      root.append(from);
      const dst=[to,...to.children].map(values);
      const pieces=[from,...from.children].map((e,i)=>[e,values(e),dst[i]]);
      this.swing=t=>{
        for(const [el,s,d] of pieces)set(el,'transform',matrix(s.map((x,i)=>mix(x,d[i],t))));
      };
    }else if(this.a.open&&this.b.open&&this.a.side===this.b.side&&this.a.over!==this.b.over){
      this.swing=swingingTie(this.el,this.a,this.b);
    }else{
      this.tie1=attach(this.a);this.tie2=attach(this.b);
    }
    this.s=a;this.d=b;
  }
  paint(t,r){
    const {a,b,s,d}=this;
    const m=a.m.map((n,i)=>mix(n,b.m[i],t));
    m[4]+=r.x-mix(s.x,d.x,t);m[5]+=r.y-mix(s.y,d.y,t);
    set(this.el,'transform',matrix(m));
    set(this.neck,'transform','scale('+mix(a.width,b.width,t)+' 1)');
    this.bib.paint(t);this.roll.paint(t);
    // 绳结从颈后探出。贴近侧面时，结头盖在翻领之上。
    if(this.swing)return this.swing(t);
    const tie=(e,c,u,other)=>{
      if(!e)return;
      const q=other.open?ease(u,.34,.64):ease(u,.15,.84);
      set(e,'transform','scale('+c.side+' 1) translate('+(1-q)*(other.open?8:44)+' '+(1-q)*-7+')');
      set(e,'opacity',other.open?ease(q,.15,.96):ease(q,0,.54));
    };
    tie(this.tie1,a,1-t,b);tie(this.tie2,b,t,a);
  }
}
// 绳结的两片带尾各绕结心转动。前后层引用同一组笔触，结头从领边绕出。
const values=el=>{
  const m=el.transform.baseVal.consolidate().matrix;
  return [m.a,m.b,m.c,m.d,m.e,m.f];
};
function swingingTie(root,a,b){
  const side=a.side;
  const info=p=>{
    const body=p.over?p.tie:p.tie.firstElementChild;
    const [extra,tail,knot]=body.children;
    return {pos:values(p.tie),extra:values(extra),tail:values(tail),knot:values(knot),over:p.over};
  };
  const s=info(a),d=info(b),base=(a.over?a:b).tie.cloneNode(true);
  const uid=newId(),id=newId();
  const back=svg('g',{id:uid,transform:'scale('+side+' 1)'});
  back.append(base);root.prepend(back);
  const mask=svg('rect',{y:-40,height:140},svg('clipPath',{id},root));
  svg('use',{href:'#'+uid,'clip-path':'url(#'+id+')'},root);
  const [extra,tail,knot]=base.children;
  return t=>{
    const m=k=>s[k].map((v,i)=>mix(v,d[k][i],t));
    const q=a.over?1-t:t,reach=ease(q,.12,.79);
    set(base,'transform',matrix(m('pos')));
    set(tail,'transform',matrix(m('tail')));
    set(knot,'transform',matrix(m('knot')));
    const v=(a.over?s:d).extra;
    set(extra,'transform',matrix(mul(v,[.02+.98*reach,0,0,.25+.75*reach,0,0])));
    set(extra,'opacity',ease(q,.06,.24));
    const w=137*ease(q,.14,.78);
    set(mask,'x',side>0?-158:158-w);set(mask,'width',w);
  };
}
function chime(p){
  const g=p.art.el.firstElementChild;
  const sign=det(p.m)<0?-1:1;
  const slot=g.children[3].querySelector('path');
  const n=88,ring=X.sampleCurve(slot.getAttribute('d'),n);
  const pts=ring.map((p,i)=>{
    const [x,y]=sign<0?ring[(n-i)%n]:p;
    return [sign*x,y];
  });
  return {m:sign<0?mul(p.m,reflect):p.m,pts,wide:g.firstElementChild.transform.baseVal.consolidate()?.matrix.a||1};
}
class Bell {
  constructor(parent,s,d){
    this.s=s;this.d=d;
    this.a=chime(s);this.b=chime(d);
    this.el=svg('g',{'data-shape':'bell'},parent);
    const base=X.artSource(X.model(0).bell).firstElementChild.cloneNode(true);
    this.el.append(base);
    this.hook=base.firstElementChild;
    this.edges=base.children[3].firstElementChild.querySelectorAll('path');
  }
  paint(t,r){
    const {s,d,a,b}=this;
    const m=a.m.map((v,i)=>mix(v,b.m[i],t));
    m[4]+=r.x-mix(s.x,d.x,t);m[5]+=r.y-mix(s.y,d.y,t);
    set(this.el,'transform',matrix(m));
    set(this.hook,'transform','scale('+mix(a.wide,b.wide,t)+' 1)');
    const slot=a.pts.map(([x,y],i)=>(i?'L':'M')+round(mix(x,b.pts[i][0],t))+' '+round(mix(y,b.pts[i][1],t))).join('')+'Z';
    for(const edge of this.edges)set(edge,'d',slot);
  }
}
Object.assign(X,{Scarf,Bell});
})();
