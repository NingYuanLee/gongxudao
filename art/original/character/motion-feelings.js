//! 八种心情共用一套五官。全身演出为同一情绪增加站姿、身体节奏和手势。
(() => {
'use strict';
const X=window.XzMotion;
const {ease,arc,mix,clamp,keys}=X;
const calm={
  dx:0,dip:0,lean:0,curl:0,shoulder:0,breath:0,tilt:0,nod:0,hx:0,
  stance:0,jump:0,kick:0,left:0,right:0,rollL:0,rollR:0,
  tail:0,flick:0,fluff:0,drape:0,drag:0,hug:0,wrapX:0,wrapY:0,wrapTilt:0,bell:0,
  L:[210,399,-9,43,0],R:[211,400,-7,42,0]
};
// 手臂按肘横坐标、肘高度、前臂转角、掌心距离、亮掌程度记录。右爪以胸口为轴镜像。
const stances=[
  calm,
  {dx:-4,lean:-1.2,tilt:-5.8,nod:2,hx:-3,tail:-8,shoulder:-3,bell:-6,
    L:[204,384,-148,51,0],R:[210,395,-12,44,0]},
  {dip:3,curl:1,shoulder:-5,stance:7,nod:6,breath:1,tail:5,fluff:.75,
    L:[181,385,-39,39,0],R:[179,381,-41,39,0]},
  {dx:-2,dip:5,curl:13,lean:-1.5,shoulder:7,nod:9,tilt:3.7,drape:1,drag:-2,bell:3,
    L:[219,399,-18,45,0],R:[220,398,-16,44,0]},
  {dx:16,lean:3.5,tilt:-7,shoulder:-4,nod:-2,tail:-5,fluff:.42,kick:.84,bell:7,
    L:[192,356,132,43,.9],R:[199,340,155,45,1]},
  {dip:-2,curl:-5,lean:1.4,nod:-3,shoulder:-6,hx:2,tail:-17,fluff:1,bell:-4,
    L:[205,395,-129,46,0],R:[207,398,-122,46,0]},
  {dx:-6,dip:11,curl:20,lean:-1.4,nod:4,tilt:1,shoulder:-2,hug:1,stance:-3,
    L:[200,388,-99,53,0],R:[202,412,-105,47,0]},
  {dip:7,curl:14,nod:5,tilt:-3,shoulder:4,drape:1,drag:-15,
    L:[220,401,-35,47,0],R:[222,398,-32,47,0]}
].map(s=>({...calm,...s}));
const calmFields=Object.keys(calm).filter(k=>k!=='L'&&k!=='R');
function moodPose(n){
  const p=stances[n];
  return {...p,L:[...p.L],R:[...p.R]};
}
function feelingPose(n){
  const rig=new X.FeelingRig(n,n);
  rig.draw(moodPose(n),0);
  return rig.el;
}
function angle(a,b,t){
  return a+((b-a+540)%360-180)*t;
}
// 肘沿肩关节画弧，向前探时只缩短投影。爪尖稍后翻到位，掌垫最后露出。
function morphArm(a,b,t,wrist=t,bow=0){
  if(t<=0&&wrist<=0)return [...a];
  if(t>=1&&wrist>=1)return [...b];
  const r=q=>Math.hypot(q[0]-223,q[1]-357);
  const theta=q=>Math.atan2(223-q[0],q[1]-357)*180/Math.PI;
  const sweep=angle(theta(a),theta(b),t)+bow*arc(t);
  const k=sweep*Math.PI/180;
  const span=mix(r(a),r(b),t);
  const travel=angle(a[2],b[2],1)-a[2];
  const u=clamp(wrist);
  const foreshorten=Math.min(8,Math.abs(travel)*.065)*arc(u);
  const paw=mix(a[4],b[4],mix(u,ease(u,.18,.93),.7));
  return [223-span*Math.sin(k),357+span*Math.cos(k),a[2]+travel*u,
    mix(a[3],b[3],u)-foreshorten,paw,limitFlex((t-u)*travel)];
}
const limitFlex=deg=>Math.max(-16,Math.min(16,deg));
function arrive(a,b,t){
  if(t<=0)return moodPose(a);
  if(t>=1)return moodPose(b);
  const p={},s=stances[a],d=stances[b];
  const guard=a===6||b===6;
  const drop=arc(t,.015,.37), settle=arc(t,.61,.965);
  const body=ease(t,.125,.88);
  for(const k of calmFields)p[k]=mix(s[k],d[k],body);
  p.tilt=mix(s.tilt,d.tilt,ease(t,.028,.79));
  p.hx=mix(s.hx,d.hx,ease(t,.056,.77));
  p.tail=mix(s.tail,d.tail,ease(t,.215,.98));
  // 在地上收尾与抱到胸前之间，先让尾尖在身侧经过，再交给下一段弧线。
  const exchange=s.hug&&d.drape||d.hug&&s.drape;
  const progress=away=>exchange?(away?ease(t,.04,.46):ease(t,.46,.93)):ease(t,.22,.82);
  p.hug=mix(s.hug,d.hug,progress(s.hug));
  p.drape=mix(s.drape,d.drape,progress(s.drape));
  p.kick=mix(s.kick,d.kick,ease(t,.23,.835));
  const passing=arc(t,.21,.84);
  p.curl+=drop*4.8-4.3*passing+settle*3.1;
  p.nod+=drop*1.9+settle*1.6;
  p.shoulder-=passing*3;
  p.bell+=keys(t,.24,-3,.58,7,.83,-3);
  p.tail+=keys(t,.19,3,.68,-4,.91,1.6);
  if(exchange)p.tail+=45*arc(t,.074,.873)*(1-p.drape)*(1-p.hug);
  for(const side of ['L','R']){
    const lead=side===(b===6||a===4?'R':'L');
    const lag=lead?0:.057;
    const u=ease(t,.115+lag,.749+lag);
    const v=ease(t,.183+lag,.84+lag);
    const hand=p[side]=morphArm(s[side],d[side],u,v,guard?15:7);
    if(guard)hand[1]-=(side==='R'?9:5)*passing;
    hand[2]+=keys(t,.115+lag,-2,.79+lag,3,.91+lag,-1);
    if(side==='L'&&(a===4||b===4))p.rollL-=6*passing;
  }
  // 两脚交替挪到新的落点，换重心时始终留一只后爪支撑。
  const shift=d.stance-s.stance;
  if(shift){
    const strideLeft=ease(t,.13,.487),strideRight=ease(t,.5,.91);
    p.stance=s.stance+.5*shift*(strideLeft+strideRight);
    p.stepX=.5*shift*(strideRight-strideLeft);
    p.left+=Math.min(11,Math.abs(shift)*1.4)*arc(t,.13,.487);
    p.right+=Math.min(9,Math.abs(shift)*1.2)*arc(t,.5,.91);
  }
  return p;
}
const faceTime=t=>ease(t,.024,.822);
function feeling(first,last,clip='transition'){
  const self=first===last,rig=new X.FeelingRig(first,last,self);
  return {el:rig.el,render(t){
    const p=self?moodPose(first):arrive(first,last,t);
    if(self)gesture(p,first,clip,t);
    rig.draw(p,self?t:faceTime(t));
  }};
}
function expressionForFeeling(m){
  const a=X.moodKey(2,m.start),b=X.moodKey(2,m.end);
  if(a!==b){
    const clip=X.blend(a,b);
    return {el:clip.el,render:t=>clip.render(faceTime(t))};
  }
  if(a)return X.idle(a,'emotion');
  const blink=X.idle(0,'blink');
  return {el:blink.el,render:t=>blink.render(clamp(.15+(t-.29)*.69/.14))};
}
// 一种心情有两个可重复的短动作。时长为基准毫秒，起止都回到该心情的停留姿态。
const feelingClips=[
  [
    ['breathe','安静呼吸',3180,'胸腹慢慢起伏，双肩松开，尾尖晚一点落下。'],
    ['stretch','伸个懒腰',2770,'弯一下膝盖，舒展两爪，伸直腰背再慢慢放松。']
  ],[
    ['chuckle','掩嘴偷笑',2010,'爪背抬到嘴边，肩膀轻颤两下，尾巴跟着摇。'],
    ['wave','歪头招手',2390,'先把手从颊边转出来，露出掌垫，招两下再收回。']
  ],[
    ['stamp','叉腰跺脚',1670,'重心移到另一边，抬脚一跺，领巾和铃铛跟着颤一下。'],
    ['fold','抱臂扭头',2420,'两爪先后叠在胸前，头转开，尾巴不耐烦地一甩。']
  ],[
    ['sigh','垂肩叹气',2990,'吸气时肩膀抬起，呼气时低头垂爪，尾尖最后才落下。'],
    ['fidget','低头搓爪',2740,'缩肩看向爪尖，两只爪子相拢，犹豫地搓几下。']
  ],[
    ['skip','蹬地欢跳',1860,'收爪屈膝，再蹬地举爪。落地时弯腿缓冲，尾巴随后回摆。'],
    ['laugh','捧腹大笑',2520,'先站稳，再捧着肚子笑两声，第二声短一些。']
  ],[
    ['startle','后仰收爪',1440,'两肩一提，双爪弹开，尾巴竖起，往后躲一下再收爪。'],
    ['pat','轻拍胸口',2240,'一只爪子轻拍胸口两下，另一只放松，慢慢缓过劲来。']
  ],[
    ['tremble','抱尾发抖',2270,'屈膝抱紧尾巴，肩和爪子短促地发抖，脚掌不挪动。'],
    ['shelter','躲进尾巴',2720,'把尾尖拉到脸前，缩成一团，从一边小心地探头。']
  ],[
    ['wipe','抬爪拭泪',2560,'侧头抬爪，沿眼角向外擦，低头把手放回去。'],
    ['sob','低头抽泣',2790,'吸气时耸肩，两次抽动后慢慢垂下两爪，尾尖也跟着沉下。']
  ]
];
function gesture(p,n,clip,t){
  const pulse=(a,b)=>arc(t,a,b);
  const hold=(a,b,c,d)=>ease(t,a,b)*(1-ease(t,c,d));
  const beat=(...v)=>keys(t,...v);
  const stroke=(a,b,c,d,delay=.043,bow=3)=>{
    const u=hold(a,b,c,d),v=hold(a+delay,b+delay,c+.58*delay,Math.min(1,d+delay));
    return [u,v,bow];
  };
  const hand=(s,curve,...target)=>{p[s]=morphArm(p[s],target,...curve)};
  const bell=beat(.18,-4,.41,6,.6,-4.6,.79,2.15);
  switch(clip){
    case 'breathe': {
      const air=beat(.37,1,.54,.87,.88,-.11);
      const release=beat(.46,1,.59,.95,.91,-.14);
      p.breath=air;p.curl=-4.3*air;p.dip=-1.8*air;
      p.tilt=1.5*pulse(.2,.93);p.shoulder=-2.3*air;p.nod=2.1*air;
      p.L[0]-=2.9*air;p.L[1]+=1.5*air;p.L[2]-=4.4*release;
      p.R[0]-=2.4*air;p.R[1]+=1.4*release;p.R[2]-=3.2*release;
      p.bell=.46*bell;p.tail=beat(.24,4,.53,-8,.84,1);
      break;
    }
    case 'stretch': {
      const squat=pulse(0,.3), reach=hold(.14,.48,.67,.968), relax=pulse(.71,.98);
      p.curl=12*squat-11*reach+6*relax;p.dip=5*squat-6*reach+3*relax;
      p.breath=1.38*reach;p.shoulder=-7*reach+3.1*relax;p.nod=4*squat-4*reach;
      p.lean=-2*reach;p.tilt=5*reach;p.bell=bell;
      hand('L',stroke(.115,.425,.68,.917,.067,6),194,338,149,50,.94);
      hand('R',stroke(.17,.51,.63,.947,.047,7),185,348,131,48,.8);
      p.L[2]+=beat(.148,-8,.54,9,.68,3,.875,-8);
      p.R[2]+=beat(.186,-7,.58,7,.82,-11,.932,3);
      p.tail=beat(.2,9,.51,-16,.72,-11,.88,6);
      break;
    }
    case 'chuckle': {
      const u=hold(.035,.3,.68,.95), happy=pulse(.15,.45)+.83*pulse(.45,.74);
      p.lean-=2*u;p.tilt+=4*happy;p.nod+=5*u;
      p.curl+=7*u-8*happy;p.shoulder-=7*happy;p.dip-=2*happy;
      hand('L',stroke(.02,.263,.695,.92,.038,-4),218,373,-139,51,0);
      hand('R',stroke(.119,.375,.641,.944,.042,5),214,398,-30,40,0);
      p.L[1]+=4*happy;p.L[2]+=beat(.32,-5,.47,1,.612,-3,.75,1);
      p.R[2]+=beat(.26,-4,.41,6,.57,-3,.71,5,.89,-2);
      p.tail+=beat(.2,21,.38,-9,.58,17,.77,-5,.9,7);p.bell+=bell*1.42;
      break;
    }
    case 'wave': {
      const greet=hold(.016,.28,.75,.986),rock=pulse(.2,.89);
      const wave=beat(.234,5,.36,-19,.48,13,.59,-16,.714,10,.869,-4);
      const elbow=beat(.208,4,.315,-7,.437,6,.554,-6,.68,4,.818,-1);
      p.dx+=6*greet;p.lean-=3*greet;p.tilt+=5*rock;
      p.breath=.76*greet;p.shoulder-=4*rock;p.bell+=bell*1.7;
      hand('L',stroke(.014,.248,.737,.93,.047,11),184,352,151,51,1);
      p.L[0]+=elbow;p.L[1]+=elbow*.56;p.L[2]+=wave;
      p.R[1]+=4*rock;p.R[2]+=9*rock;p.tail+=beat(.24,14,.42,-6,.66,19,.88,-4);
      break;
    }
    case 'stamp': {
      const wind=hold(.03,.29,.34,.54);
      const thud=pulse(.425,.64),rebound=pulse(.58,.86);
      p.dx+=12*wind;p.lean+=2.7*wind-2.3*thud;p.curl+=6*wind+16*thud-4*rebound;
      p.dip+=-2*wind+7*thud-3*rebound;p.nod+=7*thud;
      p.left=26*hold(.11,.3,.355,.473);p.rollL=-12*wind;
      p.shoulder-=6*wind+4*thud;
      p.L[0]-=4*wind-4*rebound;p.L[1]+=3*wind+5*thud;
      p.L[2]+=beat(.34,-11,.55,6,.68,-5,.81,3);
      p.R[0]+=5*wind-4*thud;p.R[1]+=6*thud-3*rebound;
      p.R[2]+=beat(.29,7,.52,-8,.62,6,.75,-2);
      p.tail+=beat(.28,-18,.5,11,.65,16,.86,-1);
      p.bell+=beat(.33,5,.49,-25,.61,17,.76,-3);p.breath+=wind+thud;
      break;
    }
    case 'fold': {
      const u=hold(.06,.38,.74,.97);
      p.lean-=3*u;p.hx-=12*u;p.tilt-=5*u;p.curl+=6*u;p.nod-=4*u;
      hand('L',stroke(.012,.293,.755,.927,.051,8),228,393,-105,54,0);
      hand('R',stroke(.138,.406,.663,.89,.039,9),236,412,-97,52,0);
      p.L[2]+=beat(.32,-4,.54,4,.688,2,.86,6);
      p.R[1]-=5*pulse(.399,.75);
      p.tail+=beat(.31,-7,.49,-25,.61,17,.76,-3);
      p.breath=1-.56*u;p.bell+=bell;break;
    }
    case 'sigh': {
      const air=beat(.23,1,.36,.93,.69,-1,.8,-.9);
      const fall=beat(.318,1,.659,-1,.84,-.75);
      p.breath=air;p.nod+=-6*air;p.tilt+=2.2*pulse(.4,.94);
      p.shoulder-=9*air;p.curl-=10*air;p.dip-=3*air;
      p.L[0]-=5*air;p.R[0]-=4*air;
      p.L[1]+=6*pulse(.35,.96);p.R[1]+=4*pulse(.387,.932);
      p.L[2]-=8*fall;p.R[2]-=7*beat(.34,1,.687,-1,.825,-.84);
      p.drag+=beat(.31,-3,.76,5,.93,1);p.bell+=.76*bell;break;
    }
    case 'fidget': {
      const u=hold(.05,.34,.76,.96);
      const roll=beat(.28,-2,.4,8,.52,-7,.61,6,.7,-7,.84,1);
      p.curl+=4*u;p.tilt-=7*u;p.hx+=6*u;p.nod+=3*u;p.bell+=bell*.8;
      hand('L',stroke(.024,.282,.723,.895,.064,-4),238,395,-63,45,0);
      hand('R',stroke(.08,.327,.783,.952,.038,-2),234,399,-60,45,0);
      p.L[1]+=roll*.55;p.R[1]-=roll*.68;p.L[2]+=roll*.92;p.R[2]-=roll*.86;
      p.L[0]+=roll*.31;p.R[0]-=roll*.24;
      p.drag+=beat(.34,-5,.69,2);break;
    }
    case 'skip': {
      // 蹲下时先把爪背带回胸口。蹬地时领侧伸展，掌心在越过肩高后才完全翻开。
      const down=pulse(0,.325),load=pulse(.551,.842);
      const ready=hold(.018,.171,.212,.354),land=hold(.511,.628,.692,.932);
      const a=clamp((t-.273)/.352),flight=4*a*(1-a);
      p.jump=56*flight;p.curl+=16*down+14*load-5*flight;
      p.dip+=7*down+7*load-3*flight;p.lean-=4*ready+4*land;
      p.dx-=11*ready+10*land+6*flight;p.nod+=5*down-4*flight+6*load;
      p.kick=clamp(p.kick*(1-ready)*(1-land)+.12*flight);
      p.right+=6*flight;p.rollR=13*flight;
      p.shoulder+=5*down-5*flight+5*load;
      hand('L',stroke(.015,.158,.215,.363,.035,6),204,398,-119,39,0);
      hand('R',stroke(.044,.176,.193,.324,.038,4),208,390,-130,40,0);
      hand('L',stroke(.486,.621,.692,.899,.058,7),196,392,-98,39,0);
      hand('R',stroke(.521,.667,.717,.948,.042,5),207,388,-110,41,0);
      p.L[1]-=6*flight;p.L[2]+=beat(.187,-4,.418,-10,.498,4,.685,5,.9,-5);
      p.R[0]-=6*flight;p.R[2]+=beat(.17,4,.379,8,.476,-6,.647,3,.86,-7,.935,3);
      p.tail+=beat(.145,36,.316,-21,.462,41,.608,-22,.737,34,.899,-9);
      p.flick=beat(.134,-13,.228,16,.323,2,.415,-11,.505,18,.634,-15,.773,14,.91,-6);
      p.bell+=beat(.17,-7,.34,5,.6,-14,.75,10,.88,-4);
      break;
    }
    case 'laugh': {
      const u=hold(.035,.295,.715,.977);
      const shake=pulse(.20,.51)+.77*pulse(.46,.766);
      p.kick*=1-u;p.dx-=16*u;p.lean-=4*u;
      p.curl+=7*u+13*shake;p.dip+=3*u+4*shake;p.nod+=7*shake;
      p.shoulder-=8*shake;p.breath=1.4*shake;
      hand('L',stroke(.02,.282,.708,.908,.045,4),222,417,-69,47,0);
      hand('R',stroke(.071,.316,.661,.87,.052,7),223,409,-76,49,0);
      p.L[1]-=5*shake;p.R[1]-=7*shake;
      p.L[2]-=5*shake;p.R[2]+=4*(pulse(.326,.585)+.7*pulse(.563,.802));
      p.tail+=beat(.126,-14,.26,40,.408,-18,.545,37,.675,-12,.795,26,.925,-7);
      p.flick=beat(.107,6,.212,-13,.309,17,.455,-12,.595,15,.713,-11,.849,12,.936,-5);
      p.bell+=1.66*bell;
      break;
    }
    case 'startle': {
      const start=pulse(0,.19),recoil=hold(.087,.231,.364,.72);
      const after=pulse(.46,.862);
      p.curl+=6*start-9*recoil+11*after;p.dip+=3*start-4*recoil+4*after;
      p.hx+=6*recoil;p.lean+=4*recoil;p.dx+=6*recoil;p.tilt-=5*after;
      p.nod+=2*start-5*recoil;p.shoulder-=7*recoil;
      p.left+=14*recoil;p.rollL=-9*recoil;
      hand('L',stroke(.066,.224,.331,.676,.054,5),189,362,150,45,.92);
      hand('R',stroke(.101,.259,.42,.736,.042,7),191,379,140,46,.82);
      p.L[2]+=beat(.21,4,.314,-7,.65,8,.82,-3);
      p.R[2]+=beat(.22,-4,.35,8,.76,-9,.891,5);
      p.tail+=beat(.145,11,.32,-8,.56,24,.73,-5,.9,4);
      p.bell+=beat(.22,-11,.4,12,.56,-7,.76,5);break;
    }
    case 'pat': {
      const u=hold(.031,.286,.75,.95);
      const touch=pulse(.227,.48)+.81*pulse(.5,.76);
      p.tilt+=6*u;p.curl+=11*u;p.dip+=2*u;p.breath=u-touch;
      hand('R',stroke(.068,.347,.724,.906,.054,6),208,401,-14,42,0);
      hand('L',stroke(.019,.229,.739,.922,.046,3),213,397,-119,45,0);
      p.L[0]+=8*touch;p.L[2]+=10*touch;p.L[3]-=3*touch;
      p.bell-=7*touch;p.tail+=16*u;p.shoulder+=4*touch;break;
    }
    case 'tremble': {
      const hug=hold(.02,.24,.73,.978);
      const shake=Math.sin(2*Math.PI*(6*t+.067*Math.sin(8*t)))*hug;
      const pulse2=Math.sin(14*Math.PI*t-.58)*hug;
      p.dx+=2.2*shake;p.tilt+=1.3*pulse2;p.curl+=6*hug+2*shake;
      p.shoulder+=2.6*pulse2;p.dip+=2*hug;p.lean+=shake*.41;
      p.wrapY-=6*hug+3*shake;p.wrapX+=2*pulse2;p.wrapTilt=shake*1.4;
      p.L[0]+=6*hug;p.R[0]+=5*hug;p.L[1]-=6*hug;p.R[1]-=9*hug;
      p.L[2]+=2.4*shake;p.R[2]-=2.7*pulse2;p.L[3]-=4*hug;p.R[3]-=3*hug;
      p.bell+=4*shake;break;
    }
    case 'shelter': {
      const hug=hold(.04,.26,.69,.978),peek=pulse(.37,.899);
      p.curl+=13*hug-7*peek;p.dip+=4*hug;p.shoulder-=6*hug;
      p.hx+=23*peek;p.tilt+=7*peek;p.nod+=6*hug-7*peek;
      p.wrapY+=-42*hug+17*peek;p.wrapX-=14*peek;p.wrapTilt-=7*peek;
      const lead=hold(.02,.224,.658,.957),follow=hold(.057,.289,.715,.986);
      p.L[1]-=28*lead-9*peek;p.R[1]-=32*follow-11*peek;
      p.L[0]-=8*peek;p.R[0]+=10*peek;
      p.lean+=2*peek;p.L[2]-=9*hug+4*peek;p.R[2]-=9*follow-5*peek;break;
    }
    case 'wipe': {
      const wipe=hold(.025,.341,.643,.918),brush=hold(.331,.571,.67,.916);
      p.wiped=hold(.32,.474,.739,.972);
      p.hx-=6*wipe;p.tilt-=4*wipe;p.nod+=7*wipe;p.lean-=2*wipe;
      p.curl+=7*wipe;p.dip+=3*wipe;p.shoulder-=5*wipe;
      hand('L',stroke(.016,.312,.649,.909,.042,8),202,332,-148,54,0);
      p.L[2]-=26*brush;p.L[0]-=10*brush;p.L[1]+=6*brush;
      p.R[2]+=13*wipe;p.R[0]-=5*brush;
      p.drag+=beat(.29,-4,.69,4,.89,-1);p.bell+=bell;break;
    }
    case 'sob': {
      const surge=pulse(.08,.325)+.83*pulse(.345,.554);
      const shiver=pulse(.139,.404)+.78*pulse(.401,.608);
      const settle=pulse(.535,.992);
      p.dip+=-2*surge+4*settle;p.curl+=-7*surge+9*settle;
      p.breath=surge-settle;p.shoulder-=10*surge-3*settle;
      p.nod+=6*surge+8*settle;p.tilt+=4*settle;
      hand('L',[surge,shiver],223,397,-52,43,0);
      hand('R',[shiver,surge],227,395,-47,44,0);
      p.L[2]+=13*settle;p.R[2]+=11*settle;
      p.drag+=beat(.31,-4,.52,-1,.69,5,.9,2);p.bell+=bell;break;
    }
    default: throw new Error('未登记的心情动作 '+clip);
  }
}
Object.assign(X,{feeling,feelingPose,feelingClips,expressionForFeeling,moodPose,morphArm});
})();
