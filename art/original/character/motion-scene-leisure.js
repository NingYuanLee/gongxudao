//! 躺椅、马桶、浴桶与盆边坐姿。前沿和后壁共用锚点，相互遮挡的细节仍可单独编辑。
(() => {
'use strict';
const X=window.XzMotion;
const {svg,set,move,pivot,mul,point,mix,ease,arc,visible}=X;
const {group,pose,place,item,wave,hold,bounce,release,settle,shadow}=X.sceneArt;
const jobs=X.sceneJobs;
function divided(before,after,key){
  const part=new X.Piece(before,X.prop('scene-'+key));
  const layer=svg('g',{'data-part':'scene-'+key+'-front'},after);
  const front=part.inline().querySelector('[data-front]');
  layer.append(front);
  return (x,y,a=0,w=1,h=w,opacity=1)=>{
    const m=place(x,y,a,w,h);
    part.pose(m,opacity);pose(layer,m);
    set(layer,'opacity',opacity);
  };
}
function sitting(p,x,dip,angle=2){
  p.yaw=p.tailYaw=2;p.headYaw=angle;p.travel=x;p.chair=1;
  p.dip=dip;p.order=['front','back'];
}
function legs(actor){
  const far=X.sceneArt.seatedLeg(actor,1),near=X.sceneArt.seatedLeg(actor,0);
  return (p,x,y,roll=0,raise=0)=>{
    far(p,x+41,y-7+raise,roll+7,.83);
    near(p,x,y+4,roll,.97);
  };
}
jobs.rest=(actor,far,spark)=>{
  // 椅架在尾巴后面，靠枕与布面托住脸颊下缘、臀和脚后跟。
  const shade=shadow(far,326,246),chair=divided(far,far,'deck');
  const legs=[1,0].map(i=>X.sceneArt.seatedLeg(actor,i,'reclineLeg'));
  const imprint=svg('ellipse',{cx:0,cy:-92,rx:61,ry:53,fill:'#674839'},actor.load);
  const fan=item(actor.load,'fan'),ray=item(spark,'speck');
  const pressure=svg('path',{fill:'#75483c',d:'M188 409Q311 480 553 410Q550 438 456 452Q349 471 278 497Q214 486 188 409Z'},far);
  return (p,t,b)=>{
    const bask=b?hold(t,.076,.329,.711,.965):0;
    const waveFan=wave(t,b?1:3)*(b?.48:1);
    const rest=b?arc(t,.137,.935):bounce(t,2);
    sitting(p,73,-98,1);p.reclined=true;
    p.curl=10+3*rest;p.lean=-54-1.8*rest;p.tilt=31-4*bask+1.7*waveFan;
    p.nod=-2-4*bask;p.gazeX=2;p.gazeY=-1;
    p.earL=3*waveFan-7*arc(t,.66,.73)+3*arc(t,.73,.83);
    p.earR=2*wave(t,2)-4*arc(t,.69,.796);
    if(b)p.blink=hold(t,.179,.305,.777,.902);
    p.tail+=4*wave(t);p.bell-=p.lean*.62;
    settle(p);
    const alpha=1-ease(p.exit,.19,.61),k=p.chair;
    set(shade,'opacity',.14*alpha);set(pressure,'opacity',.22*alpha);
    chair(0,0,0,1,1,alpha);
    for(const [i,draw] of legs.entries()){
      const roll=(i?-6:-8)+(i?2:-2)*rest;
      draw(p,i?310:345,i?424:403,roll,i?1.026:.946,i?1:.93);
    }
    // 先旋腕放平。放妥后握柄、竹骨和扇影贴着腹部的同一个点随呼吸移动。
    const {arms,body}=X.feelingMatrices(p);
    const [bx,by]=point(body,256,411),swing=arc(bask);
    const x=mix(270-5*waveFan,bx,bask)+20*swing,y=mix(292+6*waveFan,by,bask)+7*swing;
    const angle=mix(35+22*waveFan,p.lean+122,bask);
    const w=mix(.98-.36*Math.abs(waveFan),.54,bask),h=mix(1.08,.94,bask);
    pose(imprint,place(x,y+6,angle,w,h));set(imprint,'opacity',.24*bask);
    fan(x,y,angle,w,h,1-ease(p.exit,.052,.32));
    // 肘朝椅面一侧折，沿肩到握柄的垂线走。放扇和拿起时不会穿过肩腕连线。
    const [sx,sy]=point(arms,X.sceneArt.shoulderAt(p,0),357);
    const dx=x-sx,dy=y-sy,bend=(27+11*bask)/Math.max(55,Math.hypot(dx,dy));
    release(p,0,x,y,-bend*(arms[0]*dy-arms[1]*dx),bend*(arms[0]*dx+arms[1]*dy));
    release(p,1,301,365-6*bask,13,16);
    ray(493,126-18*bask,18,1.22,1.22,alpha*(.38+.54*rest));
    if(k>.01){
      const hip=X.feelingMatrices(p).at(231,477,p.tail-24*k,-34*k,-12*k);
      p.tailPose=mul(hip,pivot(231,477,0,1,1-.054*k));
    }
  };
};
jobs.loo=(actor,far,spark)=>{
  // 座圈后半在身体之后，前唇在臀部之前，大腿和小腿从座圈前方垂下。
  const rim=group(null,'rim');actor.leg.before(rim);
  const shade=shadow(far,245,141),toilet=divided(far,rim,'commode');
  const foot=legs(actor),stand=item(far,'paperStand');
  const curtains=group(spark,'privacy'),rail=group(curtains,'rail');
  svg('rect',{x:-31,y:-72,width:660,height:16,rx:8,stroke:'#183b3b','stroke-width':5,fill:'#ceb589'},rail);
  const fixture=group(actor.desk,'fixture'),roll=item(fixture,'roll');
  const coil=svg('path',{stroke:'#bc9571','stroke-width':2.1,fill:'none',d:'M-10 -4Q-12 4 -6 12'},fixture);
  const tissue=new X.Piece(fixture,X.prop('scene-tissue'));
  const [sheet,perforation]=tissue.inline().querySelectorAll('path');
  const loose=group(fixture,'tornPaper');
  svg('path',{fill:'#fff8e6',stroke:'#5b7778','stroke-width':3,'stroke-linejoin':'round',
    d:'M-17 -3L-8 2L-1 -4L13 2Q18 30 12 64L1 59L-8 66L-18 61Q-12 28 -17 -3Z'},loose);
  svg('path',{stroke:'#d6bb9b','stroke-width':2.1,fill:'none',d:'M-11 10Q-5 22 -10 46M6 58L10 43'},loose);
  const flick=svg('path',{stroke:'#c88543','stroke-width':3.5,fill:'none','stroke-linecap':'round',
    d:'M-10 -9L-20 -19M-13 4L-28 6M6 -14L4 -25'},fixture);
  const cord=svg('path',{stroke:'#946442','stroke-width':5,fill:'none'},fixture);
  const bead=svg('circle',{r:12,fill:'#f1a840',stroke:'#183b3b','stroke-width':4},fixture);
  const panels=[item(curtains,'curtain'),item(curtains,'curtain')],badge=item(curtains,'door');
  return(p,t,b)=>{
    const reach=b?0:hold(t,.049,.223,.507,.757);
    const pull=b?0:hold(t,.207,.349,.462,.588);
    const close=b?0:hold(t,.275,.49,.813,.993);
    const paper=b?hold(t,.035,.211,.696,.94):0;
    const tug=b?ease(t,.213,.438):0,split=b&&t>=.473;
    const snap=b?ease(t,.473,.562):0,recoil=b?arc(t,.513,.644):0;
    const rest=b?ease(t,.553,.718):0,fold=b?ease(t,.72,.9):0;
    const relax=hold(t,.021,.115,.817,.995);
    sitting(p,-4,-96+5*relax,2);
    p.lean=3+9*reach+paper*(16-15*snap)-1.2*recoil;p.hx=-25*paper;
    p.curl=12+4*relax+8*pull+9*paper;p.nod=10+7*paper-4*reach-4*recoil;
    p.gazeX=6;p.gazeY=7*paper-6*reach;p.tilt=1-6*reach-8*paper+3*pull;p.tail+=4*wave(t);
    p.blink=Math.max(p.blink,b?arc(t,.439,.513):0);
    settle(p);
    const alpha=1-ease(p.exit,.123,.538),x=435-p.travel;
    pose(rim,move(-p.travel,0));
    toilet(260,564,0,1,1,alpha);set(shade,'opacity',.15*alpha);
    foot(p,349,404+4*relax,4-2*pull);
    if(p.chair>.01){
      const k=p.chair;
      const hip=X.feelingMatrices(p).at(231,477,p.tail-18*k,-7*k,-13*k);
      p.tailPose=mul(hip,pivot(231,477,0,1-.09*k,1-.11*k));
    }
    set(fixture,'opacity',alpha);
    // 支架固定，只有卷芯滚动。整条纸带从筒的下缘送出，齿线随纸走，拉到位留半拍。
    const rollX=442-p.travel;
    stand(472,564,0,1,1.157,alpha);
    roll(rollX,321,0,.91);
    pose(coil,place(rollX-18,322,360*tug,.954,1.21));
    const tilt=17+35*tug-35*snap-13*recoil;
    const length=split?44:44+65*tug;
    const top=place(rollX+9,334,tilt);
    tissue.pose(top);
    set(sheet,'d','M-16 0Q-14 '+length*.5+' -17 '+(length-3)+'l9 5 7 -6 14 6Q17 '+length*.5+' 16 0');
    set(perforation,'d','M-12 44h5m4 0h5m4 0h5');
    set(perforation,'opacity',split?0:ease(tug,.36,.64));
    // 撕断帧前后，爪子握在同一张纸末端往里 10 单位。撕下后手腕先回收，纸头再垂下。
    const [tx,ty]=point(place(rollX+9,334,17+35*tug),0,34+65*tug);
    const px=tx-29*snap-10*recoil+12*rest,py=ty-46*snap-13*recoil-7*rest;
    const cy=268+71*pull;
    const gripX=mix(mix(342,px,paper),x,reach);
    const gripY=mix(mix(363,py,paper)-13*arc(paper),cy,reach);
    const angle=52+22*snap+71*rest+19*fold;
    const free=mul(place(gripX,gripY,angle,1-.25*fold,1-.72*fold),move(0,-55));
    pose(loose,free);set(loose,'opacity',split?1-ease(fold,.81,1):0);
    pose(flick,place(413-p.travel,356,15,.8));
    set(flick,'opacity',b?arc(t,.469,.552):0);
    set(cord,'d','M'+[x,-57]+'V'+cy);
    set(bead,'cx',x);set(bead,'cy',cy);
    release(p,0,gripX,gripY,-12-7*paper,14+24*reach+19*paper);
    release(p,1,367,372,0,12);
    // 拉珠下行后帘布才开始合拢。中缝稍有搭接，不能在呼吸时漏出角色。
    set(curtains,'opacity',alpha);
    const width=65+261*close;
    for(const [i,panel] of panels.entries()){
      const sign=i?-1:1;
      panel(i?615:-19,-58,0,sign*width/303,1.076+.006*wave(t,4)*close);
    }
    badge(298,202+6*bounce(t,2),0,1.13,1.13,ease(close,.89,1));
  };
};
jobs.bath=(actor,far,spark)=>{
  const behind=svg('g',{},far),wall=svg('g',{},spark);
  const tub=divided(behind,wall,'tub'),rim=item(spark,'foam');
  const limit=X.newId(),bodyClip=X.newId();
  svg('path',{d:'M-100 -180H740V486H512L493 543Q483 573 300 571Q119 570 109 543L91 486H-100Z'},
    svg('clipPath',{id:limit},far));
  const body=svg('rect',{x:-200,y:-190,width:960},svg('clipPath',{id:bodyClip},actor.el));
  for(const part of [behind,wall])set(part,'clip-path','url(#'+limit+')');
  const shade=shadow(far,302,159),steam=[item(far,'steam'),item(far,'steam')];
  const bubbles=Array.from({length:5},()=>item(spark,'bubble'));
  return(p,t,b)=>{
    const watch=b?hold(t,.106,.397,.709,.92):0;
    const bob=bounce(t,2),pop=b?arc(t,.572,.756):0;
    p.yaw=p.headYaw=p.tailYaw=2;p.travel=27;p.order=['front','back'];
    p.dip=65+8*bob-17*watch;p.curl=22;p.nod=3-5*watch;
    p.lean=1;p.tilt=-6-10*watch+3*pop;p.hx=10*watch;
    p.gazeY=-6*watch;p.gazeX=6*watch;p.blink=Math.max(1-watch,pop);
    p.earL+=6*pop;
    const up=ease(p.exit,.008,.379);
    p.dip*=1-up;p.blink*=1-up;
    settle(p);
    // 木桶沿地面的弧线退下，露出的身体由同一道泡沫水线裁出，防止躯干和四肢互相透色。
    const drain=ease(p.exit,.138,.466),alpha=1-ease(p.exit,.146,.405);
    const level=396+3*bob+173*drain;
    for(const node of [actor.tail.el,actor.neck.el,actor.torso.el,actor.rear,actor.front,actor.floor,...actor.feet.map(f=>f.el)]){
      set(node,'opacity',up>0?1:0);
    }
    if(up>0&&drain<1){
      set(actor.el,'clip-path','url(#'+bodyClip+')');
      set(body,'height',level+193);
    }else actor.el.removeAttribute('clip-path');
    set(shade,'opacity',.15*alpha);
    tub(302,565+173*drain,0,1.02,1.04,alpha);
    rim(303,level,0,.99-.1*drain,.667-.35*drain,1-ease(p.exit,.307,.471));
    // 桶内两爪自然收在胸前，升起时随肩离开水面。
    const [lx,ly]=point(X.feelingMatrices(p).arms,327,431);
    const [rx,ry]=point(X.feelingMatrices(p).arms,409,414);
    release(p,0,lx,ly,-20,8);release(p,1,rx,ry,3,19);
    steam.forEach((steam,i)=>{
      const u=(t+i*.5)%1;
      steam(107+345*i+8*wave(t),358-144*u,-6+i*19,1.1,1.21,alpha*.62*arc(u));
    });
    bubbles.forEach((bubble,i)=>{
      if(i===0){
        const u=ease(t,.128,.678);
        bubble(489-36*u,362-126*u,0,.62+.21*u,.62+.21*u,b?alpha*hold(t,.112,.292,.643,.684):0);
      }else{
        const u=(t*2+i*.224)%1;
        const k=.21+(i%3)*.11;
        bubble([0,144,469,172,409][i]+13*wave(t,2),393-u*(82+i*21),0,k,k,arc(u)*alpha);
      }
    });
  };
};
jobs.wash=(actor,far,spark)=>{
  const seat=item(actor.seat,'stool'),foot=legs(actor);
  const bench=shadow(far,200,85),water=shadow(far,468,120);
  const basin=group(actor.desk,'wash'),tub=divided(basin,spark,'basin');
  const board=new X.Piece(basin,X.prop('scene-washboard'));
  const cloth=new X.Piece(actor.load,X.prop('scene-laundry'));
  const suds=item(actor.load,'suds'),foam=item(spark,'foam');
  const drops=Array.from({length:5},()=>item(spark,'drop'));
  // 板头的近侧角搭在膝上。宽轴向远处退，长轴从膝盖斜向盆内，衣物也使用同一透视。
  const slope=[.58,-.437,.951,.602,397,436];
  const waterline=svg('path',{fill:'#87cec3',opacity:.79,
    d:'M352 467Q394 451 427 463Q459 467 488 457Q524 452 554 466L505 492H380Z'},basin);
  const track=group(null,'ripple');waterline.after(track);
  const arch=svg('path',{fill:'none',stroke:'#fffef0','stroke-width':4},track);
  return(p,t,b)=>{
    const lift=b?hold(t,.075,.338,.686,.943):0;
    const beat=b?0:wave(t,4),twist=b?wave(t,3)*lift:0;
    const press=9*beat-5*lift;
    sitting(p,-56,-69);
    // 下压时肩向前送，提衣时在胸前拧干，远爪保留弯肘的余量。
    p.lean=15+8.1*beat+2*lift;p.curl=24+press;p.tilt=-1+1.5*beat-6*lift;p.nod=13+4*beat-8*lift;
    p.gazeX=6;p.gazeY=7-4*lift;p.bell+=5*beat;p.tail-=4*wave(t,2);
    p.order=['front','back'];p.shoulder=3*beat-8*lift;
    settle(p);
    const k=p.chair,alpha=1-ease(p.exit,.079,.413);
    // 大腿由髋窝落到凳面，小腿从凳沿垂下。盆放在脚尖前方，只遮远脚。
    seat(256,471,0,.954,1,ease(k,.02,.71));foot(p,302,424,5);
    set(bench,'opacity',.132*k);set(water,'opacity',.158*alpha);
    pose(basin,move(-p.travel,0));set(basin,'opacity',alpha);
    tub(468,564,0,.951,1,alpha);
    board.pose(slope);
    const push=-44+30*beat;
    const laid=mul(slope,place(0,push,0,.925,.743));
    const lifted=place(391+3*twist,326+5*twist,3+13*twist,.916+.052*Math.abs(twist),1.07-.17*Math.abs(twist));
    const fabric=laid.map((v,i)=>mix(v,lifted[i],lift));
    fabric[5]-=26*arc(lift);
    cloth.pose(mul(move(-p.travel,0),fabric),alpha);
    const swipe=(i,u,v,bx,by)=>{
      const [x,y]=point(fabric,u,v);
      release(p,i,x-p.travel,y-10*(1-lift),bx,by);
    };
    swipe(0,-41-13*lift,-3-7*lift-12*twist,-17,24+9*lift);
    swipe(1,56-6*lift,-27+13*twist,-9,6+19*lift);
    const [x,y]=point(fabric,0,7);
    suds(x-p.travel,y+6,-27,.79,.66,alpha*(1-lift));
    set(arch,'d','M367 472Q404 '+(468-5*beat)+' 428 472T506 466');
    foam(452,477+2*beat,0,.58,.29,alpha);
    drops.forEach((drop,i)=>{
      const u=(t*5+i*.2)%1,shower=lift*hold(t,.265,.37,.687,.827);
      const [px,py]=point(fabric,(i-2)*14,43);
      const squirt=arc(u)*Math.max(0,beat);
      const dx=lift?px:456+12*i+u*17;
      drop(dx,lift?py+u*u*(463-py):465-29*arc(u)-6*i,0,.43,.66,alpha*arc(u)*(shower+.7*squirt));
    });
  };
};
Object.assign(X.sceneLayers,{rim:'座圈前沿',wash:'搓衣板和衣物',ripple:'近侧波纹',privacy:'布帘与标识',rail:'滑杆',fixture:'拉绳与纸架',tornPaper:'撕下的卷纸',shot:'篮球与球路'});
Object.assign(X.sceneArt,{divided,sitting,legs});
})();
