//! 番茄到点。肩、肘、两只爪的握点和钟壳共用一组坐标，双铃和指针在其内部振动。
(() => {
'use strict';
const X=window.XzMotion;
const {svg,set,clamp,ease,arc,move,mul,matrix,pivot}=X;
function timerAlarm(clip='timerAlarm'){
  const el=svg('g',{'data-notification':clip});
  const rig=new X.FeelingRig(0,0);
  el.append(rig.el);
  const grip=svg('g',{'data-zone':'clock'});
  rig.hands.before(grip);
  const clock=new X.Piece(grip,X.prop('tomatoAlarm'));
  const rays=clock.details('chimes');
  const transfer=clip==='clockToHorn'||clip==='hornToClock';
  const horn=transfer?X.notify('raise'):null;
  // 在双爪放下时换道具。同一帧只挂载一个角色，退回跟随的端点直接使用正面母稿。
  let neutral;
  function show(part){
    if(part.parentNode!==el)el.replaceChildren(part);
  }
  function render(t,live){
    let lift=1;
    if(transfer){
      const q=clip==='clockToHorn'?t:1-t;
      const first=q<=.4;
      if(!first){
        show(horn.el);
        horn.render(clamp((q-.4)/.6));return;
      }
      lift=1-q/.4;t=0;
    }else if(clip==='clockUp'||clip==='clockDown'){
      lift=clip==='clockUp'?t:1-t;t=0;
    }else if(live)lift=clamp(live[0]);
    if(lift<=0){
      neutral??=new X.Actor(0);
      show(neutral.el);
      return;
    }
    show(rig.el);
    const u=ease(lift),p=X.moodPose(0);
    const beat=t*2*Math.PI;
    const sway=Math.sin(beat),ring=Math.sin(beat*8);
    // 一大一小两次蹬地。预蹲、离地和落地分别驱动肩颈、脚掌与尾尖。
    const jump=(a,b)=>{const r=clamp((t-a)/(b-a));return 4*r*(1-r)};
    const big=jump(.105,.35),little=jump(.527,.721);
    const air=big+.66*little;
    const land=arc(t,.003,.133)+.93*arc(t,.32,.46)+.64*arc(t,.46,.55)+.69*arc(t,.693,.83);
    const jingle=.48+.52*(arc(t,.055,.436)+arc(t,.487,.858));
    const wobble=jingle*ring;
    p.jump=27*air*u;
    p.curl=u*(15*land-4*air);p.dip=u*(5*land-2*air);
    p.lean=u*(2.1*sway+1.4*wobble);p.hx=-3*u*sway;
    p.shoulder=u*(4.1*land-4.7*air);
    p.tilt=u*(-4*sway+1.8*wobble);p.nod=u*(5*land-4*air);
    p.stance=u*(4+3*land);p.left=7*little*u;p.right=8*big*u;
    p.rollL=-9*little*u;p.rollR=11*big*u;
    p.tail=u*(17*Math.sin(beat*2-.7)+7*sway-9*air);
    p.flick=u*7*Math.cos(beat*2);p.fluff=.35*u;
    p.bell=u*(14*Math.sin(beat*4-.61)-3*sway);
    const x=296+u*(10*sway+4*wobble),y=459-u*(38+12*air+6*wobble-4*land);
    const angle=u*(5*sway+8*wobble);
    const size=.60+.45*u;
    const held=X.moodPose(0);
    X.sceneArt.holdBoth(held,x,y,angle,67*size,1);
    for(const side of ['L','R'])p[side]=X.morphArm(p[side],held[side],u,ease(lift,.1,1),6);
    rig.draw(p,t);
    const face=rig.face.parts;
    for(const dir of [-1,1]){
      const side=dir<0?'L':'R';
      X.blinkEye(face['eye'+side],u*Math.max(arc(t,.344,.422),arc(t,.72,.79)));
      X.rotateEar(face['ear'+side],u*(-dir*7*land+3*wobble+dir*4*air));
    }
    face.tuft.turn(u*(6*wobble+7*air),.5,.79);
    face.mouth.turn(0,.5,.41,0,1.5*air*u,1+.16*air*u,1+.37*air*u);
    set(grip,'transform',rig.hands.getAttribute('transform'));
    clock.pose(pivot(0,0,angle,size,size,x,y),ease(lift,.11,.63));
    const bell=16*jingle*Math.sin(beat*12);
    clock.detail('bellLeft','rotate('+bell+' -38 -49)');
    clock.detail('bellRight','rotate('+(-bell)+' 38 -49)');
    clock.detail('hands','rotate('+(wobble*14)+' 0 6)');
    clock.detail('crown','rotate('+(-wobble*9)+' 0 -50)');
    for(const e of rays){
      set(e,'opacity',u*(.12+.88*jingle)*(.55+.45*Math.cos(beat*10)));
      set(e,'transform',matrix(pivot(0,0,0,1+.075*wobble,1+.04*wobble)));
    }
  }
  return {el,render,viewBox:transfer?X.callView:X.feelingView};
}
Object.assign(X,{timerAlarm});
})();
