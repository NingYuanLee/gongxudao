"""从分层母稿打包桌宠的本地矢量资源与动作菜单。正常 Rust 构建不启动浏览器。"""
import argparse
import gzip
import hashlib
import json
import re
import struct
from xml.etree import ElementTree as ET

from playwright.sync_api import sync_playwright

from build_character_motion import Library, SOURCE, source_svg
from paths import ROOT

TARGET = ROOT / "assets/character"


def scripts():
    names = re.findall(r'<script src="(motion-[\w-]+\.js)">',
                       (SOURCE / "index.html").read_text(encoding="utf-8"))
    return names[names.index("motion-rig.js"):names.index("motion-catalog.js")+1]


def measure(data, brushes):
    # 只有无外轮廓的五官、穿戴和道具依赖浏览器的几何外框。原始图形无损保留。
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        page = browser.new_page()
        page.set_content('<svg xmlns="http://www.w3.org/2000/svg"><defs id="bank"/></svg>')
        for name in scripts():
            page.add_script_tag(content=(SOURCE / name).read_text(encoding="utf-8"))
        boxes = page.evaluate("""({art,defs})=>{
          const bank=document.getElementById('bank');
          bank.innerHTML=defs;
          const all=art.map(a=>{
            if(!a)return;
            const node=XzMotion.svg('g',{},bank);node.innerHTML=a;
            return node;
          });
          return all.map(el=>{
            if(!el)return;
            const {x,y,width:w,height:h}=el.getBBox();
            return [x,y,x+w,y+h].map(v=>Math.round(v*1000)/1000);
          });
        }""", dict(art=[a["svg"] for a in data["art"]]+[s.decode() for s in brushes], defs=data["defs"]))
        for a, (x, y, r, b) in zip(data["art"], boxes):
            if "ring" not in a:
                a["rect"] = [[x,y], [r,y], [r,b], [x,b]]
        catalog = page.evaluate("""()=>{
          const X=XzMotion;
          const time=m=>X.timetable(m).reduce((s,[ms])=>s+ms,0);
          const clips=[];
          for(const [mode,m] of X.modes.entries()){
            if(mode<2)continue;
            for(const [pose,group] of m.moves.entries())for(const a of group){
              if(a.start!==a.end)continue;
              const category=mode===4?X.sceneCategories[X.scenes[pose].group]:'';
              clips.push([mode,pose,m.poses[pose],category,a.clip,a.name,time(a)]);
            }
          }
          const routes=X.modes[0].poses.map((_,i)=>X.modes[0].poses.map((_,j)=>
            i===j?[i]:X.resolve(0,i,j).route));
          const transitions=X.modes.map((m,k)=>k<2?[]:m.poses.map((_,i)=>
            m.poses.map((_,j)=>i===j?0:time(X.resolve(k,i,j)))));
          return {clips,routes,transitions};
        }""")
        browser.close()
    return catalog, boxes


def outline(node):
    return [node.tag, node.attrib, [outline(child) for child in node]]


def compact(root, brushes):
    """保留动作会改动的路径和遮罩。长串静止的水彩散笔单独索引，按需加载。"""
    for group in list(root.iter("g")):
        if len(group) < 40 or any(k in n.attrib for n in group.iter()
                                 for k in ("data-detail", "data-base", "data-ink")):
            continue
        runs = [[]]
        for child in group:
            if any(p.get("fill", "").startswith("url(") for p in child.iter("path")):
                runs += [[child], []]
            else:
                runs[-1].append(child)
        group[:] = []
        for run in runs:
            if len(run) < 40:
                group.extend(run)
                continue
            strokes = ET.Element("g")
            strokes.extend(run)
            xml = ET.tostring(strokes, encoding="utf-8")
            index = brushes.setdefault(xml, len(brushes))
            ET.SubElement(group, "use", href=f"#wash{index}")


def dump(obj):
    return json.dumps(obj, ensure_ascii=False, separators=(",", ":")).encode()


def bake():
    # 固定道具只存一次。主岛首次绘制可单独解开它，无需等待动画线程或解析整套笔触。
    window = source_svg(SOURCE / "review/island-window.svg")
    if window.get("viewBox") != "0 0 440 440":
        raise ValueError("小窗母稿与 44 DIP 插槽不匹配")
    window.set("transform", "scale(.1)")
    data = Library().build(include_window=False)
    brushes = {}
    nodes = [ET.fromstring(a["svg"]) for a in data["art"]]
    for node in nodes:
        compact(node, brushes)
    catalog, boxes = measure(data, brushes)
    bank = ET.fromstring("<svg>"+data.pop("defs")+"</svg>")
    for i, rect in enumerate(boxes):
        name = f"xza-{i}" if i < len(nodes) else f"wash{i-len(nodes)}"
        resource = ET.SubElement(bank, "g", id=name, box=" ".join(map(str, rect)))
        if i < len(nodes):
            art = data["art"][i]
            del art["svg"]
            # 保留为独立的 JSON 文本，脚本只在克隆活动细节时展开原画节点。
            art["tree"] = dump(outline(nodes[i])).decode("utf-8")
            # 桌面轮廓按 x、y、笔宽、内缩连续存储，旋转和镜像仍用双精度。
            if "ring" in art:
                ring, offsets = art["ring"], art.pop("inset")
                if len(ring) != 3 * len(offsets):
                    raise ValueError(f"部件 {i} 的轮廓与内缩点数不一致")
                art["ring"] = [v for j, offset in enumerate(offsets)
                               for v in (*ring[j*3:j*3+3], offset)]
            resource.append(nodes[i])
    # 顺序即绘制顺序。运行时无需遍历大批与当前动作无关的原画和笔触。
    raw = [ET.tostring(window, encoding="utf-8"), dump(data), ET.tostring(bank, encoding="utf-8"), *brushes]
    packet = bytearray(b"XZV3")
    stamp = hashlib.sha256()
    for piece in raw:
        stamp.update(struct.pack("<I", len(piece)))
        stamp.update(piece)
        block = gzip.compress(piece, compresslevel=6, mtime=0)
        packet.extend(struct.pack("<I", len(block)))
        packet.extend(block)
    catalog["rig"] = stamp.hexdigest()
    return packet, dump(catalog)+b"\n"


def unpack(blob):
    pos = 4
    if blob[:pos] != b"XZV3":
        raise ValueError("无法识别的桌宠数据")
    while pos < len(blob):
        size, = struct.unpack_from("<I", blob, pos)
        pos += 4
        yield gzip.decompress(blob[pos:pos+size])
        pos += size


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    check = parser.parse_args().check
    packet, catalog = bake()
    vector, menu = TARGET / "motion.bin", TARGET / "actions.json"
    if check:
        if (not vector.exists() or not menu.exists() or menu.read_bytes() != catalog
                or list(unpack(vector.read_bytes())) != list(unpack(packet))):
            raise SystemExit("桌宠动作数据已过期，请运行 python tools/bake_character.py")
    else:
        TARGET.mkdir(parents=True, exist_ok=True)
        vector.write_bytes(packet)
        menu.write_bytes(catalog)
    print(f"{len(json.loads(catalog)['clips'])} clips, {len(packet):,} bytes of layered vector data.")


if __name__ == "__main__":
    main()
