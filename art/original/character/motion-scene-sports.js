//! 独立动作共用当前情景的停留姿态。坐标与角色 600 单位原画一致。
(() => {
'use strict';
const X=window.XzMotion;
const {arc,keys,mix,ease,clamp,set,point}=X;
const {shows,place,hand,holdBoth,hold,wave,bounce,stroll,lerpPoint}=X.sceneArt;

const {coordinates}=X.sceneArt;
const flight=u=>4*u*(1-u);
shows.weights=s=>{
  const dumbbells=[s.handle('weight'),s.handle('weight')];
  const band=s.art('head','sweat');
  return(p,t,b)=>{
    const push=b?hold(t,.255,.487,.651,.971):0,down=b?arc(t,.029,.379)+.51*arc(t,.7,.938):0;
    const reps=b?[push,push]:[hold(t,.045,.212,.318,.563),hold(t,.415,.658,.752,.971)];
    const effort=Math.max(...reps),sway=reps[0]-reps[1];
    p.lean=-3*sway;p.tilt=5*sway;p.nod=4+down*10-6*push;p.curl=5+27*down-7*push;
    p.stance=13;p.dip=3+12*down;p.shoulder=3-6*push;
    p.gazeX=-6*sway;p.gazeY=6-7*effort;p.earL+=-9*push;p.earR+=7*push;
    p.bell-=5*sway;p.tail+=12*wave(t);p.fluff=.4*push;
    band(294,144,-3,1.19,.896);
    for(const [i,sign] of [-1,1].entries()){
      const u=reps[i],curl=flight(u);
      const x=296+sign*(134+18*curl+23*push-14*u);
      const y=429-107*u-33*push+8*down;
      const ex=296+sign*(97+8*u+12*push),ey=399-15*u-36*push;
      hand(p,sign<0?'L':'R',x,y,ex,ey);
      dumbbells[i](x,y,sign*(-13+23*u-8*push+9*curl),1.21,.864);
    }
  };
};
shows.rope=s=>{
  const grip=[s.art('grip','handle'),s.art('grip','handle')];
  // 绳圈越过耳尖和脚底时才切换前后层。同一根绳的两端跟随真实的手柄。
  const cords=['far','spark'].map(zone=>['#234346','#ed7756'].map((stroke,i)=>
    s.path(zone,'绳圈',{stroke,'stroke-width':i?5:9})));
  return (p,t,b)=>{
    const count=b?4:3,cycle=t*count;
    const u=cycle%1,phase=2*Math.PI*u,c=Math.cos(phase),v=Math.sin(phase);
    const up=flight(clamp((u-.295)/.414)),down=arc(u,.065,.309)+arc(u,.69,.951);
    const skip=b?Math.sin(Math.PI*cycle):0;
    p.jump=(b?32:48)*up;p.dip=7*down;p.curl=4+13*down-6*up;
    p.nod=5*down-3*up;p.bell+=9*v;p.tail+=16*v;p.flick=12*up;
    p.lean=3*skip;p.dx=10*skip;p.tilt=-4*skip;
    p.left=26*Math.max(skip,0);p.right=26*Math.max(-skip,0);
    const {stage}=coordinates(p);
    const tips=[-1,1].map((sign,i)=>{
      const x=296+sign*(146+4*v),y=385-19*c;
      const a=sign*(69-29*c);
      grip[i](x,y,a,.96,1.18);
      hand(p,i?'R':'L',x,y,296+sign*(105+6*v),396+6*v);
      return stage(...point(place(x,y,a),0,-42));
    });
    const [[ax,ay],[bx,by]]=tips;
    const cx=(ax+bx)*.5,cy=253-298*c+35*v,k=69+62*Math.abs(v);
    const d='M'+ax+' '+ay+' C'+(ax-k)+' '+(ay-76*c)+' '+(cx-279)+' '+cy+' '+cx+' '+cy+
      ' C'+(cx+279)+' '+cy+' '+(bx+k)+' '+(by-76*c)+' '+bx+' '+by;
    cords.forEach((pair,i)=>pair.forEach(line=>{
      set(line,'d',d);set(line,'opacity',i===0?(v<=0?1:0):(v<=0?0:1));
    }));
  };
};

const {item,release,settle,between,runSteps,steps,shadow,pose,group}=X.sceneArt;
function ballShade(far){
  const shade=shadow(far,0,40);
  return(x,y,a=1)=>{
    const u=clamp((515-y)/480);
    set(shade,'cx',x);set(shade,'rx',42-24*u);set(shade,'opacity',a*(.16-.14*u));
  };
}
// 右臂离开背部时，沿同一条袖底曲线补墨到背线。用背部原画的外缘裁掉伸入体内的部分。
function throwingArm(arm){
  const id=X.newId(),holder=arm.sleeve.el;
  const mask=X.svg('clipPath',{id},holder);
  const back=X.points(X.model('back').body).map(([x,y])=>[x,y]);
  const cut=X.svg('path',{'clip-rule':'evenodd',d:'M-600 -600H1200V1200H-600Z M'+back.join('L')+'Z'},mask);
  const edge=X.svg('path',{'data-curve':'underarm','clip-path':'url(#'+id+')',
    stroke:'#0b3535','stroke-width':5.5,fill:'none'},holder);
  let raised=false;
  arm.traceFlank=(top,m,body)=>{
    X.visible(edge,raised);
    if(!raised)return;
    const local=new DOMMatrix(m).inverse().multiply(new DOMMatrix(body));
    set(cut,'transform',local);
    set(edge,'d','M'+top(9,-47)+'Q'+top(18,-43)+' '+top(22,-31)+'Q'+top(29,-17)+' 29 0');
  };
  return on=>{raised=on};
}
// 原地运球和背身投篮从同一拍开始。篮圈的前沿在球前，篮板和后沿在球后。
X.sceneJobs.basket=(actor,far,spark)=>{
  const board=item(far,'board'),net=item(spark,'net'),shade=ballShade(far);
  const layer=group(actor.load,'shot'),ball=item(layer,'basketball');
  const followThrough=throwingArm(actor.limbs[1].arm);
  return(p,t,b)=>{
    const turn=b?hold(t,.015,.281,.636,.973):0;
    const gather=b?hold(t,.025,.273,.653,.951):0;
    const prep=b?arc(t,.191,.335)+.92*arc(t,.472,.657):0;
    const push=b?hold(t,.276,.386,.496,.685):0;
    const leap=b?flight(between(t,.296,.526)):0;
    const beat=b?0:t*3%1,fall=Math.min(beat,1-beat)*2;
    const press=b?0:arc(beat,.021,.569);
    const contact=b?arc(t,.76,.796):arc(beat,.449,.551);
    const aim=b?hold(t,.194,.338,.687,.859):0,catching=b?arc(t,.739,.954):0;
    p.yaw=p.headYaw=p.tailYaw=0;
    if(b)steps(p,turn,[0,0],[-86,4],5);
    // 肩窝随转背收进背毛。抬手时幅度最大，球仍从腕爪正上方离手。
    p.insetR=(17+12*push)*ease(p.yaw,2.65,3.93);
    p.curl=5+8*press+26*prep-6*leap+9*catching;p.dip+=8*prep;p.jump=52*leap;
    p.lean=3+4*press-3*gather+3*catching;p.tilt+=-4+3*press+4*aim;
    p.nod=7+4*press+5*prep-18*aim;p.shoulder-=7*push;
    p.gazeX=6-6*gather+6*aim;p.gazeY=7-14*aim;p.bell-=6*press+8*leap;
    p.tail+=8*wave(t,2)+11*press-10*leap;
    settle(p);
    const fade=1-ease(p.exit,.073,.34),away=p.yaw>2.57;
    const bend=Math.min(1,Math.abs(p.yaw)*.5);
    const x=442+18*arc(turn)-37*gather+10*push;
    const y=431-65*gather-111*push+19*prep;
    const hoop=555,level=179,out=.376,rim=.632,floor=.778;
    const show=b?hold(t,.018,.211,.812,.991):0;
    const swish=b?arc(t,.616,.737):0;
    board(hoop,level,0,1,1,show);
    net(hoop,level,1.8*swish,1,1+.29*swish-.07*arc(t,.715,.795),show);
    let cx=x,cy=mix(y,515,fall*fall)-p.jump,spin=360*t;
    if(b){
      const u=between(t,out,rim),v=between(t,rim,floor),w=between(t,floor,.96);
      if(t>=out&&t<=rim){
        // 出手位置按起跳高度和手腕推送幅度计算。越过篮板后沿再落入篮圈。
        const start=hold(out,.276,.386,.496,.685);
        cx=mix(405+10*start,hoop,1-(1-u)**1.74);
        cy=mix(366-111*start-52*flight(between(out,.296,.526)),level,u)-177*flight(u);
      }else if(t>rim&&t<floor){
        cx=hoop-7*v;cy=mix(level,515,.88*v+.12*v*v);
      }else if(t>=floor){
        cx=mix(548,442,1-(1-w)**1.36);cy=mix(515,431,w)-65*flight(w);
      }
      spin=-46*gather+270*u+56*v+34*w;
    }
    cy+=6*contact;
    // 绕至背面时近手托住球底，远臂留在胸前。缩回的手臂不盖住正在飞行的球。
    p.order=['front',p.yaw>2?'shoulder':'front'];
    p.expose=[1-ease(p.yaw,2.09,2.99),1-ease(p.yaw,.53,1.48)+ease(p.yaw,2.13,3)];
    followThrough(turn>.897);
    if(away&&layer.parentElement!==actor.el)actor.rear.before(layer);
    else if(!away&&layer.parentElement!==actor.load)actor.load.append(layer);
    ball(cx-p.travel,cy+p.jump,spin,1.01+.08*contact,1.01-.12*contact,fade);
    shade(cx,cy,fade);
    const wrap=Math.PI*gather;
    const wristX=x-58*Math.sin(wrap)-30*gather;
    const wristY=y-68*Math.cos(wrap)-6*gather+36*press;
    // 离手后只跟送一小段，避免把肘拉直贴到脸颊。回身时先收肘，再顺着反弹球抬腕。
    const follow=b?arc(t,out,.59):0;
    const catchUp=b?hold(t,.688,.822,.914,.99):0;
    const catchX=454-17*arc(t,.741,.863),catchY=353-10*arc(t,.851,.951);
    release(p,1,mix(wristX,catchX,catchUp)+4*follow-p.travel,
      mix(wristY,catchY,catchUp)-8*follow,14-35*gather,10+31*gather);
    const near=arc(turn);
    release(p,0,209+74*bend+109*near,424-15*press-64*push-32*near,-19,15);
  };
};
// 跑步的落点和球路用同一条场地基线。助跑、脚背触球、随摆与回追各占一步。
X.sceneJobs.football=(actor,far,spark)=>{
  const ball=item(spark,'football'),shade=ballShade(far);
  const goal=item(far,'goal'),knee=item(actor.leg,'haunch');
  return(p,t,b)=>{
    const route=b?[[0,-146,2],[.161,-41,2,4],[.306,47,2,4],[.434,128,2,4],
      [.594,148,-2,4,1],[.727,9,-2,4],[.888,-116,2,4],[1,-146,2,3,1]]:
      [[0,-146,2],[.302,-41,2,4],[.393,-41,2,2],[.552,26,2,3,1],[.704,-15,2,2],[1,-146,2,5,1]];
    const stride=runSteps(p,t,route);
    const dir=Math.sin(p.yaw*Math.PI/4);
    const speed=Math.abs(stride);
    const prep=b?0:arc(t,.249,.355),blast=b?0:arc(t,.302,.435);
    const kick=b?arc(t,.115,.218)+arc(t,.265,.356)+arc(t,.391,.49)+arc(t,.726,.818):blast;
    const run=hold(t,.001,.067,.935,1);
    p.lean=dir*(3+6*run+4*prep-12*blast);
    p.curl=6+11*prep-3*speed;p.dip-=4*speed;
    p.tilt+=dir*(2-6*blast);p.nod=9+3*prep-6*blast;
    p.gazeX=6*dir;p.gazeY=7-6*blast;
    p.tail+=dir*(-3+11*stride-15*blast);p.bell+=7*dir*(stride-kick);
    const leg=p.feet[0];
    leg.x+=dir*(18*kick+11*blast-19*prep);leg.lift+=13*kick+10*blast+18*prep;
    leg.roll+=dir*(19*prep-13*kick-9*blast);
    for(const f of p.feet)f.lift*=1.15;
    const show=b?0:hold(t,.185,.314,.419,.537);
    p.shin=show;
    leg.x+=blast*4;leg.roll-=14*blast;
    knee(263+leg.x*.42,489-18*show,leg.roll*.5,.715+.204*show,.08+.721*show,show);
    settle(p);
    p.expose=[ease(p.yaw,-1.55,-.46),1-ease(p.yaw,.46,1.55)];
    const fade=1-ease(p.exit,.02,.3);
    // 上臂保持弯曲，反向摆臂为起脚和折返让开空间。
    const arm=(i,sign)=>{
      const clear=b?hold(t,.392,.436,.541,.583):hold(t,.34,.387,.477,.554);
      // 摆臂绕肩、肘两处旋转。起脚时两臂向后展开，让开球路。
      // 转身角度本身已有缓动。肘腕直接跟着这个角度打开，经过正面时不突然加速。
      const swing=p.yaw*.5,turn=1-swing*swing;
      const u=sign*(stride+.35*kick)*(1-.68*clear)*(1-.78*turn);
      const upper=(swing*(-47+44*u-27*clear)+turn*sign*(45+17*clear))*Math.PI/180;
      const lower=(swing*(78+33*u-12*clear)+turn*sign*(82+17*clear))*Math.PI/180;
      const sx=X.sceneArt.shoulderAt(p,i);
      const ex=sx+45*Math.sin(upper),ey=357+45*Math.cos(upper);
      const reach=44-7*turn;
      const x=ex+reach*Math.sin(lower),y=ey+reach*Math.cos(lower);
      const m=X.feelingMatrices(p).arms;
      release(p,i,...point(m,x,y),ex-(sx+x)/2,ey-(357+y)/2);
    };
    arm(0,-1);arm(1,1);
    let x=342,y=516,spin=0;
    const shot=between(t,.353,.565),returning=between(t,.566,.937);
    const net=b?0:arc(t,.515,.675);
    goal(580,564,0,1+.09*net,1,fade);
    if(b){
      // 每次拨球后惯性滑行。接近边线时脚背横拨，追过球再切回右侧。
      const path=[[0,342],[.16,342],[.305,430],[.434,511],[.52,501],[.758,216],[1,342]];
      const i=path.slice(1).findIndex(q=>t<=q[0]),a=path[i],d=path[i+1],u=between(t,a[0],d[0]);
      x=mix(a[1],d[1],u*(1.3-.3*u));
      y-=flight(u)*[0,8,6,13,9,6][i];
      spin=(x-342)*180/(Math.PI*48);
    }else{
      x+=228*(shot-(1-(1-returning)**1.35));
      y-=88*shot+71*flight(shot)-88*returning;
      if(returning){
        const u=clamp(returning/.43);
        y=428+88*u*u-30*flight(between(returning,.43,.777))-8*flight(between(returning,.777,1));
      }
      spin=276*shot+84*returning;
    }
    shade(x,y,fade);
    ball(x,y,spin,.948-.05*net,.948+.03*net,fade);
  };
};
// 侧身挑球。拍柄握点、拍面甜区和羽球软木头在同一帧相切，击球后球走独立的抛物线。
X.sceneJobs.racket=(actor,far,spark)=>{
  const bat=item(actor.load,'racquet'),bird=item(spark,'shuttle');
  const lines=[-1,0,1].map(i=>X.svg('path',{'data-drawing':'击球线'+i,
    fill:'none',stroke:'#d4862b','stroke-width':4},spark));
  const swing=(t,b)=>{
    const ready=arc(t,.008,.219)+(b?arc(t,.345,.526):0);
    const hit=arc(t,.141,.388)+(b?arc(t,.449,.692):0);
    const x=383-6*ready+21*hit,y=381-49*hit+23*ready;
    const a=68-32*hit+17*ready;
    const [hx,hy]=point(place(x,y,a,.927),0,-154);
    return {x,y,a,hx,hy,ready,hit};
  };
  return (p,t,b)=>{
    const start=.211,mid=.518,end=.858;
    const {x,y,a,ready,hit}=swing(t,b);
    const r=between(t,0,start),u=between(t,start,b?mid:end),v=b?between(t,mid,end):0;
    const air=flight(u)+flight(v),follow=arc(t,.26,.767);
    p.yaw=p.headYaw=p.tailYaw=2;p.travel=-68;
    p.lean=2+5*ready-5*hit;p.tilt=-5-8*follow;p.nod=4+5*ready-10*air;
    p.gazeY=2-10*air;p.gazeX=6-2*follow;p.curl=7+10*ready-5*hit;
    p.tail+=7*wave(t)+5*hit;p.bell+=9*hit-5*ready;
    p.order=['front','back'];
    settle(p);
    const alpha=1-ease(p.exit,.072,.313);
    release(p,0,x,y,-9,36-15*ready);
    bat(x,y,a,.927,.927,alpha);
    const toss=hold(t,.01,.149,.742,.85);
    release(p,1,448-76*toss+12*arc(toss),322+106*toss,-16,32-19*toss);
    const touch=at=>{
      const {hx,hy}=swing(at,b);
      return [hx-68,hy-.813*36];
    };
    const from=[412,311],s=touch(start),d=b?touch(mid):from;
    const [bx,by]=t<start?lerpPoint(from,s,r):t<mid||!b?lerpPoint(s,d,u):lerpPoint(d,from,v);
    const cx=bx+air*(b?39:105),cy=by-68*flight(r)-air*(b?196:249);
    const angle=-180*ease(u,0,.119)-180*ease(u,.326,.735)-180*ease(v,0,.14)-180*ease(v,.345,.76);
    bird(cx,cy,angle,.813,.813,alpha);
    const burst=arc(t,start-.031,start+.034)+(b?arc(t,mid-.03,mid+.032):0);
    const [mx,my]=!b||t<.39?s:d;
    lines.forEach((line,i)=>{
      const dx=29+8*(1-i),dy=(i-1)*19+13;
      set(line,'d','M'+[mx+dx,my+29+dy]+'l'+[dx*.48,dy*.56]);
      set(line,'opacity',burst);
    });
  };
};
})();
