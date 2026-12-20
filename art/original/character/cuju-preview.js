//! 桌面蹴鞠审稿台。轨迹放慢演示，收身与探头沿用桌宠的实时分层关节。
(() => {
'use strict';
const X=window.XzMotion,{svg,set,clamp,ease}=X;
const by=id=>document.getElementById('cuju'+id);
const field=by('Field'),play=by('Play'),progress=by('Scrub'),note=by('Summary');
let view,goal=true,corner=false,t=0,animation=0,loading=false;
let variant='';
const range=(v,a,b)=>clamp((v-a)/(b-a));
function press(t){
  if(t<0)return 0;
  const keys=[[0,.36],[.045,1],[.118,-.415],[.182,.175],[.239,-.063],[.295,0]];
  for(let i=1;i<keys.length;i++){
    const [a,x]=keys[i-1],[b,y]=keys[i];
    if(t<=b)return .295*(x+(y-x)*ease(t,a,b));
  }
  return 0;
}
// 正中木窗或角门的满分样例。只有弧光和飞散方向随洞口转。
function celebrate(stage){
  const src=new DOMParser().parseFromString(X.cujuScore(),'image/svg+xml');
  const root=svg('g',{'data-layer':'进球反馈'},stage);
  const part=id=>document.importNode(src.getElementById(id),true);
  const burst=part('cuju-burst'),tag=part('cuju-result');
  root.append(burst,tag);
  const sparks=Array.from(burst.children,node=>{
    const m=node.transform.baseVal.consolidate()?.matrix;
    return {node,m,spin:Number(node.dataset.spin),delay:Number(node.dataset.delay)};
  });
  const size=1.38;
  const left=820-12-Number(tag.dataset.width)*size;
  return (v,success)=>{
    const t=range(v,.565,1)*2.05;
    const active=success&&v>=.565&&v<1;
    set(root,'opacity',active?1-ease(t,1.63,2.05):0);
    if(!active)return;
    tag.querySelector('#cuju-hits').textContent='碰撞 '+(variant==='assist'?1:0)+' 次';
    const center=corner?328:229,angle=corner?-45:-90;
    const top=center-(corner?118:112)-Number(tag.dataset.height)*size;
    set(burst,'transform','translate(748 '+center+') scale(2)');
    const a=clamp(t/.32);
    const drift=16*(1-a)**3-2.1*Math.sin(Math.PI*a)-9*ease(t,1.63,2.05);
    set(tag,'transform','translate('+left+' '+(top+drift*2)+') scale('+size+')');
    set(tag,'opacity',ease(t,0,.13));
    set(burst,'opacity',t<.8?1:0);
    if(t>=.8)return;
    for(const {node,m,spin,delay} of sparks){
      if(!m){
        const u=clamp(t/.39);
        const s=.52+.55*(1-(1-u)**3);
        set(node,'opacity',1-ease(u,.2,1));
        set(node,'transform','rotate('+(angle+12*(u-.5))+') scale('+s+')');
        continue;
      }
      const u=clamp((t-delay)/.64);
      set(node,'opacity',u>0?1-ease(u,.47,1):0);
      if(!u||u===1)continue;
      const travel=1-.69*(1-u)**3;
      const r=angle*Math.PI/180,c=Math.cos(r),s=Math.sin(r);
      const dx=(m.e*c-m.f*s)*travel,dy=(m.e*s+m.f*c)*travel+14*u*u;
      const size=ease(u,0,.18)*(1-.65*ease(u,.55,1));
      set(node,'transform','translate('+dx+' '+dy+') rotate('+(spin*(u-.35))+') scale('+size+')');
    }
  };
}
// 开挂示例：先在背向半区直滚，碰左墙后用新球心和反射方向转弯。
// 弯道的弦平分总转角，直线与出弯方向相切。回拖进度条时也按走过的距离采样。
function assistExample(){
  const n=128,ramp=.165,start=23*Math.PI/180;
  const x0=307,y0=157,x1=43.92,first=(x0-x1)/Math.cos(start),y1=y0+first*Math.sin(start);
  const dx=748-x1,dy=229-y1;
  const beta=start-Math.atan2(dy,dx),extra=.309,turn=beta+extra;
  const points=[[0,0]];
  for(let j=0;j<n;j++){
    const t=(j+.5)/n,q=Math.min(t,1-t);
    const a=(q<ramp?q*q/(2*ramp):q-ramp/2)/(1-ramp);
    const h=start-turn*(t>.5?1-a:a),[x,y]=points[j];
    points.push([x+Math.cos(h),y+Math.sin(h)]);
  }
  const unit=Math.hypot(dx,dy)*Math.sin(extra)/Math.sin(.5*turn)/Math.hypot(...points[n]);
  const bend=unit*n,step=points.map(([x,y])=>[x1+unit*x,y1+unit*y]);
  const length=first+bend+Math.hypot(748-step[n][0],229-step[n][1]);
  step.push([748,229]);
  // 归一化时间下用同一阻尼推进两段，反射后保留触墙速度的 81%。接触时短暂停在墙上。
  const drag=.000197;
  const span=(v,d)=>2*d/(v+Math.sqrt(v*v-2*drag*d));
  const time=span(1,first),bounce=time+42,speed=.81*(1-drag*time);
  const total=bounce+span(speed,length-first);
  const hit=.155+.410*time/total;
  return {length,first,hit,y1,
    fly(t){
      const a=Math.min(time,t*total),b=Math.max(0,t*total-bounce);
      return clamp((a-.5*drag*a*a+speed*b-.5*drag*b*b)/length);
    },
    born(d){return .155+.410*(d<=first?span(1,d):bounce+span(speed,d-first))/total},
    at(t){
      const d=clamp(t)*length;
      if(d<=first)return [x0-d*Math.cos(start),y0+d*Math.sin(start),157];
      const k=d-first,i=k>=bend?n:Math.min(n-1,Math.floor(k/unit));
      const fraction=i===n?(k-bend)/(length-first-bend):k/unit-i;
      const [x,y]=step[i],u=step[i+1][0]-x,w=step[i+1][1]-y;
      return [x+u*fraction,y+w*fraction,Math.atan2(w,u)*180/Math.PI];
  }};
}
const assisted=assistExample();
function scene(){
  const stage=X.stage('从桌面滚入洞口，回到主岛','0 0 820 400');
  const group=(label,parent=stage)=>svg('g',{'data-layer':label},parent);
  const dock=svg('g',{transform:'translate(-183 0)'},stage);
  const island=group('主岛示意',dock);
  svg('rect',{x:238,y:22,width:422,height:51,rx:25.5,fill:'#172e31'},island);
  const text=(x,y,size,value,weight=500,fill='#f6f6f1')=>{
    svg('text',{x,y,'font-family':'Microsoft YaHei UI, sans-serif','font-size':size,'font-weight':weight,fill,'text-anchor':'middle'},island).textContent=value;
  };
  text(364,55,19,'共序岛',600,'#a0dfc3');
  text(478,58,31,'08:36',600);
  const dots=group('主岛状态',island);
  for(const [i,fill] of ['#ffd37c','#8bc9ee','#ec9185'].entries())
    svg('circle',{cx:577+22*i,cy:48,r:6,fill},dots);
  const wood=target=>{
    for(const key of ['frame','sprig','sill'])new X.Piece(target,X.prop('window-'+key,[.1,0,0,.1,0,0]));
  };
  const frame=group('主岛小窗',dock);
  set(frame,'transform','translate(239.6 12.5) scale(1.59)');
  const home=group('小窗木框',frame);
  const curtain=X.woodenHome(home);
  const peek=X.cujuRise();
  const guest=group('探头与前爪',frame);
  guest.append(peek.el);
  const vane=group('挑战 · 风向标');
  const dial=new DOMParser().parseFromString(X.cujuArt('Wind'),'image/svg+xml');
  // 页面中另有跟随圆盘的 #dial 样式，风标底图使用独立的实例名。
  dial.getElementById('dial').id='cuju-wind-dial';
  for(const layer of dial.documentElement.children)vane.append(document.importNode(layer,true));
  set(vane.querySelector('#vane'),'transform','rotate(-90 48 48)');
  set(vane,'transform','translate(362 152)');
  const lawn=group('逐簇淡出的草叶');
  const sprig=new DOMParser().parseFromString(X.cujuArt('Turf'),'image/svg+xml');
  const prints=Array.from({length:10},(_,i)=>{
    const g=svg('g',{'data-layer':'草簇 '+(i+1)},lawn);
    for(const item of sprig.querySelectorAll('path'))g.append(document.importNode(item,true));
    return g;
  });
  const gate=group('屏幕边缘洞口');
  const arch=group('木拱门',gate);
  wood(arch);
  const fan=group('扇形角门',gate);
  // 左下母稿逆时针旋转，右下的两个直角边贴画布边界。
  set(fan,'transform','translate(820 400) rotate(-90) scale(1.625) translate(0 -96)');
  const sector=new DOMParser().parseFromString(X.cujuArt('Corner'),'image/svg+xml').documentElement;
  for(const part of sector.children)if(['defs','g'].includes(part.localName))fan.append(document.importNode(part,true));
  const impact=group('触墙',stage);
  set(impact,'transform','translate(820 180) rotate(-90) scale(2)');
  const dust=new DOMParser().parseFromString(X.cujuArt('Impact'),'image/svg+xml');
  const mark=document.importNode(dust.getElementById('cuju-print'),true);
  const flash=document.importNode(dust.getElementById('cuju-flare'),true);
  impact.append(mark,flash);
  const index=group('本球碰撞序号');
  svg('text',{x:773,y:84,fill:'#ffe173',stroke:'#174232','stroke-width':6,'paint-order':'stroke','font-size':48,'font-weight':800,'text-anchor':'middle','font-family':'Microsoft YaHei UI, sans-serif'},index).textContent='1';
  const wake=group('高速残影');
  const ghosts=[.105,.19,.30,.47].map((alpha,j)=>{
    const g=group('残影 '+(4-j),wake),copy=X.cuju();
    g.append(copy.el);
    return {g,copy,alpha,i:4-j};
  });
  const cheer=celebrate(stage);
  const actor=group('序仔 · 蜷身滚动'),ball=X.cuju();
  actor.append(ball.el);
  const place=(g,x,y,s)=>set(g,'transform','translate('+x+' '+y+') scale('+(.24*s)+') translate(-300 -300)');
  function show(v,success){
    const roll=range(v,.155,success?.565:.463);
    const drag=ease(v,.01,.155);
    const fold=ease(v,.155,.232);
    const help=variant==='assist';
    const fly=help?assisted.fly(roll):roll*(1.25-.25*roll);
    const sink=success?ease(v,.58,.697):0;
    const back=success?0:range(v,.49,.80);
    const unfold=success?0:ease(v,.817,.945);
    const rise=success?range(v,.716,.965):0;
    const reflect=1-(1-back)**2;
    const dx=success?(corner?562:595):626;
    const dy=success?(corner?83:17):-32;
    const from=[153,212],to=[153+dx,212+dy];
    set(vane,'opacity',variant==='wind'?.96*(1-ease(v,.54,.57)):0);
    // 审稿台演示弯道，残影、草簇与角色共用同一条轨迹。
    const curve=p=>{
      if(variant==='assist')return assisted.at(p);
      const bow=p*(1-p),lift=variant==='wind'?316:0;
      return [from[0]+dx*p,from[1]+dy*p+lift*bow,
        Math.atan2(dy+lift*(1-2*p),dx)*180/Math.PI];
    };
    const path1=variant==='assist'?assisted.length:Math.hypot(dx,dy),path2=Math.hypot(328,17);
    const distance=path1*fly+path2*reflect;
    const path=d=>d<=path1?
      curve(d/path1):
      [to[0]-328*(d-path1)/path2,to[1]-17*(d-path1)/path2,-177.03];
    const hit=help?assisted.hit:.463;
    const clock=(v-hit)*(help?4.6:1.66);
    const squash=help?press(clock):success?0:press(clock);
    const pull=corner?ease(v,.565,.645):0;
    const [px,py]=curve(fly);
    const offset=help?-43.92*squash*(1-ease(clock,.056,.115)):41*squash*(1-ease(v,.49,.52));
    const x=px-46*(1-drag)-328*reflect+offset+33*pull;
    const y=py+12*(1-drag)-17*reflect+33*pull;
    const turnAt=d=>(help?Math.abs(d-assisted.first)-assisted.first:d<=path1?d:2*path1-d)*180/Math.PI/43.9;
    let turn=turnAt(distance)*fold;
    if(success)turn+=ease(v,.565,.708)*118;
    else turn-=((turn+180)%360-180)*ease(v,.80,.91);
    place(actor,x,y,1);
    set(actor,'opacity',sink===1?0:1);
    ball.render(fold*(1-unfold),[turn,1-.995*sink,squash,0]);
    set(arch,'transform','translate(820 '+(success?229:303)+') rotate(-90) scale(4.58) translate(-22 -37.65)');
    set(arch,'opacity',corner?0:1);
    set(fan,'opacity',corner?1:0);
    set(gate,'opacity',(.38+.62*ease(v,.015,.115))*(1-(success?ease(v,.656,.716):ease(v,.79,.815))));
    const visible=v>=.225 && v<(success?.565:.80);
    set(lawn,'opacity',visible?1:0);
    // 由路程反解滚过每个位置的时刻，反向拖动和正向播放使用同一段淡出。
    let pos=108;
    for(const [i,g] of prints.entries()){
      const j=i%7,k=pos;
      pos+=2*[48,56,44,51,45,54,48][j];
      if(!visible||k>=distance){set(g,'opacity',0);continue;}
      const born=help?assisted.born(k):k<=path1?
        .155+(success?.41:.308)*(2.5-2*Math.sqrt(1.5625-k/path1)):
        .49+.31*(1-Math.sqrt(Math.max(0,1-(k-path1)/path2)));
      const age=(v-born)*(help?3.2:success?2.75:2.35);
      const alpha=(210/255)*(1-ease(age,0,.53));
      set(g,'opacity',alpha);
      if(alpha<=0)continue;
      const [x,y,a]=path(k);
      const tilt=14*Math.sin(a*Math.PI/180)*Math.sign(Math.cos(a*Math.PI/180))+[-5,4,-7,7,0,3,-5][j];
      const sx=2*[1,-.82,.93,-1.06,.78,1.02,-.94][j],sy=2*[1,.91,1.16,.95,.78,1.1,.87][j];
      set(g,'transform','translate('+x+' '+(y+2*[4,8,3,6,1,7,5][j])+') rotate('+tilt+') scale('+sx+' '+sy+')');
    }
    const force=ease(v,.225,.292)*(success?1-ease(v,.474,.565):
      1-ease(v,.413,.463)+ease(v,.492,.535)*(1-ease(v,.54,.705)));
    set(wake,'opacity',force>0?force:0);
    if(force>0)for(const {g,copy,alpha,i} of ghosts){
      const d=distance-i*34*(.55+.45*force);
      set(g,'opacity',d<53||distance>path1&&d<path1||help&&distance>=assisted.first&&d<assisted.first?0:alpha);
      const [x,y]=path(d);
      place(g,x,y,1-.035*i);
      copy.render(1,[turnAt(d),1,0,0]);
    }
    const collision=help?v>=hit&&v<.565:!success&&v>=hit&&v<.8;
    set(impact,'opacity',collision?1:0);
    set(impact,'transform',help?'translate(0 '+assisted.y1+') rotate(90) scale(2)':'translate(820 180) rotate(-90) scale(2)');
    const u=clamp(clock/.225);
    set(flash,'transform','scale('+(.57+.46*(1-(1-u)**3))+')');
    set(flash,'opacity',1-ease(u,.26,1));
    set(index,'opacity',help?(collision?1-ease(clock,.63,.85):0):!success&&v>=hit?1-ease(v,.673,.777):0);
    set(index,'transform',help?'translate(-730 '+(assisted.y1-169-23*ease(clock,0,.85))+')':
      'translate(0 '+(-28*ease(v,.463,.7))+')');
    cheer(v,success);
    curtain(ease(rise,0,.33)*(1-.10*ease(rise,.7,1)),v*4);
    set(guest,'opacity',rise>0?1:0);
    peek.render(rise);
    if(help&&clock>=0&&clock<.17)return '碰壁反弹';
    return v<.155?'拖动瞄准':v<.232?'收耳抱爪':success?
       (v<.565?'蜷身滚动':v<.716?'进球入洞':v<.965?'主岛探头':'回到小窗'):
       (v<.463?'蜷身滚动':v<.515?'碰壁反弹':v<.8?'减速滚动':v<.945?'舒展四肢':'恢复跟随');
  }
  return {stage,show};
}
function draw(v){
  t=clamp(v);
  progress.value=String(Math.round(t*1000));
  const label=view.show(t,goal);
  note.textContent=label+' · '+Math.round(t*100)+'%';
  field.dataset.phase=label;
}
function pause(){
  cancelAnimationFrame(animation);
  animation=0;
  play.textContent=t>=1?'重播':'播放';
}
function start(){
  if(!view)return;
  if(t>=1)draw(0);
  pause();
  play.textContent='暂停';
  const duration=goal?4600:3040,origin=performance.now()-t*duration;
  function update(now){
    draw((now-origin)/duration);
    if(t>=1)pause();
    else animation=requestAnimationFrame(update);
  }
  animation=requestAnimationFrame(update);
}
function restart(hit,fan=false,special=''){
  variant=special;
  set(by('Wind'),'aria-pressed',String(special==='wind'));
  set(by('Assist'),'aria-pressed',String(special==='assist'));
  corner=fan;
  goal=hit;
  set(by('Goal'),'aria-pressed',String(hit&&!corner&&!variant));
  set(by('Corner'),'aria-pressed',String(corner));
  set(by('Miss'),'aria-pressed',String(!hit));
  if(view){draw(0);start()}
}
async function activate(){
  if(location.hash!=='#cuju'){
    pause();
    view=null;
    field.replaceChildren();
    return;
  }
  if(loading||view)return;
  loading=true;
  try{
    await X.ready();
    if(location.hash!=='#cuju')return;
    view=scene();
    field.replaceChildren(view.stage);
    for(const key of ['Play','Again','Scrub','Save'])by(key).disabled=false;
    draw(.33);
    if(!matchMedia('(prefers-reduced-motion: reduce)').matches)restart(goal,corner,variant);
  }catch(err){
    note.textContent='装配失败 · '+err.message;
    console.error(err);
  }finally{loading=false}
}
function save(){
  pause();
  const output=X.withOriginalArt(()=>{
    const shot=scene();
    shot.show(t,goal);
    const svgRoot=shot.stage;
    for(const node of [...svgRoot.querySelectorAll('[opacity="0"]')])node.remove();
    const defs=svg('defs');
    const known=new Set([...svgRoot.querySelectorAll('[id]')].map(e=>e.id));
    X.copyDefinitions(defs,svgRoot.outerHTML,known);
    svgRoot.prepend(defs);
    for(const g of svgRoot.querySelectorAll('[data-layer],[data-part]')){
      const name=g.dataset.layer||g.dataset.part;
      g.setAttributeNS('http://www.inkscape.org/namespaces/inkscape','inkscape:groupmode','layer');
      g.setAttributeNS('http://www.inkscape.org/namespaces/inkscape','inkscape:label',name);
    }
    set(svgRoot,'width',820);set(svgRoot,'height',400);
    return new XMLSerializer().serializeToString(svgRoot);
  });
  const url=URL.createObjectURL(new Blob([output],{type:'image/svg+xml;charset=utf-8'}));
  const a=document.createElement('a');
  a.href=url;a.download='xuzai-cuju-'+(variant||(corner?'corner':goal?'goal':'miss'))+'-'+progress.value+'.svg';a.click();
  setTimeout(()=>URL.revokeObjectURL(url),2000);
}
by('Save').onclick=save;
by('Goal').onclick=()=>restart(true);
by('Corner').onclick=()=>restart(true,true);
by('Miss').onclick=()=>restart(false);
by('Wind').onclick=()=>restart(true,false,'wind');
by('Assist').onclick=()=>restart(true,false,'assist');
by('Again').onclick=()=>restart(goal,corner,variant);
play.onclick=()=>animation?pause():start();
progress.oninput=()=>{pause();draw(Number(progress.value)/1000)};
addEventListener('hashchange',activate);
document.addEventListener('visibilitychange',()=>{if(document.hidden)pause()});
activate();
})();
