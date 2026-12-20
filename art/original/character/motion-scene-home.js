//! 独立动作共用当前情景的停留姿态。坐标与角色 600 单位原画一致。
(() => {
'use strict';
const X=window.XzMotion;
const {arc,keys,mix,ease,clamp,set,point}=X;
const {shows,place,hand,holdBoth,hold,wave,bounce,stroll,lerpPoint}=X.sceneArt;

shows.drink=s=>{
  const straw=s.art('grip','straw'),cup=s.art('grip','cup'),ice=s.art('grip','ice');
  const lips=s.lips(true);
  return (p,t,b)=>{
    const sip=b?0:hold(t,.056,.319,.702,.951);
    const swallow=b?0:arc(t,.325,.506)+arc(t,.511,.694);
    const shake=b?wave(t,3):0;
    p.nod=7+4*swallow-3*sip;p.blink=Math.max(p.blink,.97*swallow);
    p.gazeY=7-5*sip;p.gazeX=4*shake;p.tilt=3*shake;
    p.curl+=5*swallow;p.bell+=5*shake;p.tail+=5*wave(t);
    const target=lips(p,b?0:hold(t,.166,.296,.733,.852));
    // 杯盖到管口的长度不变。喝水时，杯子与两爪一起跟随含管点和吞咽起伏。
    const angle=-6*(1-sip)-10*shake-2*swallow;
    const tip=point(place(0,-36,0,1.05),-13,-67);
    const [dx,dy]=point(place(0,0,angle),...tip);
    const x=mix(297+19*shake,target[0]-dx,sip);
    const y=mix(433+4*bounce(t,2),target[1]-dy,sip);
    const m=place(x,y,angle);
    straw(...point(m,0,-36),angle,1.05);
    cup(x,y,angle,1.14);
    ice(...point(m,1+9*wave(t,3),-11+3*swallow),angle+7*shake);
    holdBoth(p,x,y,angle,52,4,-4);
  };
};
shows.eat=s=>{
  const chair=s.art('far','diningChair');
  const knees=[s.art('panel','haunch'),s.art('panel','haunch')],table=s.art('panel','dining');
  const contact=s.path('panel','碗底投影',{stroke:'#765443','stroke-width':12});
  const bowl=s.art('grip','bowl'),chop=s.art('grip','chop'),bite=s.art('grip','bite');
  const lips=s.lips();
  return(p,t,b)=>{
    const raise=b?hold(t,.052,.36,.598,.919):hold(t,.146,.415,.507,.806)*.19;
    const scoop=b?hold(t,.185,.415,.481,.711):hold(t,.106,.413,.481,.768);
    const chew=arc(t,.541,.683)+arc(t,.692,.857),tilt=wave(t);
    p.dip=-96;p.curl=20+3*chew-5*raise;
    p.stance=13;p.left=p.right=80;
    p.nod=9+5*chew+8*raise-4*scoop;p.chew=chew;
    p.tilt=-4+4*scoop+4*tilt;p.bell+=4*tilt;p.tail+=10*wave(t,2);
    chair(296,564,0,1.12,1.286);
    knees.forEach((leg,i)=>leg(i?351:241,411,0,i?-.80:.80,.795));
    table(296,407);
    set(contact,'d','M237 389Q273 394 316 389');set(contact,'opacity',.31-.23*raise);
    const target=lips(p,hold(t,.222,.37,.462,.542));
    // 碗跟随掌心，未端起时碗底落在桌面。两段动作共用同一套入口和咀嚼口型。
    const [x,y]=X.sceneArt.coordinates(p).grip(276+16*raise,331-48*raise);
    const rim=place(x,y,-4*raise,.86);
    bowl(x,y,-4*raise,.86);
    hand(p,'L',...point(rim,-73,4),186-12*raise,395-14*raise);
    const [tx,ty]=lerpPoint(point(rim,13,-49),target,scoop);
    const a=mix(4,b?15:23,scoop)-4*raise;
    const w=1-.22*scoop;
    const [dx,dy]=point(place(0,0,a,w,1),-119,-19);
    const cx=tx-dx+17*arc(scoop),cy=ty-dy;
    chop(cx,cy,a,w,1);
    const rice=(1-hold(t,.413,.479,.837,.968))*(.752-.153*scoop);
    bite(tx+17*arc(scoop),ty,a,rice,rice,rice>.03?1:0);
    hand(p,'R',cx,cy,436-13*scoop-5*raise,387-21*scoop+11*raise);
  };
};
X.sceneLayers.skillet='锅柄与锅底';
shows.cook=s=>{
  const hob=s.art('panel','hob'),hat=s.art('head','toque');
  // 木柄越过上臂，被白爪握住。铲头落进锅中后由锅口的前半圈挡住。
  const held=s.zone('cradle'),handle=X.sceneArt.group(held,'skillet');
  const egg=X.sceneArt.item(held,'egg'),tool=X.sceneArt.item(held,'spatula');
  const pan=X.sceneArt.divided(handle,held,'pan');
  const steam=[s.art('spark','steam'),s.art('spark','steam')];
  const flames=Array.from({length:5},()=>s.path('panel','炉火',{fill:'#57c2ef',stroke:'#245f74','stroke-width':2.6}));
  return(p,t,b)=>{
    const launch=b?0:keys(t,.107,.47,.262,-1,.49,-.18,.678,.67,.824,-.18);
    const toss=b?0:hold(t,.035,.254,.574,.856);
    const flip=b?0:clamp((t-.228)/.444),fly=4*flip*(1-flip);
    const stir=b?hold(t,.048,.314,.681,.974):0,wiggle=b?wave(t,2)*stir:0;
    p.nod=6-9*fly+7*stir;p.gazeY=7-12*fly;p.gazeX=2+3*wiggle;
    p.dip=-13-9*toss;p.lean=2*wiggle;p.curl=4+7*launch+6*stir;p.bell+=6*launch;p.tail+=13*wave(t);
    hob(296,458);
    flames.forEach((f,i)=>{
      const x=248+24*i,height=14+5*wave(t,6,.16*i);
      set(f,'d','M'+[x-9,452]+'q-3 -4 3 -10l4 4 3 -'+height+'q18 '+(height+7)+' 5 '+(height+8)+'Z');
    });
    // 落锅时以锅底为支点。锅铲贴着内沿转，颠锅时先离开炉架再抛起煎蛋。
    const a=launch*12;
    const burner=X.sceneArt.coordinates(p).grip(296+8*launch,451-toss*(23-9*launch));
    const [dx,dy]=point(place(0,0,a,.905),154,61);
    const x=burner[0]-dx,y=burner[1]-dy;
    const m=place(x,y,a,.905);
    hat(288,119,-5,.9);
    pan(x,y,a,.905);
    egg(...point(m,154+13*wiggle-67*fly,-5-77*fly),a+flip*360,.94,.49+.39*fly);
    // 左掌托在木柄中段，保留露在爪外的柄尾。两肘都在握点外面，腕爪向里合。
    const [lx,ly]=point(m,32,7);
    hand(p,'L',lx,ly,155+6*launch,367-7*launch-4*toss);
    // 先探肘，再顺着锅边拨动。翻腕经过正对观众的角度时，铲身的投影变短。
    const rx=405-4*stir+12*wiggle,ry=418-32*stir-6*wiggle+2*toss;
    const angle=-108-84*stir+4*wiggle;
    tool(rx,ry,angle,.895-.062*stir-.19*arc(stir),.84-.093*arc(stir));
    hand(p,'R',rx,ry,441-5*stir+6*wiggle,367-10*stir-5*wiggle);
    steam.forEach((v,i)=>{
      const u=(i*.5+t*2)%1;
      v(263+i*64+6*Math.sin(u*6),379-u*76,-7+i*15,.74,.89,.77*arc(u)*(1-fly));
    });
  };
};
shows.sort=s=>{
  const block=s.art('grip','cube'),book=s.art('grip','closedBook');
  const bin=s.art('ground','basketBin'),spare=s.art('ground','closedBook');
  return (p,t,b)=>{
    const carry=b?0:hold(t,.132,.418,.715,.941);
    const high=b?0:arc(t,.035,.448)+arc(t,.675,.991);
    const drop=b?0:hold(t,.416,.537,.618,.724);
    const release=b?0:hold(t,.43,.533,.596,.692);
    const low=b?hold(t,.102,.402,.692,.951):0;
    const line=b?ease(t,.46,.572):0,pat=b?arc(t,.58,.73):0;
    const pickup=b?arc(t,.12,.556)+.55*arc(t,.562,.879):arc(t,.018,.205)+arc(t,.414,.646)+arc(t,.817,.991);
    p.lean=b?8*low-2*pat:1.5*arc(t)-6*carry;
    p.dx=16*low;p.dip=13*low;p.shoulder=6*low;
    p.nod=11+7*pickup;p.curl=9+9*pickup+20*low;
    p.gazeX=b?6*arc(t):4*carry-6*arc(t);p.gazeY=8;p.bell-=p.lean;p.tilt=4*wave(t);
    p.tail+=8*wave(t)-17*low;
    // 腕爪始终从积木的左上角托住它。肘跟随掌心平移，避免握点经过肘心时整只前爪翻转。
    const {stage,grip}=X.sceneArt.coordinates(p);
    const x=209+89*carry-16*ease(t,.547,.611)*carry;
    const y=411-47*high-4*carry;
    block(x,y+78*drop,-8+13*high,.86);
    const lx=x-41-16*release,ly=y-14+10*drop-21*release;
    hand(p,'L',lx,ly,146+45*carry+13*release,362+27*carry-38*high);
    // 先把书放到同一条水平线上，再沿封面推齐。书不随拍书的爪子弹起。
    const [sx,sy]=stage(402,421);
    const rx=mix(sx,466-11*line,low),ry=mix(sy,505,low)-(b?20*arc(t,0,.356)+16*arc(t,.74,.99):0);
    const tilt=mix(5+p.lean,0,low);
    book(...grip(rx,ry),tilt-p.lean,.83,.96);
    const free=b?hold(t,.408,.491,.579,.661):0;
    const [px,py]=grip(...point(place(rx,ry,tilt),44-12*low,-16-15*low-16*free+5*pat));
    hand(p,'R',px,py,px-36,py-19-10*low);
    bin(297,481,0,.86,.96);spare(455,544,0,.83,.96);
  };
};
// 远爪从壶后提住提梁，近爪从壶前托住重心。喷水孔与两只爪子在同一壶身坐标系下。
X.sceneJobs.plant=(actor,far,spark)=>{
  const {release,settle,item}=X.sceneArt;
  const pot=item(spark,'pot'),sprout=item(spark,'sprout'),can=item(actor.load,'can');
  const drops=Array.from({length:5},()=>item(spark,'drop'));
  return(p,t,b)=>{
    const offer=b?0:hold(t,.056,.308,.673,.941);
    const smell=b?hold(t,.067,.388,.713,.99):0;
    const sniff=b?arc(t,.409,.56)+arc(t,.592,.735):0;
    const quiver=offer*wave(t,3);
    p.yaw=p.headYaw=p.tailYaw=-1;p.order=['under','front'];
    p.travel=63;p.lean=-3-3*offer-18*smell;
    p.nod=10+17*smell+5*sniff;p.hx=-4-30*smell;
    p.tilt=-4-8*smell;p.gazeX=-7;p.gazeY=6;p.blink=Math.max(p.blink,sniff);
    p.curl=8+26*smell;p.dip=8*smell;p.tail+=4+14*smell;
    settle(p);
    const alpha=1-ease(p.exit,.087,.323),garden=1-ease(p.exit,.153,.463);
    const x=292-12*offer+57*smell-p.travel,y=406-22*offer+24*smell;
    const a=2-24*offer-31*smell+2*quiver;
    can(x,y,a,.968,.968,alpha);
    const m=place(x,y,a,.968);
    release(p,0,...point(m,-36,-32),-28,19);
    release(p,1,...point(m,43,45),22,17);
    pot(100,519,0,1.15,1.09,garden);sprout(93,486,-9+4*quiver+7*sniff,.92,.98,garden);
    const [tx,ty]=point(m,-168,-14);
    drops.forEach((paint,i)=>{
      const u=(i/5+t*4)%1;
      paint(mix(tx+p.travel,137,u)-7*arc(u),ty+6+(474-ty)*(.32*u+.68*u*u),
        10,.607,.709,hold(u,0,.17,.778,1)*ease(offer,.54,.98));
    });
  };
};
})();
