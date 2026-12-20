//! 心情、情景停留姿态与当前帧的分层 SVG 导出。保留原画笔触，排除播放器缓存。
(() => {
'use strict';
const X=window.XzMotion;
const names={
  'window-frame':'木拱与窗洞','window-sprig':'窗边新芽','window-sill':'窗台','window-curtain':'门帘 · 双幅绣纹',
  portrait:'探出窗外的头部',collar:'颈下翻领',ledgeGrip:'弯腕扣沿',pawShadow:'爪下投影',
  haunches:'髋部与尾根',ankleL:'翻掌 · 左后脚',ankleR:'翻掌 · 右后脚',window:'树洞小窗',
  root:'耳根毛',veil:'口鼻毛',nape:'后颈毛',cheek:'脸颊毛',shoulder:'肩部',bib:'腹毛前缘',
  horn:'通知喇叭',signal:'声纹',bubble:'通知气泡',carry:'握爪',
  tail:'尾巴',footL:'左后脚',footR:'右后脚',body:'躯干',chest:'胸腹毛',armL:'左前肢',armR:'右前肢',
  scarf:'红领巾',bell:'金铃',earL:'左耳',earR:'右耳',head:'头与脸颊',tuft:'呆毛',accent:'表情符号',
  spotL:'左眉斑',spotR:'右眉斑',eyeL:'左眼',eyeR:'右眼',nose:'鼻头',mouth:'嘴巴',tearL:'左泪',tearR:'右泪',
  contact:'脚底投影',feet:'后脚',torso:'身体',kick:'抬脚',shoulders:'肩与前肢',neck:'领巾与铃铛',
  expression:'表情',hands:'腕爪',pawL:'左爪',pawR:'右爪',sleeve:'上臂',mitt:'腕爪',bean:'掌垫',
  yoke:'肩与胸腰',shoulderL:'左肩',shoulderR:'右肩',mantle:'肩峰与肩毛',
  tailFront:'尾巴前层',wrapTail:'腹前卷尾',lowTail:'贴地垂尾',tailBase:'尾根',tailSweep:'尾身',tailTip:'乳白尾尖',
  'scene-pan-front':'锅身与近侧锅沿','scene-tub-front':'浴桶前沿','scene-deck-front':'躺椅前架','scene-basin-front':'洗衣盆前沿',
  'scene-weight-front':'哑铃前侧铃片','scene-wake-front':'近侧水面','scene-commode-front':'马桶座圈前沿',
  overChest:'胸前尾毛',actor:'角色',turn:'转身',outline:'墨线',watercolor:'水彩',bed:'枕垫与投影',quilt:'盖毯与呼吸符号'
};
const ink='http://www.inkscape.org/namespaces/inkscape';
function layer(el,id,title){
  el.id=id;
  el.setAttributeNS(ink,'inkscape:groupmode','layer');
  el.setAttributeNS(ink,'inkscape:label',title);
}
// 跨层的耳朵、脚掌或卷尾可能仅露出一部分。保留原层和前景遮罩，
// 将前景副本上的裁切与渐变改成本地唯一 ID，单独编辑时不会联动。
function foreground(source,ref){
  const holder=X.svg('g');
  for(const a of ref.attributes)if(a.localName!=='href')holder.setAttribute(a.name,a.value);
  const copy=source.cloneNode(true);
  copy.removeAttribute('id');
  const ids=new Map();
  for(const def of copy.querySelectorAll('[id]')){
    const id=X.newId();ids.set(def.id,id);def.id=id;
  }
  if(ids.size){
    for(const el of [copy,...copy.querySelectorAll('[clip-path],[mask],[fill],[stroke]')]){
      for(const key of ['clip-path','mask','fill','stroke']){
        const attr=el.getAttribute(key);
        if(attr?.startsWith('url(#')&&ids.has(attr.slice(5,-1))){
          el.setAttribute(key,'url(#'+ids.get(attr.slice(5,-1))+')');
        }
      }
    }
  }
  holder.append(copy);
  ref.replaceWith(holder);
}
function sheet(pick=-1,category=-1,frame=null,nodeOnly=false){
  const single=pick>=0,scene=category>=0;
  // 任意模式的单帧只按该模式的姿态索引取图，跟随圆盘的编号可到 32。
  const entries=frame?[[pick,X.poseTitle(frame.move.mode,pick)]]:scene?X.scenes.map((v,i)=>[i,v.name]).filter(([n])=>X.scenes[n].group===category):[...X.tags.entries()];
  const cols=entries.length===6?3:4,w=scene?768:600,h=scene?728:600;
  // 泳池两端和骑行时的耳尖超出常规缩略图的裁切，保留完整的舞台边距。
  const fullStage=scene&&single&&['swim','cycle'].includes(X.scenes[pick].key);
  const preview=fullStage?{width:w,height:h,viewBox:X.sceneView}:{width:716,height:668,viewBox:'-58 -63 716 668'};
  const size=single?(scene?preview:{width:580,height:590,viewBox:'10 0 580 590'}):
    {width:w*cols,height:h*2,viewBox:'0 0 '+(w*cols)+' '+(h*2)};
  if(frame){
    const viewBox=frame.move.mode===0?'0 0 600 600':scene?X.sceneView:frame.move.mode===1?X.callView:X.feelingView;
    const [,,width,height]=viewBox.split(' ');
    Object.assign(size,{width,height,viewBox,'data-clip':frame.move.clip,'data-progress':frame.t});
  }
  const root=X.svg('svg',{...size,'stroke-linecap':'round','stroke-linejoin':'round'});
  root.setAttributeNS('http://www.w3.org/2000/xmlns/','xmlns:inkscape',ink);
  X.svg('title',{},root).textContent=frame?frame.label:single?(scene?X.scenes[pick].name:X.tags[pick]):
    '序仔 · '+(scene?'情景演绎 · '+X.sceneCategories[category]:'八种心情')+'（全身姿态，待审）';
  X.svg('defs',{},root);
  for(const [index,[n,name]] of entries.entries()){
    if(single&&n!==pick)continue;
    const group=X.withOriginalArt(()=>{
      if(!frame)return scene?X.scenePose(n):X.feelingPose(n);
      const clip=frame.move.local?X.assembleMove(frame.move,frame.face):X.buildMove(frame.move,frame.face);
      clip.render(frame.t);
      return clip.el;
    });
    const call=frame?.move.mode===1;
    const prefix=(scene?'scene-':call?'call-':frame?.move.mode===0?'follow-':frame?.move.mode===2?'face-':'feeling-')+n;
    layer(group,prefix,String(n+1).padStart(2,'0')+'  '+(call?X.poseTitle(1,n):name));
    if(!single){
      const x=w*(index%cols)+(scene?84:0),y=h*Math.floor(index/cols)+(scene?96:0);
      group.setAttribute('transform','translate('+x+' '+y+')');
    }
    root.append(group);
    // 停留稿可以直接移到前景。运动中先检查前景是否仍在部分遮挡。
    for(const part of group.querySelectorAll('[style],[opacity="0"]')){
      if(part.style.display==='none'||part.getAttribute('opacity')==='0')part.remove();
    }
    for(const ref of group.querySelectorAll('use')){
      const source=group.querySelector(ref.getAttribute('href'));
      if(!source)throw Error('未能还原前景层');
      if(frame&&(ref.hasAttribute('clip-path')||ref.hasAttribute('mask')||Number(ref.getAttribute('opacity')??1)!==1)){
        foreground(source,ref);
        continue;
      }
      source.removeAttribute('id');
      ref.replaceWith(source);
    }
    for(const path of group.querySelectorAll('path[data-curve="elbow"]'))if(!path.getAttribute('d'))path.remove();
    let i=0;
    const selector='g[data-part],g[data-joint],g[data-zone]'+(frame?',g[data-track]':'');
    for(const part of group.querySelectorAll(selector)){
      const k=part.dataset.part||part.dataset.joint||part.dataset.zone||part.dataset.track;
      const label=(part.dataset.part&&names[k])||X.sceneLayers?.[k]||names[k]||part.firstElementChild?.dataset.title;
      if(label&&part.childElementCount)layer(part,prefix+'-'+(++i)+'-'+k,label);
    }
    for(const part of [...group.querySelectorAll('g')].reverse())if(!part.childElementCount)part.remove();
  }
  if(root.querySelector('image,use,script'))throw Error('原画仍含预览引用');
  return nodeOnly?root:serialize(root);
}
function serialize(root){
  const defs=root.querySelector(':scope > defs')||root.insertBefore(X.svg('defs'),root.firstChild);
  // 水彩渐变和裁切按 ID 去重，避免把其他姿态及道具的数据一起导出。
  const serializer=new XMLSerializer();
  const known=new Set([...root.querySelectorAll('[id]')].map(el=>el.id));
  X.copyDefinitions(defs,serializer.serializeToString(root),known);
  return '<?xml version="1.0" encoding="UTF-8"?>\n'+serializer.serializeToString(root);
}
// 独立 SVG 只在首次选中该组时生成，翻页后复用。
const thumbnails=new Map();
function thumbnail(n,category){
  const key=category+'-'+n;
  if(!thumbnails.has(key)){
    const xml=sheet(n,category);
    thumbnails.set(key,URL.createObjectURL(new Blob([xml],{type:'image/svg+xml'})));
  }
  const img=new Image();
  img.alt='';
  img.src=thumbnails.get(key);
  return img;
}
X.feelingThumbnail=n=>thumbnail(n,-1);
X.sceneThumbnail=n=>thumbnail(n,X.scenes[n].group);
function download(xml,name){
  const data=new Blob([xml],{type:'image/svg+xml;charset=utf-8'});
  const a=document.createElement('a');
  a.href=URL.createObjectURL(data);
  a.download=name;
  a.click();
  setTimeout(()=>URL.revokeObjectURL(a.href),30000);
}
// 根据本次点击的精确进度重新装配，不读取缩略图，也不改动播放中的关节或计时。
X.frameSheet=(move,t,face=-1)=>{
  const {mode,start}=move;
  const label=[X.poseTitle(mode,start),move.name,...(move.tucked?['小窗']:[]),...((mode===4||move.local)&&X.tags[face]?[X.tags[face]]:[]),String(Math.round(t*1000)).padStart(4,'0')].join('-');
  const category=mode===4?X.scenes[start].group:-1;
  return {xml:sheet(start,category,{move,t,label,face}),name:'序仔-'+label+'.svg'};
};
X.saveFrame=(move,t,face)=>{
  const {xml,name}=X.frameSheet(move,t,face);
  download(xml,name);
};
// 分层查看与导出复用当前帧装配。独立文件从所选图层重算依赖，预览页不重复挂载渐变。
X.vectorSheet={
  title:k=>names[k]||X.sceneLayers[k],
  frame(move,t,face=-1){
    const category=move.mode===4?X.scenes[move.start].group:-1;
    return sheet(move.start,category,{move,t,label:move.name,face},true);
  },
  save(svg,name){
    const copy=svg.cloneNode(true);
    for(const node of copy.querySelectorAll('[data-excluded]'))node.remove();
    for(const g of [...copy.querySelectorAll('g')].reverse())if(!g.childElementCount)g.remove();
    copy.setAttributeNS('http://www.w3.org/2000/xmlns/','xmlns:inkscape',ink);
    const title=copy.querySelector(':scope > title')||X.svg('title',{},copy);
    title.textContent=name;
    let i=0,previous=null;
    for(const el of copy.querySelectorAll('[data-layer]')){
      const label=el.dataset.layer;
      el.removeAttribute('data-layer');
      // 同一笔触的描边和填色相邻时合成一个可编辑组，不能为了合并移走夹在中间的层。
      if(el.localName==='g'){
        layer(el,el.id||'part-'+(++i),label);
        previous=null;
      }else{
        if(!previous||previous!==el.previousElementSibling||previous.getAttributeNS(ink,'label')!==label){
          previous=X.svg('g');
          layer(previous,'part-'+(++i),label);
          el.before(previous);
        }
        previous.append(el);
      }
    }
    const {width:w,height:h}=copy.viewBox.baseVal;
    X.set(copy,'width',w);X.set(copy,'height',h);
    download(serialize(copy),'序仔-'+name+'.svg');
  }
};
function exportSheet(id,statusId,which){
  const button=document.getElementById(id),status=document.getElementById(statusId);
  button.onclick=async()=>{
    const category=which();
    button.disabled=true;
    status.textContent='正在整理图层…';
    try{
      await X.ready();
      const name=category<0?'xuzai-feelings.svg':'xuzai-scenes-'+(category+1)+'-'+X.sceneCategories[category]+'.svg';
      download(sheet(-1,category),name);
      status.textContent='';
    }catch(error){
      status.textContent='未能导出。'+error.message;
    }finally{button.disabled=false}
  };
}
exportSheet('saveFeelings','saveStatus',()=>-1);
exportSheet('saveScenes','sceneStatus',()=>Number(document.getElementById('sceneTabs').dataset.group));
})();
