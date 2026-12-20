//! 分层查看与道具库按需读取动画台的同一份 SVG。保留母稿的画序、裁切与遮挡。
(() => {
'use strict';
const X=window.XzMotion, $=id=>document.getElementById(id);
const {svg,set,vectorSheet}=X;
const element=(parent,tag,attrs={},title='')=>{
  const el=document.createElement(tag);
  Object.assign(el,attrs);
  if(title)el.textContent=title;
  parent.append(el);
  return el;
};
const button=(parent,title,fn)=>element(parent,'button',{onclick:fn},title);
function active(b,on){
  b.classList.toggle('on',on);
  b.setAttribute('aria-pressed',on);
}
function viewBox(s,rect,padding=.08){
  const {x,y,width:w,height:h}=rect;
  if(!w&&!h)return;
  const pad=Math.max(w,h)*padding+4;
  set(s,'viewBox',[x-pad,y-pad,w+2*pad,h+2*pad].join(' '));
}
function mark(node,show){
  if(show){node.removeAttribute('data-excluded');node.style.removeProperty('display')}
  else {node.dataset.excluded='';node.style.display='none'}
}
function check(parent,name){
  const label=element(parent,'label',{title:name});
  const input=element(label,'input',{type:'checkbox',checked:true});
  element(label,'span',{},name);
  return input;
}
const role=(k,node)=>{
  if(/^(?:head|ear|tuft|root|cheek|spot|eye|nose|mouth|veil|tear|accent|expression|lips)/.test(k))return 'head';
  if(/^(?:scarf|bell|neck)$/.test(k))return 'dress';
  if(k.startsWith('scene-'))return node.firstElementChild?.hasAttribute('data-limb')?'torso':'propsOnly';
  return /^(?:body|torso|nape|chest|bib|foot|feet|tail|arm|backLeg|bentLeg|leg|paw|shoulder|yoke|sleeve|mitt|bean|mantle|hand|kick|wrapTail|lowTail|overChest|thighs|outstretched|crossing|behind|otherArm|actor|ankle|cuff|carry|contact)/.test(k)?'torso':'propsOnly';
};
const jointNames={tomatoAlarm:'番茄双铃钟',armL:'左上臂',armR:'右上臂',pawL:'左腕爪',pawR:'右腕爪',legNear:'近侧小腿',legFar:'远侧小腿'};
const custom={headRim:'头顶外缘',pedalNear:'近侧脚蹬',pedalFar:'远侧脚蹬',fixture:'拉绳与卷芯',rail:'帘杆',wave:'水波',
  contact:'接触投影',far:'远景笔触',near:'前景笔触',ground:'地面投影',actor:'身体细节',spark:'局部动效'};
function layers(drawing){
  const slots=[],groups=new Map();
  function add(owner,key,node,caption){
    let item=groups.get(owner);
    if(!item){
      const shadow=node.localName==='ellipse'&&['ground','near','far','wash','studio','observatory'].includes(key);
      const name=caption||(shadow?'投影':custom[key])||vectorSheet.title(key)||'局部笔触';
      groups.set(owner,item={key,name,kind:role(key,node),nodes:[]});
      slots.push(item);
    }
    node.dataset.layer=item.name;
    item.nodes.push(node);
  }
  function visit(node,owner=drawing,key='actor'){
    const {part,joint,zone,track,drawing:label}=node.dataset;
    if(['title','defs','clipPath','mask','linearGradient','radialGradient'].includes(node.localName))return;
    if(part){
      const title=part.startsWith('scene-')?node.firstElementChild?.dataset.title:null;
      add(node,part,node,title);
      return;
    }
    if(joint&&jointNames[joint]){
      add(node,joint,node,jointNames[joint]);
      return;
    }
    if(node.localName==='g'){
      const k=joint||track||zone;
      if(k){owner=node;key=k}
      for(const child of node.children)visit(child,owner,key);
    }else add(label?key+'-'+label:owner,key,node,label);
  }
  for(const node of drawing.children)visit(node);
  // 同名物件按画面位置逐个开关，靠近观看者的层排在前面。
  const counts=new Map();
  for(const item of slots)counts.set(item.name,(counts.get(item.name)||0)+1);
  return slots.reverse().map(item=>{
    const n=counts.get(item.name);
    if(n>1){counts.set(item.name,n-1);item.name+=' · '+n}
    return item;
  });
}
function followFile(n){
  if(!n)return 'expressions.svg';
  if(n<10)return n>=3&&n<=7?'ground.svg':'review/follow.svg';
  return 'review/'+(n<17?'up':n<26?'outer':'outer-up')+'.svg';
}
function setupRig(){
  const bar=$('rigModes'),pose=$('rigPose'),clip=$('rigClip'),at=$('rigAt');
  const sets=[...X.modes,{name:'半背与全背',poses:['半背','全背']}];
  const saved=sets.map(()=>0);
  let mode=0,drawing,initial,items=[],zoom=false,currentFace=-1,filter='show',savePosition;
  function rememberPosition(){
    if(location.hash!=='#rig')return;
    const q=new URLSearchParams({layers:mode,pose:pose.value});
    if(clip.value.startsWith('to-'))q.set('to',clip.value.slice(3));
    else if(clip.value)q.set('clip',clip.value);
    if(clip.value)q.set('at',at.value);
    if(currentFace>=0)q.set('face',currentFace);
    if(!changes.size){
      if(filter==='torso')q.set('only','body');
      if(filter==='propsOnly')q.set('only','props');
    }
    if(location.search!=='?'+q)history.replaceState(null,'','?'+q+'#rig');
  }
  const changes=new Map();
  const actions=['show','head','torso','dress','propsOnly'];
  const filters=actions.map(id=>$(id));
  function apply(name){
    if(name){
      changes.clear();
      filter=typeof name==='string'?name:'single';
      if(filter==='single')changes.set(name.id,true);
    }
    const sheets=new Set(),bodies=new Set();
    let count=0;
    for(const item of items){
      item.box.checked=changes.get(item.id)??(filter==='show'||item.kind===filter);
      const state=item.box.checked;
      for(const node of item.nodes){
        mark(node,state);
        const sheet=node.firstElementChild?.dataset.sheet;
        if(!state)continue;
        if(sheet)sheets.add(sheet);
        if(item.kind==='head'||item.kind==='torso'){
          const part=X.bodyLibrary.source(node,item.key);
          if(part)bodies.add(part);
        }
      }
      item.row.classList.toggle('muted',!state);
      count+=+state;
    }
    for(const el of filters){
      el.hidden=el.id!=='show'&&!items.some(item=>el.id===item.kind);
      active(el,items.every(item=>item.box.checked===(el.id==='show'||el.id===item.kind)));
    }
    // 单看一处直接打开该部位 SVG，多处一起查看时按姿态列出所有相关母稿。
    const link=$('rigSheet');
    link.hidden=!bodies.size&&sheets.size!==1;
    if(bodies.size===1&&!sheets.size){
      const [key]=bodies;
      link.href='review/body/'+key+'.svg';
      link.textContent=window.XzBody[key].name+'母稿 ↗';
    }else if(bodies.size){
      link.href=X.bodyLibrary.url(mode,+pose.value);
      link.textContent='本姿态身体部件 ↗';
    }else if(!link.hidden){
      link.href=sheets.has('island-window')?'review/island-window.svg':sheets.has('island-curtain')?'review/island-curtain.svg':'review/scene-props.svg';
      link.textContent='道具母稿 ↗';
    }else link.removeAttribute('href');
    $('layerTotal').textContent='已选 '+count+' / '+items.length+' 层';
    $('rigStatus').textContent=count?'':'当前帧没有选中的图层，可换个时间点或选「全部显示」。';
    $('saveLayers').disabled=$('fitLayers').disabled=!count;
    $('fitLayers').setAttribute('aria-pressed',zoom);
    set(drawing,'viewBox',initial);
    if(zoom&&count)viewBox(drawing,drawing.getBBox());
    // 拖动时不生成历史记录。停稳后复制地址或刷新，仍可回到所选动作的这一刻。
    clearTimeout(savePosition);
    savePosition=setTimeout(rememberPosition,140);
  }
  function readTime(){
    $('rigProgress').textContent=Number((at.value/10).toFixed(1))+'%';
  }
  function preview(){
    readTime();
    const n=+pose.value,title=mode===5?sets[mode].poses[n]:X.poseTitle(mode,n);
    const end=clip.value.startsWith('to-')?Number(clip.value.slice(3)):n;
    const dest=end!==n?'&to='+end:'&clip='+clip.value;
    const url='?from='+n+dest+'&at='+at.value+(currentFace<0?'':'&face='+currentFace);
    const live=mode===3||mode===4||X.windowClip(clip.value);
  const alarm=mode===1&&(n===2||end===2);
    const calling=mode===1&&(n||clip.value==='announce'||clip.value==='to-1');
    $('rigSource').href=live?url+(mode===4?'#scenes':mode===0?'#actions':'#feelings'):mode===5?'neutral.svg':
      mode===2?'expressions.svg':alarm?'review/pomodoro-alarm.svg':calling?'review/call.svg':followFile(n);
    $('rigSource').textContent=live?'查看对应动作 ↗':alarm?'番茄钟母稿 ↗':calling?'通知气泡与提示线 ↗':'打开整姿原画 ↗';
    const caption=end===n?title:title+' → '+sets[mode].poses[end];
    $('region').textContent=caption;
    if(clip.value){
      const move=end===n?X.find(mode,n,n,clip.value):X.resolve(mode,n,end);
      drawing=vectorSheet.frame(move,at.value/1000,currentFace);
    }else{
      const id=mode===5?['rear','back'][n]:X.moodKey(mode,n);
      drawing=X.stage(title);
      drawing.append(X.withOriginalArt(()=>new X.Actor(id).el));
    }
    $('stack').replaceChildren(drawing);
    initial=drawing.getAttribute('viewBox');
    items=layers(drawing);
    const list=$('checks');
    list.replaceChildren();
    for(const item of items){
      const row=item.row=element(list,'div',{className:'check'});
      item.box=check(row,item.name);
      item.id=item.key+'-'+item.name;
      item.box.onchange=()=>{changes.set(item.id,item.box.checked);apply()};
      const isolate=button(row,'单看',()=>apply(item));
      isolate.setAttribute('aria-label','单看'+item.name);
      row.dataset.key=item.key;
    }
    const frameName=sets[mode].name+'-'+caption+(clip.value?'-'+clip.value+'-'+at.value:'');
    $('saveLayers').onclick=()=>vectorSheet.save(drawing,frameName);
    apply();
  }
  function choose(n){
    const perched=mode===0&&clip.value==='perch';
    saved[mode]=n;pose.value=String(n);
    [...$('pick').children].forEach((el,i)=>active(el,i===n));
    const moves=mode<5?sets[mode].moves[n].filter(m=>m.end===n):[];
    clip.replaceChildren(...moves.map(m=>new Option(m.name,m.clip)));
    if(mode===0||mode===2||mode===1&&!n)clip.prepend(new Option('静态原画','',true,true));
    if(perched)clip.value='perch';
    if(mode===1||mode===3||mode===4){
      const group=element(clip,'optgroup',{label:'转场'});
      sets[mode].poses.forEach((name,i)=>{if(n!==i)group.append(new Option('转到'+name,'to-'+i))});
    }
    $('rigMove').hidden=!moves.length;
    const shot=request;
    if(shot&&[...clip.options].some(o=>o.value===shot.clip))clip.value=shot.clip;
    at.hidden=$('rigProgress').hidden=!clip.value;
    at.value=shot?.at||0;
    changes.clear();
    currentFace=mode===4||X.windowClip(clip.value)?shot?.face??-1:-1;
    filter=shot?.only==='body'?'torso':shot?.only==='props'?'propsOnly':'show';
    request=null;
    preview();
  }
  function select(i){
    mode=i;
    [...bar.children].forEach((b,n)=>active(b,n===mode));
    const names=sets[i].poses.map((name,n)=>i?name:X.poseTitle(0,n));
    pose.replaceChildren(...names.map((name,n)=>new Option(name,n)));
    $('pick').hidden=mode!==0;
    choose(saved[i]);
  }
  sets.forEach((set,i)=>button(bar,set.name,()=>select(i)));
  for(let i=0;i<33;i++)button($('pick'),String(i).padStart(2,'0'),()=>choose(i)).title=X.poseTitle(0,i);
  for(const el of filters)el.onclick=()=>apply(el.id);
  $('fitLayers').onclick=()=>{zoom=!zoom;apply()};
  pose.onchange=()=>choose(+pose.value);
  let refresh;
  at.oninput=()=>{
    readTime();
    if(!refresh)refresh=requestAnimationFrame(()=>{refresh=null;preview()});
  };
  at.onchange=()=>{
    if(refresh)cancelAnimationFrame(refresh);
    refresh=null;
    if(+drawing.dataset.progress!==at.value/1000)preview();
  };
  clip.onchange=()=>{
    at.hidden=$('rigProgress').hidden=!clip.value;
    preview();
  };
  const params=new URLSearchParams(location.search);
  if(!request&&params.has('layers')){
    const mode=+params.get('layers'),n=+params.get('pose');
    if(sets[mode]?.poses[n])request={mode,n,clip:params.has('to')?'to-'+params.get('to'):params.get('clip'),at:params.get('at'),
      only:params.get('only'),face:params.has('face')?+params.get('face'):-1};
  }
  loadPose=()=>{
    if(request)saved[request.mode]=request.n;
    select(request?.mode||0);
  };
  loadPose();
  requestAnimationFrame(X.bodyLibrary.align);
}

// 交叉索引用姿态键，不把同一张桌子、同一个泡泡重复登记成多份。清单由动画自检核对。
const usage={
  walk:'butterfly',bored:'table paper',cute:'heart',rest:'deck fan speck',
  sleep:'pillow quilt sleepy',loo:'commode paperStand roll tissue curtain door',
  shop:'bagCoral bagMint',bath:'tub foam bubble steam',
  drink:'cup straw ice',eat:'dining diningChair bowl chop bite',cook:'hob toque pan spatula egg steam',
  sweep:'broom brushHead tray paper',sort:'basketBin cube closedBook',carry:'box cartonSide',
  plant:'can pot sprout drop',wash:'basin washboard laundry stool suds foam drop',
  study:'glasses book page',work:'laptop keyboard table stool idea',
  play:'wand tube bubble speck',game:'gamepad pouf pixel',music:'band phone note',
  paint:'easel palette paintbrush',photo:'cam print speck',stars:'scope tripod moon speck',
  weights:'weight sweat',run:'sweat ribbon',rope:'handle',basket:'basketball board net',
  football:'football goal',racket:'racquet shuttle',swim:'wake drop',cycle:'cycle wheel'
};
const details={
  frame:'框架',pillow:'枕垫',rail:'近侧椅架',tank:'水箱',pedestal:'底座',rim:'座圈前沿',
  staves:'木桶前壁',bowl:'盆壁前沿',wave:'近侧水面',saddle:'低座',chaincase:'链罩',
  'side-dish':'配菜','carton-lid':'箱盖','carton-print':'贴纸',lid:'屏幕',hinge:'转轴',
  keys:'键盘','shoulder-L':'左肩键','shoulder-R':'右肩键'
};
function component(row){
  const s=X.stage(row.name);
  const {l:x,t:y,w:width,h:height}=row.p;
  viewBox(s,{x,y,width,height},.084);
  const part=X.withOriginalArt(()=>new X.Piece(s,row.p));
  part.el.dataset.layer=row.name;
  return {s,art:part.inline()};
}
// 短暂出现的物件要打开到确实可见的时刻。同一个亮点在三个情景里的时机不同。
const moments={
  walk:{butterfly:[1,415]},loo:{all:[1,426],door:[0,612],curtain:[0,324]},
  cook:{all:[1,415],egg:[0,381]},
  work:{idea:[1,628]},play:{speck:[1,628]},photo:{print:[1,648],speck:[0,516]},
  basket:{board:[1,625],net:[1,625],basketball:[1,625]},wash:{drop:[1,514]},
  plant:{drop:[0,371]}
};
function example(i,k){
  const times=moments[X.scenes[i].key]||{};
  const [b,at]=times[k]||times.all||[0,415];
  const clip=X.scenes[i].clips[b].id;
  return {clip,at,anchor:'&clip='+clip+'&at='+at};
}
function inspect(row,assembly=-1){
  const title=$('propName'),tag=$('propType'),source=$('propSource'),save=$('saveProp');
  const fields=$('propLayers'),links=$('propScenes'),view=$('propView');
  const groups=new Map();
  function include(name,nodes){
    if(!groups.has(name))groups.set(name,[]);
    groups.get(name).push(...nodes);
  }
  fields.replaceChildren();links.replaceChildren();
  let s;
  if(assembly>=0){
    const {clip,at,anchor}=example(assembly,row.key);
    title.textContent=X.scenes[assembly].name+' · 道具组合';
    tag.textContent='组合预览';
    source.href='?layers=4&pose='+assembly+anchor+'&only=props#rig';
    source.textContent='分层查看 ↗';
    s=vectorSheet.frame(X.find(4,assembly,assembly,clip),at/1000);
    // 现场装配可保留车轮和曲柄、跳绳绳圈、纸带、投影等跟随关节变化的笔触。
    for(const item of layers(s)){
      if(item.kind!=='propsOnly')item.nodes.forEach(n=>n.remove());
      else include(item.name.replace(/ · \d+$/,''),item.nodes);
    }
    view.replaceChildren(s);
    viewBox(s,s.getBBox(),.045);
    save.textContent='导出组合 SVG ↓';
    button(links,'返回分件',()=>inspect(row));
    element(links,'a',{href:'?from='+assembly+anchor+'#scenes'},'查看动作 ↗');
  }else{
    title.textContent=row.name;
    tag.textContent='情景道具';
    source.href='review/'+row.sheet+'.svg#scene-'+row.key;
    source.textContent='打开母稿 ↗';
    const piece=component(row);
    s=piece.s;
    view.replaceChildren(s);
    for(const node of piece.art.children){
      const key=node.dataset.front||node.dataset.detail;
      const name=node.dataset.title||details[key]||'主体';
      include(name,[node]);
      node.dataset.layer=name;
    }
    save.textContent='导出分件 SVG ↓';
    element(links,'small',{},'用于');
    for(const i of row.scenes){
      const {anchor}=example(i,row.key);
      const name=X.scenes[i].name;
      const entry=element(links,'span');
      element(entry,'a',{href:'?from='+i+anchor+'#scenes',title:'查看'+name+'动作'},name+' ↗');
      button(entry,'看组合',()=>inspect(row,i)).setAttribute('aria-label','看'+name+'的道具组合');
    }
  }
  save.disabled=false;
  if(groups.size>1)for(const [name,nodes] of groups){
    const box=check(fields,name);
    box.onchange=()=>{
      nodes.forEach(n=>mark(n,box.checked));
      save.disabled=!fields.querySelector(':checked');
    };
  }
  save.onclick=()=>vectorSheet.save(s,title.textContent);
}
const keywords={
  gamepad:'游戏手柄 游戏机',laptop:'笔记本电脑 显示屏',keyboard:'笔记本电脑',cam:'照相机',
  print:'相片 照片 相纸',roll:'卫生纸 厕纸 卷筒纸',paperStand:'卫生纸架 厕纸架',tissue:'卫生纸 厕纸',
  deck:'躺椅 沙滩椅',fan:'扇子',tub:'浴桶 澡盆 浴缸',curtain:'窗帘 布帘 帘子',laundry:'衣服',
  wheel:'车轮 轮胎 自行车轮',cycle:'单车 车架 踏板 脚蹬 座椅',hob:'炉灶 料理台',
  can:'水壶 浇花壶',chop:'筷子',bowl:'饭碗 碗筷',bite:'米饭',egg:'荷包蛋',scope:'天文望远镜',
  phone:'耳机',steam:'蒸汽 水汽',speck:'亮点 闪光',basketBin:'收纳箱',brushHead:'扫把',broom:'扫把'
};
function setupProps(){
  const bank=new Map();
  for(const p of X.sceneParts()){
    const {prop:key,title:name,sheet}=p.art.el.firstElementChild.dataset;
    bank.set(key,{key,name,sheet,p,scenes:[]});
  }
  for(const [i,scene] of X.scenes.entries()){
    for(const key of usage[scene.key].split(' '))bank.get(key).scenes.push(i);
  }
  const bar=$('gearTabs'),pose=$('gearPose'),cards=$('propCards'),search=$('findProp');
  let group=-1,picked=null;
  function pick(row,store=true,assembly=-1){
    if(picked)active(picked.b,false);
    picked=row;
    active(row.b,true);
    inspect(row,assembly);
    if(store)remember(row.key);
  }
  function filter(){
    const text=search.value.trim().toLowerCase(),n=+pose.value;
    const belongs=i=>group<0||X.scenes[i].group===group;
    const found=[...bank.values()].filter(r=>r.scenes.some(i=>belongs(i)&&(n<0||i===n))&&
      [r.name,r.key,keywords[r.key],...r.scenes.flatMap(i=>[X.scenes[i].name,...X.scenes[i].clips.map(c=>c.title)])]
        .join(' ').toLowerCase().includes(text));
    const order=n<0?null:usage[X.scenes[n].key].split(' ');
    if(order)found.sort((a,b)=>order.indexOf(a.key)-order.indexOf(b.key));
    else found.sort((a,b)=>Math.min(...a.scenes.filter(belongs))-Math.min(...b.scenes.filter(belongs)));
    $('gearCount').textContent=found.length+' / '+bank.size+' 件';
    $('propLibrary').querySelector('.propPanel h3').textContent=n<0?(group<0?'全部分件':X.sceneCategories[group]):X.scenes[n].name;
    cards.replaceChildren(...found.map(r=>r.b));
    cards.scrollTop=0;
    const empty=!found.length;
    $('propLibrary').querySelector('.propFocus').hidden=empty;
    if(empty){
      element(cards,'p',{},'没有匹配的分件。可换个名称，或清除筛选。');
      button(cards,'清除筛选',()=>{search.value='';category(-1)});
      return;
    }
    const current=n<0&&found.includes(picked)?picked:found[0];
    pick(current,false,text?-1:n);
    if(current.b.offsetTop-cards.offsetTop>cards.clientHeight-100)
      cards.scrollTop=current.b.offsetTop-cards.offsetTop;
  }
  function category(i,n=-1){
    group=i;
    [...bar.children].forEach((b,n)=>active(b,n===i+1));
    const choices=X.scenes.flatMap((s,n)=>i<0||s.group===i?[new Option(s.name,n)]:[]);
    pose.replaceChildren(new Option('全部姿态',-1),...choices);
    pose.value=String(n);
    filter();
  }
  for(const r of bank.values()){
    const b=r.b=button(cards,'',()=>pick(r));
    b.dataset.prop=r.key;b.title=r.name;
    const {s}=component(r);
    s.setAttribute('aria-hidden','true');
    b.append(s);element(b,'span',{},r.name);
  }
  ['全部',...X.sceneCategories].forEach((name,n)=>button(bar,name,()=>category(n-1)));
  pose.onchange=search.oninput=filter;
  const params=new URLSearchParams(location.search);
  // 本姿态道具只列该姿态的分件。旧链接 ?from=... 保持全部可见，同时展示对应组合。
  const n=params.has('propsOf')?+params.get('propsOf'):-1;
  const from=params.has('from')?+params.get('from'):params.get('layers')==='4'?+params.get('pose'):-1;
  const single=bank.get(params.get('item'));
  picked=single||(X.scenes[from]&&bank.get(usage[X.scenes[from].key].split(' ')[0]));
  category(-1,X.scenes[n]?n:-1);
  if(single&&!single.b.hidden&&single.b.isConnected&&n>=0)pick(single,false);
  else if(!single&&!X.scenes[n]&&X.scenes[from])inspect(picked,from);
  $('gearStatus').textContent='';
}
function remember(key){
  if(location.hash!=='#gear')return;
  const url=new URL(location.href);
  if(key==='scenes')url.searchParams.delete('item');else url.searchParams.set('item',key);
  history.replaceState(null,'',url);
}

const pending=new Set();
let request=null,loadPose=null;
function capture(move,t,face){
  const clip=move.start===move.end?move.clip:'to-'+move.end;
  request={mode:move.mode,n:move.start,clip,at:Math.round(t*1000),face};
}
let gearSet=false;
function showGear(key){
  const props=key==='scenes',perch=key==='window';
  $('propLibrary').hidden=$('sceneSources').hidden=!props;
  $('classicGear').hidden=$('classicLinks').hidden=props||perch;
  $('perchGear').hidden=!perch;
  $('openProps').classList.toggle('on',props);
  for(const b of document.querySelectorAll('[data-item]'))b.classList.toggle('on',b.dataset.item===key);
  $('gearType').textContent=props?'情景分件 · SVG':perch?'主岛道具 · 分层 SVG':'独立六视图 · SVG';
  if(gearSet)remember(key);
  gearSet=true;
  open();
}
function open(){
  const rig=$('rig').classList.contains('on');
  if(rig&&loadPose&&request)loadPose();
  const page=rig?'rig':'gear';
  if((!rig&&(!$('gear').classList.contains('on')||$('propLibrary').hidden))||pending.has(page))return;
  const status=$(page+'Status');
  status.textContent='正在读取 SVG 原画…';
  pending.add(page);
  X.originalsReady().then(rig?setupRig:setupProps).catch(e=>{
    status.textContent='无法装配图层。'+e.message;
    pending.delete(page);
    console.error(e);
  });
}
// 空窝在屏幕内时才推进风相位。再次点击可直接从当前幅度折返。
function emptyHome(){
  const button=$('perchArt'),hint=$('clothHint');
  const view=X.stage('左端小窝 · 门帘','-4 -4 52 52');
  const curtain=X.woodenHome(view);
  button.replaceChildren(view);
  const motion=matchMedia('(prefers-reduced-motion: reduce)');
  let target=false,amount=0,frame=0,last=0,visible=false;
  function update(time){
    frame=0;
    if(!visible)return;
    const dt=last?Math.min(100,time-last):0;last=time;
    amount=motion.matches?+target:X.clamp(amount+(target?1:-1)*dt/470);
    curtain(X.ease(amount),motion.matches?0:time/1000);
    if(amount!==+target||(!motion.matches&&!target))frame=requestAnimationFrame(update);
  }
  function refresh(){
    cancelAnimationFrame(frame);last=0;
    if(visible)frame=requestAnimationFrame(update);
  }
  button.onclick=()=>{
    target=!target;
    button.setAttribute('aria-pressed',String(target));
    button.setAttribute('aria-label',target?'合上门帘':'打开门帘');
    hint.textContent=target?'再次轻点合帘。爬窗时布幅先让开，再跟着序仔的动作收拢。':'轻点试开门帘。空窝时两幅帘脚在窗台上方随风轻摆。';
    refresh();
  };
  curtain(0);
  new IntersectionObserver(entries=>{visible=entries[0].isIntersecting;refresh()}).observe(button);
  motion.addEventListener('change',refresh);
}
// 主岛道具页直接复用跟随模式中的探窗片段。只在用户选择小窗时装配。
function previewWindow(){
  const pose=$('perchPose'),preview=$('perchPreview');
  if(pose.options.length)return;
  X.modes[0].poses.forEach((_,n)=>pose.add(new Option(X.poseTitle(0,n),n)));
  let handle=0,clip;
  preview.disabled=pose.disabled=true;
  function select(){
    cancelAnimationFrame(handle);
    const i=Number(pose.value);
    const view=X.stage('主岛探窗 · '+X.poseTitle(0,i),'-120 0 840 600');
    svg('rect',{x:-103,y:600*6/44,width:806,height:600*32/44,rx:600*16/44,fill:'#13181a'},view);
    clip=X.perchDemo(i);
    view.append(clip.el);
    clip.render(0);
    preview.replaceChildren(view);
    $('perchLive').href='?from='+i+'&clip=perch#actions';
    $('perchLayers').href='?layers=0&pose='+i+'&clip=perch#rig';
  }
  X.ready().then(()=>{
    select();
    emptyHome();
    preview.disabled=pose.disabled=false;
    pose.onchange=select;
    preview.onclick=()=>{
      cancelAnimationFrame(handle);
      const start=performance.now();
      function step(now){
        if($('perchGear').hidden||!$('gear').classList.contains('on')){clip.render(0);return}
        const t=X.clamp(.28+(now-start)*1.25/2450);
        clip.render(t);
        if(t<1)handle=requestAnimationFrame(step);
      }
      handle=requestAnimationFrame(step);
    };
  }).catch(error=>{$('perchHint').textContent='装配小窗失败。'+error.message});
}
X.library={showGear,open,capture,usage,previewWindow};
})();
