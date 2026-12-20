//! 侧坐办公、转身扫地与搬箱。道具的接触点用角色平移后的舞台坐标，所有位置可逆向求值。
(() => {
'use strict';
const X=window.XzMotion;
const {svg,set,point,clamp,mix,ease,arc,pivot,move,mul,visible}=X;
const {group,pose,item,place,wave,hold,bounce,TaskActor,steps,reach,shoulderAt}=X.sceneArt;
const jobs={};
const deg=Math.PI/180;
const between=(t,a,b)=>clamp((t-a)/(b-a));
const shadow=(parent,cx,rx)=>svg('ellipse',{cx,cy:563,rx,ry:6,fill:'#224542'},parent);
const office=[449,438,0,.833,1.24];
const deskPos=(actor,shared)=>{
  const table=shared?null:item(actor.desk,'table');
  if(shared)shared.work=office;
  return (p,alpha)=>{
    if(table)table(office[0]-p.travel,office[1],0,office[3],office[4],alpha);
    else shared.at(actor.desk,p.travel);
  };
};
// 道具还握在爪中时按握点反算肘腕。松手时记录肩部局部姿态，后续只随肩转动，
// 避免身体经过旧握点时前臂缩短到零，或在正负 180 度之间突然翻腕。
const letGo=.222;
const offset=(p,i)=>i?369-shoulderAt(p,i):shoulderAt(p,i)-223;
function release(p,i,x,y,bx,by){
  if(!p.departure)return reach(p,i,x,y,bx,by);
  const key=i?'R':'L',from=[...p.departure[key]];
  from[0]-=offset(p.departure,i);
  const u=ease(p.exit,letGo+i*.022,.91),v=ease(p.exit,.258+i*.023,.948);
  const hand=X.morphArm(from,X.moodPose(0)[key],u,v,8);
  hand[0]+=offset(p,i);
  p[key]=hand;
}
function settle(p){
  if(!p.exit)return;
  const q=p.exit,bow=arc(q,.145,.541),a=ease(q,.22,.95);
  p.seatDip=p.dip;
  for(const k of ['dip','dx','lean','curl','tilt','hx','nod','gazeX','gazeY','tail','shoulder'])p[k]*=1-a;
  if(p.chair)p.dip=p.seatDip*(1-ease(q,.247,.664));
  if(p.reclined)p.lean*=1-ease(q,.25,.692);
  p.curl+=9*bow;p.nod+=5*bow;
  // 保留浴桶里闭眼、潜水时合眼的原始进度，避免一进入转场就睁圆双眼。
  p.blink=Math.max(p.blink,X.wink(q,.34,.53));
  const span=p.chair?0:.23;
  p.chair*=1-ease(q,.21,.75);
  const u=between(q,span,.974),look=p.headYaw-p.yaw,swing=p.tailYaw-p.yaw;
  steps(p,u,[p.travel,p.yaw],[0,0],Math.abs(p.yaw)>2?4:3,p.yaw<0?0:1);
  if(!span)for(const foot of p.feet)foot.lift*=ease(q,.578,.754);
  p.headYaw+=look*(1-ease(u,0,.783));
  p.tailYaw+=swing*(1-ease(u,.068,.897));
}
jobs.work=(actor,far,spark,shared)=>{
  const table=deskPos(actor,shared);
  const stool=item(actor.seat,'stool'),lower=X.sceneArt.seatedLeg(actor,1),upper=X.sceneArt.seatedLeg(actor,0);
  const seatX=-52;
  const stoolShade=shadow(far,270+seatX,84),deskShade=shadow(far,449,128);
  const laptop=group(actor.desk,'computer'),light=item(spark,'idea');
  const deck=item(laptop,'keyboard'),lid=item(laptop,'laptop');
  // 同一条转轴的两端为 (-45,-7) 与 (45,7)，屏盖、底座和爪尖共用这个坐标系。
  deck(0,0);lid(0,0);
  return (p,t,b)=>{
    const think=b?hold(t,.105,.366,.623,.871):0,aha=b?arc(t,.421,.818):0;
    const idea=b?hold(t,.297,.463,.69,.904):0;
    const focus=b?0:hold(t,.065,.299,.57,.857);
    const tap=b?0:wave(t,6)*(1-hold(t,.428,.503,.535,.621));
    const breathe=bounce(t,2),q=p.exit,alpha=1-ease(q,.056,.32);
    p.yaw=p.tailYaw=2;p.headYaw=2-think;p.travel=seatX;p.chair=1;
    p.dip=-59;p.curl=24+7*focus-8*think+2*breathe;p.shoulder=-1.5*tap;
    p.lean=4+3*focus-7*think;p.tilt=2+1.5*wave(t,2)-11*think+8*arc(t,.693,.895);
    p.nod=5+3*focus-7*think;p.gazeX=6-7*think;p.gazeY=7-13*think-2*wave(t,3);
    p.tail=4+6*wave(t)+9*aha;p.bell+=3*tap-9*think;
    p.order=['front','back'];
    settle(p);
    const k=p.chair,rise=1-k,x=seatX-p.travel;
    stool(275+x,471+11*rise,0,1.04,1.001,ease(k,.02,.71));
    set(stoolShade,'opacity',.14*k);
    set(deskShade,'opacity',.11*alpha);
    const foot=2*wave(t,2)+5*aha;
    lower(p,367,440,9+foot,.85);
    upper(p,331,447,-3-aha*4+foot*.53,.977,.986);
    table(p,alpha);
    const hingeX=466-p.travel,hingeY=410;
    pose(laptop,move(hingeX,hingeY));set(laptop,'opacity',alpha);
    const x1=-112+6*wave(t,2)-47*think,y1=-20+7*tap-110*think;
    release(p,0,hingeX+x1,hingeY+y1,-16-32*think,25+19*think);
    release(p,1,hingeX-75-16*think,hingeY-25-7*tap+5*think,-12,17);
    light(428,137-17*aha,-13+19*aha,.85+.27*aha,.85+.27*aha,idea);
  };
};

function runSteps(p,t,stops){
  const k=stops.slice(1).findIndex(s=>t<=s[0]);
  const a=stops[k],b=stops[k+1],u=between(t,a[0],b[0]);
  return steps(p,u,a.slice(1,3),b.slice(1,3),b[3],b[4]||0);
}
jobs.sweep=(actor,far)=>{
  const tray=item(far,'tray'),paper=item(far,'paper');
  const handle=item(actor.load,'broom'),brush=item(actor.load,'brushHead');
  const mark=shadow(far,0,59);
  return(p,t,b)=>{
    const stops=b?[[0,-33,-1],[.13,-49,-1.45,2],[.462,36,2,4],[.715,36,2,2],[1,-33,-1,4,1]]:
      [[0,-33,-1],[.16,-60,-2,2],[.505,31,2,5],[.665,35,1.56,2],[1,-33,-1,4,1]];
    const stride=runSteps(p,t,stops);
    const toss=b?hold(t,.3,.565,.721,.898):0;
    const work=b?arc(t,.4,.691):arc(t,.17,.575)+arc(t,.643,.951);
    const direct=Math.sin(p.yaw*Math.PI/4);
    p.lean=direct*(6+4*work+2*toss);p.curl=11+6*work;p.tilt+=3*direct;
    p.nod=8+6*work;p.gazeX=direct*6;p.gazeY=8;
    p.tail-=8*wave(t,2);p.bell+=-8*direct-4*stride;
    settle(p);
    const swing=b?15*wave(t,2):34*wave(t,3);
    const x=296+136*direct+22*toss+swing;
    const angle=-26*direct-5*toss-6*wave(t,3);
    const opacity=1-ease(p.exit,.079,.348);
    const y=506;
    const pole=place(x,y,angle);
    handle(x,y,angle,1,.815,opacity);
    // 扫帚不绕角色中心转。刷毛倾斜时根部随柄，最下方仍压住地板。
    const drag=angle*.145;
    brush(x,y,drag,1.02,58/(59*Math.cos(drag*deg)),opacity);
    set(mark,'cx',p.travel+x);set(mark,'opacity',opacity*.18);
    release(p,0,...point(pole,0,-82),-21,17);
    release(p,1,...point(pole,0,-146),23,30+9*direct);
    tray(541,537,0,.92,.9,opacity);
    const edge=p.travel+x+43;
    const pushed=clamp((edge-409)/115);
    const inTray=b?hold(t,.39,.54,.786,.87):0;
    const heap=Math.max(pushed,inTray),renew=b?hold(t,.778,.86,.888,.979):0;
    paper(409+115*heap,539-7*arc(heap),-146*heap,.708,.708,opacity*(1-renew));
  };
};
// 正面、侧板、箱顶共用四条竖棱。贴纸和向上箭头随正面缩短，侧板的提手随转身露出。
function carton(parent){
  const box=new X.Piece(parent,X.prop('scene-box'));
  const source=box.inline(),tag=source.querySelector('[data-detail="carton-print"]');
  const paper=source.firstElementChild.getAttribute('fill');
  const lid=source.querySelector('[data-detail="carton-lid"]').getAttribute('fill');
  source.replaceChildren();
  const broad=group(source,'broad'),end=new X.Piece(source,X.prop('scene-cartonSide'));
  svg('rect',{x:-100,y:-67,width:200,height:134,fill:paper},broad);
  svg('path',{d:'M-61 -67H-30V-26L-39 -31L-47 -24L-53 -30L-61 -24Z',fill:'#ffeab3'},broad);
  const marks=svg('g',{transform:'matrix(1.016 -.053 0 .934 21 -7)'},broad);
  marks.append(tag);
  const cap=svg('path',{fill:lid},source),tape=svg('path',{fill:'#f4c982'},source);
  const crease=svg('path',{fill:'none',stroke:'#93542e','stroke-width':2.3},source);
  const outline=svg('path',{fill:'none',stroke:'#193638','stroke-width':4.6},source);
  return (yaw,x,y,roll,alpha)=>{
    const theta=Math.min(2,Math.abs(yaw))*Math.PI/4,dir=yaw<0?-1:1;
    const c=Math.cos(theta),s=Math.sin(theta),f=100*c,d=58*s;
    const front=100*s*.135,side=58*c*.135,h=67;
    box.pose(place(x,y,roll),alpha);
    pose(broad,[c,-dir*.135*s,0,1,dir*d,side]);
    end.pose([s,dir*.135*c,0,1,-dir*f,front]);
    visible(broad,c>.0001);visible(end.el,s>.0001);
    const corner=(i,j,z=-1)=>[dir*(i*f+j*d),-i*front+j*side+z*h];
    const a=corner(-1,-1),b=corner(-1,1),r=corner(1,1),z=corner(1,-1);
    set(cap,'d','M'+a+'L'+b+' '+r+' '+z+'Z');
    const u=-dir*.79,v=-dir*.48;
    set(tape,'d','M'+corner(u,-1)+'L'+corner(v,-1)+' '+corner(v,1)+' '+corner(u,1)+'Z');
    set(crease,'d','M'+corner(-1,0)+'L'+corner(1,0));
    const at=corner(-1,-1,1),bt=corner(-1,1,1),rt=corner(1,1,1);
    set(outline,'d','M'+a+'L'+z+' '+r+' '+rt+' '+bt+' '+at+'Z M'+a+'L'+b+' '+r+'M'+b+'L'+bt);
    return {f,d,front,side};
  };
}
jobs.carry=(actor,far)=>{
  const pack=carton(actor.load),under=shadow(far,0,105);
  return(p,t,b)=>{
    const stops=b?[[0,-49,1],[.31,24,2,3],[.688,24,2,2],[1,-49,1,3,1]]:
      [[0,-49,1],[.148,6,2,2],[.307,83,2,3],[.568,83,-2,4],[.792,-49,-2,4],[1,-49,1,4,1]];
    const stride=runSteps(p,t,stops);
    const down=b?hold(t,.179,.413,.605,.789):0,loose=b?arc(t,.414,.604):0;
    const angle=p.yaw*Math.PI/4,dir=Math.sin(angle);
    const weight=b?arc(t,.105,.33)+arc(t,.661,.904):bounce(t,2);
    p.lean=dir*(-2+11*down)+1.6*stride;
    p.shoulder=3+8*down;p.dip+=6+down*12;p.curl=12+5*weight+33*down;
    p.nod=7+7*down;p.gazeY=5+3*down;p.gazeX=dir*(6-4*down);
    p.tilt+=dir*(2+5*down);p.tail+=6*dir-13*dir*down;p.bell-=4*stride;
    p.blink=Math.max(p.blink,.9*arc(t,.65,.798));
    p.order=p.yaw>0?['front','under']:['under','front'];
    settle(p);
    const alpha=1-ease(p.exit,.077,.342);
    const x=296+dir*(131+21*down);
    const y=mix(420-5*Math.abs(stride)+3*weight,481.2,down)+13*ease(p.exit,.025,.341);
    const roll=-1.8*stride;
    const {f,d,front,side}=pack(p.yaw,x,y,roll,alpha);
    set(under,'cx',p.travel+x);set(under,'rx',f+d);
    set(under,'opacity',(.053+.19*down)*alpha);
    for(const [i,sign] of [-1,1].entries()){
      const near=ease(-sign*dir,-.18,.18),turn=Math.abs(dir);
      const grip=mix(f+d+21-77*turn,f+d*.68+21*(1-turn)**3,near);
      const vx=sign*(grip+loose*17),vy=mix(10-front,16+front,near)+side-32*loose;
      const pt=point(place(x,y,roll),vx,vy);
      release(p,i,...pt,sign*(23+15*(1-turn)),12+10*turn);
    }
  };
};
function sceneTask(spec,clip,exiting=false,shared){
  const el=svg('g',{'data-scene':spec.key,'data-turn':spec.key});
  const far=group(el,'far'),actor=new TaskActor(el),spark=group(el,'spark');
  const perform=jobs[spec.key](actor,far,spark,shared);
  const second=clip===spec.clips[1].id;
  let departure;
  function frame(progress,origin){
    const t=exiting?0:progress;
    const p={...X.sceneArt.stance(),L:null,R:null,chair:0,exit:exiting?progress:0,departure:origin,
      order:['front','front'],blink:X.wink(t,.202,.273),breath:arc(t)*.43,
      bell:wave(t,2)*3,earL:arc(t,.512,.768)*4,earR:arc(t,.591,.83)*3};
    perform(p,t,second);
    return p;
  }
  return {el,render(progress){
    const free=exiting&&progress>letGo;
    // 任意跳帧、倒播都从同一次松爪姿态出发。
    if(free&&!departure)departure=frame(letGo);
    actor.draw(frame(progress,free?departure:null));
  }};
}
Object.assign(X.sceneLayers,{broad:'纸箱正面',computer:'笔记本电脑'});
Object.assign(X.sceneArt,{release,settle,shadow,between,runSteps});
Object.assign(X,{sceneTask,sceneJobs:jobs});
})();
