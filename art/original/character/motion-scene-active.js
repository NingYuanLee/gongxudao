//! 俯卧游水与骑行。运动中有固定水线或踏板约束，爪尖不跟随肩膀作机械平移。
(() => {
'use strict';
const X=window.XzMotion;
const {svg,set,move,pivot,point,mix,mul,ease,arc,clamp,visible,model,Piece}=X;
const {group,pose,place,item,wave,hold,bounce,release,settle,shadow,divided}=X.sceneArt;
const tau=Math.PI*2;
const shift=(p,t)=>p.exit?1-ease(p.exit,.052,t):1;
// 俯泳的水线固定在池面。前爪在水下往后推，换气先仰头、再张嘴，入水前闭合。
function breathing(actor){
  const lips=group(actor.face.el,'lips');
  const mouth=svg('path',{fill:'#642d2a',stroke:'#39241d','stroke-width':2.6},lips);
  const tongue=svg('path',{fill:'#fc8f7c'},lips);
  const base=X.baseModel(17).mouth;
  actor.afterFace=({tracks,el},p)=>{
    const {wet,open}=p;
    if(lips.parentNode!==el)el.append(lips);
    const tuft=tracks.tuft;
    if(tuft){
      // 呆毛贴着浸湿的前额，出水时才舒开。耳尖仍有各自的摆角。
      const {x,y,h}=tuft.pose;
      pose(tuft.el,pivot(x,y+h*.42,-18*wet,1-.23*wet,1-.79*wet));
    }
    if(tracks.mouth)visible(tracks.mouth.el,open<=.006);
    visible(lips,open>.006);
    if(open<=.006)return;
    pose(lips,move(base.x-6*open,base.y+open));
    const w=9+3*open,h=2+14*open;
    set(mouth,'d','M'+[-w,-1]+'Q'+[-w*.22,5-12*open,w-4*open,-4]+'Q'+
      [w+2*open,-3,w,h*.28]+'C'+[w-1,h*.78,w*.18,h,-2,h]+
      'Q'+[-w,h-.4,-w,-1]+'Z');
    set(tongue,'d','M-8 10Q-3 5.4 6 9.7Q3 14 -2 14Q-7 14 -8 10Z');
    pose(tongue,pivot(0,0,0,open,open));
  };
}
X.sceneJobs.swim=(actor,far,spark)=>{
  const pool=divided(far,spark,'wake');
  const id=X.newId();
  const below=svg('rect',{x:-200,y:-140,width:1000},svg('clipPath',{id},actor.el));
  set(actor.el,'clip-path','url(#'+id+')');
  const kicks=[actor.backLeg,actor.leg].map(node=>new Piece(node,X.prop('scene-reclineLeg')));
  const splashes=Array.from({length:8},()=>item(spark,'drop'));
  const eddies=Array.from({length:4},()=>{
    const wave=group(spark,'wave');
    svg('path',{d:'M-48 1Q-20 17 16 10T52 -3',fill:'none',stroke:'#439bb4','stroke-width':4},wave);
    svg('path',{d:'M-30 0Q-8 9 15 4M22 3L28 1',fill:'none',stroke:'#f1fff6','stroke-width':6},wave);
    return wave;
  });
  const bubbles=Array.from({length:4},()=>svg('circle',{r:6,fill:'#b8eeee',stroke:'#fbfff4',
    'stroke-width':2.6,'data-drawing':'换气水泡'},spark));
  breathing(actor);
  return(p,t,b)=>{
    const lap=b?1:2,stroke=t*lap*tau,glide=bounce(t,1);
    const breathe=p.exit?ease(p.exit,.007,.307):b?hold(t,.115,.395,.573,.893):0;
    const bob=bounce(t,lap*2),surge=Math.sin(stroke);
    const water=354+5*bob;
    p.yaw=p.tailYaw=2;p.headYaw=1+ease(breathe,.04,.74);p.order=['front','back'];p.chair=1;
    p.travel=-38+76*glide;p.dx=-112;p.dip=mix(81,-64,breathe)-5*bob;
    p.lean=76+2*surge-6*breathe;p.curl=6+8*bob;
    p.tilt=-p.lean+1-16*breathe;p.hx=27+5*surge;
    const neck=point(X.feelingMatrices(p).body,294,311);
    p.nod=water+186-205*breathe+6*surge-neck[1];
    p.blink=Math.max(p.blink,hold(breathe,.025,.18,.75,.999),.65*arc(t,.78,.906));
    p.gazeY=2-5*breathe;p.gazeX=4;p.earL=5*surge-4*bob;
    p.earR=-6*surge+2*bob;p.bell=-15+6*surge;
    p.open=b?hold(t,.31,.405,.549,.676):0;
    settle(p);
    const k=p.chair,rise=ease(p.exit,.194,.789),fade=1-ease(p.exit,.657,.886);
    p.wet=(1-breathe)*k;
    p.hideFeet=k>.57;
    const level=mix(water,574,rise);
    set(below,'height',level+140+mix(44,8,rise)+64*(1-fade));
    pool(298,level,0,1.13-.42*rise,1.45-1.14*rise,fade);
    const {body,at,arms}=X.feelingMatrices(p),tips=[];
    for(const [i,sign] of [-1,1].entries()){
      const phase=stroke+i*Math.PI;
      const pull=Math.sin(phase),reach=Math.cos(phase);
      const sx=X.sceneArt.shoulderAt(p,i);
      const [baseX,baseY]=point(arms,sx,357);
      const x=baseX+97*reach,y=baseY+49*pull;
      const r=(38-22*Math.abs(reach))/Math.hypot(x-baseX,y-baseY);
      const bx=-(y-baseY)*r,by=(x-baseX)*r;
      release(p,i,x,y,arms[0]*bx+arms[1]*by,arms[2]*bx+arms[3]*by);
      const kick=Math.sin(2*stroke)*sign,roll=-14+14*sign*Math.sin(2*stroke-.32);
      const [hipX,hipY]=point(body,i?258:246,i?489:498);
      const w=(i?.743:.683)*(.947+.053*kick);
      const m=mul(place(hipX,hipY,roll,-w,i?.7:.648),move(45,0));
      kicks[i].pose(m,ease(k,.57,.949));
      tips.push(point(m,139,-41));
    }
    if(k>.001){
      const anchor=at(231,473,(-22+7*breathe)*k-4*surge,-8*k,-18*k);
      p.tailPose=mul(anchor,pivot(231,473,0,1-.094*k,1-.063*k));
    }
    // 耳根的涟漪随头前进，后脚打出的水花沿相反方向散开。
    eddies.forEach((el,i)=>{
      const u=(lap*t*2+i*.5)%1,front=i>1;
      const x=(front?324+123*(i-2)+5*surge:224-148*u)+p.travel;
      pose(el,place(x,level+(front?4+10*(i-2):13+19*i),front?-4:2,front?.9:.32+.91*u,1));
      set(el,'opacity',fade*(1-rise)*(front?1-.77*breathe:.95*arc(u)));
    });
    bubbles.forEach((el,i)=>{
      const u=(lap*t*2+.255*i)%1;
      pose(el,place(558-33*u+p.travel+10*(i%2),level+5-45*u*u,0,.48+.63*u));
      set(el,'opacity',fade*arc(u)*(1-breathe));
    });
    splashes.forEach((paint,i)=>{
      const u=(t*lap*2+i*.179)%1;
      const foot=i<4,x=(foot?tips[i%2][0]+17:534+11*surge)+p.travel;
      const h=foot?32+12*i:24+12*(i-4);
      paint(x+(foot?-1:1)*(30*u+10*(i%3)),level-4-h*4*u*(1-u),
        (foot?-1:1)*(19-41*u),.54,.61,arc(u)*fade*(1-rise)*(foot?1-.62*breathe:(.43+.57*bob)*(1-breathe)));
    });
  };
};
// 鞍座中心在 (240,397)，短曲柄与车架母稿同轴。松开胯侧笔锋，膝头随受力方向出轮廓。
const crankX=310,crankY=426,crankRadius=20;
function pedallingThigh(root,near){
  const thigh=new Piece(root,X.prop('scene-haunch'));
  const art=thigh.inline();
  // 大腿的近髋端顺着臀毛消隐，膝盖的弧线朝前。保留屈膝原画的底色、水彩笔触和毛束。
  const contour=art.querySelector('path[fill="#0b3535"]');
  set(contour,'d','M-29 -47C-1 -65 30 -50 41 -31Q61 -8 55 17Q52 31 40 38Q60 12 44 -16L43 -11'+
    'Q37 -25 30 -28L33 -32Q13 -54 -13 -49Z M-50 25Q-35 45 -9 44L-15 39Q7 46 27 40Q12 52 -18 48Q-40 43 -50 25Z');
  return (hx,hy,kx,ky)=>{
    const angle=Math.atan2(ky-hy,kx-hx)*180/Math.PI;
    thigh.pose(place(mix(hx,kx,.55),mix(hy,ky,.55),angle,near?.886:.805,near?.686:.627));
  };
}
// 脚掌保留全侧原画的趾端，压进小腿的旧上沿裁去。脚跟沿着弯曲的小腿直接接进膝窝。
function ridingCalf(root,foot,near){
  const ankle=group(root,'ankle');
  const paw=foot.inline(),id=X.newId(),clip=svg('clipPath',{id},foot.el);
  svg('path',{d:'M-52 -29Q-12 -35 49 -28V13H-52Z'},clip);
  set(paw,'clip-path','url(#'+id+')');
  const fill=X.artSource(X.prop('scene-haunch')).querySelector('path').getAttribute('fill');
  const fur=svg('path',{fill},ankle);
  const under=svg('path',{fill:'#195548',opacity:near?.26:.5},ankle);
  const light=svg('path',{fill:'#c4edc2',opacity:.36},ankle);
  const rim=svg('path',{stroke:'#0b3535','stroke-width':4.8,fill:'none'},ankle);
  return (x,y,angle,kx,ky)=>{
    const size=foot.p.w/69;
    pose(ankle,place(x,y,angle,size,1));
    const a=angle*Math.PI/180,c=Math.cos(a),s=Math.sin(a);
    const u=((kx-x)*c+(ky-y)*s)/size;
    const v=Math.min(-44,(ky-y)*c-(kx-x)*s);
    const d=Math.hypot(u+9,v+27),nx=26*(-27-v)/d,ny=26*(u+9)/d;
    const l=[u-nx,v-ny],r=[u+nx,v+ny];
    const back='M-33 -24Q'+[mix(-35,l[0],.13),mix(-30,l[1],.59),...l];
    const front='Q'+[mix(17,r[0],.32),mix(-30,r[1],.62),17,-28];
    const cap='Q'+[u+ny*1.4,v-nx*1.4,...r];
    const ridge='L11 -30L7 -25L3 -28L-6 -22L-8 -27L-16 -24L-15 -29L-25 -23L-24 -26L-31 -22Z';
    set(fur,'d',back+cap+front+ridge);
    set(under,'d',back+'L'+[u,v]+'Q'+[mix(-9,u,.39),mix(-29,v,.5),-11,-26]+'L-16 -24L-15 -29L-27 -23Z');
    set(light,'d','M'+r+front+'L8 -36L9 -31Q'+[mix(11,r[0],.23),mix(-33,r[1],.62),...r]);
    set(rim,'d',back+cap+front);
  };
}
function cyclist(actor,parent,near){
  const root=group(parent,near?'legNear':'legFar');
  const rod=svg('g',{'data-track':near?'crankNear':'crankFar'},root);
  const crank=svg('path',{fill:'none',stroke:'#183b3b','stroke-width':13},rod);
  const axle=svg('path',{fill:'none',stroke:'#aececb','stroke-width':6},rod);
  const pedal=svg('g',{'data-track':near?'pedalNear':'pedalFar'},root);
  svg('rect',{x:-33,y:-1,width:65,height:13,rx:5,stroke:'#183b3b','stroke-width':4,fill:'#9b5948'},pedal);
  svg('path',{d:'M-12 6H14',stroke:'#ffcf5a','stroke-width':4},pedal);
  const name=near?'footL':'footR',i=near?0:1;
  const leg=svg('g',{'data-seated-foot':name},root),art=svg('g',{},leg);
  const foot=new Piece(art,model(17)[name]);
  const lower=ridingCalf(art,foot,near);
  const thigh=pedallingThigh(art,near);
  let unfold;
  const cover=near&&X.sceneArt.kneeCover(actor,leg);
  return(p,a,alpha,rise)=>{
    const c=Math.cos(a),s=Math.sin(a);
    const x=crankX+crankRadius*c,y=crankY+crankRadius*s;
    const angle=3+7*c+5*rise;
    const [hipX,hipY]=point(X.feelingMatrices(p).body,(near?258:276)+7*rise,483+14*rise);
    const drive='M'+[crankX,crankY]+'L'+[x,y];
    set(crank,'d',drive);set(axle,'d',drive);
    pose(pedal,place(x,y,angle));
    set(rod,'opacity',alpha);set(pedal,'opacity',alpha);
    // 脚先从脚蹬抬起，腿的实色和车架的淡出互不影响。收膝期间按同一脚跟求膝窝和落点。
    const end=near?.535:.496,u=ease(p.exit,near?.183:.157,end);
    (p.toeTurn ||= [])[i]=ease(p.exit,end,end+.165);
    visible(leg,u<1);
    if(u>=1){
      if(near)cover(1,0,0);
      return;
    }
    (p.seated ||= [])[i]=(cx,cy,roll)=>{
      const tx=mix(x,cx,u),ty=u?mix(y-2-p.seatDip,cy-p.dip,u)+p.dip-10*arc(u):y-2;
      const a=mix(angle,roll,u);
      const [ax,ay]=point(place(tx,ty+2,a),-11,-32);
      const ux=ax-hipX,uy=ay-hipY,d=Math.max(1,Math.hypot(ux,uy));
      const offset=Math.sqrt(Math.max(10**2,57**2-(d*.5)**2))*(1-.81*u);
      const kx=(hipX+ax)/2+uy/d*offset,ky=(hipY+ay)/2-ux/d*offset;
      const f=foot.p;
      foot.pose(pivot(f.x,f.b,a,1,1,tx-f.x,ty-f.b));
      lower(tx,ty,a,kx,ky);
      thigh(hipX,hipY,kx,ky);
      if(near)cover(ease(u,.15,.868),tx,ty);
      const flip=ease(u,.59,.995);
      if(flip&&!unfold)unfold=X.sceneArt.unfoldToe(leg,art,i);
      unfold?.(flip,tx,ty,a);
    };
  };
}
X.sceneJobs.cycle=(actor,far,spark)=>{
  const low=group(actor.seat,'bicycle');
  const wheels=[item(low,'wheel'),item(low,'wheel')];
  const distant=cyclist(actor,low,false);
  const frame=divided(low,actor.near,'cycle');
  const hip=group(actor.leg,'legRoot');
  svg('path',{fill:'#377b69',d:'M251 530Q289 524 314 526Q284 552 251 530Z'},hip);
  svg('path',{fill:'none',stroke:'#0b3535','stroke-width':5.5,d:'M249 531Q280 546 313 527'},hip);
  const near=cyclist(actor,actor.leg,true);
  const lines=Array.from({length:5},()=>svg('path',{
    fill:'none',stroke:'#73b6ad','stroke-width':4,'data-drawing':'疾行线'},far));
  const marks=[shadow(far,153,49),shadow(far,458,49)];
  return (p,t,b)=>{
    const sprint=b?hold(t,.066,.309,.671,.947):0;
    const laps=b?3*t-.149*Math.sin(t*tau):2*t;
    const a=laps*tau,beat=Math.sin(a),sway=(1-Math.cos(2*a))/2;
    p.yaw=p.headYaw=p.tailYaw=2;p.chair=1;
    p.travel=-2+21*wave(t)+27*sprint;p.order=['front','back'];
    const rise=b?hold(t,.087,.291,.711,.93):0;
    p.dx=-34+11*rise+(2+2*rise)*beat;
    p.dip=-135+1.9*sway-(44+5*sway)*rise;p.curl=26+1.6*sway-12*rise;
    p.lean=14+24*sprint+(1.2+1.4*sprint)*beat;p.tilt=-9-12*sprint;
    p.nod=6+2*sway+9*sprint;p.hx=-12*sprint;p.gazeX=7;p.gazeY=3-4*sprint;
    p.tail+=3+6*beat-12*sprint;p.bell-=13+6*beat;
    settle(p);
    const alpha=shift(p,.56);
    const rotation=720*laps;
    const hinge=place(300,473);
    frame(300,473,0,1,1,alpha);
    wheels.forEach((wheel,i)=>{
      const [x,y]=point(hinge,i?158:-147,i?6:5);
      wheel(x,y,rotation,1,1,alpha);
      set(marks[i],'cx',x+p.travel);set(marks[i],'opacity',.18*alpha);
    });
    pose(hip,X.feelingMatrices(p).body);set(hip,'opacity',1-ease(p.exit,.22,.392));
    distant(p,a+Math.PI,alpha,rise);near(p,a,alpha,rise);
    // 髋部上移，肩膀向前压，双肘随身体前倾弯曲。两只掌心仍各自贴着握把。
    release(p,1,...point(hinge,156,-193),-14,22);
    release(p,0,...point(hinge,105,-178),-7-12*sprint,29-18*sprint);
    lines.forEach((line,i)=>{
      const u=(t*3+.29*i)%1;
      const x=92+27*(i%3)-86*u+p.travel;
      set(line,'d','M'+[x,246+i*42]+'h'+[26+23*sprint]);
      set(line,'opacity',arc(u)*(.29+.63*sprint)*alpha);
    });
  };
};
Object.assign(X.sceneLayers,{'scene-cycle-front':'近侧车把端帽',legNear:'近侧蹬踏',legFar:'远侧蹬踏',legRoot:'臀腿交界',bicycle:'车架与车轮',
  pedalNear:'近侧脚踏',pedalFar:'远侧脚踏',crankNear:'近侧曲柄',crankFar:'远侧曲柄'});
})();
