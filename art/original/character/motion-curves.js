//! 额纹、内耳、嘴线和铃孔共用的 SVG 取样。每条手稿只展开一次，镜像与姿态在其后应用。
(() => {
'use strict';
const X=window.XzMotion;
const {mix}=X;
const xy=(a,b,u)=>[mix(a[0],b[0],u),mix(a[1],b[1],u)];
function uniform(points,n){
  const lengths=[0];
  for(let i=1;i<points.length;i++){
    const a=points[i-1],b=points[i];
    lengths.push(lengths.at(-1)+Math.hypot(a[0]-b[0],a[1]-b[1]));
  }
  let k=0;
  return Array.from({length:n},(_,i)=>{
    const d=lengths.at(-1)*i/n;
    while(k<points.length-2&&lengths[k+1]<d)k++;
    return xy(points[k],points[k+1]||points[k],(d-lengths[k])/(lengths[k+1]-lengths[k]||1));
  });
}
const samples=window.XzEmbedded?.cache(20)||new Map();
function flatten(d){
  const points=[];
  const tokens=d.match(/[A-Za-z]|[-+]?(?:\d+\.?\d*|\.\d+)(?:e[-+]?\d+)?/gi);
  let i=0,op,x=0,y=0;
  const read=()=>Number(tokens[i++]);
  const bend=(a,b,c,f,g,h)=>Math.hypot(a-2*c+g,b-2*f+h);
  while(i<tokens.length){
    if(/[A-Za-z]/.test(tokens[i]))op=tokens[i++];
    const ax=x,ay=y;
    if(op==='M'||op==='L'){
      if(op==='M'&&points.length)return;
      x=read();y=read();op='L';
    }else if(op==='H')x=read();
    else if(op==='V')y=read();
    else if(op==='Z'){
      [x,y]=points[0];op=null;
    }else if(op==='Q'||op==='C'){
      // 用二阶导数上界决定每段的取样数，折点精确保留，弦与曲线偏差不超过 0.04。
      const bx=read(),by=read(),cx=read(),cy=read();
      const cubic=op==='C';
      x=cubic?read():cx;y=cubic?read():cy;
      const k=bend(ax,ay,bx,by,cx,cy);
      const m=cubic?6*Math.max(k,bend(bx,by,cx,cy,x,y)):2*k;
      const n=Math.ceil(Math.sqrt(m/(8*.04)));
      for(let j=1;j<n;j++){
        const t=j/n,s=1-t;
        if(cubic){
          const u=s*s*s,v=3*t*s*s,w=3*t*t*s,q=t*t*t;
          points.push([ax*u+bx*v+cx*w+x*q,ay*u+by*v+cy*w+y*q]);
        }else points.push([ax*s*s+bx*2*t*s+x*t*t,ay*s*s+by*2*t*s+y*t*t]);
      }
    }else return;
    points.push([x,y]);
  }
  return points;
}
function sampleCurve(d,n){
  const tag=n+'|'+d;
  if(!samples.has(tag)){
    const points=flatten(d);
    if(points)samples.set(tag,uniform(points,n));
    else if(window.XzEmbedded){
      samples.set(tag,uniform(JSON.parse(window.nativeCurve(d)),n));
    }else{
      // 多子路径、椭圆弧或相对指令沿用浏览器自身的几何解释。
      const node=X.svg('path',{d}),length=node.getTotalLength();
      samples.set(tag,Array.from({length:n},(_,i)=>{
        const p=node.getPointAtLength(length*i/n);
        return [p.x,p.y];
      }));
    }
  }
  return samples.get(tag);
}
Object.assign(X,{sampleCurve,uniform,xy});
})();
