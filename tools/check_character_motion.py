"""在本地 Chromium 里检查序仔 SVG 动画。--frames 额外逐条对照起止图、运动与反向拖动。"""
import argparse
import re
from xml.etree import ElementTree

import numpy as np
from playwright.sync_api import sync_playwright

from check_character_body import check_body_library, check_masters
from paths import ROOT

PAGE = ROOT / "art/original/character/index.html"
COLS, ROWS, WIDTH = 4, 3, 176


def check_routes(page):
    counts = page.evaluate("""() => {
      const fail = msg => { throw new Error(msg); };
      const check = (expr, msg) => { if (!expr) fail(msg); };
      const modes = X.modes;
      const edges = new Set(), counts = [];
      for (const [m, mode] of modes.entries()) {
        const moves = mode.moves.flat();
        for(const [n,list] of mode.moves.entries()){
          check(list.some(v=>v.end===n)&&list.some(v=>v.end!==n),'孤立姿态 '+m+'/'+n);
        }
        for(const move of moves){
          const {start,end,route,clip}=move;
          check(route[0]===start&&route.at(-1)===end&&!!clip,'无效动作 '+route);
          for(let k=1;k<route.length;k++)edges.add(m+':'+route[k-1]+'-'+route[k]);
          for(const speed of [.5,1.25,3]){
            const c=X.clock(X.timetable(move),speed);
            check(c.duration>0&&c.wall>0,'无效时长 '+move.name);
            for(const t of [0,.11,.32,.61,.89,1]){
              check(Math.abs(t-c.progress(c.at(t)))<1e-8,'调速位置不连续 '+move.name);
            }
          }
        }
        for(let a=0;a<mode.poses.length;a++)for(let b=0;b<mode.poses.length;b++){
          const seq=X.resolve(m,a,b).route;
          check(seq[0]===a&&seq.at(-1)===b,'不可达 '+[a,b]);
          for(let i=1;i<seq.length;i++)check(edges.has(m+':'+seq[i-1]+'-'+seq[i]),'缺少分段 '+seq);
        }
        const n=mode.poses.length;
        counts.push([moves.length,n*(n-1)]);
      }
      const scenes=modes[4];
      check(scenes.name==='情景演绎'&&scenes.poses.length===X.scenes.length,'情景目录不全');
      const required=['溜达','无聊','娱乐','学习','工作','卖萌','干饭','睡觉','悠闲','上厕所','打游戏',
        '喝水','听音乐','做饭','购物','打扫房间','整理物品','搬东西','浇花','泡澡','洗衣服','游泳','骑自行车','跑步'];
      check(required.every(n=>scenes.poses.includes(n)),'缺少情景');
      const sports=X.sceneCategories.indexOf('运动');
      check(sports!==-1&&X.scenes.filter(v=>v.group===sports).length>=8,'运动种类不足');
      ['walk bored cute rest shop drink eat carry','sleep loo cook sweep sort plant bath wash'].forEach((keys,i)=>
        check(X.scenes.filter(s=>s.group===i).map(s=>s.key).join(' ')===keys,'情景分组错误 '+X.sceneCategories[i]));
      const clips=new Set();
      for(const [i,list] of scenes.moves.entries()){
        const same=list.filter(m=>m.start===m.end);
        check(same.length>=2&&same.length===X.scenes[i].clips.length,'原地动作缺少 '+i);
        check(new Set(list.map(m=>m.end)).size===scenes.poses.length,'情景转场不全 '+i);
        for(const m of same){
          check(!clips.has(m.clip)&&m.ms>0,'片段重复或缺少时长 '+m.name);
          clips.add(m.clip);
          const key=X.scenes[i].key;
          check(X.sceneArt.shows[key]||X.sceneJobs[key]||['walk','sleep','run'].includes(key),
            '找不到表演 '+m.name);
        }
      }
      const land=[[0,2,3],[0,2,3,4],[0,8,7],[0,8,7,6],[4,5,0],[6,5,0]];
      for(const seq of land){
        const move=X.resolve(0,seq[0],seq.at(-1));
        check(move.route.join()===seq.join(),'改变了指定路线 '+seq);
        check(X.clock(X.timetable(move),1.25).wall===1200,'改变了复合路线的总时长');
      }
      check(modes[2].name==='表情和微动作'&&modes[3].name==='心情','不能用全身动作替换原有表情');
      for(const [i,entries] of modes[3].moves.entries()){
        const ids=entries.filter(m=>m.start===m.end).map(m=>m.clip);
        check(new Set(ids).size===2,'原地动作不足 '+i);
        check(new Set(entries.map(m=>m.end)).size===8,'心情转场不全 '+i);
        for(const m of entries){
          check(m.mode===3&&m.route.length===2&&m.ms>0,'心情动作缺少独立时长');
          if(m.start!==m.end)continue;
          // 独立检查颈下的实际关节。只眨眼、转头或增加表情符号不能代替身体表演。
          const rig=X.buildMove(m);
          const transforms=k=>rig.el.querySelector('[data-joint="'+k+'"]').getAttribute('transform');
          const samples=[0,.18,.33,.44,.57,.75,.91,1].map(t=>{
            rig.render(t);
            return ['torso','shoulders','pawL','pawR'].map(transforms);
          });
          check(samples.some(v=>v[0]!==samples[0][0]&&v[1]!==samples[0][1]),'肩腰未动 '+m.name);
          check(samples.some(v=>v[2]!==samples[0][2]||v[3]!==samples[0][3]),'前爪未动 '+m.name);
        }
      }
      for(const [a,b] of [[0,5],[1,17],[17,18],[17,32],[9,25],[25,24],[25,26]]){
        check(X.resolve(0,a,b).route.length===2&&X.resolve(0,b,a).route.length===2,'直接过渡绕路');
      }
      for(const speed of [.5,1.25,3]){
        const c=X.clock(X.timetable(X.find(1,0,0,'announce')),speed);
        const hold=c.at((X.raiseMs+X.holdMs)/c.duration)-c.at(X.raiseMs/c.duration);
        check(Math.abs(hold-3200)<.001,'喊话时长受倍速影响');
      }
      return counts;
    }""")
    print("Actions / ordered pairs:", counts, flush=True)


def check_turn_layers(page):
    # 覆盖真实动作图中的所有换向分段，再检查两种有道具的转身。
    count = page.evaluate("""() => {
      const check=(ok,reason)=>{if(!ok)throw Error(reason)};
      const view=X.stage('turns');
      view.style='position:fixed;left:0;top:0;width:600px;height:600px;visibility:hidden';
      document.body.append(view);
      const shown=node=>{
        for(;node&&node!==view;node=node.parentNode){
          if(node.style.display==='none'||node.getAttribute('opacity')==='0')return false;
        }
        return true;
      };
      const active=(root,q)=>[...root.querySelectorAll(q)].filter(shown);
      const inspect=(root,label)=>{
        const head=active(root,'[data-shape="head"]');
        if(!head.length)return false;
        check(head.length===1&&active(head[0],'[data-marking="head"]').length===1,'额纹重叠 '+label);
        for(const suffix of ['L','R']){
          const eyes=active(root,'[data-track="eye'+suffix+'"]');
          const blush=active(head[0],'[data-detail="blush'+suffix+'"]');
          check(eyes.length<=1&&blush.length<=1,'眼睛或腮红重复 '+label);
          if(!eyes.length)continue;
          const eye=eyes[0];
          const copies=active(eye,'[data-shape^="eye"],[data-part^="eye"]')
            .filter(e=>!e.parentNode.closest('[data-shape^="eye"]'));
          check(copies.length<=1,'同一眼窝出现两套轮廓 '+label);
          for(const el of copies)check(!el.hasAttribute('opacity')||+el.getAttribute('opacity')===1,
            '眼窝半透明 '+label);
        }
        const chest=active(root,'[data-marking="chest"]');
        if(chest.length)check(chest.length===1&&!active(root,'[data-track="chest"] > [data-part="chest"]:not([data-detail])').length,
          '半侧和全侧腹毛叠印 '+label);
        return true;
      };
      // 眨眼不能在停下转动时失效，旧眼窝和闭眼线也不能同时可见。
      for(const i of [0,1,13,17,25,32]){
        const peek=X.peek(i);
        view.replaceChildren(peek.el);
        peek.render(i===0||i===13?.438:.493);
        const lids=active(view,'[data-eyelid] [data-shape^="eye"]');
        check(lids.length===2&&lids.every(el=>el.querySelector('[visibility="hidden"]')),
          '偷看时眨眼没有随头到位 '+i);
        peek.render(.91);
        check(!active(view,'[data-eyelid] [data-shape^="eye"]').length,'睁眼后残留闭眼线 '+i);
      }
      const notice=X.notify('raise');
      notice.render(.38);
      check(notice.el.querySelector('[data-detail="rolling-paw"]'),'举喇叭时缺少专用翻腕掌面');
      // 两个方向下趴时，浅色腹毛的底色与水彩一起展开。单独的纹理没有完整腹毛轮廓。
      for(const [a,b] of [[17,18],[25,24]]){
        const clip=X.blend(a,b);
        view.replaceChildren(clip.el);
        for(const u of [.95,.92,.959]){
          clip.render(u);
          const patch=active(view,'[data-marking="chest"]');
          const box=patch[0]?.getBBox();
          check(patch.length===1&&box.width>100&&box.height>85,'腹毛跳帧 '+[a,b,u]);
        }
      }
      // 笔尖圆头和其它曲线在同一个 path。不能因读到圆弧指令而丢掉整笔的粗细和偏心。
      for(const key of ['head','armL','tail']){
        const pts=X.baseModel(0)[key].pts;
        check(pts.every(p=>p.length===4&&p.every(Number.isFinite))&&
          pts.filter(p=>p[2]>4.5).length>pts.length*.4&&pts.some(p=>Math.abs(p[3])>.25),
          '缺少原画笔锋 '+key);
      }
      // 换到笑眼、收泪或重新睁开时，每侧只有一条上眼睑。倒拖也要隐藏原眼线。
      for(const [a,b] of [[0,'m6'],['m2','m4'],['m1','m3'],['m7','m5']]){
        const clip=X.blend(a,b);
        view.replaceChildren(clip.el);
        for(const u of [.28,.39,.45,.63,.71,.45]){
          clip.render(u);
          for(const side of ['L','R']){
            const eye=active(view,'[data-track="eye'+side+'"]')[0];
            check(eye&&active(eye,'[data-lash]').length===1&&
              !active(eye,'[data-detail="lid"] path').length,'换表情时眼线重叠 '+[a,b,u,side]);
            const marks=active(view,'[data-shape="spot'+side+'"] > ellipse');
            const mark=marks[0];
            const area=mark&&Math.abs(X.det(X.through(mark,view)))*mark.rx.baseVal.value*mark.ry.baseVal.value;
            check(marks.length===1&&Math.abs(area-12*9.6)<.4,'眉斑被皱眉线撑大 '+[a,b,u,side]);
            const ear=active(view,'[data-track="ear'+side+'"]')[0];
            check(ear&&[...ear.children].filter(shown).length===1,'换表情时出现两只同侧耳朵 '+[a,b,u,side]);
          }
        }
      }
      const edges=new Map();
      for(const move of X.modes[0].moves.flat()){
        for(let i=1;i<move.route.length;i++){
          const a=move.route[i-1],b=move.route[i];
          if(a!==b)edges.set(a+'-'+b,[a,b]);
        }
      }
      let turned=0;
      for(const [label,[a,b]] of edges){
        const clip=X.blend(a,b);
        if(!clip.stack.tracks.head.skin)continue;
        view.replaceChildren(clip.el);
        for(const t of [.31,.455,.611,.749]){
          clip.render(t);
          check(inspect(clip.el,label+'@'+t),'缺少换向头部 '+label);
        }
        turned++;
      }
      for(const key of ['sweep','carry']){
        const n=X.scenes.findIndex(s=>s.key===key);
        for(const row of X.scenes[n].clips){
          const clip=X.scene(n,n,row.id);
          view.replaceChildren(clip.el);
          const expr=view.querySelector('[data-zone="expression"]');
          let checked=0;
          for(let j=1;j<40;j++){
            clip.render(j/40);
            if(inspect(clip.el,row.id+'@'+j))checked++;
            const nose=active(expr,'[data-track="nose"] [data-part="nose"]')[0];
            if(!nose)continue;
            const x=el=>el.getBoundingClientRect().x+el.getBoundingClientRect().width/2;
            for(const el of active(expr,'[data-shape="head"] [data-detail^="blush"]')){
              const dir=el.dataset.detail==='blushL'?-1:1;
              check(dir*(x(el)-x(nose))>0,'腮红跨过鼻尖 '+[row.id,j,dir]);
            }
          }
          check(checked>6,'缺少换向检查 '+row.id);
        }
      }
      view.remove();
      return turned;
    }""")
    print(f"Single contours in {count} follow turns, sweeping and carrying: OK", flush=True)


