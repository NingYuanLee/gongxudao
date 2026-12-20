//! 按身体部位查看母稿。缩略图直接取 SVG 的拼版坐标，动作链接回到对应分层。
(() => {
'use strict';
const X=window.XzMotion,library=window.XzBody,$=id=>document.getElementById(id);
const parts=Object.keys(library);
const modes=[...X.modes,{name:'背影视图',poses:['半背','全背']}];
const modeNames=['跟随','通知','表情','心情','情景','背影'];
const byArt=new Map();
const file=key=>'review/body/'+key+'.svg';
const pad=n=>String(n).padStart(2,'0');
function url(mode=-1,pose=-1,key='',query=''){
  const params=new URLSearchParams();
  if(key)params.set('part',key);
  if(mode>=0)params.set('bodyMode',mode);
  if(mode>=0&&pose>=0)params.set('bodyPose',pose);
  if(query)params.set('bodyFind',query);
  return (params.size?'?'+params:'')+'#motion';
}
function title(m,n){
  return m===5?modes[m].poses[n]:X.poseTitle(m,n);
}
function describe(code){
  const [mode,n,clip,at]=code.split('.');
  const m=+mode,i=+n;
  const name=title(m,i);
  const move=clip&&modes[m].moves[i].find(v=>v.clip===clip);
  const what=move&&(Number(at)>0||m>=3||m===1&&i===1)?move.name:'';
  return {m,i,move,name,what,at:+at||0};
}
function origin(frame){
  const {m,i,move,at}=describe(frame);
  const params=new URLSearchParams({layers:m,pose:i});
  if(move&&(at||m>=3||m===1&&i===1)){
    if(move.start===move.end)params.set('clip',move.clip);
    else params.set('to',move.end);
    params.set('at',at);
  }
  return '?'+params+'#rig';
}
let count=0,rawCount=0;
for(const k of parts){
  const sheet=library[k];
  let a=0,b=0;
  for(const row of sheet.items){
    row.code=row.bind?'A'+pad(++a):'B'+pad(++b);
    row.key=k;
    if(row.art!=null)byArt.set(row.art,k);
    const tags=[...new Set(row.poses.map(p=>Number(p.split('.')[0])))];
    row.caption=tags.filter(i=>i<5).length===5?'五条轨道共用':tags.map(i=>modeNames[i]).join(' · ');
    if(row.frame){
      const {m,name,at}=describe(row.frame);
      row.caption=modeNames[m]+(row.name.includes(name)?'':' · '+name)+(at?'  '+at/10+'%':'');
    }
    count++;
  }
  rawCount+=a;
}
// 关节组优先按所选关节定位。原画按编译后的部件索引定位，避免把着地的整条后腿归到脚尖。
const jointFile={legNear:'legs',legFar:'legs',ankle:'legs',armL:'arms',armR:'arms',pawL:'paws',pawR:'paws',
  lips:'mouth',shoulderL:'shoulders',shoulderR:'shoulders',tail:'tail',wrapTail:'tail',lowTail:'tail'};
function source(node,key){
  return byArt.get(node.sourceArt)||jointFile[key]||byArt.get(node.querySelector('[data-part]')?.sourceArt);
}
const el=(parent,tag,cls='',label='')=>{
  const e=document.createElement(tag);
  if(cls)e.className=cls;
  if(label)e.textContent=label;
  parent.append(e);return e;
};
function thumb(parent,row){
  const [w,h]=library[row.key].size;
  // 外框负责等比缩放，内框只裁取画芯。横竖比例不同时也不会露出上下格的图注。
  const [,,width,height]=row.box;
  const svg=X.svg('svg',{viewBox:'0 0 '+width+' '+height,'aria-hidden':'true'},parent);
  const cut=X.svg('svg',{width,height,viewBox:row.box.join(' '),overflow:'hidden'},svg);
  X.svg('image',{href:file(row.key),width:w,height:h},cut);
}
function matches(row){
  const sheet=library[row.key];
  if(mode>=0&&!row.poses.some(code=>pose>=0?code===mode+'.'+pose:code.startsWith(mode+'.')))return false;
  if(!query)return true;
  if(!row.search){
    const words=row.frames.map(f=>{
      const {m,name,what}=describe(f);
      return [modes[m].name,name,what].join(' ');
    });
    row.search=[row.name,row.caption,sheet.name,sheet.group,row.code,...words].join(' ').toLowerCase();
  }
  return query.toLowerCase().split(/\s+/).every(word=>row.search.includes(word));
}
const bar=$('bodyModes'),selector=$('bodyPart'),poseSelect=$('bodyPose'),search=$('bodySearch');
const grid=$('bodyCards'),zoom=$('bodyZoom'),where=$('bodyWhere');
let part='',mode=-1,pose=-1,query='',visible=[],focus=0;
function read(){
  const params=new URLSearchParams(location.search);
  const raw=params.get('part');
  part=parts.includes(raw)?raw:'';
  mode=params.has('bodyMode')&&modes[+params.get('bodyMode')]?+params.get('bodyMode'):-1;
  pose=params.has('bodyPose')&&modes[mode]?.poses[+params.get('bodyPose')]?+params.get('bodyPose'):-1;
  query=params.get('bodyFind')?.trim()||'';
  search.value=query;
}
function update(push=false){
  const link=url(mode,pose,part,query);
  const route=link.startsWith('?')?link:'index.html'+link;
  history[push?'pushState':'replaceState'](null,'',route);
  draw();
}
function choose(key){
  part=key;
  update(true);
  align();
}
function clear(){
  mode=pose=-1;query=search.value='';update();
}
const highlights={
  head:['0.head','17.head','back.head'],ears:['0.earL','m7.earL','rear.earR'],tuft:['0.tuft','17.tuft','back.tuft'],
  brows:['0.spotL','m2.spotL','m7.spotL'],eyes:['0.eyeL','m2.eyeL','m4.eyeL'],
  blush:['0.head.blushL','1.head.blushR','m4.accent'],nose:['0.nose','17.nose','3.veil'],
  mouth:['0.mouth','m4.mouth','m6.mouth'],marks:['m2.accent','m5.accent','m7.tearL'],
  neck:['16.nape','29.nape','向左抬头'],torso:['0.body','3.body','rear.body'],
  chest:['0.chest','1.bib','5.chest'],shoulders:['4.shoulder','mantle','平静 · 左'],
  arms:['0.armL','3.armL','乐 · 左'],paws:['carry','伸个懒腰 · 左','bean'],
  legs:['3.footL','scene-bentLeg','迎风骑行 · 近'],feet:['0.footL','17.footL','scene-tuck'],
  tail:['0.tail','wrapTail','lowTail']
};
function caption(row){
  if(mode<0||!row.bind)return row.caption;
  const applied=row.frames.filter(f=>pose>=0?f.startsWith(mode+'.'+pose+'.')||f===mode+'.'+pose:f.startsWith(mode+'.'));
  const {name,what,at}=describe(applied[0]);
  if(what&&at)return what+' '+at/10+'%';
  if(applied.length>1)return modeNames[mode]+' · '+applied.length+' 个姿态';
  return modeNames[mode]+' · '+name;
}
function sheetCard(key,rows){
  const s=library[key],card=el(grid,'article','bodyCollection');
  const button=el(card,'button','bodyPreview');
  button.setAttribute('aria-label','查看'+s.name+'的全部姿态');
  button.dataset.body=key;
  button.onclick=()=>choose(key);
  const topline=el(button,'span','bodyCardTitle');
  el(topline,'b','',s.name);
  el(topline,'small','',s.group+'   /   '+pad(parts.indexOf(key)+1));
  const strip=el(button,'span','bodyStrip');
  // 首屏同时展示原画、不同朝向及动作，保留原有 A、B 编号。
  let preview=highlights[key].map(id=>rows.find(r=>r.bind?.includes(id)||r.name.includes(id))).filter(Boolean);
  if(preview.length<Math.min(3,rows.length)){
    preview=[...new Set([rows[0],rows[Math.floor((rows.length-1)/2)],rows.at(-1)])];
  }
  for(const row of preview)thumb(strip,row);
  const bottom=el(card,'div','bodyTail');
  const a=rows.filter(r=>r.bind).length;
  el(bottom,'small','',[a?a+' 格原画':'',rows.length>a?rows.length-a+' 格姿态':''].filter(Boolean).join(' · '));
  const link=el(bottom,'a','','打开 SVG ↗');
  link.href=file(key);
  link.setAttribute('aria-label','打开'+s.name+'母稿 SVG');
}
function tile(row,i,parent){
  const btn=el(parent,'button','bodyTile');
  btn.onclick=()=>show(i);
  btn.dataset.tile=row.code;
  el(btn,'span','bodyCode',row.code);
  thumb(btn,row);
  el(btn,'b','',row.name);
  el(btn,'small','',caption(row));
}
function draw(){
  [...bar.children].forEach((btn,i)=>{
    const on=mode===i-1;
    btn.classList.toggle('on',on);btn.setAttribute('aria-pressed',on);
  });
  poseSelect.hidden=mode<0;
  poseSelect.replaceChildren(new Option('全部姿态',-1));
  if(mode>=0)modes[mode].poses.forEach((_,n)=>poseSelect.add(new Option(title(mode,n),n)));
  poseSelect.value=pose;
  selector.value=part;
  const sheet=library[part];
  const single=!!sheet;
  for(const id of ['bodyBack','bodyFile','bodyDownload'])$(id).hidden=!single;
  grid.replaceChildren();visible=[];
  grid.classList.toggle('bodyOverview',!single);
  let total=0;
  if(!single){
    for(const key of parts){
      const rows=library[key].items.filter(matches);
      if(!rows.length)continue;
      sheetCard(key,rows);total+=rows.length;
    }
    $('bodyInfo').textContent='选一个部位看全部画法。每张 SVG 的原画和动作姿态分层，可分别隐藏图注和底纸。';
    $('bodyCount').textContent=grid.childElementCount+' 个部位  ·  '+total+' 格';
  }else{
    $('bodyFile').href=$('bodyDownload').href=file(part);
    $('bodyDownload').download='序仔-'+sheet.name+'.svg';
    $('bodyInfo').textContent=sheet.note+'  点任一格放大，查看对应动作。';
    visible=sheet.items.filter(matches);total=visible.length;
    const raw=visible.filter(r=>r.bind).length;
    $('bodyCount').textContent=raw+' 格原画  ·  '+(total-raw)+' 格姿态';
    for(const type of ['A','B']){
      const items=visible.filter(r=>r.code.startsWith(type));
      if(!items.length)continue;
      const heading=el(grid,'h3','bodySub');
      el(heading,'span','',type);
      el(heading,'b','',type==='A'?'部件原画':'动作姿态');
      el(heading,'small','',type==='A'?'保留笔触与局部坐标':'取自实际动作，含转向和关节弯曲');
      const list=el(grid,'div','bodyList');
      for(const row of items)tile(row,visible.indexOf(row),list);
    }
  }
  $('bodyEmpty').hidden=!!total;
}
function show(index){
  focus=(index+visible.length)%visible.length;
  const row=visible[focus],s=library[part];
  $('bodyCaption').textContent=s.name+'　'+row.code+'  '+row.name;
  $('bodyLarge').replaceChildren();
  thumb($('bodyLarge'),row);
  $('bodyOrdinal').textContent=(focus+1)+' / '+visible.length;
  $('bodyPrev').disabled=$('bodyNext').disabled=visible.length===1;
  $('bodyMaster').href=file(part)+'#'+row.code;
  where.replaceChildren();
  const id=row.bind?.[0].split('.')[0];
  let direct;
  if(id==='rear'||id==='back')direct=id==='rear'?'5.0':'5.1';
  else if(/^m\d+$/.test(id))direct='2.'+id.slice(1);
  else if(/^\d+$/.test(id))direct='0.'+id;
  const preferred=row.frame||row.frames.find(f=>f===direct||f.startsWith(direct+'.'))||row.frames[0];
  for(const f of row.frames){
    const {m,name,what,at}=describe(f);
    const caption=modes[m].name+' · '+name+(what&&at?' · '+what+' '+at/10+'%':'');
    where.add(new Option(caption,f));
  }
  const match=row.frames.find(f=>pose>=0?f.startsWith(mode+'.'+pose+'.')||f===mode+'.'+pose:f.startsWith(mode+'.'));
  where.value=match||preferred;
  const updateLink=()=>{
    $('bodyRig').href=origin(where.value);
    const route=describe(where.value);
    $('bodyUse').textContent=row.bind?(route.at?'此部件在「'+route.what+'」过程中使用，点击查看该时刻的叠放。':'原画按格放大，实际大小和位置以分层画面为准。'):
      where.value!==row.frame?'这段动作采用相近的关节姿态，分层页可看具体握点和角度。':'姿态取自当前动作，完整画面可在分层页逐帧查看。';
  };
  where.onchange=updateLink;updateLink();
  if(!zoom.open)zoom.showModal();
}
function align(){
  const panel=location.hash==='#motion'?$('motion'):location.hash==='#rig'?$('rig'):null;
  if(!panel)return;
  const nav=document.querySelector('nav');
  const top=getComputedStyle(nav).position==='sticky'?nav.offsetHeight:0;
  panel.style.scrollMarginTop=(top+12)+'px';
  $('bodyLegacy').style.scrollMarginTop=(top+12)+'px';
  panel.scrollIntoView({block:'start'});
}
window.addEventListener('load',()=>requestAnimationFrame(align));
window.addEventListener('hashchange',()=>requestAnimationFrame(align));
function open(){
  if(location.hash!=='#motion')return;
  read();draw();
}
$('bodyIntro').textContent=parts.length+' 张母稿，'+rawCount+' 格原画，'+(count-rawCount)+' 格动作姿态。三个模式共用这些部件，可按原画轨道筛选，配饰和道具另列。';
for(const [i,name] of ['全部来源',...modes.map(m=>m.name)].entries()){
  const btn=el(bar,'button','',name);
  btn.onclick=()=>{mode=i-1;pose=-1;update()};
}
selector.add(new Option('全部部位',''));
for(const k of parts)selector.add(new Option(library[k].name,k));
selector.onchange=()=>choose(selector.value);
$('bodyBack').onclick=()=>choose('');
$('bodyClear').onclick=clear;
poseSelect.onchange=()=>{pose=+poseSelect.value;update()};
search.oninput=()=>{query=search.value.trim();update()};
$('bodyClose').onclick=()=>zoom.close();
$('bodyPrev').onclick=()=>show(focus-1);
$('bodyNext').onclick=()=>show(focus+1);
zoom.onkeydown=e=>{
  if(e.target===where)return;
  if(['ArrowLeft','ArrowRight'].includes(e.key)){e.preventDefault();show(focus+(e.key==='ArrowLeft'?-1:1))}
};
zoom.onclick=e=>{
  if(e.target!==zoom)return;
  const r=zoom.getBoundingClientRect();
  if(e.clientX<r.left||e.clientX>r.right||e.clientY<r.top||e.clientY>r.bottom)zoom.close();
};
window.addEventListener('popstate',()=>{if(zoom.open)zoom.close();open()});
X.bodyLibrary={open,url,source,align};
})();
