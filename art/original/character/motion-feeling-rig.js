//! 心情的全身装配。表情原画、腕爪、躯干和前后两层尾毛共用一套正面坐标。
(() => {
'use strict';
const X=window.XzMotion;
const {svg,model,prop,Piece,set,move,mul,matrix,point,pivot,mix,ease,arc,clamp,newId,visible}=X;
const tau=Math.PI/180;
const limit=(v,a,b)=>Math.max(a,Math.min(b,v));
const turn=(x,y,angle,sx=1,sy=1)=>pivot(0,0,angle,sx,sy,x,y);
const group=(el,name)=>svg('g',{'data-joint':name},el);
const pose=(el,m)=>set(el,'transform',matrix(m));
const idFor=n=>n?'m'+n:0;
const feelingView='-28 -63 656 656';

// 原画的底色、遮罩、笔触与轮廓共用一组弧线。每帧从原坐标重算，不累积变形。
function curvedArt(parent,name){
  const piece=new Piece(parent,prop(name)),el=piece.inline();
  const paint=el.querySelector('[data-boundary]'),base=el.querySelector('[data-base]');
  const uid=newId(),clip=svg('path',{},svg('clipPath',{id:uid},el));
  set(paint,'clip-path','url(#'+uid+')');
  // 此处的可弯曲路径只用绝对坐标 M、L、Q、C、Z，控制点也随毛流移动。
  const paths=[...el.querySelectorAll('path[d]:not([data-curve])')].map(path=>{
    const d=path.getAttribute('d');
    if(/[^MLQCZ\d.,\s-]/.test(d))throw Error(name+' 需要绝对坐标的贝塞尔曲线');
    return {path,d,wrist:path.getAttribute('data-rim')==='wrist'};
  });
  return {el,piece,clip,base,paint(project,rim=project){
    for(const item of paths){
      const {path,d:original,wrist}=item,map=wrist?rim:project;
      if(map.arc){
        set(path,'d',window.XzEmbedded.bend(original,map.arc));
        continue;
      }
      const terms=item.terms??=original.match(/[MLQCZ]|-?[\d.]+/g).map(v=>isNaN(+v)?v:+v);
      let d='';
      for(let i=0;i<terms.length;i++){
        const x=terms[i];
        if(typeof x==='string')d+=x;
        else{
          const [u,v]=map(x,terms[++i],path);
          d+=X.round(u)+' '+X.round(v)+' ';
        }
      }
      set(path,'d',d.trim());
    }
    set(clip,'d',base.getAttribute('d'));
  }};
}
// 以肘为圆心衔接两段中心线。沿弯曲方向移动横截面，肘、腕和掌面的宽度各自保持。
function flex(length,span,degrees,width=1){
  const bend=degrees*tau,half=bend/2;
  const radius=Math.abs(half)<.00001?0:length/(2*Math.sin(half));
  const project=(x,y)=>{
    const u=clamp(y/span),a=bend*u,c=Math.cos(a),s=Math.sin(a);
    const beyond=y-u*span;
    const w=x*mix(1,width,u*u*(3-2*u));
    const along=radius?s*radius:length*u;
    return [radius*(c-1)+w*c-beyond*s,along+w*s+beyond*c];
  };
  // 桌面按路径批量计算控制点。腕口收褶、尾巴和网页预览仍用逐点映射。
  if(window.XzEmbedded?.bend)project.arc=[length,span,bend,width,radius];
  return project;
}
const signed=a=>a-360*Math.floor((a+180)/360);
class Arm {
  constructor(shoulders,rear,front,side,boundary){
    this.side=side;
    if(boundary){
      this.root=group(shoulders,side===1?'shoulderL':'shoulderR');
      this.cover=svg('path',{'data-contour':side===1?'L':'R'},boundary);
      this.bridge=svg('path',{fill:'none',stroke:'#0b3535','stroke-width':5.55},this.root);
    }
    this.upper=group(rear,side===1?'armL':'armR');
    this.palm=group(front,side===1?'pawL':'pawR');
    this.sleeve=curvedArt(this.upper,'sleeve');
    this.mitt=curvedArt(this.palm,'mitt');
    this.cap=this.mitt.el.querySelector('[data-curve="elbow"]');
    this.seam=this.mitt.el.querySelector('[data-tip]');
    this.pad=new Piece(this.palm,prop('bean'));
    this.fold=svg('path',{fill:'#18584f'},this.palm);
    this.edge=this.sleeve.el.querySelector('[data-curve="shoulder"]');
    if(!boundary)return;
    this.mantle=new Piece(this.root,prop('mantle'));
    this.root.append(this.bridge);
    this.short=this.sleeve.el.querySelector('[data-rim="inside"]');
    this.bottom=svg('path',{'data-curve':'waist',fill:'none',stroke:'#0b3535','stroke-width':5.4},this.root);
  }
  connect(body,m,a,top){
    // 领巾下的肩峰、肘外侧和腋下是三个不同的落笔点。将躯干上的落点换到上臂的局部坐标。
    const sign=this.side,left=sign===1,reach=ease(a,17,64),rise=ease(a,35,79);
    const local=(x,y)=>{
      const [u,v]=point(body,x,y),dx=u-m[4],dy=v-m[5];
      return [dx*m[0]+dy*m[1],dx*m[2]+dy*m[3]];
    };
    const blend=(p,q,u)=>[mix(p[0],q[0],u),mix(p[1],q[1],u)];
    const S=left?[231,318]:[356,317];
    const W=left?[191.6,421.9]:[404.1,420.1];
    const neck=local(...S),waist=local(...W);
    // 肩毛尖端向外挑，沿肩下折痕接上臂。肩头先向外展开，近侧前肢随后举起，遮住肩毛。
    const raised=ease(a,51,94);
    const sx=(left?192:393)-sign*(7*reach-17*raised),sy=(left?352:350.5)-reach*11-17*raised;
    const shoulder=(x,y)=>local(sx+x*sign,sy+y);
    const peak=shoulder(0,0),notch=shoulder((11-3*reach)*(1-raised),7*(1-raised));
    const crown='M'+neck+'C'+local(S[0]-sign*14,S[1]+11-reach*4)+' '+shoulder(9,-16+reach*3+12*raised)+' '+peak+
        'Q'+shoulder(4*(1-raised),4.7*(1-raised))+' '+notch;
    const l=limit(Math.hypot(notch[0]+29,notch[1])*.39,5,30);
    const c1=blend(shoulder(11-3*reach-l*(.64+.38*reach),7+l*(.81-reach*.95)),blend(notch,[-29,0],.36),raised);
    const c2=[-29,-l];
    const edge='C'+c1+' '+c2+' -29 0';
    const outer='M'+notch+edge;
    // 低垂时胸侧埋在前肢下，抬爪后肘下弧线直接转入腰部，两端始终留在躯干外缘上。
    const armpit=blend(local(left?215:378,366),[29,0],rise);
    const b=limit(Math.hypot(waist[0]-29,waist[1])*.39,9,28);
    const c3=blend(local(left?214:382,388),[29,-b],rise);
    const c4=local(W[0]+sign*b*.7,W[1]-b*.76);
    const flank='C'+c3+' '+c4+' '+waist;
    pose(this.root,m);
    // 外轮廓位于上臂坐标中，遮罩则在躯干原画内。
    const inv=new DOMMatrix(mul(body,model(0).body.m)).inverse();
    set(this.cover,'transform',inv.multiply(new DOMMatrix(m)));
    set(this.cover,'d',crown+edge+'L29 0L'+armpit+flank+'L'+local(left?212:385,435)+'L'+local(S[0]+sign*16,341)+'Z');
    set(this.bridge,'d',crown);
    set(this.bottom,'d','M'+armpit+flank);
    const u=shoulder(1-reach*.27,0),v=shoulder(0,1-.11*reach);
    this.mantle.pose([u[0]-peak[0],u[1]-peak[1],v[0]-peak[0],v[1]-peak[1],...peak],1-raised);
    const fill=outer+'L29 0C'+top(29,-12)+' '+top(26,-24)+' '+top(23,-30)+
        'Q'+top(19,-38)+' '+top(4,-41)+'L'+top(7,-46)+'L'+top(-2,-43)+'Z';
    set(this.sleeve.clip,'d',fill);
    set(this.sleeve.base,'d',fill);
    set(this.edge,'d',outer);
    set(this.edge,'stroke-width',5.55-.5*raised);
    set(this.short,'opacity',1-rise);
  }
  draw(shoulder,q,body,arms){
    const sign=this.side;
    const [ex,ey,twist,length,show,soft=0]=q;
    const x=sign>0?ex:592-ex;
    const dx=(x-shoulder)*sign,dy=ey-357;
    const a=Math.atan2(-dx,dy)/tau;
    const angle=signed(twist-a);
    // 小幅抬爪时，肩肘和前臂共用切线。抱臂时保留肘的外弧，腕部向内卷。
    const openArm=1-ease(Math.abs(angle),112,180);
    const curl=limit((angle*.5-9+soft)*openArm,-40,32);
    const upperBend=limit(2*angle-curl,-23,23)*openArm;
    const upperEnd=a+upperBend*.5,foreStart=twist-curl*.5;
    const joint=signed(upperEnd-foreStart);
    const roll=ease(show,.08,.96);
    const upper=turn(x,ey,upperEnd*sign,sign,1);
    pose(this.upper,upper);
    pose(this.palm,turn(x,ey,foreStart*sign,sign,1));
    const top=flex(-Math.hypot(dx,dy),-40,upperBend);
    const wrist=flex(length,43,curl,1+.075*roll);
    this.sleeve.paint(top);

    if(this.root)this.connect(body,mul(arms,upper),a,top);
    else{
      // 侧转时保留原画的肩峰。上臂根部用短笔触接入肩毛，肘外缘仍与腕爪相接。
      set(this.edge,'d','M'+top(-17,-36)+'C'+top(-26,-29)+' '+top(-29,-15)+' -29 0');
    }
    this.traceFlank?.(top,mul(arms,upper),body);
    // 弯肘时内侧轮廓在毛流里收尖，外侧一直画到肘部。前臂反转时重新分配两侧。
    const pinch=ease(Math.abs(joint),21,85)*openArm;
    this.mitt.paint(wrist,(x,y)=>{
      if(y===-1&&x*joint>0){
        const k=Math.sign(x)*29;
        return wrist(mix(x,k,pinch),y+pinch*7);
      }
      return wrist(x,y);
    });
    // 只在肘外侧画连接两条切线的弧。内侧短褶随弯曲显现，掌垫随腕面翻转。
    const side=joint<0?1:-1,open=Math.abs(joint)*tau;
    const px=side*29*Math.cos(open),py=-29*Math.sin(open);
    const arcPath='M'+side*29+' 0'+(open<.002?'':'A29 29 0 0 '+(side>0?0:1)+' '+px+' '+py);
    set(this.cap,'d',open<.002?'':arcPath);
    // 上臂覆盖内弯部分。只把露在身形之外的扇形并入前臂，交界的墨线不会被整块圆帽盖住。
    const curve=side<0?arcPath+'L0 -1L29 0':'M-29 0L0 -1L'+px+' '+py+'A29 29 0 0 1 29 0';
    const join='M-26 0Q-22 -1 -18 -6L-19 -3L-13 -11L-13 -7Q-3 -10 3 -17L1 -10L8 -14L6 -9L18 -4L16 -9L26 0L25 5H-25Z';
    const lower=this.mitt.base.getAttribute('d').replace(/^M[^C]+C[^C]+C[^C]+/,'');
    set(this.mitt.clip,'d',curve+lower+join);

    set(this.fold,'d','M'+(-side*27)+' 8q'+side*3+' -16 '+side*17+' -19q'+(-side*14)+' 8 '+(-side*17)+' 19Z');
    set(this.fold,'opacity',.45*pinch);
    set(this.seam,'opacity',1-ease(roll,0,.33));
    const [cx,cy]=wrist(0,44+7*(1-roll));
    this.pad.pose(turn(cx,cy,curl,1.03,.14+.9*roll),roll);
  }
}

// 尾巴的三种姿态都绕右髋转动。贴地时把重量留在地面，抱起时只弯曲前端的毛束。
class Tail {
  constructor(back,front,first,last){
    const p=model(0),root=group(back,'tail');
    this.root=root;
    this.base=p.tail;
    this.rest=new Piece(root,p.tail);
    const wrap=first===6||last===6;
    const down=n=>n===3||n===7;
    const travel=first!==last;
    if(wrap){
      this.curl=curvedArt(front,'wrapTail');
      if(travel){
        this.sweep=new X.Track('tail',p,{tail:prop('wrapTail',move(0,-12))});
        root.append(this.sweep.el);
        const id=newId();set(root,'id',id);
        const mask=newId();
        this.roll=svg('path',{},svg('clipPath',{id:mask},front));
        this.fore=svg('use',{href:'#'+id,'data-joint':'overChest','clip-path':'url(#'+mask+')'},front);
      }
    }
    if(down(first)||down(last)){
      this.low=new Piece(root,prop('lowTail'));
      if(down(first)!==down(last)){
        // 先把伏地的原画转回尾根的局部方向，避免在两个外接矩形之间直接挤压成长条。
        this.fall=new X.Track('tail',p,{tail:prop('lowTail',pivot(393,480,-72))});
        root.append(this.fall.el);
      }
    }
  }
  draw(p,body){
    const u=clamp(p.hug),v=clamp(p.drape);
    const [x,y]=point(body,393,480);
    const {rest,root,base,curl,low,sweep,fall}=this;
    const swing=u>0&&u<1,dropping=v>0&&v<1;
    visible(root,u!==1);
    visible(rest.el,!u&&!v);
    if(sweep){
      visible(sweep.el,swing);
      visible(this.fore,swing&&u>.165);
      if(swing){
        // 先让靠近胯外的尾缘翻到前面，再露出胸前一侧，换层时不让整段胯线突然消失。
        const border=x+59-238*ease(u,.165,.62);
        set(this.roll,'d','M'+(border+48)+' 230Q'+(border-63)+' 470 '+(border+51)+' 630H670V230Z');
      }
    }
    if(curl)visible(curl.piece.el,u===1);
    if(fall)visible(fall.el,dropping);
    if(low)visible(low.el,v===1);
    if(u===1){
      const tip=pivot(314,441,p.wrapTilt,1,1,p.wrapX,p.wrapY);
      curl.piece.pose(move(x-393,y-492));
      curl.paint((cx,cy)=>{
        const w=(1-ease(cx,300,390))*(1-.87*ease(cy,391,550));
        const [tx,ty]=point(tip,cx,cy);
        return [mix(cx,tx,w),mix(cy,ty,w)];
      });
      return;
    }
    // 尾根先摆，尾尖随后。剪切量在髋点为零，脚和尾根的相对位置保持不变。
    const sweepX=p.flick/154;
    const lag=[1,0,-sweepX,1,480*sweepX,0];
    let tail=mul(pivot(393,480,p.tail,1+p.fluff*.065,1+p.fluff*.038,x-393,y-480),lag);
    if(v){
      const ground=pivot(393,563,0,1+p.drag/182,(563-y)/83,x-393,0);
      tail=tail.map((q,i)=>mix(q,ground[i],ease(v,.48,1)));
      if(dropping){
        const r=X.box(base,fall.d,v);
        r.angle=72*v;r.px=393;r.py=480;
        fall.render(v,r);
      }
    }else if(swing){
      const reach=ease(u,.27,1),outside=arc(u,0,.63);
      const r=X.box(base,sweep.d,reach);
      r.x+=12*outside;r.y-=14*arc(u);
      r.angle=12*outside;r.px=393;r.py=480;
      sweep.render(reach,r);
      const still=move(x-393,y-480);
      tail=tail.map((q,i)=>mix(q,still[i],ease(u,.23,.89)));
    }
    pose(root,tail);
  }
}

function makeFace(first,last,animate){
  const id=idFor(first);
  if(first!==last){
    const change=X.blend(id,idFor(last));
    for(const [k,track] of Object.entries(change.stack.tracks))if(!X.face.test(k)){
      track.el.remove();delete change.stack.tracks[k];
    }
    return change;
  }
  if(first&&animate){
    const clip=X.idle(id,'emotion');
    for(const part of [...clip.el.children])if(!X.face.test(part.dataset.part))part.remove();
    return clip;
  }
  const portrait=new X.Actor(id);
  for(const [k,p] of Object.entries(portrait.parts))if(!X.face.test(k))p.el.remove();
  return {el:portrait.el,parts:portrait.parts,render(t){
    if(!animate)return;
    for(const s of ['L','R']){
      X.blinkEye(portrait.parts['eye'+s],X.wink(t,.29,.43));
      X.rotateEar(portrait.parts['ear'+s],(s==='L'?4:-2)*arc(t,.6,.86));
    }
  }};
}
// 肩、颈的原点跟随躯干，手臂的长度不受屈膝压缩。道具沿用同一套坐标。
function feelingMatrices(p){
  const body=pivot(296,518,p.lean,1+p.curl*.00091+p.breath*.013,1-p.curl/206,p.dx,p.dip);
  const at=(x,y,slope,offsetX=0,offsetY=0)=>{
    const [nx,ny]=point(body,x,y);
    return pivot(x,y,slope,1,1,nx-x+offsetX,ny-y+offsetY);
  };
  return {body,at,arms:at(296,357,p.lean,0,p.shoulder)};
}
class FeelingRig{
  constructor(first,last,animate=false,kickFoot=false){
    const el=svg('g',{'data-feeling':first+'-'+last});
    this.el=el;
    const under=group(el,'contact'),back=group(el,'behind'),legs=group(el,'feet');
    const torso=group(el,'torso'),lift=group(el,'kick'),shoulders=group(el,'yoke'),sleeves=group(el,'shoulders');
    const dress=group(el,'neck'),head=group(el,'expression');
    const front=group(el,'tailFront'),hands=group(el,'hands');
    const p=model(0);
    this.shade=['L','R'].map((side,i)=>svg('ellipse',{cx:i?338:256,cy:564,rx:35,ry:5.4,fill:'#275951'},under));
    this.tail=new Tail(back,front,first,last);
    if(this.tail.low)this.tailShade=svg('ellipse',{cx:472,cy:564,rx:91,ry:4,fill:'#275951'},under);
    this.feet=[new Piece(legs,p.footL),new Piece(legs,p.footR)];
    this.footPose=[];
    // 肩、腋和腰沿用躯干原画的同一层水彩。肩以下的遮罩随上臂改变，后脚上方保留母稿轮廓。
    this.body=new Piece(torso,p.body);
    this.chest=new Piece(torso,p.chest);
    const torsoArt=this.body.inline(),[ox,oy]=p.body.m.slice(4);
    const base=torsoArt.querySelector('[data-base]'),outline=torsoArt.querySelector('[data-ink]');
    const crop=newId(),skin=newId();
    const boundary=svg('clipPath',{id:skin},torso);
    const cut=svg('clipPath',{id:crop},torso);
    svg('path',{d:'M223 285H353L375 369L389 420H545V600H30V422H208L216 369Z',
      transform:matrix(move(-ox,-oy))},cut);
    set(outline,'clip-path','url(#'+crop+')');
    svg('path',{d:base.getAttribute('d'),'clip-path':'url(#'+crop+')'},boundary);
    set(base,'d','M60 320H401V580H60Z');
    set(torsoArt.querySelector('[data-boundary]'),'clip-path','url(#'+skin+')');
    this.scales=torso;
    this.ankle=svg('path',{fill:'#0b3535',
      d:'M221 525Q230 528 235 529L234 526L249 532L248 528L258 532L270 525L270 529L284 524Q280 532 266 536L266 533L259 538L253 536L253 539L226 531Z'},torso);
    if(kickFoot||first===4||last===4){
      this.kick=new X.Track('footL',p,{footL:prop('kick',move(211,451))});
      const uid=newId();
      set(this.kick.el,'id',uid);
      this.feet[0].el.replaceWith(this.kick.el);
      if(kickFoot||animate||first!==last){
        this.kneeId=newId();
        this.knee=svg('path',{},svg('clipPath',{id:this.kneeId},lift));
      }
      this.frontFoot=svg('use',{href:'#'+uid},lift);
      this.bean=new Piece(lift,prop('bean'));
    }
    this.lift=lift;
    this.arms=[1,-1].map(side=>new Arm(shoulders,sleeves,hands,side,boundary));
    this.hands=hands;this.sleeves=sleeves;
    this.neck=dress;
    this.scarf=new Piece(dress,p.scarf);
    this.bell=new Piece(dress,p.bell);
    this.face=makeFace(first,last,animate);
    head.append(this.face.el);this.head=head;
    this.figure=group(el,'figure');
    // 向前抬手时，上臂和腕爪一起越过领巾及下颌。肩根的开口由躯干毛色承接。
    this.figure.append(back,legs,torso,shoulders,lift,dress,head,front,sleeves,hands);
  }
  draw(p,t){
    const fly=p.jump;
    pose(this.figure,move(0,-fly));
    // 脚底是站立基准。腰部前倾、屈膝和呼吸由不同的关节承担。
    const {body,at,arms}=feelingMatrices(p);
    pose(this.scales,body);
    this.chest.turn(0,.5,.91,0,-1.45*p.breath,1+.04*p.breath,1+.033*p.breath);
    set(this.ankle,'opacity',Math.max(ease(p.left,13,24),ease(p.kick,.25,.61)));
    this.tail.draw(p,body);
    if(this.tailShade){
      set(this.tailShade,'cx',472+p.dx+p.drag*.5);
      set(this.tailShade,'opacity',.115*ease(p.drape,.8,1));
    }
    for(let i=0;i<2;i++){
      const sign=i?1:-1,x=i?338:256;
      const lift=i?p.right:p.left,k=i?0:p.kick;
      const heel=i?p.rollR:p.rollL;
      const dx=sign*p.stance+(p.stepX||0);
      const h=limit(1-p.dip/77,.81,1.16),w=1+clamp(p.dip/22)*.05;
      if(i===0&&this.kick){
        // 支撑爪逐渐转出脚心，同一片轮廓向前越过腹毛。只有抬脚后才补画腹部下缘。
        const roll=ease(k,0,.66),foot=this.kick;
        const r=X.box(foot.s,foot.d,roll);
        const cx=foot.s.x+dx,cy=564+(foot.s.y-564)*h-lift;
        r.x=cx+(p.dx*.45-48)*k;
        r.y=cy-83*k;
        r.w*=mix(w,1,roll);r.h*=mix(h,1,roll);
        r.angle=mix(heel,-26*k,roll);
        r.px=r.x;r.py=mix(564-lift,r.y,roll);
        foot.render(roll,r);
        // 从腹毛下沿逐渐翻出爪背，避免半透明脚掌透出身后的绿毛。
        if(this.knee&&k<.54){
          const y=533-126*ease(k,.035,.54);
          set(this.knee,'d','M'+(r.x-58)+' '+(y+52)+'q58 -104 116 0v154h-116Z');
          set(this.frontFoot,'clip-path','url(#'+this.kneeId+')');
        }else this.frontFoot.removeAttribute('clip-path');
        visible(this.frontFoot,k>.018);
        const amount=ease(k,.29,.69);
        this.bean.pose(mul(turn(r.x,r.y,r.angle),turn(-2,-1-5*amount,180,1.23,.47+.75*amount)),amount);
      }else{
        this.footPose[i]=pivot(x,564,heel,w,h,dx,-lift);
        this.feet[i].pose(this.footPose[i]);
      }
      set(this.shade[i],'cx',x+dx);
      set(this.shade[i],'rx',35-.16*fly-7*k);
      set(this.shade[i],'opacity',.155*(1-clamp((lift+fly+k*50)/89)));
    }
    // 肩保留前臂的长度。头和领巾分别在颈部接上，金铃绕挂环滞后摆动。
    pose(this.sleeves,arms);pose(this.hands,arms);
    this.arms[0].draw(223,p.L,body,arms);this.arms[1].draw(369,p.R,body,arms);
    pose(this.neck,at(294,312,p.lean*.83,0,p.shoulder*.29));
    this.bell.turn(p.bell,.52,.08,0,-.03*Math.abs(p.bell));
    this.scarf.detail('bib','rotate('+p.bell*.15+' 0 12)');
    this.face.render(t);
    if(p.wiped!==undefined){
      // 擦过眼角以后泪痕慢慢重新积起，另一侧保持原表情的节奏。
      this.stream ||= this.face.el.querySelector('[data-part="tearL"]');
      this.drop ||= this.face.el.querySelector('[data-drop="L"]');
      set(this.stream,'opacity',1-p.wiped);
      this.drop.style.opacity=String(+this.drop.getAttribute('opacity')*(1-p.wiped));
    }
    pose(this.head,at(294,311,p.lean+p.tilt,p.hx,p.nod+p.shoulder*.24));
  }
}
Object.assign(X,{FeelingRig,feelingView,feelingMatrices,Arm});
})();