def check_joints(page):
    # 比较舞台坐标。取实际路径的起止点，不能只验证两层用了同一个常量。
    page.evaluate("""() => {
      const stage=X.stage('joint test',X.feelingView);
      stage.style='position:fixed;left:0;top:0;width:656px;height:656px;visibility:hidden';
      document.body.append(stage);
      const point=(el,x,y)=>new DOMPoint(x,y).matrixTransform(el.getCTM());
      const tip=(path,end=false)=>{
        const p=path.getPointAtLength(end?path.getTotalLength():0);
        return point(path,p.x,p.y);
      };
      function close(a,b,label){
        const d=Math.hypot(a.x-b.x,a.y-b.y);
        if(!(d<.18))throw Error(label+' 间距 '+d);
      }
      for(const [n,entries] of X.modes[3].moves.entries()){
        for(const m of entries.filter(m=>m.end===n)){
          const clip=X.buildMove(m);
          stage.replaceChildren(clip.el);
          const joint=k=>stage.querySelector('[data-joint="'+k+'"]');
          const part=k=>stage.querySelector('[data-part="'+k+'"]');
          if(!(joint('neck').compareDocumentPosition(joint('hands'))&Node.DOCUMENT_POSITION_FOLLOWING))
            throw Error('腕爪藏到了领巾后方');
          for(const t of [0,.32,.61,.87,1]){
            clip.render(t);
            const body=joint('torso');
            for(const [s,x,y] of [['L',191.6,421.9],['R',404.1,420.1]]){
              const root=joint('shoulder'+s);
              const crown=root.querySelector(':scope > path:not([data-curve])');
              const outer=joint('arm'+s).querySelector('[data-curve="shoulder"]');
              const waist=root.querySelector('[data-curve="waist"]');
              close(tip(crown,true),tip(outer),m.name+' 肩外缘 '+s);
              close(tip(waist,true),point(body,x,y),m.name+' 腋下至胸腰 '+s);
            }
            if(n===6)close(point(part('wrapTail'),393,492),point(body,393,480),'抱尾的尾根');
            if(n===3||n===7){
              const low=part('lowTail');
              close(point(low,393,480),point(body,393,480),'垂尾的尾根');
              if(Math.abs(point(low,393,563).y-point(stage,393,563).y)>.15)throw Error('尾尖离地');
            }
          }
        }
      }
      stage.remove();
    }""")
    print("Shoulder, waist, wrist order and tail contacts: OK", flush=True)


def check_frame_download(page):
    expected = page.evaluate("[player.move.clip, player.position]")
    with page.expect_download() as saved:
        page.locator("#saveFrame").click()
    data = saved.value.path().read_text(encoding="utf-8")
    frame = ElementTree.fromstring(data)
    assert [frame.get("data-clip"), float(frame.get("data-progress"))] == expected
    assert not any(s in data for s in ("blob:", "<image", "<use ", "<script", "data:image", "NaN", "Infinity"))
    assert frame.get("viewBox") == page.locator("#actStage > svg").last.get_attribute("viewBox")
    assert len(frame.findall("{*}g")) == 1
    ids = [el.get("id") for el in frame.iter() if el.get("id")]
    assert len(set(ids)) == len(ids) and set(re.findall(r"url\(#([^)]+)\)", data)) <= set(ids)
    assert page.evaluate("!player.playing && $('frameStatus').hidden")
    assert page.evaluate("[player.move.clip, player.position]") == expected


def check_feeling_art(page):
    # 单独解码的缩略图必须可见，且不依赖动画台当前的眼睛、脚掌或尾巴图层。
    assert page.evaluate("""async () => {
      const imgs = [...document.querySelectorAll('#poseList.feelings button img')];
      await Promise.all(imgs.map(img=>img.decode()));
      return new Set(imgs.map(img=>img.src)).size===8 && imgs.every(img=>img.naturalWidth && img.offsetHeight);
    }""")
    with page.expect_download() as saved:
        page.locator("#saveFeelings").click()
    text = saved.value.path().read_text(encoding="utf-8")
    root = ElementTree.fromstring(text)
    layers = root.findall("{*}g")
    ids = [el.get("id") for el in root.iter() if el.get("id")]
    assert [el.get("id") for el in layers] == [f"feeling-{i}" for i in range(8)]
    assert len(ids) == len(set(ids)) and set(re.findall(r"url\(#([^)]+)\)", text)) <= set(ids)
    assert not any(key in text for key in ("<image", "<use ", "blob:", "data:image", "<script", "NaN", "Infinity"))
    assert page.evaluate("player.position===.46 && !player.playing && $('actStage').children.length===2")
    check_frame_download(page)
    print("Eight SVG thumbnails, layered poses and current frame: OK", flush=True)


def check_controls(page):
    def click(name):
        page.locator("#" + name).click()

    def zone(n):
        page.locator(f'#dial [data-zone="{n}"]').dispatch_event("click")

    def finish():
        page.wait_for_function("!player.playing && !livePending")

    def switch_away(reverse=False):
        # 无头 Chromium 不会在新标签打开时自动隐藏原页。保留原始 DOM 属性。
        return page.evaluate("""async reverse => {
          if(reverse){
            const zone=n=>$('dial').querySelector('[data-zone="'+n+'"]').dispatchEvent(new Event('click'));
            zone(4);
            await X.ready();
            if(!livePending||!player.playing)throw Error('圆盘未开始跟随');
            player.seek(.31);
            zone(0);
            if(player.direction!==-1)throw Error('中途折返未生效');
          }
          const start=player.position;
          Object.defineProperty(document,'hidden',{configurable:true,value:true});
          document.dispatchEvent(new Event('visibilitychange'));
          const frozen=!player.playing;
          delete document.hidden;
          document.dispatchEvent(new Event('visibilitychange'));
          return [frozen,player.playing,player.position===start];
        }""", reverse)

    for width, height in [(1440, 900), (1024, 768), (781, 800), (390, 844), (320, 700)]:
        page.set_viewport_size(dict(width=width, height=height))
        assert page.evaluate("""() => document.documentElement.scrollWidth<=innerWidth+1
            && ['actTime','playAct','actStage','actList'].every(k=>$(k).offsetWidth>0)"""), width
    page.set_viewport_size(dict(width=1366, height=820))
    click("dialOpen")
    assert page.locator("#wheelMap [data-cell]").count() == 33
    page.locator('#wheelMap [data-cell="26"]').dispatch_event("click")
    assert page.evaluate("activePose===26 && !wheel.open")
    zone(0)
    page.select_option("#actTarget", "4")
    # 同一次刷新中检查与点击，避免高负载时跨进程往返后动画已到终点，按键变成重播。
    page.wait_for_function("""() => {
      if(!player.playing||player.position<=.12)return false;
      $('playAct').click();
      return !player.playing&&player.position<1;
    }""")
    assert switch_away() == [True, False, True]
    page.evaluate("$('actTime').value=530;$('actTime').dispatchEvent(new Event('input'))")
    page.select_option("#actSpeed", "3")
    assert page.evaluate("player.position===.53")
    click("actPrev")
    assert page.evaluate("player.position<.53")
    click("actNext")
    assert page.evaluate("Math.abs(player.position-.53)<1e-7")
    click("actReverse")
    finish()
    assert page.evaluate("player.position===0")
    click("actZoom")
    assert page.evaluate("$('actLarge').open")
    page.keyboard.press("Escape")
    page.wait_for_function("$('actPanel').parentElement===$('actColumn')")
    click("dialLive")
    assert switch_away(reverse=True) == [True, True, True]
    finish()
    assert page.evaluate("landed===0")
    zone(4)
    finish()
    zone(0)
    finish()
    assert page.evaluate("landed===0 && player.move.route.join()==='4,5,0'")
    click("dialLive")
    for mode in [0, 2, 1, 4, 3]:
        if mode == 3:
            page.locator("#sceneTabs button").nth(4).click()
        elif mode == 2:
            click("originView")
        else:
            page.locator("#modeList button").nth([0, 1, 4].index(mode)).click()
        page.wait_for_function("!$('actControls').disabled || $('actStage').textContent.includes('动画加载失败')")
        assert page.evaluate("!$('actControls').disabled"), page.locator("#actStage").inner_text()
        click("actTour")
        page.wait_for_function("player.playing")
        click("actTour")
        assert page.evaluate("!player.playing && tour.length===0")
    page.evaluate("player.pause()")
    click("actCompare")
    for n in range(8):
        page.locator("#poseList button").nth(n).click()
        page.wait_for_function("""n=>player.move.mode===3&&player.move.start===n&&player.move.end===n
            && !$('actControls').disabled && (player.playing||player.position===1)""", arg=n)
        page.evaluate("player.pause();player.seek(.46)")
        assert page.locator("#actStage > svg").count() == 2
        assert page.locator("#actStage > svg:first-child [data-feeling]").count() == 0
        assert page.locator("#actStage > svg:last-child [data-feeling]").count() == 1
    check_feeling_art(page)
    for width in [1366, 1024, 781, 390, 320]:
        page.set_viewport_size(dict(width=width, height=800))
        assert page.evaluate("""() => document.documentElement.scrollWidth===document.documentElement.clientWidth
            && [...$('actStage').children].every(v=>v.getBoundingClientRect().width>100)"""), width
    page.set_viewport_size(dict(width=1366, height=820))
    click("actCompare")
    assert page.evaluate("player.position===.46 && !player.playing && $('actStage').children.length===1")
    click("originView")
    assert page.evaluate("activePose===7 && activeMode===2 && $('actCompare').hidden")
    page.locator("#poseList button").nth(7).click()
    click("actRoute")
    page.select_option("#actTarget", "4")
    page.wait_for_function("player.playing")
    page.locator('[data-tab="intro"]').click()
    page.wait_for_function("!player.playing && !$('actions').classList.contains('on')")
    for section, mode in [("call", 1), ("moods", 2), ("actions", 0)]:
        page.goto(PAGE.as_uri() + "#" + section)
        page.wait_for_function("m=>activeMode===m && !player.playing && !$('actControls').disabled", arg=mode)
    print("Playback, speed, reverse, dial, tour, zoom, navigation and mobile layout: OK", flush=True)


