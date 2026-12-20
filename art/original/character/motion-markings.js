//! 跟随与情景转身共用一条乳白毛色边界。前额、腮红和尾尖有各自的轨迹，散笔留在毛色两侧。
(() => {
'use strict';
const X=window.XzMotion;
const {svg,set,point,mul,det,matrix,round,mix,ease}=X;
const outlines=window.XzEmbedded?.cache(32)||new Map();
const norm=(p,x,y)=>[(x-p.x)/p.w,(y-p.y)/p.h];
const {xy,uniform}=X;
// 额头在两眼之间有一道向下的弧，随面朝方向偏移。只按整圈弧长对齐会把这个弯拉平。
function forehead(upper,p,nose){
  const bridge=(nose.x-p.x)/p.w*.91;
  const last=upper.length-1;
  let mid=1;
  for(let i=2;i<last;i++){
    const score=([x,y])=>Math.abs(x-bridge)-.32*y;
    if(score(upper[i])<score(upper[mid]))mid=i;
  }
  const arch=pts=>{
    const high=pts.reduce((k,p,i)=>p[1]<pts[k][1]?i:k,0);
    return uniform(pts.slice(0,high+1),30).concat(uniform(pts.slice(high),26));
  };
  return [...arch(upper.slice(0,mid+1)),...arch(upper.slice(mid))];
}
function border(d,p,nose,face,vertical=false,count=52){
  const key=[p.id,...p.m,p.x,p.y,p.w,p.h,vertical,count,face?nose.x:'',d].join('|');
  if(outlines.has(key))return outlines.get(key);
  const n=face?384:Math.max(48,count*4);
  const pts=X.sampleCurve(d,n).map(([x,y])=>norm(p,...point(p.m,x,y)));
  let area=0;
  for(let j=0;j<n;j++){
    const [x,y]=pts[j],[u,v]=pts[(j+1)%n];
    area+=x*v-y*u;
  }
  if(area<0)pts.reverse();
  const tip=dir=>{
    const score=([x,y])=>vertical?dir*y:dir*x-(face?.48*Math.max(0,y-.19):0);
    return pts.reduce((j,v,i)=>score(v)>score(pts[j])?i:j,0);
  };
  const l=tip(-1),r=tip(1);
  const section=(a,b)=>a<=b?pts.slice(a,b+1):pts.slice(a).concat(pts.slice(0,b+1));
  const upper=section(l,r),lower=section(r,l);
  const hi=face?forehead(upper,p,nose):uniform(upper,count);
  const result=hi.concat(uniform(lower,face?76:count));
  outlines.set(key,result);
  return result;
}
// 用原画变换的方向识别腮红。侧脸的近侧腮红可能越过外框中心，仍应跟随近眼下方的颊毛。
function blush(piece){
  const p=piece.p,out=new Map();
  for(const el of piece.inline().querySelectorAll('[data-detail^="blush"]')){
    const m=el.transform.baseVal.consolidate().matrix;
    const v=mul(p.m,[m.a,m.b,m.c,m.d,m.e,m.f]);
    const side=det(v)>0?-1:1;
    out.set(side,{el,basis:v.slice(0,4),c:norm(p,v[4],v[5])});
    el.remove();
  }
  return out;
}
function facePaint(parent,a,b){
  const left=blush(a),right=blush(b);
  const paint=[];
  for(const side of [-1,1]){
    const s=left.get(side),d=right.get(side);
    if(!s&&!d)continue;
    const {el}=s||d;
    set(el,'data-detail',side<0?'blushL':'blushR');
    parent.append(el);
    paint.push((t,r)=>{
      const u=s&&d?1:ease(s?1-t:t,.256,.864);
      X.visible(el,u>.005);
      if(u<=.005)return;
      const c=s&&d?xy(s.c,d.c,t):xy([side*.509,(s||d).c[1]],(s||d).c,u);
      const m=s&&d?s.basis.map((x,i)=>mix(x,d.basis[i],t)):(s||d).basis.slice();
      m[0]*=u;m[1]*=u;
      set(el,'transform',matrix([...m,r.x+c[0]*r.w,r.y+c[1]*r.h]));
    });
  }
  return (t,r)=>{for(const show of paint)show(t,r)};
}
// 从同一个轮廓内分出底色下的笔触与表面的毛丝。中间的色面只画一次。
function washes(piece,mark,parent){
  const range=document.createRange();
  range.setStart(piece.el,0);range.setEndBefore(mark);
  const under=svg('g',{},parent);
  under.append(range.extractContents());
  mark.remove();
  piece.el.removeAttribute('data-part');
  set(piece.el,'data-detail','fur');
  return (r,amount,opacity=amount)=>{
    const fit=X.fit(piece.p,r);
    piece.pose(fit,amount);
    set(under,'transform',matrix(mul(fit,piece.p.m)));
    set(under,'opacity',opacity);
  };
}
function coat(fills,a,b,start,end){
  const bed=svg('g');
  fills.prepend(bed);
  const early=washes(a,start,bed),late=washes(b,end,bed);
  return {bed,paint(t,r){
    const u=ease(t,.065,.935);
    early(r,1-u,1);
    late(r,u);
  }};
}
function boundary(a,b,t,r){
  if(window.XzEmbedded)return window.XzEmbedded.mark(a,b,t,r);
  let d='';
  for(let j=0;j<a.length;j++){
    const [x,y]=xy(a[j],b[j],t);
    d+=(j?'L':'M')+round(r.x+x*r.w)+' '+round(r.y+y*r.h);
  }
  return d+'Z';
}
// 趾缝以画面中的横向次序配对。转到全侧后，分线朝掌底收短，不会透出另一只脚的趾缝。
function toes({a,b,fills}){
  const read=piece=>{
    const marks=[];
    for(const el of piece.copy.querySelectorAll('path[fill^="#"]:not([transform])')){
      const color=el.getAttribute('fill'),alpha=+(el.getAttribute('opacity')??1);
      if(alpha<.38||!/^#[9abc][a-f0-9]{5}$/i.test(color))continue;
      const d=el.getAttribute('d').match(/M[^M]+/g);
      if(!d||d.length!==2)continue;
      const pair=d.map(path=>border(path,piece.p,null,false,true,10));
      if(pair.some(path=>path[0][1]<.04||path[10][1]<.23))continue;
      pair.sort((l,r)=>l[10][0]-r[10][0]);
      el.remove();
      marks.push({pair,color,alpha});
    }
    return marks.sort((l,r)=>l.pair[0][0][1]-r.pair[0][0][1])[0];
  };
  const s=read(a),d=read(b);
  if(!s&&!d)return;
  const line=svg('path',{'data-detail':'toes'},fills);
  return (t,r)=>{
    X.visible(line,r.plant===undefined);
    if(r.plant!==undefined)return;
    const u=s&&d?1:ease(s?1-t:t,.22,.87);
    const x=s||d,y=d||s;
    const close=path=>path.map(()=>path[10]);
    let ink='';
    for(let i=0;i<2;i++){
      const l=x.pair[i],z=y.pair[i];
      ink+=s&&d?boundary(l,z,t,r):boundary(close(l),l,u,r);
    }
    set(line,'d',ink);
    set(line,'fill',t<.5?x.color:y.color);
    set(line,'opacity',mix(x.alpha,y.alpha,t));
  };
}
function surface(skin,from,to){
  const {a,b,key,fills}=skin;
  // 举喇叭把前臂换成了专用握爪，掌面由 rollingPaw 绕腕翻转，保留它的原有图层。
  if(key!=='tail'&&(a.p.key!==b.p.key||!/^(head|arm[LR]|foot[LR])$/.test(key)))return;
  const pigment=piece=>piece.inline().querySelector('path[fill^="url("]:not([data-base])');
  const start=pigment(a),end=pigment(b);
  if(!start||!end)return;
  const head=key==='head';
  const paths=node=>node.getAttribute('d').match(/M[^M]+/g);
  const l=paths(start),r=paths(end),face=head&&l.length===1&&r.length===1;
  const curves=(v,piece,el,pose)=>{
    const {p}=piece;
    const frame={...p,m:mul(p.m,X.through(el,piece.el))};
    return v.map(d=>border(d,frame,pose.nose||p,face));
  };
  const A=curves(l,a,start,from),B=curves(r,b,end,to);
  // 半背只在右颊留下乳白色特征，远侧较小的一簇从后脑边缘露出来。
  if(A.length!==B.length){
    const small=(A.length<B.length?A:B);
    small.unshift(small[0].map(()=>[-.37,.28]));
  }
  set(skin.el,'data-part',key);
  const tint=head?facePaint(fills,a,b):null;
  const lines=/^(foot|arm)/.test(key)?toes(skin):null;
  const layer=coat(fills,a,b,start,end);
  const patch=svg('path',{'data-marking':key,fill:start.getAttribute('fill')},layer.bed);
  return (t,r)=>{
    layer.paint(t,r);
    let d='';
    for(let i=0;i<A.length;i++)d+=boundary(A[i],B[i],t,r);
    set(patch,'d',d);
    if(tint)tint(t,r);
    if(lines)lines(t,r);
  };
}
// 半侧的腹毛独立压在远臂上，全侧的腹毛画在躯干剪影内。两者共用胸口和腹尖，
// 把色面接在同一条轨道上，转到背向时让它沿外轮廓收走。
function turnBelly({body,chest}){
  const skin=body?.skin;
  if(!skin||!skin.a||chest?.skin||chest?.solo)return;
  const read=(part,free)=>{
    const original=part.copy.querySelector('[data-detail="belly"]');
    // 伏地稿的主色块和水彩分列在相邻图层，半侧稿则把主色块放在水彩裁切组内。
    const ink=original||free?.inline().cloneNode(true);
    if(!ink)return;
    const mark=original?ink.querySelector('path[fill^="url("]'):ink.querySelector('[data-base]');
    if(!mark)return;
    const p=free?.p||part.p;
    const points=border(mark.getAttribute('d'),{...part.p,m:p.m},null,false,true);
    const fill=mark.getAttribute('fill');
    mark.remove();
    ink.removeAttribute('clip-path');
    for(const clip of ink.querySelectorAll('[clip-path]'))clip.removeAttribute('clip-path');
    return {ink,points,fill,p,base:part.p};
  };
  const a=read(skin.a,chest?.a),b=read(skin.b,chest?.b);
  if(!a&&!b)return;
  const host=svg('g',{'data-detail':'belly'},chest?.el||skin.fills);
  if(chest){
    set(host,'data-part','chest');
    const key=X.newId();
    skin.innerRim=svg('path',{},svg('clipPath',{id:key},skin.el));
    set(host,'clip-path','url(#'+key+')');
  }
  const ref=a||b;
  const outer=ref.points.map(([,y])=>[.54,y]);
  const paint=svg('path',{'data-marking':'chest',fill:ref.fill},host);
  const id=X.newId(),cut=svg('path',{},svg('clipPath',{id},host));
  const coat=svg('g',{'clip-path':'url(#'+id+')'},host);
  for(const paper of [a,b])if(paper)coat.append(paper.ink);
  return ()=>{
    const r=body.pose,t=body.t;
    const on=!skin.el.hiddenState;
    X.visible(host,on);
    if(!on)return;
    if(chest)X.visible((chest.a||chest.b).el,false);
    const d=boundary(a?.points||outer,b?.points||outer,t,r);
    set(paint,'d',d);set(cut,'d',d);
    for(const paper of [a,b])if(paper){
      set(paper.ink,'transform',matrix(mul(X.fit(paper.base,r),paper.p.m)));
      set(paper.ink,'opacity',paper===a?1-t:t);
    }
  };
}
Object.assign(X,{markingSurface:surface,turnBelly,coat});
})();
