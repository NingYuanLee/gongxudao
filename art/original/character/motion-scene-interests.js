//! 独立动作共用当前情景的停留姿态。坐标与角色 600 单位原画一致。
(() => {
'use strict';
const X=window.XzMotion;
const {arc,keys,mix,ease,clamp,set,point}=X;
const {shows,place,hand,holdBoth,hold,wave,bounce,stroll,lerpPoint}=X.sceneArt;

shows.study=s=>{
  const glasses=s.art('head','glasses'),page=s.art('cradle','page'),book=s.art('cradle','book');
  return (p,t,b)=>{
    const think=b?hold(t,.19,.442,.721,.962):0;
    const turn=b?0:ease(t,.23,.61),lift=b?0:arc(t,.23,.61);
    const read=wave(t,2),reach=b?0:hold(t,.143,.332,.415,.653);
    p.sit=1;p.dip=22;p.curl=31+4*lift-13*think;p.shoulder=-5-3*reach;
    p.tilt=-4+read*2+10*think;p.nod=10-18*think+2*read;p.lean=1.8*read-3*reach;
    p.gazeX=read*6-4*lift;p.gazeY=8-9*think;p.blink=Math.max(p.blink,think);
    p.tail=-7+5*read;p.flick=7*wave(t);p.bell+=4*think;
    const x=296-4*lift,y=399-5*reach+17*think,a=read*2+think*4;
    glasses(296,244,0,.985);
    const at=(u,v)=>point(place(x,y,a),u,v);
    page(...at(0,-38*lift),a,Math.cos(turn*Math.PI)*.86,.74+.19*lift,Math.min(1,lift*5));
    book(x,y,a,.913,.659-.12*think);
    hand(p,'L',...at(-105,9+5*think),156,382+13*think);
    hand(p,'R',...at(105-reach*(36+65*turn),10-59*reach+7*think),431-54*reach,388-14*reach);
  };
};
shows.play=s=>{
  const lips=s.lips(true);
  const wand=s.art('grip','wand'),liquid=s.art('grip','tube');
  const balls=[s.art('spark','bubble'),s.art('spark','bubble'),s.art('spark','bubble')];
  const glint=[s.art('spark','speck'),s.art('spark','speck'),s.art('spark','speck')];
  return(p,t,b)=>{
    const blow=b?0:hold(t,.035,.256,.602,.901);
    const pop=b?hold(t,.16,.5,.556,.885):0;
    p.tilt=-4+4*blow-6*pop;p.lean=-5*pop;p.nod=4+4*blow-6*pop;
    p.gazeX=-4-5*pop;p.gazeY=3-8*pop;p.tail+=11*wave(t);
    p.earL+=b?12*arc(t,.48,.68):0;
    const [mx,my]=lips(p,blow);
    const a=-16+43*blow-2*pop;
    const [dx,dy]=point(place(0,0,a),0,-91);
    const x=mix(181-52*pop,mx-35-dx,blow),y=mix(408-68*pop,my-3-dy,blow);
    wand(x,y,a);liquid(356,411,5-6*blow,1.065,1.13);
    hand(p,'L',x,y,212-19*blow-29*pop,437-16*blow-35*pop);
    hand(p,'R',381,439,424,406);
    const [wx,wy]=point(place(x,y,a),0,-91);
    balls.forEach((paint,i)=>{
      const u=b?ease(t,.04,.53):ease(t,.26+i*.103,.832+i*.077);
      const alpha=b?hold(t,.027+i*.041,.205,.48+i*.04,.55+i*.045):hold(t,.19+i*.117,.361+i*.11,.738+i*.074,.84+i*.075);
      const k=b?1.19-.19*i:(.39+u*1.21)*(1-.18*i);
      const cx=b?109+i*34-9*u:mix(wx,59+59*i,u),cy=b?301-55*u-65*i:mix(wy,110-56*i,u);
      paint(cx,cy,0,k,k,alpha);
      glint[i](105+36*i,237-64*i,i*14,.93,.93,b?arc(t,.44+i*.043,.735+i*.042):0);
    });
  };
};
shows.game=s=>{
  const game=s.art('cradle','gamepad'),hearts=[0,1,2].map(()=>s.art('spark','pixel'));
  return(p,t,b)=>{
    const dodge=b?0:wave(t,2),press=b?0:wave(t,6),win=b?hold(t,.243,.409,.603,.856):0;
    const settle=b?arc(t,.084,.345)+arc(t,.553,.855):.5*bounce(t,4);
    const kick=b?arc(t,.315,.651):0;
    p.sit=p.lounge=1;p.dip=-15+6*settle;p.curl=44+10*settle-19*win;
    p.squeeze=settle-.31*kick;p.shoulder=-3-10*win;
    p.lean=7*dodge-3*win;p.dx=4*dodge;p.hx=9*dodge;
    p.nod=5+settle*4-11*win;p.gazeX=-7*dodge;p.gazeY=-1-3*win;p.tilt=-4*dodge+7*win;
    p.bell+=-10*dodge-5*win;p.tail+=-11*dodge-16*win;p.flick=8*wave(t,2);
    p.tapL=kick+.78*Math.max(0,-dodge);
    p.tapR=(b?arc(t,.375,.714):0)+.73*Math.max(0,dodge);
    p.cheer=win;
    const x=296+11*dodge,y=403-52*win+6*settle,a=-14*dodge+6*win;
    game(x,y,a,1.105,1.015);
    const m=place(x,y,a);
    hand(p,'L',...point(m,-91,3+press*4),154+11*dodge,386-15*win);
    hand(p,'R',...point(m,91,3-press*4),438+11*dodge,386-16*win);
    hearts.forEach((h,i)=>{
      const beat=b?arc(t,.246+i*.062,.566+i*.062):0;
      h(236+i*58,42+7*wave(t,2)-16*win-20*beat,0,.73+.18*beat,.73+.18*beat,b?.74+.26*win:.78-.21*press);
    });
  };
};
shows.music=s=>{
  const band=s.art('head','band'),cups=[s.art('head','phone'),s.art('head','phone')];
  const notes=[s.art('spark','note'),s.art('spark','note'),s.art('spark','note')];
  return(p,t,b)=>{
    const tilt=wave(t,b?2:1.5),tap=b?hold(t,.075,.36,.644,.917):0;
    const step=wave(t,2),beat=bounce(t,4);
    p.lean=5*tilt;p.dx=9*tilt;p.tilt=-5+7*tilt;p.nod=6*beat;
    p.bell+=-8*tilt;p.curl=3+6*beat;p.left=14*Math.max(0,step);p.right=14*Math.max(0,-step);
    p.tail+=20*step;p.flick=6*tilt;
    band(295,230,0,.966,.91);
    cups.forEach((paint,i)=>paint(i?451:139,229,i?6:-6,i?-.99:.99,1.06));
    hand(p,'L',212-43*tap,409-124*tap+8*tilt,178-10*tap,371-33*tap);
    const x=377+52*tap+16*step,y=424-22*tap+11*tilt;
    hand(p,'R',x,y,394-7*tap,380+6*tilt);
    notes.forEach((v,i)=>{
      const side=i===1?1:-1,scale=.58+.19*(i+1)+.09*beat;
      v(296+side*(217+17*i+11*tilt),102+i*72-16*step,i*13+12*tilt,scale,scale,.9);
    });
  };
};

shows.photo=s=>{
  // 上臂留在机身后面，腕爪只包住机身两端。相纸从取景器后方升起。
  const held=s.zone('cradle'),photo=X.sceneArt.item(held,'print'),camera=X.sceneArt.item(held,'cam');
  const flare=[s.art('top','speck'),s.art('top','speck')];
  return(p,t,b)=>{
    const shoot=b?0:hold(t,.052,.368,.653,.936),flash=b?0:arc(t,.464,.61);
    const reveal=b?hold(t,.068,.419,.766,.96):0,offer=b?hold(t,.336,.599,.698,.927):0;
    p.nod=6+15*shoot+9*reveal-8*offer;p.hx=-14*shoot;p.tilt=4-5*shoot-6*reveal;
    p.gazeX=-3*shoot+6*offer;p.gazeY=5*(reveal-offer)-4*shoot;p.curl=5+8*shoot;
    p.squint=.99*shoot;p.lean=2-2*shoot;p.bell+=6*wave(t);p.tail+=10*wave(t,2);
    const x=296+45*shoot-32*offer,y=414-110*shoot+7*flash+4*reveal+11*offer,a=-4+5*shoot-4*offer;
    const m=place(x,y,a,1.02),cx=x+39*reveal+107*offer,cy=y-94*reveal+16*offer;
    const size=.85+.16*offer;
    photo(cx,cy,5+6*offer,size,size,ease(reveal,0,.156));
    camera(x,y,a,1.02);
    const l=point(m,-87,6-10*offer),r=point(m,87,5);
    const [px,py]=point(place(cx,cy,5+6*offer,size),25,31);
    hand(p,'L',...l,168+31*shoot-33*offer,381-29*shoot-7*offer);
    hand(p,'R',mix(r[0],px,offer),mix(r[1],py,offer),424-13*shoot+109*shoot*(1-shoot)+6*offer,381-20*shoot+52*offer+31*arc(offer));
    flare.forEach((star,i)=>{
      const scale=flash*(i?.9:1.84);
      star(...point(m,62+31*i,-36-26*i),i*16+flash*15,scale,scale,flash);
    });
  };
};
})();
