"""按部位核对分层母稿、动作来源以及离线素材库。"""
import base64
import gzip
import json
import re
from xml.etree import ElementTree as ET

from character_body import FOLDER, INDEX, JOINTS, SHEETS, sheet_for
from paths import ROOT

PAGE = ROOT / "art/original/character/index.html"


def check_masters():
    data = json.loads(gzip.decompress(base64.b64decode(
        (INDEX.parent / "motion-data.js").read_bytes().split(b"'")[1])))
    catalog = json.loads(INDEX.read_text(encoding="utf-8").split("window.XzBody=")[1].rstrip(";\n"))
    assert list(catalog) == list(SHEETS)
    assert {p.stem for p in FOLDER.glob("*.svg")} == set(SHEETS)
    assert set(JOINTS) == set(data["bodyParts"])
    needed = {f"{name}.{key}": spec[0] for name, pose in data["poses"].items()
              for key, spec in pose.items() if key not in ("scarf", "bell")}
    needed.update(data["bodyParts"])
    covered, inserted, limbs, poses = set(), set(), [], set()
    for key, sheet in catalog.items():
        text = (FOLDER / f"{key}.svg").read_text(encoding="utf-8")
        root = ET.fromstring(text)
        assert root.get("data-body") == key
        assert not any(token in text for token in ('data-prop=', '<image', '<script', 'data:image', 'blob:',
                                                   '<foreignObject', 'NaN', 'Infinity')), key
        ids = [n.get("id") for n in root.iter() if n.get("id")]
        assert len(ids) == len(set(ids)) and set(re.findall(r"url\(#([^)]+)\)", text)) <= set(ids), key
        links = re.findall(r'(?:xlink:)?href="([^"]+)"', text)
        assert all(link.startswith('#art-') and link[1:] in ids for link in links), key
        originals = root.find("*[@id='originals']")
        variants = root.find("*[@id='examples']")
        assert len(originals) and len(variants) and originals.find(".//{*}use") is None
        assert len(originals) + len(variants) == len(sheet["items"])
        for tile, rec in zip([*originals, *variants], sheet["items"]):
            assert tile.attrib["data-name"] == rec["name"] and rec["poses"]
            assert rec["poses"] == [".".join(s.split(".")[:2]) for s in rec["frames"]]
            poses.update(rec["poses"])
            x, y, w, h = rec["box"]
            assert 0 <= x < x+w <= sheet["size"][0] and 0 <= y < y+h <= sheet["size"][1], rec
            if tile in variants:
                assert "bind" not in rec and rec["frame"] in rec["frames"]
                continue
            assert rec["bind"] == tile.attrib["data-binds"].split()
            for slot in rec["bind"]:
                assert slot not in covered and sheet_for(slot) == key, slot
                if slot.count(".") < 2:
                    assert rec["art"] == needed[slot], slot
                covered.add(slot)
            for sub in tile.findall(".//*[@data-insert]"):
                inserted.add(sub.get("data-insert"))
            if limb := tile[0].get("data-limb"):
                assert ("scene-"+limb) in rec["bind"] and tile[0].get("data-title")
                limbs.append(limb)
    assert covered == set(needed) | inserted
    assert not set(needed.values()).intersection(data["props"].values())
    assert poses == {f"{m}.{n}" for m, total in enumerate([33, 4, 8, 8, 32, 2]) for n in range(total)}
    call = ET.parse(FOLDER.parent / "call.svg").getroot()
    assert {tile.get("id") for tile in call.findall("{*}g")} == {"bubble", "signal"}
    return limbs