def check_scene_contacts(page):
    # 读实际 SVG 的嵌套变换，验证球、手持物和地面的相对位置。
    page.evaluate("""() => {
      const view=X.stage('scene contact',X.sceneView);
      view.style='position:fixed;left:0;top:0;width:768px;height:728px;visibility:hidden';
      document.body.append(view);
      const part=name=>view.querySelector('[data-part="scene-'+name+'"]');
      const paw=side=>view.querySelector('[data-joint="paw'+side+'"] [data-part="bean"]');
      const pt=(el,x=0,y=0)=>{
        check(el,'缺少测量部件');
        let p=new DOMPoint(x,y);
        for(let node=el;node&&node!==view;node=node.parentNode){
          const transforms=node.transform?.baseVal;
          if(!transforms)continue;
          for(let i=transforms.numberOfItems-1;i>=0;i--)p=p.matrixTransform(transforms.getItem(i).matrix);
        }
        return p;
      };
      const dist=(a,b)=>Math.hypot(a.x-b.x,a.y-b.y);
      const check=(ok,why)=>{if(!ok)throw Error(why)};
      const ahead=(a,b)=>a.compareDocumentPosition(b)&Node.DOCUMENT_POSITION_FOLLOWING;
      function load(key,i){
        const n=X.scenes.findIndex(s=>s.key===key);
        const clip=X.scene(n,n,X.scenes[n].clips[i].id);
        view.replaceChildren(clip.el);
        return t=>clip.render(t);
      }
      for(const i of [0,1]){
        const sweep=load('sweep',i);
        for(let k=0;k<=16;k++){
          sweep(k/16);
          const broom=part('broom'),brush=part('brushHead');
          check(dist(pt(brush),pt(broom))<.2,'扫把头离开木柄');
          check(Math.abs(pt(brush,0,59).y-564)<3,'刷毛离地');
          for(const [side,y] of [['L',-82],['R',-146]]){
            check(dist(pt(paw(side)),pt(broom,0,y/.815))<10,'爪子离开木柄 '+side);
          }
        }
      }
      const sort=load('sort',1);
      for(const t of [.59,.64,.687]){
        sort(t);
        const [upper,base]=view.querySelectorAll('[data-part="scene-closedBook"]');
        check(Math.abs(pt(upper).x-pt(base).x)<.1,'书脊没有对齐');
        check(dist(pt(upper,0,20),pt(base,0,-20))<1.5,'叠书出现空隙');
      }
      const shoot=load('basket',1);
      shoot(.632);
      const board=part('board'),ball=part('basketball'),net=part('net');
      check(ahead(board,ball)&&ahead(ball,net),'篮球前后层级错误');
      check(dist(pt(board),pt(ball))<1&&dist(pt(net),pt(ball))<1,'篮球没能穿过篮圈');
      shoot(.778);
      const floor=pt(ball);
      shoot(.91);
      check(floor.y>513&&floor.x>522&&pt(ball).y<465&&pt(ball).x<500,'落地后未接回球');
      const layer=(name,tag='zone')=>view.querySelector('[data-'+tag+'="'+name+'"]');
      // 出手时新笔锋从背部以内起，接到手肘外缘。进入背毛的部分须由躯干反向裁掉。
      const back=X.model('back').body.pts;
      const flank=y=>Math.max(...back.flatMap(([x0,y0],i)=>{
        const [x1,y1]=back[(i+1)%back.length];
        if((y0<y)===(y1<y))return [];
        return [X.mix(x0,x1,(y-y0)/(y1-y0))];
      }));
      for(let k=0;k<=20;k++){
        shoot(.352+.217*k/20);
        const edge=layer('underarm','curve');
        check(edge&&edge.style.display!=='none'&&edge.hasAttribute('clip-path'),'背身投篮缺右臂下缘');
        const world=layer('torso').getCTM().inverse().multiply(edge.getCTM());
        const start=edge.getPointAtLength(0).matrixTransform(world);
        const end=edge.getPointAtLength(edge.getTotalLength()).matrixTransform(world);
        check(start.x<flank(start.y)-4&&end.x>flank(end.y)+3,'投篮右臂与背部没有接上 '+k);
      }
      // 扫描双前臂整段，单独看爪尖会漏掉球穿过肘弯的画面。
      const segment=(p,a,b)=>{
        const dx=b.x-a.x,dy=b.y-a.y,q=X.clamp(((p.x-a.x)*dx+(p.y-a.y)*dy)/(dx*dx+dy*dy));
        return dist(p,{x:a.x+q*dx,y:a.y+q*dy});
      };
      for(const i of [0,1]){
        const kick=load('football',i);
        for(let k=0;k<=360;k++){
          kick(k/360);
          const ball=pt(part('football'));
          for(const side of ['L','R']){
            const d=segment(ball,pt(paw(side)),pt(layer('paw'+side,'joint')));
            check(d>77,'足球碰到前肢 '+[i,side,k,d]);
          }
        }
        const plant=load('plant',i);
        for(const u of [0,.26,.434,.643,.85,1]){
          plant(u);
          const can=part('can');
          check(ahead(paw('L'),can)&&ahead(can,paw('R')),'两爪没有分列水壶前后');
          check(dist(pt(can,-36,-32),pt(paw('L')))<10&&dist(pt(can,43,45),pt(paw('R')))<10,'前爪脱离水壶');
          check(layer('expression').querySelector('[data-part="head"] use').getAttribute('href')==='#xza-'+X.model(9).head.id,
            '浇花未使用半侧原画');
        }
        const press=load('weights',i);
        for(const u of [.03,.191,.348,.532,.695,.973]){
          press(u);
          for(const [j,side] of ['L','R'].entries()){
            const bar=view.querySelectorAll('[data-part="scene-weight"]')[j];
            const plate=view.querySelectorAll('[data-part="scene-weight-front"]')[j];
            check(ahead(bar,paw(side))&&ahead(paw(side),plate),'哑铃遮挡错误');
            check(dist(pt(bar),pt(plate))<.1&&dist(pt(bar),pt(paw(side)))<10,'哑铃与手掌分离');
          }
        }
        const serve=load('racket',i);
        for(const u of i?[.211,.518]:[.211]){
          serve(u);
          check(dist(pt(part('racquet'),0,-154),pt(part('shuttle'),0,36))<.2,'羽球没有击中拍面');
          check(dist(pt(part('racquet')),pt(paw('L')))<10,'手掌离开球拍');
        }
        const work=load('work',i);
        for(const u of [.11,.44,.63,.88]){
          work(u);
          const lid=part('laptop'),base=part('keyboard');
          check(part('stool')&&lid.parentElement===base.parentElement,'电脑或座具分离');
          for(const x of [-45,45]){
            const at=pt(base,x,x*7/45);
            check(dist(at,pt(lid,x,x*7/45))<.1&&Math.abs(at.x-466-x)<.1,'转轴两端错位');
          }
        }
        const meal=load('eat',i);
        meal(0);
        const table=part('dining');
        check(part('diningChair')&&pt(table).y<424&&Math.abs(pt(table,0,155).y-562)<2,'餐桌支腿高度不对');
        check(dist(pt(part('bowl'),0,69),pt(table,-20,-17))<1,'碗底未落在餐垫上');
        const footL=pt(view.querySelector('[data-part="footL"]'));
        const footR=pt(view.querySelector('[data-part="footR"]'));
        meal(.426);
        check(dist(footL,pt(view.querySelector('[data-part="footL"]')))<.1&&
          dist(footR,pt(view.querySelector('[data-part="footR"]')))<.1,'吃饭时双腿不应交替蹬动');
        check(dist(pt(part('bite')),pt(layer('lips'),0,8.6))<.2,'食物没有落在下唇');
        const wheel=load('cycle',i);
        for(let k=0;k<=24;k++){
          wheel(k/24);
          const a=pt(layer('pedalNear','track')),b=pt(layer('pedalFar','track'));
          const hub=pt(part('cycle'),10,-47),saddle=pt(part('cycle'),-60,-76);
          check(Math.abs(dist(a,b)-40)<.1&&Math.abs(dist(a,hub)-20)<.1&&Math.abs(dist(b,hub)-20)<.1,
            '曲柄与中轴或踏板错位');
          check(Math.max(a.y,b.y)-saddle.y<=49.1,'短腿车座离踏板过远');
          const frame=layer('torso'),seat=pt(frame,296,518),chest=pt(frame,296,406);
          const tilt=Math.atan2(chest.x-seat.x,seat.y-chest.y)*180/Math.PI;
          const hip=Math.max(...X.model(17).body.pts.map(([x,y])=>pt(frame,x,y))
            .filter(p=>Math.abs(p.x-saddle.x)<16).map(p=>p.y));
          if(!i||!k||k===24)check(Math.abs(saddle.y-hip)<8&&tilt<18,'未坐稳在鞍座上');
          if(i&&k>=8&&k<=16)check(tilt>34&&saddle.y-hip>45&&saddle.y-hip<65,'加速时没有离座前倾');
          check(dist(pt(paw('L')),pt(part('cycle'),105,-178))<10&&
            dist(pt(paw('R')),pt(part('cycle'),156,-193))<10,'骑车手掌离开车把');
          check(part('cycle-front')&&ahead(paw('L'),part('cycle-front')),'握把应露出近侧端帽');
          for(const [j,leg] of ['legNear','legFar'].entries()){
            const name=j?'footR':'footL',f=X.model(17)[name];
            const local=new DOMPoint(f.x,f.b).matrixTransform(new DOMMatrix(f.m).inverse());
            const foot=layer(leg).querySelector('[data-part="'+name+'"]');
            check(dist(pt(foot,local.x,local.y),j?b:a)<3,'脚掌离开踏板');
          }
        }
      }
      const sip=load('drink',0);
      for(const t of [.323,.438,.523,.631,.699]){
        sip(t);
        check(dist(pt(part('straw'),-13,-67),pt(layer('lips'),0,5.1))<.2,'吸管未对准嘴');
      }
      for(const key of ['game','study']){
        load(key,0)(.33);
        check(layer('thighs')&&part('haunch'),'未装配坐姿 '+key);
      }
      const pad=X.artSource(X.prop('scene-gamepad'));
      check(pad.querySelectorAll('[data-detail^="shoulder-"]').length===2,'手柄应朝向前棱');
      const paint=load('paint',0);
      for(const t of [.25,.32,.45,.62,.755]){
        paint(t);
        const trace=layer('虹色0','drawing'),tip=trace.getPointAtLength(trace.getTotalLength());
        check(dist(pt(part('paintbrush'),129,-1),pt(trace,tip.x,tip.y))<.2,'画笔离开彩虹');
      }
      for(const [key,i,t] of [['paint',0,.46],['stars',1,.632],['basket',1,.396]]){
        load(key,i)(t);
        check(!layer('expression').querySelector('[data-part^="eye"]'),'背向时五官外露 '+key);
      }
      const loo=load('loo',0);
      loo(.604);
      const drapes=view.querySelectorAll('[data-part="scene-curtain"]');
      check(part('commode')&&pt(drapes[0],303).x>=pt(drapes[1],303).x,'帘子未拉合');
      // 放扇落点随腹部转动。腕部的单位向量沿同侧旋转，不能在交接处翻面。
      for(const i of [0,1]){
        const rest=load('rest',i);
        let dir;
        for(let k=0;k<=120;k++){
          rest(k/120);
          const origin=pt(layer('pawL','joint')),palm=pt(paw('L'));
          const u=(palm.x-origin.x)/dist(palm,origin),v=(palm.y-origin.y)/dist(palm,origin);
          if(dir)check(dir[0]*u+dir[1]*v>.97,'放扇时腕爪突然翻面 '+[i,k]);
          dir=[u,v];
          check(dist(palm,pt(part('fan')))<10,'腕爪脱离扇柄');
          if(i===1&&k>=42&&k<=84){
            const face=pt(part('fan'),0,-94);
            check(face.x>303&&face.x<366&&face.y>330&&face.y<391,'团扇没有落到肚皮上');
          }
        }
        const cook=load('cook',i);
        for(let k=0;k<=66;k++){
          cook(k/66);
          const grip=pt(part('pan'),32,7),wrist=pt(part('spatula'));
          check(dist(grip,pt(paw('L')))<10&&dist(wrist,pt(paw('R')))<10,'做饭时握点滑脱');
          check(pt(layer('pawR','joint')).x>wrist.x&&pt(layer('pawL','joint')).x<grip.x,
            '做饭时腕肘反向 '+[i,k]);
          check(ahead(part('pan'),part('spatula'))&&ahead(part('spatula'),part('pan-front'))&&
            ahead(part('pan-front'),paw('R')),'锅沿没有遮住铲尖');
          if(i||!k||k===66)check(dist(pt(part('pan'),154,61),pt(part('hob'),0,-7))<.1,'锅没有落回灶台');
        }
        const rear=load('stars',i);
        for(let k=0;k<=10;k++){
          rear(k/10);
          const body=layer('torso'),upper=layer('armR','joint');
          const socket=upper.querySelector('[data-base]').getBBox().y+7;
          const base=pt(upper,0,socket);
          check(ahead(upper,body)&&base.x<pt(body,366,358).x,'观星右臂根部脱离背毛');
        }
        const swim=load('swim',i);
        for(let k=0;k<=24;k++){
          swim(k/24);
          const torso=layer('torso'),tail=pt(layer('behind'),231,473);
          const leg=layer('bentLeg').querySelector('[data-part="scene-reclineLeg"]');
          const hip=pt(leg,-45,0);
          check(dist(hip,pt(torso,258,489))<1&&dist(tail,pt(torso,231,473))<21&&tail.y<hip.y,
            '游泳时髋或尾根错位');
          const face=layer('expression'),surface=pt(part('wake')).y,mouth=layer('lips');
          if(!i||k===0||k===24){
            const top=key=>Math.min(...X.model(1)[key].pts.map(([x,y])=>pt(layer(key,'track'),x,y).y));
            check(top('head')>surface+8&&top('tuft')>surface+8,'划水时额头或呆毛浮出水面');
            check(top('earL')<surface-30&&top('earR')<surface-30,'划水时双耳未露出');
            check(mouth.style.display==='none','划水时不应张口');
          }
          if(i&&k>=10&&k<=13){
            check(mouth.style.display!=='none'&&mouth.firstElementChild.getBBox().height>16&&
              layer('mouth','track').style.display==='none','换气时没有张嘴或叠了两张嘴');
          }
          if(mouth.style.display!=='none')check(pt(mouth,0,16).y<surface-6&&face.contains(mouth),
            '口鼻仍在水下时张口');
        }
      }
      const tissue=load('loo',1);
      for(const t of [0,.12,.324,.438,.47,.541,.569,.695,.88,1]){
        tissue(t);
        const [l,r]=view.querySelectorAll('[data-part="scene-curtain"]');
        check(pt(r,303).x-pt(l,303).x>460&&+part('door').getAttribute('opacity')===0,'取纸时不应拉帘');
        if(t===.47)check(dist(pt(part('tissue'),0,99),pt(paw('L')))<10&&
          +layer('tornPaper').getAttribute('opacity')===0,'拉纸时纸带提前断开');
        if(t>.54&&t<.7){
          check(dist(pt(layer('tornPaper'),0,55),pt(paw('L')))<10,'断纸脱离手掌');
          check(dist(pt(part('tissue'),0,44),pt(layer('tornPaper')))>26&&
            +layer('tornPaper').getAttribute('opacity')===1,'余纸和断纸没有分开');
        }
      }
      const paper=load('photo',1);
      for(const t of [.24,.353,.485,.637,.72,.812]){
        paper(t);
        const cam=part('cam'),printed=part('print');
        check(ahead(printed,cam)&&ahead(layer('armL','joint'),cam)&&ahead(cam,paw('L'))&&
          dist(pt(cam),pt(layer('pawL','joint')))>84,'看相片时手臂压到镜头');
        if(t===.637)check(dist(pt(paw('R')),pt(printed,25,31))<10,'相片离开掌心');
      }
      load('bath',1)(.516);
      check(layer('torso').getAttribute('opacity')==='0'&&layer('behind').getAttribute('opacity')==='0'&&
        ahead(part('tub'),layer('expression'))&&ahead(layer('expression'),part('foam')),'泡澡时身体或尾巴外露');
      load('wash',0)(.328);
      check(part('stool')&&ahead(part('washboard'),part('laundry'))&&ahead(part('laundry'),part('basin-front')),
        '衣服、搓衣板与盆沿遮挡错误');
      load('swim',0)(.346);
      check(ahead(part('wake'),layer('actor'))&&ahead(layer('actor'),part('wake-front'))&&
        layer('actor').hasAttribute('clip-path'),'游泳前后水面有误');
      const run=load('run',0);
      run(.063);
      const right=view.querySelector('[data-stride="1"]');
      const tilted=right.querySelector('[data-part="body"]').transform.baseVal.getItem(0).matrix;
      const feet=[...right.querySelectorAll('[data-part^="foot"]')].map(el=>{
        const f=X.model(17)[el.dataset.part];
        const p=new DOMPoint(f.x,f.b).matrixTransform(new DOMMatrix(f.m).inverse());
        return pt(el,p.x,p.y);
      });
      check(tilted.b>.28&&feet.length===2&&Math.abs(feet[1].x-feet[0].x)>140&&
        feet.every(f=>f.y<550),'跑步没有前倾、大步和腾空');
      // 跑步每次进入或离开转身段，发带的绳结在耳后，星形徽记始终沿额头移动。
      for(const [lo,hi] of [[.175,.332],[.67,.829]]){
        let last;
        for(let k=0;k<=50;k++){
          run(X.mix(lo-.00001,hi+.00001,k/50));
          const zone=[...view.querySelectorAll('[data-stride],[data-zone="turn"]')].find(g=>g.style.display!=='none');
          const band=zone.querySelector('[data-part="scene-sweat"]');
          const tie=zone.querySelector('[data-part="scene-ribbon"]');
          const star=band.querySelector('[data-detail="star"]');
          // 侧身使用整件原画，星标在发带轴上偏 48。
          const now=star?pt(star):pt(band,48,0);
          check(ahead(tie,zone.querySelector('[data-part="head"]')),'飘带穿到耳前');
          if(last)check(dist(last,now)<8,'转身时额头星标跳边 '+[lo,k]);
          last=now;
        }
      }
      load('sleep',0)(.31);
      const ears=[...view.querySelectorAll('[data-track^="ear"]')];
      check(ears.length===2&&ears.every(e=>e.querySelector('[data-part] use[href="#xza-'+
        X.model('m7')[e.dataset.track].id+'"]')),'睡觉缺少垂耳');
      view.remove();
    }""")
    print("Scene posture, layered props, hand, foot and ball contacts: OK", flush=True)


