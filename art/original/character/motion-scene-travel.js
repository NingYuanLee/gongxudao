//! 全侧行走和低趴入睡使用相应方向的定稿。支撑脚留在地面，身体跟随两脚的实际落点。
(() => {
'use strict';
const X=window.XzMotion;
const {svg,set,point,matrix,move,mul,pivot,arc,ease,mix,clamp,visible}=X;
const {item,group,pose,hold,wave,bounce}=X.sceneArt;
function shade(parent,x,w){
  return svg('ellipse',{cx:x,cy:563,rx:w,ry:6,fill:'#25514a',opacity:.14},parent);
}
// 脚掌仍用全侧原画。小腿从膝窝向脚踝收窄，在脚背前以毛束收笔，关节内侧不描横线。
function shank(parent,foot,near,dir=1){
  const layer=group(parent,'ankle');
  const fill=X.artSource(X.prop('scene-haunch')).querySelector('path').getAttribute('fill');
  const shin=svg('path',{fill},layer);
  const shade=svg('path',{fill:'#236c62',opacity:near?.32:.61},layer);
  const sheen=svg('path',{fill:'#cbf4c9',opacity:near?.36:.21},layer);
  const line=svg('path',{fill:'#0b3535'},layer);
  const scale=foot.p.w/69;
  return(x,y,deg,kx,ky,alpha=1)=>{
    visible(layer,alpha>.001);
    if(alpha<=.001)return;
    set(layer,'opacity',alpha);
    pose(layer,pivot(0,0,deg,dir*scale,1,x,y));
    const a=deg*Math.PI/180,c=Math.cos(a),s=Math.sin(a);
    const u=dir*((kx-x)*c+(ky-y)*s)/scale;
    const v=Math.min(-48,(ky-y)*c-(kx-x)*s);
    const m=mix(v,-39,.63),l=mix(u-32,-33,.6),r=mix(u+29,16,.72);
    const left='M'+[u-29,v]+'Q'+[l,m,-33,-33],right='M16 -33Q'+[r,m,u+27,v];
    set(shin,'d',left+'L-31 -27 -25 -30 -26 -25 -17 -29 -19 -24 -10 -28 -6 -24 0 -29 4 -25 10 -30 16 -27'+
      'L'+right.slice(1)+'Q'+[u+5,v-25,u-29,v]+'Z');
    set(shade,'d',left+'L-31 -28 -26 -31 -20 -28 -22 -36 -15 -31Q'+[l+12,m,u-9,v-2]+'Z');
    set(sheen,'d','M'+[u+8,v-5]+'Q'+[r-7,m,10,-35]+'L4 -39 7 -33 -4 -45 1 -42Q'+[r-14,m,u+2,v+5]+'Z');
    set(line,'d',left+'L-34 -22Q'+[l-10,m,u-29,v]+'Z'+right+'Q'+[r+9,m,16,-33]+'Z');
  };
}
Object.assign(X.sceneLayers,{ankle:'小腿与脚踝'});
X.sceneArt.shank=shank;
function profile(dir,run){
  const el=svg('g',{'data-stride':dir}),actor=new X.Actor(dir===1?17:25);
  const p=actor.parts,shadows=[shade(el,0,29),shade(el,0,29)];
  const ear=dir===1?'earL':'earR',eye=dir===1?'eyeL':'eyeR',arm=dir===1?'armL':'armR';
  const ribbon=run?item(el,'ribbon'):null,band=run?item(actor.el,'sweat'):null;
  el.append(actor.el);
  const other=run?new X.Piece(actor.el,p[arm].p):null;
  if(other)p.body.el.before(other.el);
  const feet=dir===1?['footL','footR']:['footR','footL'];
  const legs=run&&feet.map((key,i)=>{
    const part=p[key],root=group(null,i?'legFar':'legNear');
    part.el.before(root);root.append(part.el);
    const lower=shank(root,part,!i,dir),thigh=item(root,'haunch');
    return {lower,thigh};
  });
  function draw(x,travel,t,n,gaze=0,ready=1,startTurn=false,endTurn=false,pace=false,walk=null){
    const d=clamp(t)*n,index=Math.min(n-1,Math.floor(d)),u=d-index;
    const step=travel/(n-1),hop=arc(u),stride=hop*(index%2?-1:1);
    const foot=step*mix(Math.max(0,index-1),Math.min(n-1,index+1),ease(u));
    const planted=step*index;
    const motion=walk?walk.weight:travel?1:pace?.58:0;
    const along=x+dir*(run?travel*t:(foot+planted)*.5);
    const forward=(startTurn?ease(t,0,.29):1)*(endTurn?1-ease(t,.71,1):1);
    // 跑步时先蹬地，再让双脚同时离地。转弯前收步降低重心，头仍看着前方。
    const drive=run?forward*ready:0;
    const flying=arc(u,.34,1)*drive*motion;
    const land=arc(u,0,.451)*drive*motion;
    const up=run?31*flying-7*land:hop*motion*6;
    const turn=dir*(23*drive+2.5*stride*motion+4*land-gaze*8);
    const stand=pivot(300,523,turn,1,1,along,-up);
    const face=mul(stand,pivot(p.head.p.x,321,-dir*(gaze*9+motion*stride*2+11*drive)));
    const arms=run?dir*drive*(49*Math.cos(Math.PI*d)-17):dir*stride*motion*21;
    if(other){
      // 折返时让远侧肩收进胸后，保持整条前肢的实色。
      const swing=pivot(p[arm].p.x,p[arm].p.t+4,-arms-28*dir*drive,.94,.99,dir*mix(-26,43,drive),-8);
      other.pose(mul(stand,swing));
      visible(other.el,drive>0);
    }
    for(const [key,part] of Object.entries(p)){
      if(key.startsWith('foot'))continue;
      let tf=stand;
      if(key===arm)tf=mul(stand,pivot(part.p.x,part.p.t+3,arms));
      if(key==='tail')tf=mul(stand,pivot(dir===1?231:369,471,dir*(-6*gaze+stride*motion*(run?14:7))));
      if(key==='bell')tf=mul(stand,pivot(part.p.x,part.p.t,-18*dir*stride*motion));
      if(X.face.test(key)){
        tf=face;
        if(key===ear)tf=mul(tf,pivot(part.p.x,part.p.b,dir*(motion*hop*(run?10:4)+gaze*5)));
      }
      part.pose(tf);
    }
    for(const [i,key] of feet.entries()){
      const part=p[key],f=part.p,air=index%2===i,amount=air?hop*motion:0;
      let tx=f.x+x+dir*(air?foot:planted),raise=amount*19,angle=dir*(u-.5)*amount*39;
      // 桌面行走时，窗口跟着两脚的中点平移。把身体已走过的路程还给支撑脚。
      const ground=walk?(i?-walk.y:walk.y):0;
      if(walk){
        tx+=i?-walk.x:walk.x;
        raise-=ground;
        set(shadows[i],'cy',563+ground);
      }
      if(run){
        // 着地前先伸爪，再向后收至重心下方。承重段足底锁在世界坐标，蹬离后才向后摆。
        const planted=(index%2===i),span=travel/n;
        const load=ease(u,.363,.81),reach=ease(u,.083,.757),catchStep=ease(u,.758,1);
        const toe=planted?mix(24-span*u,-88,load)+27*catchStep:
          -61+150*reach-65*catchStep;
        const high=planted?42*ease(u,.369,1)+17*arc(u,.42,.97):
          42+17*arc(u,0,.52)-42*ease(u,.58,1);
        const roll=planted?41*ease(u,.306,.85)-4*catchStep:
          37+9*arc(u,0,.364)-54*reach+17*catchStep;
        const blend=drive;
        tx=mix(f.x+along,along+300+dir*toe,blend);
        raise=high*blend;angle=dir*roll*blend;
        const [hx,hy]=point(stand,300-dir*(i?-9:15),475);
        const kx=mix(hx,tx,.58)+dir*(18+11*arc(u)),ky=Math.min(hy+5,f.b-raise-60);
        const visibleLeg=ease(blend,.058,.41);
        legs[i].lower(tx,f.b-raise,angle,kx,ky,visibleLeg);
        legs[i].thigh(mix(hx,kx,.62),ky+5,-9*dir,dir*.81,.765,visibleLeg);
      }
      part.pose(pivot(f.x,f.b,angle,1,1,tx-f.x,-raise));
      set(shadows[i],'cx',tx);
      set(shadows[i],'opacity',.14*(1-clamp((raise+ground)/46))*(pace?1:ready)*forward);
    }
    X.look(p[eye],gaze*3*dir,-7*gaze);
    X.blinkEye(p[eye],walk?walk.blink:X.wink(t,.4,.56)*motion);
    if(run){
      const [bx,by]=point(face,dir===1?277:323,153);
      const [rx,ry]=point(face,dir===1?182:418,161);
      const adjust=pace?24*(1-ready):0;
      ribbon(rx,ry-adjust,turn+dir*(7-17*stride-11*drive),dir*.91,.91,ready);
      band(bx,by-adjust,turn-dir*(2+11*drive),dir*.927,.94,ready);
    }
  }
  return {el,draw};
}
// 同一套侧身溜达的 SVG 部件。步幅、坡度和最后半步由桌面实际落点决定。
X.walkTo=dir=>{
  const rig=profile(dir,false);
  return {el:rig.el,render(t,live){
    rig.draw(0,0,t,2,0,1,false,false,false,{x:live[12],y:live[13],weight:live[14],blink:live[2]});
  }};
};
// 发带两侧的弧度不同，正脸处把两边的笔触对齐，再转到另一侧。星星沿额头走，结留在脑后。
function runningBand(turn){
  const back=svg('g');
  turn.prepend(back);
  const tie=item(back,'ribbon');
  const band=new X.Piece(turn,X.prop('scene-sweat')),art=band.inline();
  const [cloth,shade,fold,stripe,edge]=art.querySelectorAll(':scope > path');
  const star=art.lastElementChild,base=X.through(star,art);
  set(star,'data-detail','star');
  const accents=[shade,fold,edge].map(el=>[el,+el.getAttribute('opacity')]);
  // 深色带边从左端开始，先沿上缘的两段三次曲线走到右端；高光是一条开放曲线。
  const sweep=(path,closed)=>{
    const d=path.getAttribute('d'),p=X.cubicData(d,X.I);
    const last=p.length/2-1;
    const opposite=p.map((_,i)=>{
      const k=i>>1,j=closed?(6-k+last)%last:last-k;
      return i%2?p[j*2+1]:-p[j*2];
    });
    return t=>{
      const v=p.map((x,i)=>X.round(mix(x,opposite[i],t)));
      set(path,'d',t?'M'+v.slice(0,2)+'C'+v.slice(2)+(closed?'Z':''):d);
    };
  };
  const rim=sweep(cloth,true),light=sweep(stripe,false);
  return dir=>{
    const side=Math.abs(dir),open=1-dir*dir;
    const width=(dir<0?-1:1)*(.927+.25*open);
    band.pose(pivot(0,0,-dir*2,width,.94,300-23*dir,153-5*open));
    rim((1-side)*.5);light((1-side)*.5);
    for(const [el,opacity] of accents)set(el,'opacity',opacity*side);
    set(star,'transform',matrix([...base.slice(0,4),base[4]*side,base[5]]));
    tie(300-118*dir,161,dir*7,dir*.91,.91);
  };
}
function stroll(spec,second){
  const run=spec.key==='run',chase=!run&&second;
  const el=svg('g',{'data-scene':spec.key,'data-travel':'walk'});
  const right=profile(1,run);el.append(right.el);
  if(chase){
    const insect=item(el,'butterfly');
    return {el,render(t){
      const watching=hold(t,.055,.372,.624,.942);
      const u=t<.5?ease(t,.056,.445):1-ease(t,.572,.965);
      right.draw(0,81,u,4,watching);
      const fly=hold(t,0,.125,.824,1),q=wave(t,2);
      insect(460+85*u-42*q,276-162*watching+44*wave(t,1),-7+18*wave(t,3),(.49+.67*bounce(t,14))*.95,.97,fly);
    }};
  }
  const left=profile(-1,run);el.append(left.el);
  const space=run?145:94;
  const stops=run?[0,.175,.332,.67,.829,1]:[0,.173,.337,.663,.827,1];
  const turn=group(el,'turn');
  let route;
  return {el,render(t){
    const k=stops.slice(1).findIndex(v=>v>=t),u=clamp((t-stops[k])/(stops[k+1]-stops[k]));
    const turning=k===1||k===3;
    visible(turn,turning);visible(right.el,k===0||k===4);visible(left.el,k===2);
    const n=run?(second?4:2):4;
    if(turning){
      // 经过半侧与正面，调头时保留左右脚的先后。两次转身共用一条可反向拖动的路线。
      if(!route){
        route=X.route([17,1,0,9,25]);turn.append(route.el);
        if(run)route.band=runningBand(turn);
      }
      const v=k===1?u:1-u,dir=1-2*ease(v,.14,.86);
      pose(turn,move(k===1?space:-space,0));
      route.render(v);
      if(run)route.band(dir);
    }else if(k===0)right.draw(0,space,u,n,0,1,false,true);
    else if(k===2)left.draw(space,space*2,u,run?2*n:2*n-1,0,1,true,true);
    else right.draw(-space,space,u,n,0,1,true,false);
  }};
}
function bed(){
  const el=svg('g',{'data-scene':'sleep'}),actor=new X.Actor(21),p=actor.parts;
  // 睡着后耳根留在头侧，耳尖沿外弧落向枕面。耳廓取垂耳原稿，不把竖耳整片扳倒。
  const folded=['earL','earR'].map(key=>{
    const spec=X.model('m7')[key],from=X.model(21);
    const down=X.describe(key,[spec.id,...mul(move(9,123),spec.m)]);
    const track=new X.Track(key,from,{...from,[key]:down});
    p[key].el.replaceWith(track.el);
    return track;
  });
  const under=group(el,'bed'),pillow=item(under,'pillow');
  const shadow=shade(under,299,213);
  el.append(actor.el);
  const covers=group(el,'quilt'),quilt=item(covers,'quilt');
  const breath=[0,1,2].map(()=>item(covers,'sleepy'));
  return {el,draw(t,dream,rest=1){
    const air=bounce(t,dream?2:1)*rest;
    const twitch=dream?(arc(t,.191,.37)-.61*arc(t,.375,.568)):0;
    const y=rest*28-5*air-4*twitch;
    const head=pivot(300,446,-4*rest+2*twitch,1,1,rest*-5,y);
    for(const [i,track] of folded.entries()){
      const u=ease(rest,.03,.929),r=X.box(track.s,track.d,u);
      r.angle=(i?1:-1)*(-9*twitch+1.7*air);
      r.px=i?380:220;r.py=316;
      track.render(u,r);
      pose(track.el,head);
      // 独立耳尖轻颤，颅顶不会跟着整片抬起。
      if(r.angle)pose(track.el,mul(head,pivot(r.px,r.py,r.angle)));
    }
    for(const [key,part] of Object.entries(p)){
      if(key.startsWith('ear'))continue;
      if(X.face.test(key)){
        part.pose(head);
      }else if(key==='tail')part.pose(pivot(405,478,16*rest+2*air+9*twitch,1,.93+.07*(1-rest)));
      else if(key.startsWith('arm'))part.turn(twitch*(key==='armL'?9:-4),.5,1,0,-twitch*4);
      else if(key==='body'||key==='chest')part.turn(0,.5,1,0,0,1+.016*air,1+.034*air);
      else part.turn(0,.5,.9,0,-air*1.8);
    }
    for(const eye of [p.eyeL,p.eyeR])X.blinkEye(eye,rest);
    pillow(300,518+25*(1-rest),0,1.08,.87,rest);
    quilt(300,525+63*(1-rest)-air*4,0,1.04,1.03+air*.071,rest);
    set(shadow,'opacity',.14*rest);
    breath.forEach((mark,i)=>{
      const u=(t+i/3)%1,scale=.46+u*.34;
      mark(483+78*u+13*Math.sin(u*6),291-196*u,12*u-11,scale,scale,rest*hold(u,0,.16,.74,1));
    });
  }};
}
function sceneTravel(spec,clip){
  const second=clip===spec.clips[1].id;
  if(spec.key!=='sleep')return stroll(spec,second);
  const sleep=bed();
  return {el:sleep.el,render:t=>sleep.draw(t,second)};
}
function scenePace(a,b){
  // 两种步态朝向相同。换脚的同时从站直过渡到前倾，减速沿相反的受力顺序还原。
  const runner=profile(1,true);
  const el=svg('g',{'data-scene':a.key+'-'+b.key,'data-travel':'pace'});
  el.append(runner.el);
  return {el,render(t){
    const u=a.key==='walk'?t:1-t;
    const stride=.76*u+.24*u*u;
    runner.draw(0,0,stride,2,0,ease(u,.12,.84),false,false,true);
  }};
}
function sceneTurn(spec){
  const asleep=spec.key==='sleep',run=spec.key==='run';
  const el=svg('g',{'data-turn':spec.key});
  const start=asleep?bed():profile(1,run);
  el.append(start.el);
  let route;
  return {el,render(t){
    const threshold=asleep?.31:.178;
    const atStart=t<threshold;
    visible(start.el,atStart);
    if(atStart){
      const u=1-ease(t,0,threshold);
      if(asleep)start.draw(0,false,u);else start.draw(0,0,0,4,0,u);
    }else{
      if(!route){
        route=X.route(asleep?[21,5,0]:[17,1,0]);el.append(route.el);
      }
      route.render((t-threshold)/(1-threshold));
    }
    if(route)visible(route.el,!atStart);
  }};
}
Object.assign(X,{sceneTravel,sceneTurn,scenePace});
})();
