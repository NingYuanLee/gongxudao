"""用动画台的原始矢量装配记录每格原画的用法，提取各部位有轮廓变化的代表姿态。"""
import base64
import gzip
import json
import re

from build_character_motion import SOURCE

# 每段选一个有辨识度的动作时刻。停留稿取本姿态第一段的起点。
# 跟随与表情使用共用的原地动作，只在正面展示相同的微动作。
SAMPLE = r"""
(propIds) => {
  const accessoryIds = new Set(propIds);
  const X=window.XzMotion, used={}, samples=[];
  const timing={
    stretch:460,wave:360,chuckle:360,stamp:370,fold:580,sigh:580,fidget:360,skip:410,
    laugh:520,startle:280,pat:480,tremble:410,shelter:530,wipe:410,sob:480,
    walkA:110,walkB:420,boredA:510,boredB:390,cuteA:480,cuteB:510,restA:310,restB:540,
    sleepA:520,sleepB:510,looA:470,looB:634,shopA:290,shopB:480,drinkA:450,drinkB:320,
    eatA:401,eatB:457,cookA:365,cookB:541,sweepA:312,sweepB:551,sortA:400,sortB:581,
    carryA:661,carryB:482,plantA:495,plantB:493,studyA:458,studyB:472,workA:410,workB:612,
    playA:465,playB:487,gameA:418,gameB:521,musicA:364,musicB:471,paintA:376,paintB:554,
    photoA:435,photoB:521,starsA:510,starsB:552,weightsA:314,weightsB:481,runA:124,runB:476,
    ropeA:305,ropeB:411,basketA:311,basketB:515,footballA:562,footballB:394,racketA:455,
    racketB:397,bathA:350,bathB:510,washA:390,washB:581,swimA:141,swimB:460,
    cycleA:323,cycleB:504
  };
  // 浏览器的 transform 列表仍是母稿坐标。去掉外面的舞台缩放，保留镜像、旋转和透视。
  function matrix(el){
    let m=X.I;
    while(el && el.localName!=='svg'){
      const list=el.transform?.baseVal;
      for(let j=(list?.numberOfItems||0)-1;j>=0;j--){
        const {a,b,c,d,e,f}=list.getItem(j).matrix;
        m=X.mul([a,b,c,d,e,f],m);
      }
      el=el.parentElement;
    }
    return m.map(v=>+v.toFixed(7));
  }
  const prop=/^(?:scarf|bell|horn|signal|bubble|tomatoAlarm|islandLetter|window-|scene-(?!(?:haunch|bentLeg|reclineLeg|tuck)$))/;
  const xml=new XMLSerializer();
  function copy(nodes){
    const root=X.svg('g');
    for(const [node,label] of nodes){
      const g=node.cloneNode(true);
      for(const el of [g,...g.querySelectorAll('*')]){
        if(prop.test(el.dataset.part||''))throw Error('身体姿态混入道具 '+el.dataset.part);
        if(el.localName==='use'||el.localName==='image')throw Error('取样需要原始笔触');
        if(el.localName==='g')el.removeAttribute('id');
        for(const a of [...el.attributes]){
          if(a.name.startsWith('data-')||a.namespaceURI||a.name==='style')el.removeAttributeNode(a);
        }
      }
      // 两组关节的父级常在道具两侧。按画面坐标重新叠起来，保留原有绘制顺序。
      g.setAttribute('transform',X.matrix(matrix(node)));
      if(label)g.setAttribute('data-label',label);
      root.append(g);
    }
    return xml.serializeToString(root);
  }
  function take(mode,n,move,at,kind='key'){
    const frame=X.vectorSheet.frame(move,at/1000);
    const clip=move.clip, key=mode+'.'+n, source=key+'.'+clip+'.'+at;
    if(!frame.querySelector("[data-part]"))throw Error("动作帧没有原画 "+source);
    const title=mode===0?X.poseTitle(0,n).split(' · ')[1]:X.poseTitle(mode,n);
    const parts=[...frame.querySelectorAll('[data-part]')].filter(el=>{
      if(prop.test(el.dataset.part)||el.sourceArt==null||accessoryIds.has(el.sourceArt))return false;
      if(!used[el.sourceArt])used[el.sourceArt]={};
      used[el.sourceArt][key]??=source;
      return true;
    });
    const pick=k=>parts.find(p=>p.dataset.part===k);
    const add=(sheet,label,side,nodes,extra={})=>{
      const img=nodes.length?copy(nodes):'';
      samples.push({source,mode,n,clip,at,title,kind,sheet,label,side,img,...extra});
    };
    function reference(p,label,side,force=false){
      if(p)add(null,label,side,[],{id:p.sourceArt,m:matrix(p),force,part:p.dataset.part});
    }
    const view=mode===0?String(n).padStart(2,'0')+'  '+title:title;
    const sideName=e=>e?.endsWith('L')?'左':e?.endsWith('R')?'右':'';
    if(kind==='idle'){
      const actions={
        ear:['earL','左耳轻抖'],earR:['earR','右耳轻抖'],tuft:['tuft','毛尖回弹'],
        tail:['tail',at>500?'尾尖收回':'尾尖摆出'],nose:['nose','鼻尖轻嗅'],breath:['chest','吸气上抬']
      };
      if(actions[clip]){
        const [k,label]=actions[clip];reference(pick(k),label,'',true);
      }else if(['blink','glance','vertical'].includes(clip)){
        const p=pick('eyeL');
        const label=clip==='blink'?(at<400?'半眨眼':'闭眼'):clip==='glance'?'横向扫视':at>500?'向下看':'抬眼';
        add('eyes',label,'左',[[p,'眼睑与瞳孔']]);
      }else if(clip==='whiskers'){
        const g=pick('head').querySelector('[data-detail=blushL]');
        if(g)add('blush','胡须轻摆','左',[[g,'颊毛短笔触']]);
      }
      return;
    }
    if(mode===1&&clip==='raise'){
      const p=frame.querySelector('[data-track=armR]');
      if(p)add('paws',at<500?'翻腕':'合爪握筒','右',[[p,'折肘与握爪']]);
      return;
    }
    if(kind==='base'||mode>=3){
      for(const p of parts){
        const k=p.dataset.part;
        if(['mantle','sleeve','mitt','bean'].includes(k))continue;
        if(k==='wrapTail'&&kind!=='base'){
          if(kind==='key')add('tail',move.name,'',[[p,'腹前卷尾']]);
          continue;
        }
        if(kind!=='base'&&!/^(arm|foot|ear|tail|body|head|tuft|lowTail|scene-|kick)/.test(k))continue;
        const label=kind==='base'?view:move.name;
        const sleep=mode===4&&clip==='sleepA'&&kind==='base'&&k.startsWith('ear');
        const poseName=({root:'耳根毛',veil:'口鼻毛',bib:'腹毛前缘',nose:'鼻头'})[k];
        const leg=k==='scene-haunch'&&p.closest('[data-zone=legNear],[data-zone=legFar]');
        if(leg&&leg.querySelector('[data-zone=ankle]'))continue;
        const feet=p.closest('[data-track^=foot],[data-seated-foot]');
        let side=sideName(k)||sideName(feet?.dataset.track||feet?.dataset.seatedFoot)||poseName||'';
        if(clip.startsWith('run')&&/^arm[LR]$/.test(k)&&parts.filter(u=>u.dataset.part===k).length===2){
          side=p===pick(k)?'远':'近';
        }
        reference(p,sleep?'睡觉垂耳':label,side,sleep);
      }
    }
    if(mode===2&&kind==='key'){
      if(n===7){
        const tear=pick('tearL'),drop=frame.querySelector('[data-drop="L"]');
        if(tear)add('marks','泪珠滑落','左',[[tear,'眼角泪珠'],...(drop?[[drop,'泪滴']]:[])]);
      }
      return;
    }
    if(mode<3)return;
    const lips=frame.querySelector('[data-zone=lips]');
    if(lips&&kind==='key')add('mouth',n===7?'含住吸管':n===8?(clip==='eatA'?'张口进食':'再来一口'):n===16?'吹泡泡':'出水换气','',[[lips,'口型与舌面']]);
    // 仅选同侧肘腕。即使道具在两层中间，也不携带握柄或遮挡副本。
    for(const letter of ['L','R']){
      const find=k=>frame.querySelector('[data-joint="'+k+letter+'"]');
      const arm=find('arm'),paw=find('paw'),cap=find('shoulder'),side=sideName(letter);
      const label=kind==='base'?title:move.name;
      if(arm && paw){
        const pose={a:matrix(arm),b:matrix(paw),pad:+(paw.querySelector('[data-part=bean]')?.getAttribute('opacity')??0)};
        if(paw.querySelector('[data-part=bean]:not([opacity])'))pose.pad=1;
        add('arms',label,side,[[arm,'上臂与肘弯'],[paw,'腕爪与掌垫']],pose);
        add('paws',label,side,[[paw,'腕爪与掌垫']],pose);
      }
      if(cap&&cap.querySelector('[data-part=mantle]')&&arm&&mode===3&&letter==='L'&&kind==='base'){
        // 肩线之间实际露出的是穿过肩部遮罩的躯干水彩。只带走这个肩峰窗口内的笔触。
        const body=pick('body'),edge=frame.querySelector('[data-contour=L]');
        const wash=body.querySelector('[data-boundary]').cloneNode(true),id=X.newId();
        const patch=X.svg('g',{transform:X.matrix(matrix(body))});
        const rim=X.svg('clipPath',{id},patch);
        const contour=edge.cloneNode(true);
        // 在肘关节处收住肩峰。仅保留肩、袖的共同上缘，腋下到腰侧的长线留给躯干。
        contour.setAttribute('d',edge.getAttribute('d').split('L29 0')[0]+'L29 0Z');
        rim.append(contour);
        wash.setAttribute('clip-path','url(#'+id+')');
        const toLocal=new DOMMatrix(matrix(body)).inverse();
        const [u,v]=X.point(matrix(cap),0,-28),center=new DOMPoint(u,v).matrixTransform(toLocal);
        for(const brush of wash.querySelectorAll('g[transform^=translate]')){
          const m=matrix(brush);
          if(Math.hypot(m[4]-center.x,m[5]-center.y)>126)brush.remove();
        }
        patch.append(wash);
        const layers=[...cap.children].filter(t=>t.dataset.curve!=='waist');
        add('shoulders',label,side,[[patch,'肩头底色与水彩'],...layers.map(t=>[t,'肩峰与外缘']),[arm,'上臂衔接']]);
      }
    }
    if(mode===4&&kind!=='base'){
      for(const [k,side] of [['legNear','近'],['legFar','远']]){
        const leg=frame.querySelector('[data-zone="'+k+'"],[data-joint="'+k+'"]');
        if(!leg)continue;
        const root=leg.querySelector('[data-seated-foot]')||leg;
        if(root.querySelector('[data-track^=pedal],[data-track^=crank]'))throw Error('脚蹬未分离');
        if(root.querySelector('[data-zone=ankle]'))add('legs',move.name,side,[[root,'大腿、小腿与后脚']]);
      }
    }
  }
  for(const [m,mode] of X.modes.entries()){
    for(const [n,moves] of mode.moves.entries()){
      const loops=moves.filter(o=>o.start===o.end&&o.clip!=='announce');
      take(m,n,loops[0],0,'base');
      if(m===2&&n)take(m,n,loops[0],435);
      if(m<3)continue;
      for(const move of loops){
        const at=timing[move.clip]??450;
        take(m,n,move,at);
      }
    }
  }
  for(const [clip,at] of [['ear',210],['earR',210],['tuft',220],['tail',220],['tail',700],
      ['nose',190],['breath',390],['blink',287],['blink',440],['glance',195],['vertical',240],
      ['vertical',680],['whiskers',370]])take(2,0,X.find(2,0,0,clip),at,'idle');
  for(const at of [378,670])take(1,0,X.find(1,0,1,'raise'),at);
  // 转头偷看、折返和投篮期间会短暂借用别的朝向。覆盖所有原地片段，
  // 每段只装配一次，不把途经的方向重复画成一格，也不把所有转场终点混入起点。
  for(const [m,mode] of X.modes.entries())for(const [n,moves] of mode.moves.entries()){
    const key=m+'.'+n;
    for(const v of moves){
      if(v.start!==v.end)continue;
      X.withOriginalArt(()=>{
        const clip=X.buildMove(v,-1);
        for(const at of [0,83,155,229,305,382,461,535,618,693,774,855,933,1000]){
          clip.render(at/1000);
          for(const node of clip.el.querySelectorAll('[data-part]')){
            const id=node.sourceArt;
            if(id==null||accessoryIds.has(id)||prop.test(node.dataset.part)||used[id]?.[key])continue;
            // 眼睑等过渡层可能保留空组。等笔触实际出现后再登记可回看的时刻。
            if(!node.querySelector('path[d],ellipse,circle,rect,line,polygon,polyline'))continue;
            let visible=true;
            for(let p=node;p;p=p.parentElement){
              if(p.style.display==='none'||p.getAttribute('opacity')==='0'){visible=false;break}
            }
            if(visible)(used[id] ||= {})[key]=key+'.'+v.clip+'.'+at;
          }
        }
      });
    }
  }
  return {used,samples};
}
"""


def capture(page, data):
    page.set_content('<button id="saveFeelings"></button><button id="saveScenes"></button>')
    html = (SOURCE / "index.html").read_text(encoding="utf-8")
    for script in re.findall(r'<script src="(motion-[^"]+\.js)">', html):
        page.add_script_tag(path=SOURCE / script)
        if script == "motion-feeling-sheet.js":
            break
    # 直接装配本次读取的原稿。初次生成和手工修订后都无需先更新审稿页缓存。
    packed = base64.b64encode(gzip.compress(json.dumps(data).encode(), compresslevel=1)).decode()
    page.evaluate("async raw=>{window.motionLayers=raw;await XzMotion.originalsReady()}", packed)
    return page.evaluate(SAMPLE, list(data["props"].values()))
