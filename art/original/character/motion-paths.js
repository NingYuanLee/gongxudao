//! 动作的分段节奏、支撑脚与落爪顺序。输入是原画编号，不依赖程序帧率。
(() => {
'use strict';
const X=window.XzMotion;
const {box,arc,clamp,mix,ease,svg,model,Stack,Actor,visible,face}=X;
const down=n=>(n>=3&&n<=7)||(n>=18&&n<=24);
const profile=n=>[17,25,26,32].includes(n);
const angled=n=>[1,2,8,9,10,16,27,31].includes(n);
function phase(t,a,b,entry,exit) {
  // 复合路径只在首段加速、末段减速。段与段之间用非零切线穿过关键姿态。
  const q=clamp((t-(entry?a:0))/((exit?b:1)-(entry?a:0)));
  return q*q*(3-2*q)+(entry?0:q*(1-q)**2)-(exit?0:q*q*(1-q));
}
// 钻入主岛时仍按全身参考点算转向。省去不可见的躯干、四肢和配饰轨道。
function stackFor(a,b,headOnly){
  if(!headOnly)return new Stack(a,b);
  const portrait=p=>Object.fromEntries(Object.entries(p).filter(([key])=>face.test(key)));
  return new Stack(portrait(a),portrait(b));
}
function blend(from,to,atStart=true,atEnd=true,headOnly=false) {
  // 共用落爪与起身的几何，反向拖动时承重点完全重合。
  const flip=(down(from)&&!down(to))||(from===21&&down(to))||
    (profile(from)&&angled(to))||([26,32].includes(from)&&[17,25].includes(to));
  const [a,b,entry,exit]=flip?[to,from,atEnd,atStart]:[from,to,atStart,atEnd];
  const start=model(a), end=model(b);
  const land=!down(a)&&down(b), crawl=down(a)&&down(b);
  const step=profile(b)&&angled(a), march=profile(a)&&profile(b);
  const sameTorso=(a===1&&b===16)||(a===16&&b===1)||(a===9&&b===10)||(a===10&&b===9);
  const mood=typeof a==='string'||typeof b==='string';
  const dir=(end.nose.x+start.nose.x>=600)?1:-1;
  const near=dir>0?'L':'R';
  const leading=crawl&&end.armL.x+end.armR.x>start.armL.x+start.armR.x?'R':'L';
  const headDX=end.nose.x-start.nose.x, headDY=end.nose.y-start.nose.y;
  const jump=Math.hypot(headDX,headDY);
  const reverseMood=typeof a==='string'&&b===0;
  const stack=stackFor(start,end,headOnly);
  function render(progress,attention) {
    const t=flip?1-progress:progress;
    const q=(u,v)=>phase(t,u,v,entry,exit);
    const head=q(.052, land?.934:.855), torso=q(.15,.963);
    const fall=arc(t,.37,1);
    const stepUp=(step||march)?arc(t,.15,.57)+.55*arc(t,.56,.98):0;
    const dip=land?arc(t,.59,1)*3.8:stepUp*-5;
    const tail=q(.18,1), swing=Math.sin(2*Math.PI*t)*arc(t);
    function path(k,s,d){
      let u=torso, dx=0, dy=0, angle=0, tx, ty, width, height, plant, close, gaze;
      if (face.test(k)) {
        u=head;
        dy=dip;
        if(k.startsWith('ear')){
          u=q(.07,.92);
          angle=(k==='earL'?-1:1)*swing*(land?5:3.6);
          if (mood) angle+=(k==='earL'?-1:1)*arc(t)*3;
        }
        if(k==='tuft'){
          u=q(.078,.96);
          angle=-swing*6;
          dx=-.025*headDX*arc(t);
        }
        if(k.startsWith('eye')){
          if(attention){
            gaze=attention.gaze;
            close=attention.close;
          }
          const blink=mood||(attention?.live?.[12]!==0&&(jump>100||land)&&entry);
          if(blink){
            // 换眼型时先合眼，闭合后再抬睑；中间姿态不反复眨眼。
            close=Math.max(close||0,ease(u,.26,.483)*(1-ease(u,.519,.74)));
          } else if(!attention&&!sameTorso&&jump>6) {
            const lead=arc(t,0,.42)-.35*arc(t,.58,.96);
            gaze=[clamp(Math.abs(headDX)*.1)*Math.sign(headDX)*lead*4,
              clamp(Math.abs(headDY)*.1)*Math.sign(headDY)*lead*3];
          }
        }
        if(mood){
          if(k.startsWith('spot'))u=q(.018,.74);
          if(k==='mouth'||k==='nose')u=q(.115,.88);
          if(k==='accent')u=q(.26,.94);
          if(k.startsWith('tear'))u=reverseMood?q(0,.53):q(.51,1);
        }
      } else if(k==='tail'){
        u=tail;
        const cross=(s.x-300)*(d.x-300)<0;
        dy=cross?-18*arc(t):0;
        angle=swing*(cross?7:4);
        if(sameTorso||mood){u=torso;dy=angle=0}
      } else if(k==='footL'||k==='footR') {
        const outer=k.endsWith(near);
        if(step||march) {
          const lo=outer?.13:.55, hi=outer?.55:.985;
          const rise=arc(t,lo,hi);
          u=ease(t,lo,hi);
          dy=-(outer?18:12)*rise;
          dx=dir*(outer?1:-1)*(march?8:3)*rise;
          angle=dir*(outer?-9:6)*rise;
        } else if(land){
          // 屈膝时脚掌从脚尖向上弯，前爪落地以后再收起被挡住的后脚。
          const rear=profile(a)&&outer;
          u=q(.17,.96);
          tx=rear?ease(t,.22,.72):q(.15,.91);
          ty=rear?q(.13,.86):u;
          if(rear){dy-=12*arc(t,.22,.72);angle=7*dir*arc(t,.22,.72)}
          // 承重侧下段保留原来的一只爪，膝盖先弯。前爪接近地面后再收后爪。
          const hold=rear?u:outer&&b!==5?ease(t,.48,.94):ease(t,.76,.995);
          if(!rear)plant=hold;
          dy+=mix(s.b,d.b,hold)-mix(s.b,d.b,ty);
        } else if(crawl){
          u=q(.14,.945);
        } else if(!mood&&!sameTorso) {
          u=q(.17,.965);
          if(Math.abs(d.x-s.x)>12)dy-=5*arc(t,.16,.87);
        }
      } else if(k==='armL'||k==='armR') {
        const outer=k.endsWith(near);
        if(land){
          const lag=outer||b===5?0:.046;
          u=q(.22+lag,.92+lag);
          // 先贴胸，再前探；肩跟着躯干，腕部稍晚，最后减速压掌。
          tx=q(.155+lag,.906+lag);
          ty=q(.25+lag,.957+lag);
          dx+=(b===5?(k==='armL'?1:-1):outer?dir:-dir)*arc(t,.03,.59)*9;
          dy-=arc(t,.09,.57)*5;
          angle+=(b===5?(k==='armL'?-1:1):-dir)*7*arc(t,.1,.8);
          const settle=arc(t,.76+lag,1);
          height=mix(s.h,d.h,ty)-3*settle;
          width=mix(s.w,d.w,u)+3*settle;
          dy+=1.5*settle;
        } else if(crawl) {
          const first=k.endsWith(leading);
          const low=first?.1:.4, high=first?.61:.94;
          u=q(low,high);
          if(Math.abs(s.x-d.x)>10){
            dy=-(first?15:8)*arc(t,low,high);
            angle=dir*(first?-5:4)*arc(t,low,high);
          }
        } else if(step||march) {
          angle=(outer?1:-1)*dir*swing*8;
          dx=(outer?1:-1)*dir*swing*9;
          dy=-5*stepUp;
        }
      } else {
        if(k==='bell'||k==='scarf') {
          u=q(.112,.93);dy=dip;
          if(k==='bell'&&!mood&&!sameTorso) {
            const drag=(land?8:5)*swing;
            dx=-drag*dir;
            angle=dir*drag*1.33;
            dy+=3*arc(t,.2,.9);
          }
        }else if(k==='body'||k==='chest'||k==='bib'||k==='shoulder'){
          dy=land?3*fall:-4*stepUp;
          if(land) dx+=b===5?0:dir*5*arc(t,0,.68);
        }
      }
      // 保留关节的位移与支撑路线，关闭开关时只去掉额外摆动。
      const live=attention?.live;
      if(live){
        if((k==='earL'&&live[13]===0)||(k==='earR'&&live[14]===0)||(k==='tail'&&live[16]===0))angle=0;
        if(k==='tuft'&&live[15]===0){angle=0;dx=0;}
      }
      const r=box(s,d,u);
      if(tx!==undefined)r.x=mix(s.x,d.x,tx);
      if(ty!==undefined)r.y=mix(s.y,d.y,ty);
      r.x+=dx;r.y+=dy;
      if(width)r.w=width;
      if(height)r.h=height;
      r.angle=angle;r.t=u;r.gaze=gaze;r.close=close;r.plant=plant;
      if(k.startsWith('arm'))r.py=r.y-r.h*.34;
      if(k.startsWith('ear')||k==='tuft')r.py=r.y+r.h*.31;
      return r;
    }
    stack.render(path);
  }
  return {el:stack.el,render,stack};
}
function route(ids) {
  const el=svg('g',{'data-route':ids.join('-')});
  const clips=ids.slice(1).map((n,i)=>blend(ids[i],n,!i,i===ids.length-2));
  for(const c of clips){visible(c.el,false);el.append(c.el)}
  let current=null;
  function render(t) {
    const pos=clamp(t)*clips.length;
    const i=Math.min(Math.floor(pos),clips.length-1);
    const clip=clips[i];
    if(current!==clip){
      if(current)visible(current.el,false);
      visible(clip.el,true);current=clip;
    }
    clip.render(pos-i);
  }
  return {el,render};
}
// 偷看的原地动作：保留颈下所有部件；正面和中圈仰视只动眼珠。
function peek(id,headOnly=false){
  const p=model(id), base=model(0);
  const eyesOnly=[0,11,12,13,14,15].includes(id);
  if(eyesOnly){
    const actor=new Actor(id), eyes=[actor.parts.eyeL,actor.parts.eyeR].filter(Boolean);
    if(headOnly)for(const [key,part] of Object.entries(actor.parts))if(!face.test(key))part.el.remove();
    return {el:actor.el,render(t,live){
      const u=X.keys(t,.12,-1,.29,.2,.64,.2,.85,-.8);
      for(const eye of eyes){
        X.look(eye,(id===0?6:(id-13)*2.2)*u,id?7*u:-3*u);
        X.blinkEye(eye,live?.[12]===0?0:X.wink(t,.34,.57));
      }
    }};
  }
  const ref={};
  const size=clamp(p.head.h/base.head.h*.91)*.55+.48;
  const x=mix(p.head.x,p.body.x,.27);
  const y=p.head.b-(p.head.b-p.head.t)*.025;
  const transform=X.pivot(base.head.x,base.head.b,0,size,size,x-base.head.x,y-base.head.b);
  for(const [key,o] of Object.entries(p))if(!face.test(key))ref[key]=o;
  for(const [key,o] of Object.entries(base)){
    if(face.test(key))ref[key]=X.describe(key,[o.id,...X.mul(transform,o.m)]);
  }
  const stack=stackFor(p,ref,headOnly);
  return {el:stack.el,stack,render(t,live){
    const u=ease(t,.04,.405)*(1-ease(t,.639,.993));
    const nod=-2.8*arc(t,.23,.76);
    stack.render((key,a,b)=>{
      if(!face.test(key))return {...a,t:0};
      const r=box(a,b,u);
      r.y+=nod;
      r.t=u;
      if(key.startsWith('eye'))r.close=live?.[12]===0?0:X.wink(t,.404,.617);
      if(key.startsWith('ear')&&live?.[key==='earL'?13:14]!==0)r.angle=(key==='earL'?-1:1)*(arc(t,0,.34)-arc(t,.62,.98))*4;
      return r;
    });
  }};
}
Object.assign(X,{blend,route,peek});
})();
