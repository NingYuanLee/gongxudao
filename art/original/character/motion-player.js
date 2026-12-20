//! SVG 动画台。播放、反向、拖动、逐帧与连播都使用同一绝对进度。
(() => {
'use strict';
const X=window.XzMotion;
const $=id=>document.getElementById(id);
const fmt=ms=>(ms/1000).toFixed(2);
// 跟随试播只激活选中的局部通道；相同的 live 参数和关节由桌宠实时驱动。
function localSample(move,face){
  const {start:id,clip,tucked}=move,expr=clip==='expression'?move.face:face;
  const make=()=>{
    const actor=clip==='peek'?X.peek(id,tucked):X.followRig(id,tucked,expr);
    const view=tucked?X.perch(actor,id):actor;
    const el=tucked?X.svg('g',{transform:'scale('+(600/44)+')'}):view.el;
    if(tucked)el.append(view.el);
    const {keys}=X;
    return {el,render(t){
      const live=[0,0,0,0,0,0,0,0,0,0,0,1,1,1,1,1];
      const droop=expr===3?8.6:expr===6||expr===7?17.75:0;
      live[3]=-droop;live[4]=droop;
      switch(clip){
        case 'expression': if(!expr)live[2]=X.wink(t,.41,.57);break;
        case 'ear':case 'earR':
          live[clip==='ear'?3:4]+=(clip==='ear'?-1:1)*keys(t,.21,9.6,.39,-4.2,.55,4,.71,-1.9,.86,.8);break;
        case 'tail':live[5]=keys(t,.22,8,.43,4,.7,-7.6,.87,-2.9);break;
        case 'tuft':live[6]=keys(t,.22,12,.4,-6.7,.58,4.3,.79,-2.4);break;
        case 'blink':live[2]=X.wink(t);break;
        case 'glance':live[0]=keys(t,.2,-5.6,.4,-5.6,.73,5.6);break;
        case 'vertical':live[1]=keys(t,.23,-4.3,.47,-4.3,.68,4.3,.82,4);break;
        case 'whiskers':live[7]=keys(t,.24,1.35,.48,-.94,.7,.6);break;
        case 'nose':live[10]=keys(t,.19,2.35,.36,-.38,.52,1.96,.7,-.32);break;
        case 'breath':live[9]=keys(t,.4,1,.52,.95,.88,-.25);break;
        case 'ribbon':live[8]=keys(t,.23,.88,.58,-.66,.82,.28);break;
      }
      view.render(clip==='expression'||clip==='peek'?t:0,live);
    }};
  };
  return expr>=0?X.changeFace(expr,make):make();
}
function assemble(move,face){
  return move.local?localSample(move,face):X.buildMove(move,face);
}
function clock(spans,speed){
  const duration=spans.reduce((t,[d])=>t+d,0);
  const wall=spans.reduce((t,[d,real])=>t+d/(real?1:speed),0);
  function convert(ms,backward){
    let sum=0;
    for(const [length,real] of spans){
      const k=real?1:speed;
      const size=backward?length/k:length;
      const n=Math.min(ms,size);
      sum+=backward?n*k:n/k;
      ms-=n;
      if(ms<=0)break;
    }
    return sum;
  }
  return {wall,duration,at:t=>t>=1?wall:convert(t*duration,false),
    progress:ms=>ms>=wall?1:ms<=0?0:X.clamp(convert(ms,true)/duration)};
}
function createPlayer(done){
  const stage=$('actStage'),slider=$('actTime'),play=$('playAct'),speed=$('actSpeed');
  const compare=$('actCompare'),face=$('actFace');
  const expression=()=>face.closest('label').hidden?-1:Number(face.value);
  let reference,paired=false;
  function arrange(){
    const on=active.mode===3&&paired;
    stage.classList.toggle('paired',on);
    compare.setAttribute('aria-pressed',String(on));
    compare.textContent=on?'收起对照':'对照表情';
    if(!on){
      reference?.svg.remove();reference=null;
    }else{
      const svg=X.stage('表情 · 同步对照',X.feelingView);
      reference=X.expressionForFeeling(active);
      reference.svg=svg;
      svg.append(reference.el);
      stage.prepend(svg);
      reference.render(t);
    }
  }
  const saveFrame=$('saveFrame'),frameStatus=$('frameStatus');
  saveFrame.onclick=()=>{
    if(!clip||!active||(!active.local&&active.mode<3&&!X.windowClip(active.clip)))return;
    frameStatus.hidden=true;
    try{
      X.saveFrame(active,t,expression());
      if(handle)last=0;
    }catch(error){
      frameStatus.textContent='未能导出当前帧。'+error.message;
      frameStatus.hidden=false;
    }
  };
  compare.onclick=()=>{
    if(!clip||active.mode!==3)return;
    paired=!paired;arrange();
  };
  let serial=0,handle=0,active=null,clip,rate,t=0,dir=1,last=0,limit=1,resume=false;
  function pause(){
    resume=false;
    cancelAnimationFrame(handle);handle=0;
    play.textContent=t>0&&t<1?'继续':'播放一次';
    play.setAttribute('aria-pressed','false');
  }
  function seek(q){
    if(!clip)return;
    t=X.clamp(q);
    clip.render(t);
    reference?.render(t);
    slider.value=Math.round(t*1000);
    slider.setAttribute('aria-valuetext',fmt(rate.at(t))+' 秒，共 '+fmt(rate.wall)+' 秒');
    $('actReadout').textContent=fmt(rate.at(t))+' / '+fmt(rate.wall)+' s';
    if(!handle)play.textContent=t>0&&t<1?'继续':'播放一次';
    $('actPrev').disabled=t===0;
    $('actNext').disabled=t===1;
  }
  function tick(now){
    if(!last)last=now;
    const next=rate.at(t)+(now-last)*dir;last=now;
    seek(rate.progress(Math.max(0,next)));
    if(dir>0?t>=limit:t<=limit){
      seek(limit);
      if($('actLoop').checked){
        if(active.start!==active.end||active.clip==='climbOut'||active.clip==='climbIn'){
          dir*=-1;limit=dir>0?1:0;
          $('actReverse').setAttribute('aria-pressed',String(dir<0));
        }
        else seek(dir>0?0:1);
      }else{
        pause();
        done?.(dir,limit);
        return;
      }
    }
    handle=requestAnimationFrame(tick);
  }
  function start(direction=1,boundary=direction>0?1:0){
    if(!clip)return;
    pause();
    dir=direction;limit=boundary;last=0;
    if((dir>0&&t>=1)||(dir<0&&t<=0))seek(dir>0?0:1);
    play.textContent='暂停';
    play.setAttribute('aria-pressed','true');
    $('actReverse').setAttribute('aria-pressed',String(dir<0));
    handle=requestAnimationFrame(tick);
  }
  function stop(){
    pause();
    serial++;
  }
  // 当前帧同步重装五官。保留时间轴、方向、速度、循环、圆盘目的地和进行中的连播。
  face.addEventListener('change',()=>{
    if(!clip||$('facePicker').hidden)return;
    const next=assemble(active,expression());
    next.render(t);
    clip.el.replaceWith(next.el);
    clip=next;
    if(handle)last=0;
  });
  async function show(m,autoplay=false,progress=0){
    stop();
    const rev=serial;
    active=m;clip=null;t=0;dir=1;
    compare.hidden=m.mode!==3;
    $('facePicker').hidden=m.mode===2||m.mode===3||m.clip==='expression';
    $('facePicker').firstChild.textContent=m.mode===0?'表情':'试配';
    face.title=m.mode===0?'只替换五官，保留姿态和进度':'仅供原画对照。桌宠在这个模式下使用动作自带的表情。';
    const editable=m.mode>=3||X.windowClip(m.clip);
    $('inspectFrame').hidden=!editable;$('inspectFrame').disabled=true;
    saveFrame.hidden=!editable&&!m.local;saveFrame.disabled=true;frameStatus.hidden=true;
    reference=null;
    $('actReverse').setAttribute('aria-pressed','false');
    $('actMove').textContent=m.name;
    $('actNote').textContent=m.note;
    $('actControls').disabled=true;
    slider.value=0;
    stage.setAttribute('aria-busy','true');
    stage.dataset.playable='false';
    if(!stage.firstChild)stage.textContent='正在装配 SVG 图层…';
    try{
      await X.ready();
      if(rev!==serial)return;
      clip=assemble(m,expression());
      rate=clock(X.timetable(m),+speed.value);
      const viewBox=m.mode===1?(clip.viewBox||X.callView):m.mode===3?X.feelingView:m.mode===4?X.sceneView:'0 0 600 600';
      const svg=X.stage(X.poseTitle(m.mode,m.start)+' · '+m.name,viewBox);
      svg.append(clip.el);
      stage.replaceChildren(svg);
      arrange();
      seek(progress);
      stage.dataset.playable='true';
      stage.dataset.clip=m.clip;
      stage.dataset.route=m.route.join('-');
      $('actControls').disabled=false;
      saveFrame.disabled=saveFrame.hidden;
      $('inspectFrame').disabled=$('inspectFrame').hidden;
      if(autoplay)start();
    }catch(error){
      stage.textContent='动画加载失败，请检查本地分层数据。'+error.message;
      stage.dataset.playable='false';
      console.error(error);
    }finally{
      if(rev===serial)stage.setAttribute('aria-busy','false');
    }
  }
  play.onclick=()=>handle?pause():start(t>0&&t<1?dir:1);
  $('actReverse').onclick=()=>start(handle?-dir:-1);
  $('actPrev').onclick=()=>{pause();seek(t-1000/(30*rate.duration))};
  $('actNext').onclick=()=>{pause();seek(t+1000/(30*rate.duration))};
  slider.oninput=()=>{pause();seek(+slider.value/1000)};
  speed.onchange=()=>{
    if(!clip)return;
    rate=clock(X.timetable(active),+speed.value);
    last=0;
    seek(t);
  };
  const dialog=$('actLarge'),panel=$('actPanel');
  const zoom=$('actZoom');
  zoom.onclick=()=>{
    if(dialog.open)return dialog.close();
    dialog.append(panel);
    zoom.textContent='收起';
    dialog.showModal();
    zoom.focus();
  };
  dialog.addEventListener('close',()=>{
    $('actColumn').append(panel);
    zoom.textContent='放大';
    zoom.focus({preventScroll:true});
  });
  // 切到其他标签时冻结时钟。返回时保留方向与圆盘折返的分段终点。
  document.addEventListener('visibilitychange',()=>{
    if(document.hidden&&handle){
      pause();
      resume=true;
    }else if(!document.hidden&&resume)start(dir,limit);
  });
  return {show,stop,pause,seek,start,get direction(){return dir},get move(){return active},get playing(){return !!handle},get position(){return t}};
}
Object.assign(X,{clock,createPlayer,assembleMove:assemble});
})();
