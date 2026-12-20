//! 消息通知。喇叭、腕部、嘴形由同一握点驱动；喊话停留按实时计算。
(() => {
'use strict';
const X=window.XzMotion;
const {svg,set,model,prop,Piece,Track,mix,ease,arc,clamp,move,mul,pivot,point,matrix,keys}=X;
const callView='0 -6 862 610';
const raiseMs=1050, holdMs=3200, lowerMs=880;
const raised=[386,354];
// 从垂手到握筒：爪尖滚过手腕，不能在腕部的两端同时出现两片白毛。
function rollingPaw(arm){
  const {a,b,el}=arm.skin;
  const start=a.copy.querySelector('[data-base]'),end=b.copy.querySelector('[data-base]');
  const last=end.parentNode.parentNode.lastElementChild;
  const old=start.nextElementSibling;
  const seams=start.parentNode.nextElementSibling.nextElementSibling;
  const palm=svg('g',{'data-detail':'rolling-paw'},a.el.parentNode);
  svg('path',{fill:last.firstElementChild.getAttribute('fill'),
    d:'M-33 -6Q-32 -20 -19 -21L-20 -24L-13 -19L-10 -23L-3 -20L1 -25L8 -20L9 -23L16 -18Q31 -20 32 -6C34 7 27 22 18 23L18 19L10 22L7 18L2 22L-5 17L-9 20L-16 17Q-30 18 -33 -6Z'},palm);
  svg('path',{fill:'#fffdef',opacity:.65,
    d:'M-24 -9Q-12 -22 -2 -12L-6 -14Q-17 -13 -24 -2ZM8 -10Q21 -17 25 -4L17 -9L17 -6Z'},palm);
  const toes=svg('path',{fill:'#c28543',opacity:.6,
    d:'M-12 24Q-7 21 -9 10Q-4 17 -7 23ZM9 24Q14 20 9 10Q16 17 14 23Z'},palm);
  return (t,r)=>{
    const u=ease(t,.09,.885);
    const alpha=ease(t,.055,.22)*(1-ease(t,.81,.98));
    set(old,'opacity',1-ease(t,.13,.29));
    set(seams,'opacity',1-ease(t,.11,.23));
    set(last,'opacity',ease(t,.73,.9));
    set(palm,'opacity',alpha);
    set(palm,'transform','translate('+(r.x+5+6*arc(t))+' '+(r.y+r.h*mix(.34,-.269,u))+') scale('+(r.w/69)+' 1)');
    set(toes,'transform','scale(1 '+(1-2*u)+')');
  };
}
function notify(clip){
  const actor=X.blend(0,'m4');
  const el=svg('g',{'data-notification':clip});
  el.append(actor.el);
  const p=actor.stack.tracks;
  p.armR.el.style.display='none';
  const horn=new Piece(el,prop('horn'));
  const arm=new Track('armR',model(0),{armR:prop('carry',move(...raised))});
  el.append(arm.el);
  const roll=rollingPaw(arm);
  const ink=new Piece(el,prop('signal'));
  const card=new Piece(el,prop('bubble'));
  function render(t){
    let q,v=0,show=false;
    if(clip==='announce'){
      const time=t*(raiseMs+holdMs+lowerMs);
      q=clamp(Math.min(time/raiseMs,1-(time-raiseMs-holdMs)/lowerMs));
      v=clamp((time-raiseMs)/holdMs);show=time>=raiseMs&&time<=raiseMs+holdMs;
    }else if(clip==='hold'){
      q=1;v=t;show=true;
    }else q=clip==='raise'?t:1-t;
    const u=ease(q,.05,.96), lean=arc(q,.03,.88), grab=arc(q,.03,.69);
    const say=keys(v,.06,.55,.13,-.42,.2,.8,.26,-.28,.33,.46,.42,-.67,.48,.54,
      .55,.4,.61,-.47,.68,.97,.74,-.3,.8,.55,.87,-.51,.93,.65);
    const bob=arc(v,.01,.45)+.76*arc(v,.46,.965);
    actor.render(ease(q,.33,.956));
    set(p.mouth.el,'transform',matrix(pivot(297,278,0,1+.044*say,1+.27*say)));
    set(p.armL.el,'transform',matrix(pivot(223,369,grab*7.2+say*2,1,1,0,-bob*1.8)));
    set(p.tuft.el,'transform',matrix(pivot(290,146,grab*7+say*2.5)));
    set(p.tail.el,'transform',matrix(pivot(378,477,-4*lean-3*bob)));
    set(p.earL.el,'transform',matrix(pivot(207,208,3*say)));
    set(p.earR.el,'transform',matrix(pivot(373,208,-3*say)));
    // 喇叭的握把中心 (-49,77) 与前爪中心始终重合。
    const angle=mix(43,-10,u)-grab*13-arc(q,.61,1)*4-say*2.1;
    const zoom=.84*(.44+.56*ease(q,.09,.58));
    const tilt=pivot(0,0,angle,zoom);
    const [x,y]=point(tilt,86,77);
    const hx=mix(378,306+x,u)+grab*25+lean*4;
    const hy=mix(445,302+y,u)-grab*13-arc(q,.61,1)*6-bob*2;
    const m=mul(move(hx,hy),mul(tilt,move(49,-77)));
    horn.pose(m,ease(q,.145,.28));
    horn.detail('ribbon','rotate('+(say*6-lean*17)+' -82 30)');
    horn.detail('charm','rotate('+(-say*5-lean*19)+' -34 37)');
    const bend=ease(q,.014,.467),r=X.box(arm.s,arm.d,bend);
    r.x+=hx-mix(378,raised[0],bend);
    r.y+=hy-mix(445,raised[1],bend);
    r.h-=grab*8;
    r.angle=grab*-11+say*-1.1;
    arm.render(bend,r);
    roll(bend,r);
    const pulse=arc(v,.025,.232)+arc(v,.237,.49)+arc(v,.54,.72)+arc(v,.74,.966);
    ink.pose(mul(m,move(153,2)),pulse);
    const spring=keys(v,.039,1,.078,-.46,.125,.23,.164,0);
    const size=.926+spring*.015;
    card.pose(mul(move(511,97-spring*4),pivot(0,110,spring*.7,size)),show?1:0);
    card.detail('pendant','rotate('+(say*9+spring*11)+' 315 14)');
    card.detail('knot','rotate('+(say*2+spring*4)+' 318 8)');
  }
  return {el,render,viewBox:callView};
}
Object.assign(X,{notify,raiseMs,holdMs,lowerMs,callView});
})();