def check_scene_transfers(page):
    count = page.evaluate("""() => {
      const view=X.stage('transfers',X.sceneView);
      const check=(ok,msg)=>{if(!ok)throw Error(msg)};
      const shown=node=>{
        for(;node&&node!==view;node=node.parentNode){
          if(node.style.display==='none'||node.getAttribute('opacity')==='0')return false;
        }
        return true;
      };
      // 只计真实的脚。腹毛前的 <use> 裁片与后面共用一只脚，不能另放一套半透明的站姿。
      function feet(){
        return ['footL','footR'].map(name=>[...view.querySelectorAll(
          '[data-zone="'+name+'"],[data-seated-foot="'+name+'"],[data-joint="feet"]>[data-part="'+name+'"]')]);
      }
      const inspect=(legs,label)=>{
        for(const group of legs)check(group.filter(shown).length===1,'同侧脚重复或缺失 '+label);
      };
      let count=0;
      for(const s of X.scenes){
        if(!X.sceneJobs[s.key])continue;
        const clip=X.sceneTask(s,null,true);
        view.replaceChildren(clip.el);
        const legs=feet(),last={};
        const paws=['L','R'].map(side=>view.querySelector('[data-joint="paw'+side+'"]'));
        for(let k=0;k<=100;k++){
          clip.render(k/100);
          if(['rest','loo','work','wash','cycle'].includes(s.key))inspect(legs,[s.key,k]);
          if(s.key==='bath'&&k>1&&k<46){
            check(view.querySelector('[data-zone="actor"]').hasAttribute('clip-path'),'泡沫没有遮住身体');
            for(const key of ['behind','neck','torso','otherArm','hands','footL','footR']){
              const part=view.querySelector('[data-zone="'+key+'"]');
              check(+(part.getAttribute('opacity')??1)===1,'出浴时身体图层透色 '+[key,k]);
            }
          }
          for(const [i,wrist] of paws.entries()){
            if(!shown(wrist)){last[i]=null;continue}
            const tip=wrist.querySelector('[data-part="bean"]');
            const [x,y]=X.point(X.through(wrist,view),0,0),[u,v]=X.point(X.through(tip,view),0,0);
            const length=Math.hypot(u-x,v-y),dx=(u-x)/length,dy=(v-y)/length;
            check(length>30&&length<80,'收爪时前臂缩短或过长 '+[s.key,k,i]);
            const prev=last[i];
            if(prev)check(prev[0]*dx+prev[1]*dy>.985,'松手时翻腕 '+[s.key,k,i]);
            last[i]=[dx,dy];
          }
        }
        count++;
      }
      // 坐在餐椅上、盘腿、双腿前伸、站立，双向切换都要保持一侧一个脚掌。
      const poses=['eat','study','game','drink'].map(key=>X.scenes.findIndex(s=>s.key===key));
      for(const a of poses)for(const b of poses){
        if(a===b)continue;
        const clip=X.scene(a,b);
        view.replaceChildren(clip.el);
        const legs=feet();
        for(const t of [0,.16,.211,.279,.387,.436,.511,.594,.677,.742,.815,.9,1,.279]){
          clip.render(t);
          inspect(legs,[a,b,t]);
        }
      }
      return count;
    }""")
    print(f"Continuous wrists in {count} scene exits and single feet in seated transitions: OK", flush=True)


