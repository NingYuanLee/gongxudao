//! 模式 → 起始姿态 → 动画。原地动作、指定路线、补充试播分开登记。
(() => {
'use strict';
const X=window.XzMotion;
const pad=i=>String(i).padStart(2,'0');
const tags=['平静','喜','怒','哀','乐','惊','恐','悲'];
const followNames=['正面站立','半侧站立','半侧微倾','斜向着地','斜前着地','正面着地','斜前着地','斜向着地','半侧微倾','半侧站立','向左抬头','左斜上看','偏左仰望','正上方仰望','偏右仰望','右斜上看','向右抬头',
 '向右侧站','右侧着地','右斜向着地','右斜前着地','正面低趴','左斜前着地','左斜向着地','左侧着地','向左侧站',
 '左侧微仰','偏左侧抬头','左斜仰望','仰望正上方','右斜仰望','偏右侧抬头','右侧微仰'];
const modes=[
  {name:'跟随鼠标',poses:followNames.map((_,i)=>pad(i))},
  {name:'消息通知',poses:['正面待命','举喇叭喊话','番茄到点提醒','序仔来信']},
  {name:'表情和微动作',poses:tags},
  {name:'心情',poses:tags},
  {name:'情景演绎',poses:X.scenes.map(v=>v.name)}
];
for(const m of modes)m.moves=m.poses.map(()=>[]);
function poseTitle(m,i){
  return !m?pad(i)+' · '+followNames[i]:modes[m].poses[i];
}
function move(mode,route,name,note,clip='transition',draft=false){
  const entry={mode,route,name,note,clip,start:route[0],end:route.at(-1),draft};
  modes[mode].moves[entry.start].push(entry);
  return entry;
}
const idle=[
  ['ear','侧耳轻抖','画面左耳轻弹，呆毛晚一拍回落。',840],
  ['tail','轻摇尾巴','尾根留在臀部，尾尖摆出再收回。',1760],
  ['tuft','呆毛弹动','发根留在头顶，毛尖回弹两次。',930],
  ['earR','右耳轻抖','画面右耳从耳根转动，毛尖跟随。',840],
  ['blink','眨眼','上眼睑先落，短暂停留后睁开。',440],
  ['glance','横向扫视','眼珠向侧面瞥一眼后收回。',1100],
  ['vertical','纵向扫视','眼珠抬起再向下看，头和四肢保持原位。',1350],
  ['peek','偷看一眼','保留身体朝向，短暂看向前方、眨眼，再回到目标。',1820],
  ['whiskers','胡须轻摆','两侧颊毛和胡须错开半拍。',1270],
  ['nose','鼻尖轻嗅','轻抬鼻尖两次，嘴角跟着微动。',880],
  ['breath','胸毛呼吸','胸毛吸气上抬、呼气回落，脚掌保持接地。',2650],
  ['ribbon','领巾随风','巾角随风翻动，绳结与铃铛轻摆。',1560]
];
for(const mode of [0,1,2]){
  for(const i of modes[mode].poses.keys()){
    if(mode&&i)continue;
    for(const [clip,label,note] of idle){
      if(mode===1&&['glance','vertical','peek'].includes(clip))continue;
      move(mode,[i,i],mode===0&&i&&clip==='ear'?'耳尖轻抖':label,note,clip);
    }
    if(!mode)move(0,[i,i],'主岛探窗','趴在窗台上看向这一格。轻点时低头，再松开前肩抬起脸。','perch');
  }
}
move(0,[0,0],'爬出小窗','前爪先撑住窗台，收腿越过窗沿，尾巴展开，落脚站稳。','climbOut');
move(0,[0,0],'钻回小窗','屈膝起跳，收回尾巴和后脚，双爪先后接住窗沿。','climbIn');
function pair(a,b,name,back=name,note='视线先行，头部随后转动，躯干和尾巴跟上。'){
  move(0,[a,b],name,note);
  move(0,[b,a],back,note);
}
for(const n of [1,2,8,9])pair(0,n,'转向','回正');
for(const n of [11,12,13,14,15])pair(0,n,'仰望','回正','后爪保持原位，肩与前肢轻倾，头部直接转向目标。');
for(const [n,side] of [[10,'09'],[16,'01']])pair(0,n,'侧身抬头','回正','身体沿用 00 与 '+side+' 的半侧转身路线，头部按当前方向抬起或回正。');
pair(0,5,'正面下趴','正面起身','沿正面路线升降，保持后脚落点。');
for(const [a,b,c,d,e,f,g,h,j,k] of [[1,2,3,4,16,17,18,19,20,32],[9,8,7,6,10,25,24,23,22,26]]){
  pair(a,b,'前倾','直立');
  pair(a,e,'转头','转头','同侧身体和四肢不换姿，只有头部与视线继续运动。');
  pair(a,f,'迈步转侧','收步回转','外侧后爪先迈，重心跟进，远侧前爪逐渐藏到胸后。');
  pair(f,k,'迈步转向','迈步回转','双脚分两拍迈动，身体跟着重心起伏。');
  for(const [x,y] of [[b,c],[f,g]])pair(x,y,'前倾落爪','撑起回站','肩部先向前移，前爪贴胸后落地。起身沿相同轨迹返回。');
  for(const [x,y] of [[c,d],[h,j]])pair(x,y,'换爪转向','换爪转向','外侧前爪微抬、横移、落地，肩部保持连接。');
  for(const route of [[0,b,c],[0,b,c,d],[d,5,0]])move(0,route,route[0]?'经正面起身':'分段下趴','各段共用总时长，中间姿态不停顿。');
}
const find=(mode,start,end,clip)=>modes[mode].moves[start].find(m=>m.end===end&&(!clip||clip===m.clip));
// 跨区路线与桌宠共用。鼠标命中、迟滞和切换时机由桌宠决定。
function extra(route,name){
  if(!find(0,route[0],route.at(-1)))move(0,route,name,'补充试播，沿圆盘方向逐段衔接。','transition',true);
}
for(const route of [[3,2,0],[7,8,0]])extra(route,'经半侧起身');
for(let i=1;i<=16;i++){
  const next=i%16+1;
  for(const [a,b,label] of [[i,next,'相邻转向'],[i+16,next+16,'相邻转向'],[i,i+16,'内外换姿']]){
    extra([a,b],label);extra([b,a],label);
  }
}
move(1,[0,1,1,0],'完整通知','举起喇叭，静音展示「主人，有新消息！」3.2 秒，再收回前爪。','announce');
move(1,[0,1],'举起喇叭','正面待命，翻腕握住喇叭，把吹口举到嘴边。','raise');
move(1,[1,1],'持筒轻摆','喊话气泡保持 3.2 秒，前爪与握把同步轻摆。','hold');
move(1,[1,0],'收起喇叭','放下喇叭，前爪回落，恢复正面站立。','lower');
move(1,[0,2],'举起番茄钟','双爪从胸前托住钟壳，抬起双铃闹钟。','clockUp').ms=570;
move(1,[2,2],'番茄到点 · 连续振铃','屈膝起跳，双爪摇钟。双击番茄或序仔才会结束提醒。','timerAlarm').ms=1800;
move(1,[2,0],'收起番茄钟','铃声落下，双爪回到身体两侧。','clockDown').ms=460;
move(1,[2,0,1],'系统消息插播','收起番茄钟，站稳后举起喇叭。','clockToHorn').ms=1240;
move(1,[1,0,2],'接回番茄提醒','收起喇叭，双爪重新托起闹钟。','hornToClock').ms=1240;
move(1,[0,3,3,0],'序仔来信 · 完整回复','翻腕捧起信封，低头读信，递给岛主。','letter');
move(1,[0,3],'捧起信笺','两爪贴住信笺两侧，轻轻抬到胸前。','letterUp').ms=1050;
move(1,[3,3],'读信与递信','看一眼纸页，再抬头向前递出信笺。','readLetter').ms=3200;
move(1,[3,0],'收起信笺','信纸滑回折页，放下前爪。','letterDown').ms=880;
move(1,[3,0,1],'转为系统提醒','收好信后取喇叭。','mailToHorn').ms=1680;
move(1,[1,0,3],'喊话后递信','收起喇叭，双爪托信。','hornToMail').ms=1680;
move(1,[3,0,2],'转为到点提醒','先收信再举钟。','mailToClock').ms=1330;
move(1,[2,0,3],'提醒结束后递信','关闭到点提醒后送出回信。','clockToMail').ms=1330;
const cues=['','弯眼轻笑','蹙眉收紧','垂眼轻叹','笑眼轻颤','耳尖一跳','缩耳轻颤','泪珠滑落'];
for(let i=1;i<tags.length;i++){
  move(2,[0,i],'转为'+tags[i],'眉斑、眼睑、嘴形与耳位依次变化。');
  move(2,[i,i],cues[i],'动作结束后保留「'+tags[i]+'」的眼神与嘴形。','emotion');
  move(2,[i,0],'恢复平静','五官放松，耳位回稳。');
  for(let j=1;j<tags.length;j++)if(j!==i)move(2,[i,j],'转为'+tags[j],'两种表情直接衔接，身体保持静止。');
}
const attitudes=['放松站立','抬爪含笑','双爪叉腰','垂肩低头','举爪抬脚','收爪后仰','蜷身抱尾','垂耳落泪'];
for(const [i,clips] of X.feelingClips.entries()){
  for(const [key,label,ms,note] of clips){
    const m=move(3,[i,i],label,note,key);
    m.ms=ms;
  }
  for(const j of tags.keys()){
    if(i===j)continue;
    const m=move(3,[i,j],attitudes[j],attitudes[i]+'，转为'+attitudes[j]+'。五官先动，重心、前爪和尾巴随后到位。');
    m.ms=i===6||j===6?1580:i===4||j===4?1430:j===5?980:1230;
  }
}
for(const [i,scene] of X.scenes.entries()){
  for(const {id,title,ms,note} of scene.clips)move(4,[i,i],title,note,id).ms=ms;
  for(const [j,next] of X.scenes.entries()){
    if(i===j)continue;
    const pair=[scene.key,next.key];
    const pace=pair.includes('walk')&&pair.includes('run');
    const desk=pair.includes('work')&&pair.includes('bored');
    const turn=pair.some(key=>X.sceneJobs[key]||['walk','sleep','run'].includes(key));
    const note=pace?(next.key==='run'?'保持侧身，前倾换步，逐渐加速。':'收步减速，放松肩膀，回到散步的姿态。'):
      desk?'在同一张桌前换个姿势，前爪依次收起、放下。':
      turn?'先收势，转身或起伏后进入下一段。':'先放下手边的物件，双爪依次换位，重心落稳。';
    move(4,[i,j],'转到'+next.name,scene.name+' → '+next.name+'。'+note).ms=pace?1290:turn?2760:1630;
  }
}
// 选定任意终点时，优先匹配有方向的原编排。其余按邻接图拼接，避免绕过指定中间姿态。
function resolve(mode,start,end){
  const preset=find(mode,start,end);
  if(preset)return preset;
  const queue=[[start]], seen=new Set([start]);
  while(queue.length){
    const path=queue.shift();
    const i=path.at(-1);
    for(const edge of modes[mode].moves[i]){
      if(seen.has(edge.end)||edge.route.length!==2)continue;
      const route=[...path,edge.end];
      if(edge.end===end)return {mode,route,start,end,clip:'transition',name:'组合转场',draft:true,
        note:'按相邻姿态串联试播。各段依次经过圆盘上标出的方向。'};
      seen.add(edge.end);
      queue.push(route);
    }
  }
  throw new Error('找不到可播放的姿态');
}
const duration=Object.fromEntries(idle.map(([name,,,ms])=>[name,ms]));
const moodTimes=[0,1160,1470,2020,1380,1020,1440,1950];
const moodKey=(mode,i)=>mode===2&&i?'m'+i:i;
function buildMove(m,face=-1){
  if(m.mode!==2&&m.mode!==3&&Number.isInteger(face)&&tags[face])return X.changeFace(face,()=>buildMove(m));
  const {mode,start,clip,route}=m;
  if(mode===3)return X.feeling(start,m.end,clip);
  if(mode===4)return X.scene(start,m.end,clip);
  const id=moodKey(mode,start);
  if(clip==='transition')return X.route(route.map(i=>moodKey(mode,i)));
  if(clip==='peek')return X.peek(id);
  if(clip==='perch')return X.perchDemo(id);
  if(clip==='climbOut'||clip==='climbIn')return X.climbDemo(clip==='climbIn');
  if(mode===1&&(clip==='letter'||route.includes(3)))return X.letter(clip);
  if(mode===1&&route.includes(2))return X.timerAlarm(clip);
  if(mode===1&&['raise','hold','lower','announce'].includes(clip))return X.notify(clip);
  return X.idle(id,clip);
}
function expressionMoves(i){
  return tags.map((tag,face)=>({mode:0,start:i,end:i,route:[i,i],clip:'expression',face,local:true,
    name:face?tag+' · '+cues[face]:tag,
    note:'在 '+poseTitle(0,i)+' 的五官上试播，保留原有朝向与脚位。',ms:moodTimes[face]||1820}));
}
function timetable(m){
  const {clip,start,route,mode}=m;
  if(m.ms)return [[m.ms,false]];
  if(clip==='announce'||clip==='letter')return [[X.raiseMs,false],[X.holdMs,true],[X.lowerMs,false]];
  if(clip==='hold')return [[X.holdMs,true]];
  if(clip==='raise')return [[X.raiseMs,false]];
  if(clip==='lower')return [[X.lowerMs,false]];
  if(clip==='emotion')return [[moodTimes[start],false]];
  if(clip==='perch')return [[2450,false]];
  if(clip==='climbOut'||clip==='climbIn')return [[clip==='climbIn'?1580:1500,false]];
  if(clip==='transition'){
    const steps=route.length-1;
    return [[mode===2?860:steps===1?1080:Math.max(1500,steps*500),false]];
  }
  return [[duration[clip],false]];
}
Object.assign(X,{modes,tags,poseTitle,find,resolve,buildMove,timetable,moodKey,expressionMoves});
})();