def check_body_library(main):
    # 独立窗口保留动画台的帧抽检状态。
    page = main.context.browser.new_page()
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.on("console", lambda msg: errors.append(msg.text[:160]) if msg.type == "error" else None)
    page.goto(PAGE.as_uri()+"#motion")
    page.wait_for_selector("#bodyCards [data-body]")
    totals = page.evaluate("""async()=>{
      const cols=Object.entries(XzBody), all=new Set(),routes=new Map();
      await X.originalsReady();
      if($('bodyCards').childElementCount!==cols.length)throw Error('部位入口缺失');
      for(const [k,v] of cols){
        if(!$('links').querySelector('a[href="review/body/'+k+'.svg"]'))throw Error('缺少整稿链接 '+k);
        for(const row of v.items){
          for(const source of row.frames){
            const [m,n,clip]=source.split('.');
            all.add(m+'.'+n);
            if(m==='5')continue;
            if(!routes.has(source))routes.set(source,new Set());
            if(row.art!=null)routes.get(source).add(row.art);
            if(!X.modes[m].moves[n].some(x=>x.clip===clip))throw Error('失效的动作 '+source);
          }
        }
      }
      // 重新装配全部可跳转的时刻。索引中的用件必须能在导出的实际图层中找到。
      for(const [key,ids] of routes){
        const [m,n,k,at]=key.split('.');
        const v=X.modes[m].moves[n].find(x=>x.clip===k);
        const f=X.vectorSheet.frame(v,Number(at)/1000);
        const shown=new Set([...f.querySelectorAll('[data-part]')].map(g=>g.sourceArt));
        if(!shown.size||f.querySelector('image,use,script'))throw Error('空白或非矢量 '+key);
        for(const id of ids)if(!shown.has(id))throw Error('图层中未出现 '+id+' / '+key);
      }
      return [cols.length,cols.flatMap(([k,s])=>s.items).length,all.size];
    }""")
    assert totals[0] == len(SHEETS) and totals[2] == 87, totals
    page.locator('#bodyModes button').nth(5).click()
    page.locator('#bodyPose').select_option('31')
    page.locator('[data-body="legs"]').click()
    page.wait_for_selector('#bodyCards [data-tile^="B"]')
    assert page.locator('#bodyFile').get_attribute('href') == 'review/body/legs.svg'
    page.reload()
    assert page.locator('#bodyPart').input_value() == 'legs'
    assert page.locator('#bodyPose').input_value() == '31'
    page.locator('#bodyCards button').filter(has_text='站起来加速').first.click()
    page.wait_for_selector('#bodyZoom[open]')
    assert 'clip=cycleB&at=504#rig' in page.locator('#bodyRig').get_attribute('href')
    page.keyboard.press('ArrowRight')
    page.keyboard.press('Escape')
    page.locator('#bodyBack').click()
    page.locator('#bodySearch').fill("骑自行车")
    assert page.locator('#bodyCards [data-body="legs"]').count()
    page.locator('#bodySearch').fill("无此部件")
    page.locator('#bodyClear').click()
    assert page.locator('#bodyCards [data-body]').count() == len(SHEETS)
    for width in (1366, 768, 390, 320):
        page.set_viewport_size({"width": width, "height": 860})
        assert page.evaluate("document.documentElement.scrollWidth===document.documentElement.clientWidth"), width
    page.locator('[data-body="eyes"]').click()
    page.locator('#bodyCards button').filter(has_text="闭眼").first.click()
    assert page.evaluate("$('bodyZoom').scrollWidth===$('bodyZoom').clientWidth")
    page.locator('#bodyRig').click()
    page.wait_for_selector('#stack [data-eyelid]')
    assert page.locator('#rigAt').is_visible() and page.locator('#rigAt').input_value() == '440'
    page.goto(PAGE.as_uri()+'?layers=0&pose=32&clip=ear&at=210#rig')
    page.wait_for_selector('#stack [data-part="head"]')
    page.locator('#checks [data-key="earL"] button').click()
    assert page.locator('#rigSheet').get_attribute("href") == "review/body/ears.svg"
    page.close()
    assert not errors, errors[:5]
    print(f"Body library: {totals[0]} sheets, {totals[1]} cells, 85 mode poses and 2 rear views OK", flush=True)