def check_scene_art(page):
    def choose(group):
        page.locator("#sceneTabs button").nth(group).click()
        page.wait_for_function("""group=>{
          const buttons=[...document.querySelectorAll('#poseList button:not([hidden])')];
          return !$('actControls').disabled && X.scenes[activePose].group===group
            && buttons.length===X.scenes.filter(v=>v.group===group).length
            && buttons.every(b=>b.querySelector('img')?.naturalWidth && b.offsetHeight>0);
        }""", arg=group)

    page.emulate_media(reduced_motion="reduce")
    page.goto(PAGE.as_uri() + "?from=10&clip=sweepB#scenes")
    page.wait_for_function("activeMode===4 && player.move.clip==='sweepB' && !$('actControls').disabled")
    assert page.evaluate("!player.playing && $('actCompare').hidden")
    assert page.locator('#sceneGear').get_attribute('href') == '?propsOf=10#gear'
    assert page.locator("#modeList button").all_text_contents() == ["跟随鼠标", "消息通知", "情景演绎", "桌面蹴鞠"]
    assert page.locator("#sceneTabs button").count() == 5
    assert page.locator("#sceneTabs button span").all_text_contents() == ["8"] * 5
    assert page.locator("#actSummary").inner_text() == "40 个姿态　·　80 段动作"
    for group in range(4):
        choose(group)
        assert page.evaluate("""() => {
          const count=X.scenes.filter(s=>s.group===X.scenes[activePose].group).length;
          const steps=tourSteps(4);
          return !player.playing && steps.length===count*3 && steps[0].start===activePose
            && steps.at(-1).end===activePose && steps.every((v,i)=>!i||v.start===steps[i-1].end);
        }""")
        page.evaluate("player.seek(.37)")
        expected = page.evaluate("k=>X.scenes.flatMap((v,i)=>v.group===k?['scene-'+i]:[])", group)
        with page.expect_download() as saved:
            page.locator("#saveScenes").click()
        data = saved.value.path().read_text(encoding="utf-8")
        root = ElementTree.fromstring(data)
        ids = [el.get("id") for el in root.iter() if el.get("id")]
        assert [el.get("id") for el in root.findall("{*}g")] == expected
        assert len(ids) == len(set(ids)) and set(re.findall(r"url\(#([^)]+)\)", data)) <= set(ids)
        assert not any(key in data for key in ("<image", "<use ", "blob:", "data:image", "<script", "NaN", "Infinity"))
        assert any(el.get("data-part", "").startswith("scene-") and el.get("id") for el in root.iter())
        assert page.evaluate("!player.playing && player.position===.37")
    assert page.evaluate("""() => {
      const imgs=[...$('poseList').querySelectorAll('img')];
      const [,,width,height]=X.sceneView.split(' ').map(Number);
      for(const key of ['swim','cycle']){
        const n=X.scenes.findIndex(s=>s.key===key),img=$('poseList').children[n].querySelector('img');
        if(img.naturalWidth!==width||img.naturalHeight!==height)throw Error('泳池边缘或骑车耳尖被裁切 '+key);
      }
      return new Set(imgs.map(v=>v.src)).size===X.scenes.length;
    }""")
    for width in [1366, 1024, 781, 390, 320]:
        page.set_viewport_size(dict(width=width, height=800))
        assert page.evaluate("""() => document.documentElement.scrollWidth<=innerWidth+1
            && [...$('sceneTabs').children].every(b=>b.offsetWidth>0)
            && $('actStage').offsetWidth>180"""), width
    page.set_viewport_size(dict(width=1366, height=820))
    page.emulate_media(reduced_motion="no-preference")
    page.locator("#actRoute").click()
    assert page.locator("#actList button").count() == page.evaluate("X.scenes.length-1")
    page.select_option("#actTarget", "12")
    page.wait_for_function("player.move.end===12 && !$('actControls').disabled")
    assert page.evaluate("""() => {
      const url=new URL(location.href);
      return url.searchParams.get('from')===String(activePose)
        && url.searchParams.get('to')==='12' && !url.searchParams.has('clip');
    }""")
    page.locator("#actContinue").click()
    page.wait_for_function("activePose===12 && !$('actControls').disabled")
    assert page.evaluate("player.move.clip==='carryA' && !$('poseList').children[12].hidden")
    assert page.url.endswith("?from=12#scenes")
    page.locator('#actList [data-clip="carryB"]').click()
    page.wait_for_function("player.move.clip==='carryB' && !$('actControls').disabled")
    assert page.url.endswith("?from=12&clip=carryB#scenes")
    page.evaluate("""() => {
      const slider=$('actTime');slider.value=518;
      slider.dispatchEvent(new Event('input'));slider.dispatchEvent(new Event('change'));
    }""")
    assert page.url.endswith("?from=12&clip=carryB&at=518#scenes")
    page.reload()
    page.wait_for_function("activePose===12 && player.move?.clip==='carryB' && !$('actControls').disabled")
    assert page.evaluate("!player.playing && player.position===.518")
    page.evaluate("$('actTour').click();nextTour();nextTour();$('actTour').click()")
    assert page.url.endswith("?from=12&clip=carryB&at=518#scenes")
    page.locator("#poseList button").nth(12).click()
    page.wait_for_function("player.move.clip==='carryA' && !$('actControls').disabled")
    page.evaluate("player.pause();player.seek(.5)")
    assert page.evaluate("""() => {
      const n=key=>X.scenes.findIndex(s=>s.key===key);
      for(const [from,to] of [['bored','work'],['work','bored'],['walk','run'],['run','walk']]){
        const clip=X.scene(n(from),n(to));
        clip.render(.5);
        if(['walk','run'].includes(from)){
          if(clip.el.dataset.travel!=='pace'||clip.el.querySelector('[data-turn]'))return false;
        }else{
          const tables=clip.el.querySelectorAll('[data-part="scene-table"]');
          if(tables.length!==1||tables[0].closest('[data-set]'))return false;
        }
      }
      const actor=$('actStage').querySelector('[data-zone="actor"]');
      const at=()=>actor.transform.baseVal.consolidate().matrix.e;
      const mid=at();
      player.seek(1);const end=at();
      player.seek(0);return mid-at()>55&&Math.abs(end-at())<.01;
    }""")
    # 运动中的领巾、越过腹毛的抬脚、穿网的篮球和跨姿态遮罩都须能独立打开。
    for key, clip, t in [("walk", "walkA", .252), ("football", "footballA", .09),
                         ("basket", "basketB", .632), ("sleep", "transition", .792)]:
        page.evaluate("""([key,clip,t])=>{
          const n=X.scenes.findIndex(s=>s.key===key);
          const m=clip==='transition'?X.resolve(4,14,n):X.find(4,n,n,clip);
          activePose=m.start;
          renderActions(m);
        }""", [key, clip, t])
        page.wait_for_function("!$('actControls').disabled")
        page.evaluate("t=>player.seek(t)", t)
        check_frame_download(page)
    page.locator("#sceneTabs button").nth(4).click()
    page.wait_for_function("activeMode===3 && activePose===1 && !$('actControls').disabled")
    assert page.evaluate("""$('sceneHelp').hidden && !$('feelingHelp').hidden && !$('sceneTabs').hidden
        && $('modeList').querySelector('button.on').textContent==='情景演绎'
        && tourSteps(3).length===24 && tourSteps(3)[0].start===activePose
        && tourSteps(3).at(-1).end===activePose""")
    page.locator("#poseList button").nth(7).click()
    page.locator("#actList button").nth(1).click()
    page.wait_for_function("player.move.clip==='sob' && !$('actControls').disabled")
    assert page.url.endswith("?from=7&clip=sob#feelings")
    page.reload()
    page.wait_for_function("activeMode===3 && player.move.clip==='sob' && !$('actControls').disabled")
    choose(2)
    assert page.evaluate("activeMode===4 && $('feelingHelp').hidden && !$('sceneHelp').hidden")
    page.locator("#modeList button").nth(0).click()
    page.wait_for_function("activeMode===0 && !$('actControls').disabled")
    assert page.locator("#saveFrame").is_hidden()
    print("Scene links, reload, thumbnails, tours, displacement and layered exports: OK", flush=True)


