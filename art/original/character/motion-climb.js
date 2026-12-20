//! 序仔爬出和钻回树洞。窗沿固定在原位，前掌、肩、后脚和尾根分开交接承重。
(() => {
'use strict';
const X=window.XzMotion;
const {Piece,svg,set,prop,point,arc,ease,mix,mul,move,matrix,pivot,visible}=X;
const transform=(el,m)=>set(el,'transform',matrix(m));
const place=(x,y,a,sx,sy=sx)=>pivot(0,0,a,sx,sy,x,y);
const anchor=(x,y,angle,sx,sy,u,v)=>mul(place(x,y,angle,sx,sy),move(-u,-v));
const unit=72/600;

// 扣窗时是蜷曲的腕爪。松爪后沿同一圈墨线展开到对应的整条前肢，
// 两个端点直接使用各自原画。掌根绕肩转动，留在窗台上的爪尖不跟着头部抬升。
function wrist(j,front,i){
  const {paw,shadow}=j.grips[i],side=i?1:-1,key=i?'armR':'armL';
  const resting=prop('ledgeGrip',place(0,0,0,side*.097/unit,.095/unit));
  const track=new X.Track(key,{[key]:resting},front);
  const arm=svg('g',{'data-joint':i?'pawR':'pawL',transform:'translate(-14 0) scale(.12)'});
  arm.append(track.el);
  paw.replaceWith(arm);
  return (a,held,returning,body,land,dir)=>{
    const lead=(1-side*dir)*.037;
    const u=ease(a,.275+lead,.604+lead);
    const swing=arc(a,.27+lead,.69+lead);
    const reach=arc(a,.47+lead,.84+lead);
    const {s,d}=track;
    // 从小窗局部坐标还原为 600 单位站立坐标，让毛色和线宽跟着真实部件走。
    const hand=place((held.x+14)/unit,held.y/unit,held.angle,held.sx/.097,held.sy/.095);
    const [x,y]=point(hand,s.x,s.y);
    const [dx,dy]=point(body,d.x,d.y);
    const r=X.box(s,d,u);
    r.x=mix(x,(dx+14)/unit,u)+side*(7*swing+1.25*reach);
    r.y=mix(y,dy/unit,u)-(returning?20:14)*swing+3*reach;
    r.w=mix(s.w*held.sx/.097,d.w,u)+4*swing;
    r.h=mix(s.h*held.sy/.095,d.h,u)-8*swing;
    r.angle=held.angle*(1-u)-side*((returning?27:20)*swing+11*reach-4*land);
    r.px=mix(x,r.x,u);r.py=mix(y,r.y-r.h*.33,u);
    track.render(u,r);
    set(shadow,'opacity',.36*(1-ease(a,.27+lead,.42+lead)));
    // 收好后让前肢的根部进入领巾后面。折返和逐帧跳转均按当前深度排序。
    if(a>.62){if(arm.parentNode!==j.back)j.collar.before(arm)}
    else if(arm.parentNode===j.back)shadow.after(arm);
  };
}

// 后脚从腹毛后翻出。掌心朝向镜头时使用翻掌母稿，脚尖下落后沿原轮廓收回站姿。
// 前景只露出已经翻到肚皮前面的部分，跟后面的足部严格共用一条轮廓。
function step(lower,lift,front,i){
  const side=i?1:-1,key=i?'footR':'footL',x=i?338:256;
  const heel=prop('kick',place(x,513,0,-side,1));
  const track=new X.Track(key,front,{[key]:heel});
  const source=X.newId(),mask=X.newId();
  set(track.el,'id',source);
  lower.append(track.el);
  const cover=svg('path',{},svg('clipPath',{id:mask},lift));
  const sole=svg('g',{'data-joint':i?'ankleR':'ankleL'},lift);
  const crop={'clip-path':'url(#'+mask+')'};
  svg('use',{href:'#'+source,...crop},sole);
  const pad=new Piece(svg('g',crop,sole),prop('bean'));
  return (a,body,returning,land,dir)=>{
    const lead=(1+side*dir)*.043;
    const [hip,low]=point(body,x,525);
    const release=ease(a,.246+lead,.402+lead);
    const roll=1-ease(a,.455+lead,.698+lead);
    const swing=arc(a,.267+lead,.684+lead);
    const floor=ease(a,.7+lead,.80+lead);
    const r=X.box(track.s,track.d,roll);
    r.w*=1-.17*roll+.035*land;
    r.h*=1-(.44-.16*swing)*roll-.12*land;
    const toe=mix(low+mix(-1.8,4.6,release)+.97*swing,564*unit,floor);
    r.x=mix(hip+side*(.96*release+1.47*swing),x*unit-14,floor)/unit;
    r.y=toe/unit-r.h*.5;
    r.angle=side*((returning?27:23)*swing+4*arc(a,.47,.853));
    track.render(roll,r);
    const turn=release*roll;
    // 先把肉垫转离视线，再让腹毛盖住脚腕。避免毛边在半翻掌时平切过趾垫。
    const cropY=r.y+r.h*(.72-1.43*ease(turn,.23,.76));
    set(cover,'d','M'+(r.x-70)+' '+(cropY+27)+'q70 -54 140 0v148h-140Z');
    visible(sole,turn>.04);
    pad.pose(place(r.x,r.y+2-4*turn,180+r.angle,.77+.28*turn,
      .13+.77*ease(turn,.55,.98)),ease(turn,.54,.84));
  };
}
function hindquarters(j,front){
  const lower=svg('g',{'data-joint':'haunches'});
  j.chest.before(lower);
  const tail=new Piece(lower,front.tail);
  const legs=svg('g',{transform:'scale(.12)','data-joint':'feet'},lower);
  const lift=svg('g',{transform:'scale(.12)','data-joint':'feet'});
  j.chest.after(lift);
  const feet=[0,1].map(i=>step(legs,lift,front,i));
  return (a,body,returning,live,land,dir)=>{
    visible(lower,a>.21);
    visible(lift,a>.21);
    if(a<=.21)return;
    for(const draw of feet)draw(a,body,returning,land,dir);
    const emerge=ease(a,.318,.67),flick=arc(a,.42,.83);
    const [x,y]=point(body,393,480);
    const angle=-(returning?39:32)*(1-emerge)+17*flick-9*arc(a,.68,.98)+(live[5]||0)*emerge;
    const s=unit*(.74+.26*emerge);
    tail.pose(anchor(x-17.5*(1-emerge),y-4.8*(1-emerge),angle,s,s,393,480));
  };
}

function climb(returning){
  const el=svg('g',{'data-climb':returning?'in':'out','stroke-linejoin':'round','stroke-linecap':'round'});
  const clip=X.perch(X.portrait(0),0,false),j=clip.joints,front=X.baseModel(0);
  transform(clip.el,move(14,0));el.append(clip.el);
  const hands=[wrist(j,front,0),wrist(j,front,1)],hind=hindquarters(j,front);
  const hole=j.opening.getAttribute('d');
  const h=front.head,crown=Math.min(front.earL.t,front.earR.t,front.tuft.t);
  function render(t,input){
    const a=returning?1-t:t;
    const live=input?input.slice():Array(12).fill(0);
    const press=arc(a,.002,.312),push=arc(a,.18,.46),rise=ease(a,.19,.616);
    const fly=arc(a,.405,.858),land=arc(a,.778,.978),rock=arc(a,.88,1);
    const chestDrop=(returning?2.8:2.13)*land-.43*rock;
    // 瞳孔先看向落点。按实际位移调换承重的前爪和对侧后脚，保留原画领巾和尾巴的方向。
    const facing=returning?-1:1;
    const dir=facing*(input?.[12]??1),slope=facing*(input?.[13]??0);
    const pull=-dir;
    // 出窗先打量落点，回程先收膝，两种动作的掌序、缓冲和耳尖延迟各自独立。
    const beat=returning?arc(a,.29,.51):arc(a,.52,.78);
    const aim=returning?arc(a,.365,.977):arc(a,.105,.764);
    live[0]=mix(live[0],4.3*dir,aim);
    live[1]=mix(live[1],3.5*slope,aim);
    live[1]=mix(live[1],3.2,arc(a,.115,.427));
    live[2]=Math.max(live[2],returning?X.wink(a,.11,.215):X.wink(a,.792,.89));
    live[3]-=9*press+8*fly-5*land;
    live[4]+=7*arc(a,.01,.34)+10*beat-4*land;
    live[6]+=pull*(11*beat-6*land)+5*press;
    live[11]=0;
    const p=clip.render(t,live);
    const yaw=1.15*pull*arc(a,.05,.426)-.94*pull*fly;
    const bend=pull*(4.65*arc(a,.06,.422)-4.6*fly+1.72*land);
    const breath=live[9],cloth=live[8];

    const headScale=mix(p.s,unit,rise);
    const headX=mix(p.x,h.x*unit-14,rise)+yaw;
    const headY=mix(p.y,(crown+h.b)*.5*unit,rise)+press*1.48-.59*push+.55*fly+
      (returning?3.3:2.54)*land-.51*rock;
    transform(j.portrait,mul(place(headX,headY,p.tilt*(1-rise)+bend,headScale),p.center));

    const nx=mix(p.neckX,294*unit-14,rise)+yaw*.61;
    const ny=mix(p.neckY-1.31,306*unit,rise)+.73*press+.5*fly+chestDrop;
    // 窗内的下半身由窗台遮住。翻身时后腿向胸前收，让髋部先越沿再向下展开。
    const unfold=ease(a,.214,.606);
    const sy=mix(mix(.087,.02,ease(a,.067,.214)),unit,unfold)-chestDrop/226;
    const body=anchor(nx,ny,mix(p.lean*4,0,rise)+.56*bend,
      mix(.092,unit,rise)+.0038*land-.01*arc(a,.18,.461),sy,294,306);
    transform(j.chest,body);
    j.belly.turn(0,.5,.91,0,-1.7*breath*rise,1+.038*breath*rise,1+.021*breath*rise);
    const free=ease(a,.196,.405);
    if(free===0)set(j.opening,'d',hole);
    else{
      const edge=mix(34.77,73,free),lo=6-free*20,hi=38+free*20;
      set(j.opening,'d','M'+lo+' 1H'+hi+'V'+edge+'Q22 '+(edge+.24)+' '+lo+' '+edge+'Z');
    }
    hind(a,body,returning,live,land,dir);
    const hang=mix(p.neckY,ny, rise)+.76*press;
    const scarf=anchor(mix(p.neckX,nx-unit,rise),hang,mix(p.roll,0,rise)+bend*.56,
      mix(.094,unit,rise),mix(.081,unit,rise),293,306);
    transform(j.collar,scarf);
    j.bib.detail('tie','rotate('+(cloth*11*rise)+' -64 15)');
    j.bib.detail('bib','rotate('+(cloth*3*rise+pull*(9*fly-4*land))+' 0 12)');
    j.bib.turn(0,.5,.12,0,-1.4*breath*rise,1+.012*breath*rise,1+.009*breath*rise);
    const swing=pull*(14*beat-10*land)+5*push;
    j.bell.pose(mul(scarf,pivot(280,340,mix(cloth*5-p.lean*7,cloth*4+breath,rise)+swing,
      1,1+.12*(1-rise),cloth*2*rise,mix(-8,-breath*1.4,rise))));
    for(const [i,hand] of hands.entries()){
      const grip=p.arms[i];
      grip.sx*=1+.064*press;
      grip.sy*=1-.055*press;
      grip.y+=.13*press;
      hand(a,grip,returning,body,land,dir);
    }
  }
  return {el,render};
}

// 素材库在同一块画布里同时保留空窗与落点。桌面上的位移由左端小窗和目标位置决定。
function climbDemo(returning){
  const el=svg('g',{transform:'scale('+(600/124)+') translate(0 15)'});
  const wood=svg('g',{'data-joint':'window',transform:'translate(8 12)'},el);
  const curtain=X.woodenHome(wood);
  const clip=climb(returning);
  el.append(clip.el);
  return {el,render(t){
    const a=returning?1-t:t,u=ease(a,.415,.85);
    curtain((.9+.1*ease(a,.05,.28))*(1-ease(a,.425,.795)),4*t);
    transform(clip.el,move(mix(-6,55,u),mix(12,26,u)-9*arc(a,.415,.85)));
    clip.render(t);
  }};
}
const windowClip=key=>['perch','climbOut','climbIn'].includes(key);
Object.assign(X,{climb,climbDemo,windowClip});
})();
