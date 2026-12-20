//! 拖回小窗。用同一套前、侧、半背和背面关节转向门帘，按实装帘缝宽度摆放腕爪。
(() => {
'use strict';
const X=window.XzMotion;
const {svg,set,arc,mix,ease,clamp,pivot}=X;
const {TaskActor,stance,pose,steps,reach,shoulderAt}=X.sceneArt;

function pullHome(){
  const el=svg('g',{'data-home':'climb','stroke-linecap':'round','stroke-linejoin':'round'});
  const travel=svg('g',{'data-home':'turn'},el),actor=new TaskActor(travel);
  set(actor.floor,'opacity',0);
  const toLeft=new X.Track('tail',X.model(0),X.model(25));
  actor.seat.before(toLeft.el);
  function render(t,live=[]){
    const [open=ease(t,.43,.574),dir=1,breath=0]=live;
    const p=stance();
    p.chair=0;p.exit=0;p.order=['back','back'];
    // 正面先迈向来路的反侧。在左右侧视图重合处翻转局部坐标，尾巴不在起步时换边。
    const first=t<.210;
    const face=dir<0 && !first?-1:1;
    const side=dir<0&&first?-1:1;
    const u=first?clamp(t/.210):clamp((t-.210)/.217);
    const foot=first?steps(p,u,[0,0],[0,2*side],2,dir<0?1:0):steps(p,u,[0,2],[0,4],2,1);
    const turn=Math.abs(p.yaw),kneel=arc(t,.357,.55);
    const gather=ease(t,.39,.50);
    const haul=ease(t,.60,.801),vault=arc(t,.592,.849),inside=ease(t,.745,.989);
    const dip=arc(t,.532,.686),tail=arc(t,.695,.985);
    const lean=arc(t,.14,.35)*side;
    p.lean=2.7*lean-3.5*open+4.7*vault;
    p.tilt+=3.4*lean-6*kneel+5*open-4*vault;
    p.nod+=10*kneel+11*dip-14*vault+11*inside+1.5*breath;
    p.hx=3*lean;
    p.blink=arc(t,.033,.128);
    p.gazeX=dir*6*arc(t,0,.205);
    p.gazeY=-4*arc(t,.06,.27);
    p.curl=7*kneel+19*dip+9*inside;
    p.shoulder=-6*gather-12*vault;
    p.tail+=6*lean-13*kneel-12*gather-19*vault+37*tail+3*breath;
    // 拉帘时尾巴垂到后腿旁，给前爪让出帘脚，蹬腿时再向上卷。
    const trailing=ease(t,.315,.451)*(1-ease(t,.69,.902));
    if(trailing){
      const {at}=X.feelingMatrices(p);
      p.tailPose=X.mul(at(268,472,p.tail,12*trailing,-5*trailing),pivot(268,472,0,1-.14*trailing,1-.11*trailing));
    }
    p.bell+=-5*lean;
    p.earL=-4*lean-6*kneel+13*vault-3*tail-1.6*breath;
    p.earR=4*lean+5*kneel-10*vault+5*tail+1.6*breath;
    // 远臂先转到胸后。转成背面后两侧爪尖从肩外伸出，沿帘脚分开再压住窗沿。
    p.expose=[1-ease(turn,side<0?.48:2.08,side<0?1.62:2.96),
              1-ease(turn,side<0?2.08:.48,side<0?2.96:1.62)];
    for(const i of [0,1]){
      const sign=i?1:-1,shoulder=shoulderAt(p,i);
      const take=ease(t,.295+.024*i,.429+.012*i);
      const plant=ease(t,.565+.032*i,.689+.02*i);
      const letGo=ease(t,.742+.038*i,.888+.012*i);
      const x=mix(shoulder+sign*(13+foot*(i?9:-9)),296+sign*(130+53*open-19*plant-55*letGo),take);
      const y=mix(442+sign*foot*8,343-34*open+69*plant+32*letGo,take);
      reach(p,i,x,y,sign*(12+8*take),8*take);
      const kick=arc(t,.580+.069*i,.811+.061*i);
      p.feet[i].lift+=54*kick+19*inside;
      p.feet[i].roll+=sign*(18*kick+6*inside);
      p.feet[i].x+=sign*(10*kick-18*inside);
    }
    actor.draw(p);
    // 左转时尾巴仍然在画面的右侧。跨过半侧镜像稿，避免尾尖从身体两边跳来跳去。
    const forward=dir<0&&first;
    X.visible(actor.tail.el,!forward);
    X.visible(toLeft.el,forward);
    if(forward){
      const v=ease(u,.035,1),q=X.box(toLeft.s,toLeft.d,v);
      toLeft.render(v,{...q,t:v,angle:6*arc(u),px:391,py:467});
    }
    const scale=1-.365*ease(t,.092,.438)-.198*haul-.219*inside;
    const y=32*ease(t,.19,.44)+10*dip-22*vault-25*ease(t,.657,.85);
    pose(travel,pivot(300,300,0,scale*face,scale*(1-.046*dip+.076*vault),0,y));
    // 根节点在完全透明的一帧仍须交付给桌面，下一拍才能确认已进洞。
    set(travel,'opacity',1-ease(t,.827,.99));
  }
  return {el,render};
}
// 第二次喊它回家。手腕错开贴住，前臂随肩膀合拢，低头时眼睛还在看着自己的爪子。
function shyHome(){
  const rig=new X.FeelingRig(0,0),f=rig.face.parts,el=rig.el;
  const lip=svg('path',{'data-drawing':'委屈的小嘴',fill:'#432a26',
    d:'M280 294C286 284 300 280 313 292Q314 296 310 295Q298 288 283 296Q279 297 280 294Z'},rig.head);
  const {hold}=X.sceneArt;
  set(el,'data-home','shy');
  function render(t){
    const p=X.moodPose(0);
    const down=hold(t,.012,.285,.81,.993);
    const reach=hold(t,.112,.326,.775,.994);
    const rub=hold(t,.292,.385,.685,.792);
    const phase=(t-.294)*Math.PI*10;
    const brush=Math.sin(phase)*rub,rock=Math.cos(phase)*rub;
    const sigh=arc(t,.678,.932);
    p.curl=9*down+4*sigh;
    p.shoulder=3*down-2*rock;
    p.stance=3*reach;
    p.lean=1.3*down-.75*brush;
    p.tilt=-5*down+1.2*rock+2.8*sigh;
    p.nod=22*down+3.3*sigh+.9*rock;
    p.hx=-3*down;
    p.breath=1.6*sigh;
    p.tail=22*down+9*sigh-2.4*rock;
    p.bell=3.6*brush+6*down-3.2*sigh;
    for(const [i,key] of ['L','R'].entries()){
      const sign=i?1:-1;
      const close=hold(t,.104+i*.037,.308+i*.024,.765+i*.029,.985);
      p[key]=[210+15*close-6*arc(t,.09,.31)+sign*1.75*rock,
        399+6*close+sign*(.9*close+6.8*brush),-9-79*close+sign*(5.4*brush+1.1*close),
        43+7*close,.06*close];
    }
    rig.draw(p,0);
    // 低头时下颌内收、耳尖稍垂。眨眼短，余下时间能看到视线落在爪尖。
    pose(rig.face.el,pivot(294,295,0,1,1-.063*down,0,-3*down));
    const close=clamp(.35*down+.7*arc(t,.071,.29)+.66*arc(t,.69,.872));
    for(const [i,key] of ['L','R'].entries()){
      const sign=i?1:-1;
      X.rotateEar(f['ear'+key],20*down+.6*rock+5*sigh);
      const eye=f['eye'+key];
      eye.turn(0,.5,.5,0,6.5*down);
      X.look(eye,-sign*2.7*down,7.5*down);
      X.blinkEye(eye,close);
      f['spot'+key].turn(sign*15*down,.5,.5,0,3.1*down);
    }
    f.tuft.turn(8*down-2*rock,.5,.95);
    f.mouth.pose(pivot(297,288,0,1-.5*down,1-.8*down),1-ease(down,.15,.51));
    set(lip,'opacity',ease(down,.25,.56));
    pose(lip,pivot(297,288,0,1-.15*sigh,1,0,-2*down));
  }
  return {el,render};
}
Object.assign(X,{pullHome,shyHome});
})();