def check_cuju(page):
    page.emulate_media(reduced_motion="reduce")
    page.goto(PAGE.as_uri() + "#actions")
    page.wait_for_selector('#actStage[data-playable="true"]')
    page.locator("#modeList button").nth(3).click()
    page.wait_for_selector("#cujuField [data-cuju=roll]", state="attached")
    assert page.url.endswith("#cuju")
    seek = """v=>{ const p=$('cujuScrub'); p.value=v; p.dispatchEvent(new Event('input'));
        return $('cujuField').dataset.phase }"""
    for mode, choice, phase, target in [
        ("Assist", 213, "收耳抱爪", "roll"),
        ("Assist", 244, "碰壁反弹", "roll"),
        ("Assist", 370, "蜷身滚动", "roll"),
        ("Assist", 610, "进球入洞", "roll"),
        ("Wind", 370, "蜷身滚动", "roll"),
        ("Wind", 610, "进球入洞", "roll"),
        ("Goal", 370, "蜷身滚动", "roll"),
        ("Goal", 610, "进球入洞", "roll"),
        ("Corner", 610, "进球入洞", "roll"),
        ("Goal", 900, "主岛探头", "rise"),
        ("Miss", 480, "碰壁反弹", "roll"),
        ("Miss", 610, "减速滚动", "roll"),
        ("Miss", 970, "恢复跟随", "roll"),
    ]:
        page.locator("#cuju" + mode).click()
        assert page.evaluate(seek, choice) == phase
        with page.expect_download() as saved:
            page.locator("#cujuSave").click()
        data = saved.value.path().read_text(encoding="utf-8")
        root = ElementTree.fromstring(data)
        ids = [el.get("id") for el in root.iter() if el.get("id")]
        assert len(ids) == len(set(ids)), "蹴鞠分层稿有重复 ID"
        assert set(re.findall(r"url\\(#([^)]+)\\)", data)) <= set(ids)
        assert not any(k in data for k in ("<image", "<use ", "blob:", "data:image", "<script", "NaN", "Infinity"))
        assert 'data-cuju="' + target + '"' in data and 'groupmode="layer"' in data
        assert ('data-layer="屏幕边缘洞口"' in data) == (choice < (815 if mode == "Miss" else 716))
        assert 'data-layer="主岛小窗"' in data and data.count('data-part="window-curtain"') == 1
        assert ('data-cuju="rise"' in data) == (target == "rise")
        assert ('data-open="0"' in data) == (target != "rise")
        contact = (mode == "Miss" and 463 <= choice < 800) or (mode == "Assist" and 238 <= choice < 565)
        assert ("vane" in ids) == (mode == "Wind" and choice < 570)
        if "vane" in ids:
            assert "cuju-wind-dial" in ids and "dial" not in ids
        assert ('data-layer="扇形角门"' in data) == (mode == "Corner")
        assert ('data-layer="本球碰撞序号"' in data) == contact
        assert ("cuju-print" in ids) == contact
        assert ("cuju-flare" in ids) == (contact and choice in (244, 480))
        if choice == 370:
            assert 'data-layer="高速残影"' in data and 'data-layer="逐簇淡出的草叶"' in data
            tufts = [float(el.get("opacity")) for el in root.iter() if (el.get("data-layer") or "").startswith("草簇 ")]
            assert 1 < len(tufts) < 5 and all(0 < t < .83 for t in tufts)
            assert all(a < b for a, b in zip(tufts, tufts[1:])), "旧草簇应比新草簇更淡"
        if choice >= 900:
            assert 'data-layer="逐簇淡出的草叶"' not in data
        scored = mode != "Miss" and 565 <= choice < 1000
        hits = 1 if mode == "Assist" else 0
        assert ("cuju-hits" in ids and f"碰撞 {hits} 次" in data) == scored
        assert ('data-layer="进球反馈"' in data) == scored
        assert ("cuju-result" in ids) == scored
        assert ("绝佳" in data and "100 分" in data) == scored
        assert ("cuju-burst" in ids) == (scored and choice == 610)
    assert page.evaluate(seek, 1000) == "恢复跟随"
    page.locator("#cujuModes a").first.click()
    page.wait_for_selector('#actStage[data-playable="true"]')
    assert page.locator("#cujuField svg").count() == 0
    print("Desktop cuju, all five trajectories and editable layered frame exports: OK", flush=True)


def check_follow_views(page):
    page.goto(PAGE.as_uri() + "?from=17&face=7&clip=expression&at=430#actions")
    page.wait_for_function("player.move?.face===7 && !$('actControls').disabled")
    assert page.locator("#actList button").count() == 8
    assert page.locator("#actStage [data-part=eyeR]").count() == 0
    assert page.locator("#actStage [data-part=tearR]").count() == 0
    page.locator("#localStage button").nth(1).click()
    page.evaluate("$('dial').children[26].onclick()")
    assert page.evaluate("player.move.tucked && player.move.face===7 && player.position===.43")
    assert page.locator("#actStage [data-part=eyeL]").count() == 0
    assert page.locator("#actStage [data-part=window-sill]").count() == 1
    page.reload()
    page.wait_for_function("player.move?.start===26 && !$('actControls').disabled")
    assert page.evaluate("player.move.tucked && player.move.face===7 && player.position===.43")
    with page.expect_download() as saved:
        page.locator('#saveFrame').click()
    doc = ElementTree.parse(saved.value.path()).getroot()
    assert doc.get('data-clip') == 'expression' and doc.get('data-progress') == '0.43'
    assert doc.findall('.//{*}path') and not doc.findall('.//{*}image')
    page.locator("#actIdle").click()
    assert page.locator("#actList button").count() == 12
    page.locator("#actList [data-clip=tail]").click()
    assert not page.evaluate("player.move.tucked")
    assert page.locator("#localStage button").nth(1).is_disabled()
    page.locator("#actList [data-clip=whiskers]").click()
    page.evaluate("player.pause();player.seek(.24);pinScene()")
    assert page.locator('#actStage [data-feature=whiskers] path').count() == 3
    page.reload()
    page.wait_for_function("player.move?.clip==='whiskers' && !$('actControls').disabled")
    assert page.evaluate("player.move.tucked && player.position===.24 && activePose===26")
    for width in [1366, 1024, 781, 390, 320]:
        page.set_viewport_size(dict(width=width, height=820))
        assert page.evaluate("document.documentElement.scrollWidth===document.documentElement.clientWidth"), width
    page.set_viewport_size(dict(width=1366, height=820))
    page.evaluate("""async()=>{
      for(let i=0;i<33;i++){
        const rig=X.baseModel(i);
        const full=X.expressionMoves(i);
        const micro=X.modes[0].moves[i].filter(localMove);
        if(full.length!==8||micro.length!==12)throw Error('动作数量错误 '+i);
        for(const m of full){
          const f=X.projectFace(rig,m.face);
          if(!['eyeL','eyeR','spotL','spotR'].every(k=>!!f[k]===!!rig[k]))throw Error('远眼层级 '+i);
          if(!['head','body','tail','earL','earR','footL','footR'].every(k=>f[k]===rig[k]))throw Error('表情改变了姿态 '+i);
          if(m.face && i && f.mouth.b>f.head.b-3)throw Error('下巴溢出 '+[i,m.face]);
        }
        for(const m of [...micro,...full]){
          const clip=X.assembleMove({...m,local:true,tucked:false},-1);
          clip.render(.39);
          if(clip.el.querySelector('[transform*="NaN"],[d*="Infinity"]'))throw Error('无效局部变换 '+[i,m.clip]);
        }
      }
    }""")
    print("33 follow poses × 8 faces and 12 local motions, perch, links and SVG export: OK", flush=True)


def check_face_layers(page):
    # 确认只替换脸，进度、前肢、道具与转身朝向不受影响。
    page.evaluate("""async()=>{
      const select=$('actFace');
      if(X.modes[2].name!=='表情和微动作'||X.modes[3].name!=='心情')throw Error('表情与心情应分开');
      const samples=[[0,1,.273],[1,1,.43],[4,9,.46],[4,13,.54],[4,19,.61],[4,21,.53],
        [4,10,.269,'sweepA'],[4,12,.465,'carryA'],[4,30,.475,'swimB'],[4,31,.459,'cycleB']];
      for(const [m,n,t,clip] of samples){
        const move=X.find(m,n,n,clip);
        await player.show(move,false,t);
        if($('facePicker').hidden||select.options.length!==X.tags.length+1)throw Error('缺少表情选项');
        const signature=()=>[...$('actStage').querySelectorAll(
          '[data-part="body"],[data-part="armL"],[data-joint="pawL"],[data-part^="scene-"]')]
          .map(el=>[el.dataset.part,el.getAttribute('transform')]).join();
        const normal=signature();
        for(const i of [0,1,2,3,4,5,6,7,-1]){
          select.value=String(i);
          select.dispatchEvent(new Event('change'));
          if(player.position!==t||player.move!==move||player.playing||signature()!==normal)
            throw Error('切换表情移动了身体或道具 '+[m,n,i]);
          if(m===4&&(n===19||n===21)&&$('actStage').querySelector('[data-part^="eye"]'))
            throw Error('背影显示了眼睛');
          if(clip==='swimB'){
            const lips=$('actStage').querySelector('[data-zone="lips"]');
            if(!lips||!lips.getClientRects().length||$('actStage').querySelector('[data-track="mouth"]').getClientRects().length)
              throw Error('切换表情破坏了换气口型 '+i);
          }
          if(i>=0&&!$('actStage').querySelector('[data-expression="'+i+'"]'))throw Error('表情未替换');
        }
      }
      for(const m of [2,3]){
        await player.show(X.find(m,0,0),false,0);
        if(!$('facePicker').hidden)throw Error('不应覆盖独立表情和心情');
      }
      player.stop();
    }""")
    print("Independent expression overlays, rear visibility and playback positions: OK", flush=True)


