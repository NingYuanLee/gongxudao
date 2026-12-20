//! 独立动作共用当前情景的停留姿态。坐标与角色 600 单位原画一致。
(() => {
'use strict';
const X=window.XzMotion;
const {arc,keys,mix,ease,clamp,set,point}=X;
const {shows,place,hand,holdBoth,hold,wave,bounce,stroll,lerpPoint}=X.sceneArt;

// 无聊。桌面固定，托腮的爪子跟着下颌，不跟纸团一起移动。
shows.bored=s=>{
  const table=s.art('body','table'),paper=s.art('panel','paper');
  return (p,t,b)=>{
    const lean=b?arc(t):hold(t,.06,.43,.69,.96),nod=b?0:arc(t,.32,.79);
    const tap=b?arc(t,.07,.37):0,roll=b?hold(t,.235,.48,.545,.86):0;
    p.curl=14+9*lean;p.dip=4+nod*2;p.lean=-3-2*lean;
    p.tilt=-6-6*lean;p.nod=11+7*lean+8*nod;p.hx=-8;
    p.tail=0;p.drag=-10+4*lean;
    hand(p,'L',213,322+9*nod,181,373,.1);
    const {grip}=X.sceneArt.coordinates(p);
    hand(p,'R',...grip(357+48*tap,405-12*tap),404+35*tap,375-16*tap);
    p.blink=Math.max(p.blink,.92*nod);
    table(298,432,0,1.13,1.31);
    paper(413+55*roll,402,roll*137,.89);
    p.earR+=9*nod;p.bell-=5*lean;
  };
};
shows.cute=s=>{
  const hearts=[s.art('spark','heart'),s.art('spark','heart'),s.art('spark','heart')];
  return (p,t,b)=>{
    const sway=b?0:wave(t,1),lift=b?arc(t,.12,.74):bounce(t,2),bring=b?hold(t,.045,.294,.456,.765):0;
    const blow=b?arc(t,.34,.89):0;
    p.tilt=6+sway*10-7*bring;p.lean=1+3*sway;p.curl=3+7*lift;p.nod=6*lift;
    p.bell+=6*sway;p.dip=3*lift;p.tail=-4-18*wave(t,2);
    for(const sign of [-1,1]){
      const x=296+sign*mix(112-9*lift,31,bring);
      const y=317+sign*(10+sway*12)*(1-bring)-lift*9+bring*39-blow*9;
      hand(p,sign<0?'L':'R',x,y,296+sign*mix(124,84,bring),mix(y+40,384,bring),1-.93*bring);
    }
    for(let i=0;i<2;i++){
      const side=i===0?-1:1,scale=(.76-i*.13)*(1+.19*lift);
      hearts[i](296+side*(196+12*lift),194-i*77-18*sway,17*side,scale,scale);
    }
    const u=ease(t,.32,.94),size=.5+1.13*u;
    hearts[2](300+173*u,326-226*u-20*blow,18*wave(t,2),size,size,b?hold(t,.31,.43,.79,.974):0);
  };
};
shows.shop=s=>{
  const bag=[s.art('grip','bagCoral'),s.art('grip','bagMint')];
  return (p,t,b)=>{
    const step=b?0:stroll(p,84,t),sway=wave(t,b?1:3);
    const check=b?arc(t,0,.55)-arc(t,.48,1):0;
    p.lean+=2.7*step+5*check;p.nod=3+7*Math.abs(check);p.tilt=-3+3*sway+7*check;
    p.bell+=6*step;p.tail+=14*wave(t,2);
    for(const [i,sign] of [-1,1].entries()){
      const show=Math.max(0,check*-sign);
      const x=296+sign*(144-15*step*sign+15*show),y=401+sign*8*step-79*show;
      hand(p,sign<0?'L':'R',x,y,296+sign*(115+4*step),377-10*show);
      bag[i](x,y,-sign*7+14*sway-sign*9*show,.94);
    }
  };
};
})();
