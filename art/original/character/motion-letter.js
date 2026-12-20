//! 序仔捧信。信封以两爪中点为原点，信纸从折页后抽起，目光随纸页抬回。
(() => {
'use strict';
const X=window.XzMotion,{svg,set,pivot,clamp,ease,arc}=X;
function letter(clip='readLetter'){
  const el=svg('g',{'data-notification':clip});
  const rig=new X.FeelingRig(0,0);
  const grip=svg('g',{'data-zone':'mail'});
  rig.hands.before(grip);
  const paper=new X.Piece(grip,X.prop('islandLetter'));
  const swaps=['mailToHorn','hornToMail','mailToClock','clockToMail'];
  const pair=swaps.includes(clip);
  const other=pair?(clip.toLowerCase().includes('horn')?X.notify('raise'):X.timerAlarm('clockUp')):null;
  const show=element=>{if(element.parentNode!==el)el.replaceChildren(element)};
  let neutral;
  function render(t){
    let lift=1;
    if(pair){
      const u=clip.startsWith('mail')?t:1-t;
      if(u>=.42){show(other.el);other.render(clamp((u-.42)/.58));return}
      lift=1-u/.42;t=0;
    }else if(clip==='letter'){
      const at=t*5130;
      lift=clamp(Math.min(at/1050,(5130-at)/880));
      t=clamp((at-1050)/3200);
    }else if(clip==='letterUp'||clip==='letterDown'){
      lift=clip==='letterUp'?t:1-t;t=0;
    }
    if(lift<=0){neutral??=new X.Actor(0);show(neutral.el);return}
    show(rig.el);
    const p=X.moodPose(0),held=X.moodPose(0),u=ease(lift),beat=t*2*Math.PI;
    const read=arc(t,.02,.375),offer=arc(t,.32,.655),yes=arc(t,.62,.78)+.55*arc(t,.78,.92);
    const sway=Math.sin(beat),warm=1-Math.cos(beat),delay=arc(lift,0,.96);
    p.lean=u*(2.2-3.1*sway);p.hx=u*(-4-3.2*sway+3*offer);
    p.tilt=u*(-4-4*read+5*offer);p.nod=u*(8*read+5*yes-5*offer)+delay*4;
    p.curl=u*(5*read+3*yes-4*offer)+delay*8;p.dip=u*(3*read-5*offer)+delay*3;
    p.shoulder=u*(4*read-4*offer)-delay*3;p.stance=3*u;
    p.right=3*offer;p.rollR=4*offer;p.tail=u*(9+12*Math.sin(beat*1.0)+4*offer);
    p.bell=u*(6*sway+5*yes);p.flick=u*(4+6*sway);p.fluff=.25*u;
    const size=.57+.52*u+.1*offer,x=298+u*(6+8*sway),y=474-u*(37+6*read+14*offer-3*yes);
    const tilt=u*(4-6*sway+2*yes);
    X.sceneArt.holdBoth(held,x,y,tilt,76*size,1);
    for(const side of ['L','R'])p[side]=X.morphArm(p[side],held[side],u,ease(lift,.12,.94),9);
    rig.draw(p,t);
    const f=rig.face.parts;
    for(const i of [-1,1]){
      const k=i<0?'L':'R';
      X.blinkEye(f['eye'+k],u*Math.max(arc(t,.245,.306),arc(t,.724,.803)));
      X.rotateEar(f['ear'+k],u*(i*5*read-i*6*offer+Math.sin(beat*2+i*.6)*3));
    }
    f.tuft.turn(u*(5*yes+5*sway),.48,.77);
    f.mouth.turn(0,.5,.5,0,u*(1+read),1+.09*offer,1+.22*offer);
    set(grip,'transform',rig.hands.getAttribute('transform'));
    paper.pose(pivot(0,0,tilt,size,size,x,y),ease(lift,.1,.62));
    paper.detail('slip','translate(0 '+(22*(1-u)+3*read-10*offer-2*warm)+')');
    for(const glint of paper.details('spark'))set(glint,'opacity',u*(.18+.82*offer+.20*yes));
  }
  return {el,render,viewBox:pair?X.callView:X.feelingView};
}
Object.assign(X,{letter});
})();