def scene_sources():
    """直接核对原画文件，避免预览过滤掩盖分件放错母稿的问题。"""
    def parts(sheet, allowed, excluded):
        path = PAGE.parent / "review" / f"{sheet}.svg"
        root = ElementTree.parse(path).getroot()
        assert root.find(f".//*[@{excluded}]") is None, sheet
        groups = root.findall(f"{{*}}g[@{allowed}]")
        keys = [node.get(allowed) for node in groups]
        assert len(keys) == len(set(keys)) and all(keys), sheet
        labels = {t.find('{*}tspan').text: t for t in root.findall('.//{*}text')
                  if t.find('{*}tspan') is not None}
        assert len(labels) == len(groups), sheet
        for key, node in zip(keys, groups):
            assert node.get("id") == "scene-" + key and node.get("data-title"), key
            number = node.get("{http://www.inkscape.org/namespaces/inkscape}label").split()[0]
            title = labels.pop(number)
            assert title.find("{*}tspan").tail.strip() == node.get("data-title"), key
            # 核对最外层的拼版中心，图层可以带独立的旋转和握点偏移。
            x, y = map(float, re.match(r"translate\(([^)]+)\)", node.get("transform"))[1].split())
            assert x == float(title.get("x")) and 0 < float(title.get("y")) - y < 150, key
        return keys

    props = parts("scene-props", "data-prop", "data-limb")
    limbs = check_masters()
    assert set(limbs) == {"haunch", "tuck", "bentLeg", "reclineLeg"}
    assert len(props) == 88 and set(limbs).isdisjoint(props)
    return props, limbs


def check_library(page):
    def exported(button):
        with page.expect_download() as saved:
            page.locator(button).click()
        data = saved.value.path().read_text(encoding="utf-8")
        root = ElementTree.fromstring(data)
        ids = [el.get("id") for el in root.iter() if el.get("id")]
        assert len(set(ids)) == len(ids) and set(re.findall(r"url\(#([^)]+)\)", data)) <= set(ids)
        assert not any(s in data for s in ("blob:", "<image", "<use ", "<script", "data:image", "NaN", "Infinity"))
        assert 'inkscape:groupmode="layer"' in data
        return root

    page.locator('[data-tab="gear"]').click()
    page.wait_for_selector('#propCards button[data-prop="butterfly"]')
    assert page.locator('#sceneSources').get_attribute('href') == 'review/scene-props.svg'
    assert page.locator('#gear a[href*="review/body/"]').count() == 0
    # 每件道具都可回到源文件，包含初始隐藏或只在第二段出现的道具。
    count = page.evaluate("""([items,body])=>{
      const all=new Set(X.sceneParts().map(p=>p.key.slice(6)));
      const props=new Set(items),limbs=new Set(body);
      if(all.size!==items.length||items.some(k=>!all.has(k)))throw Error('道具索引与母稿不符');
      const buttons=[...document.querySelectorAll('#propCards button[data-prop]')];
      if(!all.size||buttons.length!==all.size)throw Error('道具库数量有误');
      for(const b of buttons){
        if(!all.delete(b.dataset.prop))throw Error('道具重复 '+b.dataset.prop);
        b.click();
        const art=$('propView').querySelector('svg');
        const box=art.getBBox();
        if(!box.width||!box.height||art.querySelector('use,image')||!$('propScenes').querySelector('a')||
           art.querySelector('[data-prop]').dataset.prop!==b.dataset.prop)throw Error('未显示 '+b.dataset.prop);
        if($('propSource').getAttribute('href')!=='review/scene-props.svg#scene-'+b.dataset.prop)
          throw Error('道具母稿链接错误 '+b.dataset.prop);
      }
      for(const [i,s] of X.scenes.entries()){
        const used=new Set();
        for(const c of s.clips){
          const clip=X.scene(i,i,c.id);
          for(const t of [0,.5]){
            clip.render(t);
            for(const e of clip.el.querySelectorAll('[data-part^="scene-"]')){
              const key=e.dataset.part.slice(6).replace(/-front$/,'');
              if(props.has(key))used.add(key);
              else if(!limbs.has(key))throw Error('未分类的情景部件 '+key);
            }
          }
        }
        const registered=X.library.usage[s.key].split(' ');
        if(registered.length!==used.size||!registered.every(k=>used.has(k)))
          throw Error(s.name+' 的动作与分件清单不一致');
      }
      const pose=$('gearPose');
      for(const i of X.scenes.keys()){
        pose.value=i;pose.dispatchEvent(new Event('change'));
        if($('propView').querySelector('[data-limb],[data-part="body"],[data-part^="foot"],[data-part="bean"],[data-part="head"]'))
          throw Error('组合里有身体 '+i);
      }
      pose.value=-1;pose.dispatchEvent(new Event('change'));
      return buttons.length;
    }""", scene_sources())
    page.locator('#findProp').fill('洗衣服')
    assert page.locator('#propCards button[data-prop="washboard"]').count() == 1
    page.locator('#findProp').fill('平底锅')
    page.locator('#propLayers input').first.uncheck()
    part = exported('#saveProp')
    assert part.find('.//{*}g[@data-front="lip"]') is not None
    assert part.find('.//{*}g[@data-prop="pan"]//{*}rect') is None
    page.locator('#findProp').fill('笔记本电脑')
    assert page.locator('#propCards button[data-prop]').count() == 2
    page.locator('#findProp').fill('')
    page.locator('#gearPose').select_option("31")
    assert page.locator('#propName').inner_text() == '骑自行车 · 道具组合'
    assert page.locator('#propView [data-part="scene-wheel"]').count() == 2
    assert page.locator('#propView [data-part="footL"]').count() == 0
    bike = exported('#saveProp')
    assert bike.find('.//{*}g[@data-part="scene-cycle"]') is not None
    assert bike.find('.//{*}g[@data-part="scene-haunch"]') is None
    assert {"crankNear", "crankFar", "pedalNear", "pedalFar"} <= {el.get('data-track') for el in bike.iter()}
    page.locator('#gearPose').select_option("-1")
    page.locator('#propCards button[data-prop="idea"]').click()
    page.locator('#propScenes button').click()
    assert page.locator('#propView [data-part="scene-idea"]').count() == 1
    assert 'clip=workB' in page.locator('#propSource').get_attribute('href')
    page.locator('#propScenes button').click()
    assert page.locator('#propName').inner_text() == "小灯泡"
    for key in ["scarf", "bell", "megaphone"]:
        page.locator(f'[data-item="{key}"]').click()
        assert page.locator("#gearAngle option").count() == 7
        page.locator("#gearAngle").select_option(index=4)
        assert page.locator("#gearDetail image").get_attribute("href") == f"accessories/{key}.svg"
    page.locator('[data-item="window"]').click()
    page.wait_for_selector('#perchPreview [data-part="window-sill"]')
    assert page.locator("#perchPose option").count() == 33
    page.select_option("#perchPose", "17")
    assert page.locator("#perchLayers").get_attribute("href") == "?layers=0&pose=17&clip=perch#rig"
    assert page.evaluate("""()=>{
      const el=$('perchPreview');
      return el.querySelectorAll('[data-part=ledgeGrip]').length===2 &&
        el.querySelectorAll('[data-part^="window-"]').length===4 &&
        el.querySelectorAll('[data-part="window-curtain"] [data-wing]').length===2 &&
        !el.querySelector('[data-part=tail],[data-part^=foot],[data-part=bean]');
    }""")
    page.wait_for_selector('#perchArt [data-part="window-curtain"][data-open="0"]')
    page.locator("#perchArt").click()
    page.wait_for_selector('#perchArt [data-part="window-curtain"][data-open="1"]')
    page.locator("#perchArt").click()
    page.wait_for_selector('#perchArt [data-part="window-curtain"][data-open="0"]')
    page.locator("#openProps").click()
    page.locator('#findProp').fill('')
    page.locator('[data-tab="rig"]').click()
    page.wait_for_selector('#stack svg [data-part="body"]')
    page.evaluate("""()=>{
      for(const b of $('pick').children){
        b.click();
        const n=Number(b.textContent);
        const parts=[...$('stack').querySelectorAll('[data-part]')].map(el=>el.dataset.part);
        // 颅顶轮廓单独放在耳后。核对原始路径和画序，不能简单忽略新增笔触。
        const model=X.model(n),expected=Object.keys(model);
        const ear=expected.findIndex(k=>k.startsWith('ear'));
        const rim=$('stack').querySelectorAll('[data-part="headRim"]');
        if(ear>=0&&model.head?.art.crown){
          expected.splice(ear,0,'headRim');
          if(rim.length!==1||rim[0].children.length!==1||
             rim[0].querySelector('path')?.getAttribute('d')!==model.head.art.crown)
            throw Error('头顶轮廓未按原稿分层 '+n);
        }
        const toggles=[...$('checks').children].map(el=>el.dataset.key);
        if(parts.join()!==expected.join()||$('stack').querySelector('image,use,img')||
           toggles.reverse().join()!==parts.join())
          throw Error('分层图不匹配 '+n+' 预期 '+expected.join()+' 实际 '+parts.join());
      }
      if($('pick').children.length!==33)throw Error('缺少区域');
      const modes=$('rigModes').children;
      for(let m=1;m<modes.length;m++){
        modes[m].click();
        for(const item of $('rigPose').options){
          $('rigPose').value=item.value;
          $('rigPose').dispatchEvent(new Event('change'));
          if(!$('stack').querySelector('path')||$('stack').querySelector('image,use,img')||
             !$('checks').childElementCount)throw Error('缺少独立矢量图层 '+[m,item.value]);
        }
      }
      modes[0].click();
      $('pick').firstChild.click();
    }""")
    page.locator('#checks [data-key="eyeL"] button').click()
    page.locator('#fitLayers').click()
    eye = exported('#saveLayers')
    assert [el.get('data-part') for el in eye.iter() if el.get('data-part')] == ['eyeL']
    assert float(eye.get('width')) < 200
    assert page.locator('#rigSheet').get_attribute('href') == 'review/body/eyes.svg'
    page.locator('#rigModes button').nth(4).click()
    for n, limb in [(3, "reclineLeg"), (5, "bentLeg"), (14, "tuck"), (31, "haunch")]:
        page.locator('#rigPose').select_option(str(n))
        page.locator('#torso').click()
        page.wait_for_selector(f'#stack [data-limb="{limb}"]')
        assert page.locator('#rigSheet').get_attribute('href') == f'?bodyMode=4&bodyPose={n}#motion'
        body = exported('#saveLayers')
        assert body.find(f'.//{{*}}g[@data-limb="{limb}"]') is not None
        assert body.find('.//*[@data-prop]') is None
        page.locator('#propsOnly').click()
        assert page.locator('#rigSheet').get_attribute('href') == 'review/scene-props.svg'
        assert not page.locator('#stack [data-limb]:visible').count()
    page.locator('#rigPose').select_option("9")
    page.locator('#propsOnly').click()
    frame = exported('#saveLayers')
    pieces = {el.get('data-part') for el in frame.iter()}
    assert {'scene-pan', 'scene-pan-front', 'scene-hob', 'scene-spatula'} <= pieces
    assert not pieces.intersection({'body', 'head', 'scarf', 'eyeL', 'mitt'})
    page.locator('#rigPose').select_option("31")
    page.locator('#propsOnly').click()
    cycle = exported('#saveLayers')
    wheels = [el for el in cycle.iter() if el.get('data-part') == 'scene-wheel']
    assert len(wheels) == 2
    assert not any(el.get('data-zone') == "ankle" or el.get('data-part') in
                   {'footL', 'footR', 'scene-haunch', 'body'} for el in cycle.iter())
    # 部位索引和道具母稿分别随身体和道具筛选恢复，刷新后仍是原动作的同一时刻。
    page.locator('#rigAt').fill('317')
    for button, only, source, hidden in (
        ('torso', 'body', '?bodyMode=4&bodyPose=31#motion', 'data-prop'),
        ('propsOnly', 'props', 'review/scene-props.svg', 'data-limb'),
    ):
        page.locator('#' + button).click()
        page.wait_for_function(f"location.search.includes('at=317&only={only}')")
        page.reload()
        page.wait_for_selector('#stack svg[data-progress="0.317"]')
        assert page.locator('#rigPose').input_value() == '31'
        assert page.locator('#' + button).get_attribute('aria-pressed') == 'true'
        assert page.locator('#rigSheet').get_attribute('href') == source
        assert not page.locator(f'#stack [{hidden}]:visible').count()
    # 从放大画面拆看同一时刻，保留动作、替换的表情与播放进度。
    page.evaluate("location.hash='scenes'")
    page.wait_for_selector('#actStage[data-playable="true"]')
    page.evaluate("""async()=>{
      $('actFace').value='2';
      await player.show(X.find(4,9,9,'cookB'),false,.428);
    }""")
    page.locator('#actZoom').click()
    page.locator('#inspectFrame').click()
    page.wait_for_selector('#stack svg[data-clip="cookB"] [data-expression="2"]')
    assert page.locator('#rigPose').input_value() == '9'
    assert page.locator('#rigAt').input_value() == '428'
    assert not page.locator('#actLarge').is_visible()
    page.locator('#checks [data-key="scene-pan"] button').click()
    page.locator('#rigAt').fill('536')
    page.wait_for_selector('#stack svg[data-progress="0.536"]')
    assert page.locator('#checks input:checked').count() == 1
    assert page.locator('#checks [data-key="scene-pan"] input').is_checked()
    page.locator('#show').click()
    page.locator('#rigClip').select_option("to-21")
    assert page.locator('#region').inner_text() == '做饭 → 观星'
    assert page.locator('#rigSource').get_attribute('href') == '?from=9&to=21&at=536&face=2#scenes'
    page.wait_for_function("location.search==='?layers=4&pose=9&to=21&at=536&face=2'")
    page.set_viewport_size({"width": 390, "height": 850})
    for tab in ["rig", "gear"]:
        page.locator(f'[data-tab="{tab}"]').click()
        page.wait_for_selector(f'#{tab}.on')
        assert page.evaluate("document.documentElement.scrollWidth<=innerWidth")
    page.set_viewport_size({"width": 1366, "height": 820})
    print(f"SVG inspector, {count} scene components and selected-layer exports: OK", flush=True)


def check_frames(page):
    # 相同屏幕坐标逐格比对，避免跨格栅格化产生的亚像素差异。
    import cv2

    size = COLS * ROWS
    page.set_viewport_size(dict(width=WIDTH * COLS, height=WIDTH * ROWS))
    moves = page.evaluate("""()=>{
      player.stop();
      document.querySelector('main').style.display='none';
      const panel=document.createElement('div');
      panel.id='tiles';
      document.body.prepend(panel);
      document.body.style='margin:0;background:#354749;overflow:hidden';
      panel.style='display:flex;flex-wrap:wrap;';
      return X.modes.flatMap(m=>m.moves.flat());
    }""")

    def sample(batch, ref, positions):
        page.evaluate("""([items,w,reference])=>{
          const root=$('tiles');
          root.replaceChildren();
          const tiles=items.map(item=>{
            const {mode,clip,start,end}=item;
            let anim;
            if(reference&&(clip==='climbOut'||clip==='climbIn')){
              // 两端用独立的趴窗原画和正面全身原画。空窗位置固定，检查越沿后有没有残留。
              const el=X.svg('g',{transform:'scale('+(600/124)+') translate(0 15)'});
              const wood=X.svg('g',{transform:'translate(8 12)'},el);
              const curtain=X.woodenHome(wood);
              const inside=X.perch(X.portrait(0),0,false),outside=new X.Actor(0);
              inside.render(0,new Array(12).fill(0));
              const g=X.svg('g',{},el);
              anim={el,render(t){
                const away=clip==='climbIn'?!t:!!t;
                curtain(away?0:.9,0);
                g.setAttribute('transform',away?'translate(55 26) scale(.12)':'translate(8 12)');
                g.replaceChildren(away?outside.el:inside.el);
              }};
            }else if(reference&&clip==='perch'){
              // 探窗的起止帧以小窗内该朝向的静态肖像为准。独立装配，避开回应动作的时间轴。
              const still=X.perch(X.portrait(start),start);
              still.render(0,new Array(12).fill(0));
              const el=X.svg('g',{transform:'scale('+(600/44)+')'});
              el.append(still.el);
              anim={el,render(){}};
            }else if(reference){
              const at=n=>mode===4?{el:X.scenePose(n)}:mode===3?{el:X.feelingPose(n)}:mode===1&&n===3?X.letter():mode===1&&n===2?X.timerAlarm():mode===1&&n?X.notify('raise'):new X.Actor(X.moodKey(mode,n));
              const a=at(start),b=start===end?a:at(end);
              anim={el:X.svg('g'),render(t){
                const pose=t?b:a;
                this.el.replaceChildren(pose.el);
                if(pose.render)pose.render(1);
              }};
            }else anim=X.buildMove(item);
            const stage=X.stage('test',mode===1?X.callView:mode===3?X.feelingView:mode===4?X.sceneView:undefined);
            stage.style='width:'+w+'px;height:'+w+'px';
            stage.append(anim.el);
            root.append(stage);
            return anim;
          });
          window.seekTiles=t=>{
            for(const anim of tiles)anim.render(t);
            const bad=root.querySelector('[d*="NaN"],[transform*="NaN"],[d*="Infinity"],[opacity*="NaN"]');
            if(bad)throw new Error('无效坐标 '+bad.outerHTML.slice(0,80));
          };
        }""", [batch, WIDTH, ref])
        for t in positions:
            page.evaluate("t=>seekTiles(t)", t)
            shot = page.screenshot()
            pix = cv2.imdecode(np.frombuffer(shot, np.uint8), cv2.IMREAD_COLOR)
            yield pix.reshape(ROWS, WIDTH, COLS, WIDTH, 3).transpose(0, 2, 1, 3, 4).reshape(size, WIDTH, WIDTH, 3)

    def diff(a, b, threshold):
        return int(np.count_nonzero(cv2.absdiff(a, b).max(axis=2) > threshold))

    problems = []
    worst = [0, 0]
    for lo in range(0, len(moves), size):
        batch = moves[lo:lo + size]
        a, z = sample(batch, True, [0, 1])
        f = list(sample(batch, False, [0, .237, .5, .748, 1, .237]))
        for i, m in enumerate(batch):
            motion = max(diff(f[0][i], frame[i], 4) for frame in f[1:5])
            start, end = a[i], z[i]
            # 持筒时气泡由喊话片段单独控制；只比较人物和握点。
            cut = 104 if m["clip"] == "hold" else WIDTH
            endpoint = max(diff(start[:, :cut], f[0][i, :, :cut], 28),
                           diff(end[:, :cut], f[4][i, :, :cut], 28))
            reverse = diff(f[1][i], f[5][i], 28)
            worst = [max(worst[0], endpoint), max(worst[1], reverse)]
            # 容许细墨线和羽化遮挡层的栅格化误差。大于 0.4% 的差异需复查。
            if motion < 5 or max(endpoint, reverse) > WIDTH * WIDTH * .004:
                problems.append([m["mode"], m["clip"], m["route"], motion, endpoint, reverse])
        if (lo + len(batch)) % 120 == 0:
            print(f"Sampled {lo + len(batch)}/{len(moves)}", flush=True)
    print("Maximum endpoint / reverse pixel deviations:", worst)
    assert not problems, problems[:15]
    print(f"Motion, endpoints and reverse seeking: {len(moves)} OK")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--frames", action="store_true", help="抽查所有条目的六个时间点，与原画逐格比对")
    args = parser.parse_args()
    errors = []
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch()
        page = browser.new_page(viewport={"width": 1366, "height": 820})
        page.set_default_timeout(90000)
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.on("console", lambda msg: errors.append(msg.text[:250]) if msg.type == "error" else None)
        page.goto(PAGE.as_uri() + "#actions")
        page.wait_for_selector('#actStage[data-playable="true"]')
        check_routes(page)
        check_joints(page)
        check_turn_layers(page)
        check_controls(page)
        check_scene_contacts(page)
        check_scene_transfers(page)
        check_scene_art(page)
        check_cuju(page)
        check_face_layers(page)
        check_follow_views(page)
        check_library(page)
        check_body_library(page)
        if args.frames:
            check_frames(page)
        browser.close()
    assert not errors, errors[:8]


if __name__ == "__main__":
    main()
