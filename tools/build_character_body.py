"""保留身体母稿中的原始笔触，按动作装配刷新同页的姿态和图注，再同步离线动画台。"""
import argparse
import math
import re
from collections import defaultdict
from copy import deepcopy
from xml.etree import ElementTree as ET
from xml.sax.saxutils import escape

from playwright.sync_api import sync_playwright

from build_character_motion import Library, REF, pack, xml
from character_body import FOLDER, SHEETS
from character_body_samples import capture

SVG = "http://www.w3.org/2000/svg"
INK = "http://www.inkscape.org/namespaces/inkscape"
XLINK = "http://www.w3.org/1999/xlink"
MODES = ["跟随", "通知", "表情", "心情", "情景", "背影"]
IDENTITY = [1, 0, 0, 1, 0, 0]


def layer(node, title):
    node.set("inkscape:groupmode", "layer")
    node.set("inkscape:label", title)
    return node


def from_xml(raw):
    node = ET.fromstring(raw)
    for el in node.iter():
        el.tag = el.tag.removeprefix("{" + SVG + "}")
        el.tail = None
        if el.text and el.text.isspace():
            el.text = None
        for attr in list(el.attrib):
            if attr.startswith("{"):
                k = attr.replace("{" + INK + "}", "inkscape:").replace("{" + XLINK + "}", "xlink:")
                if k != attr:
                    el.set(k, el.attrib.pop(attr))
    return node


def art_index(data, slot):
    if "." not in slot:
        return data["bodyParts"][slot]
    pose, role = slot.split(".")[:2]
    return data["poses"][pose][role][0]


def order(key):
    return tuple(map(int, key.split(".")[:2]))


def read_masters(data, used):
    """只取原画层和其依赖，动作区不参与下一次装配。"""
    masters, bindings = {}, {}
    for slug in SHEETS:
        tree = from_xml((FOLDER / f"{slug}.svg").read_bytes())
        defs = tree.find("defs")
        for old in defs.findall("*[@data-example]"):
            defs.remove(old)
        rows = []
        for g in tree.find("g[@id='originals']"):
            slots = g.get("data-binds").split()
            origins = {}
            for slot in slots:
                idx = art_index(data, slot)
                origins.update(used.get(str(idx), {}))
                if slot.startswith(("rear.", "back.")):
                    key = "5.0" if slot.startswith("rear.") else "5.1"
                    origins[key] = key
            if not origins:
                raise ValueError(f"{slug} 原画没有实际姿态 {slots}")
            tile = dict(name=g.attrib["data-name"], bind=slots, view=g.attrib["data-view"],
                        art=g[0], clip=g.get("clip-path"), poses=origins)
            if slots[0].count(".") < 2:
                for slot in slots:
                    bindings[art_index(data, slot)] = (slug, tile)
            rows.append(tile)
        masters[slug] = (defs, rows, [])
    return masters, bindings


def orientation(m):
    """忽略平移和等比例缩放，保留镜像、指向、横纵比例和剪切。"""
    a, b, c, d = m[:4]
    w, h = math.hypot(a, b), math.hypot(c, d)
    return (1 if a*d-b*c >= 0 else -1, math.degrees(math.atan2(b, a)),
            math.log(max(.001, w)/max(.001, h)), (a*c+b*d)/max(.001, w*h))


def close(a, b, angle):
    return (a[0] == b[0] and abs((a[1]-b[1]+180) % 360 - 180) < angle
            and abs(a[2]-b[2]) < .135 and abs(a[3]-b[3]) < .155)


def select(samples, bindings):
    """按实际活动比较肘、腕两个方向和翻掌量，保留不同的朝向及姿态。"""
    placed = {i: [orientation(list(map(float, tile["view"].split())))]
              for i, (_, tile) in bindings.items()}
    gestures = defaultdict(list)
    for item in samples:
        sheet, mode, kind = item["sheet"], item["mode"], item["kind"]
        if sheet is None:
            i = item["id"]
            if i not in bindings:
                raise ValueError(f"未登记的身体原画 {i}")
            sheet, original = bindings[i]
            item["ref"] = original["art"].attrib["id"]
            angle = 11 if mode < 3 else 19
            if sheet in {"paws", "feet", "legs", "arms", "tail"}:
                angle -= 4
            direction = orientation(item["m"])
            if not item["force"] and any(close(old, direction, angle) for old in placed[i]):
                continue
            placed[i].append(direction)
        elif "a" in item:
            a, b = map(orientation, [item["a"], item["b"]])
            arm = sheet == "arms"
            pad = item["pad"] >= .45
            # 八种心情完整保留两只前肢。情景保留不同的伸展和弯折，重复握姿只画一次。
            group = gestures[sheet, mode, item["n"] if arm else -1]
            near = next((x for x in group if pad == x[2] and close(b, x[1], 17 if arm else 19)
                         and (not arm or close(a, x[0], 16))), None)
            if near and not (arm and mode == 3 and kind == "base"):
                near[3].setdefault(f'{mode}.{item["n"]}', item["source"])
                continue
            group.append((a, b, pad, item.setdefault("more", {})))
        item["sheet"] = sheet
        yield item


def isolate(raw, number):
    """保留变形后可编辑的曲线。每格的局部裁切单独编号，共用渐变只收录一次。"""
    node = from_xml(raw)
    ids = {g.attrib["id"]: f"frame-{number}-{j}" for j, g in enumerate(node.iter()) if "id" in g.attrib}
    for g in node.iter():
        if "id" in g.attrib:
            g.set("id", ids[g.attrib["id"]])
        if "data-label" in g.attrib and g.tag == "g":
            layer(g, g.attrib.pop("data-label"))
        for k, v in g.items():
            if "url(#" in v:
                g.set(k, REF.sub(lambda m: f"url(#{ids.get(m[1], m[1])})", v))
    return node


def examples(masters, data, snapshot, bindings):
    defs = {el.attrib["id"]: el for el in ET.fromstring("<defs>" + data["defs"] + "</defs>")}
    items = list(select(snapshot["samples"], bindings))
    for n, item in enumerate(items, 1):
        key = item["sheet"]
        if item.get("img"):
            art = isolate(item["img"], n)
            view = IDENTITY
        else:
            art = ET.Element("use", {"xlink:href": "#" + item["ref"]})
            view = item["m"]
        mode, pose = item["mode"], item["n"]
        tag = f"{mode}.{pose}"
        side = item["side"]
        name = item["label"] + (f" · {side}" if side else "")
        frame = item["source"]
        # 同一姿态内可能多次出现近似动作。主链接始终指向画板上取样的那一帧。
        link = {**item.get("more", {}), tag: frame}
        hint = MODES[mode]
        if item["title"] not in name:
            hint += " · " + item["title"]
        if item["kind"] == "key":
            hint += f'  {item["at"]/10:g}%'
        masters[key][2].append(dict(name=name, art=art, poses=link, frame=frame, hint=hint,
                                    view=" ".join(map(str, view))))
    for key, (source_defs, _, poses) in masters.items():
        # 参考姿态需要的定义独立于原画，避免把临时的 mx 编号写入原始笔触。
        deps = {k for tile in poses for k in REF.findall(xml(tile["art"])) if k in defs}
        todo = list(deps)
        while todo:
            nested = set(REF.findall(xml(defs[todo.pop()]))) - deps
            deps.update(nested)
            todo.extend(nested)
        for ref in defs:
            if ref in deps:
                el = deepcopy(defs[ref])
                el.set("data-example", "")
                source_defs.append(el)
        poses.sort(key=lambda t: order(t["frame"]))


def grouping(tiles):
    content = []
    for tile in tiles:
        g = ET.Element("g", {"transform": "matrix(" + tile["view"] + ")"})
        if tile.get("clip"):
            g.set("clip-path", tile["clip"])
        g.append(tile["art"])
        content.append("<g>" + xml(g) + "</g>")
    return "".join(content)


# getBBox 包含被遮住的笔触和蒙版外的水彩。仅测量可见外缘来排版，输出始终使用原始路径。
MEASURE = r"""
async raw=>{
  const host=document.createElement('div');
  document.body.append(host);
  host.innerHTML=raw;
  const s=host.firstElementChild, groups=[...s.querySelectorAll(':scope > g')], cell=256;
  const boxes=groups.map(g=>g.getBBox()),cols=Math.min(8,groups.length);
  const width=cell*cols,height=cell*Math.ceil(groups.length/cols);
  const maps=groups.map((g,i)=>{
    const b=boxes[i],scale=(cell-16)/(Math.max(b.width,b.height)+12);
    const u=i%cols*cell,v=Math.floor(i/cols)*cell;
    const x=u+cell/2-(b.x+b.width/2)*scale,y=v+cell/2-(b.y+b.height/2)*scale;
    g.setAttribute('transform','translate('+x+' '+y+') scale('+scale+')');
    return {scale,u,v,x,y};
  });
  s.removeAttribute('viewBox');
  s.setAttribute('width',width);s.setAttribute('height',height);
  const url=URL.createObjectURL(new Blob([new XMLSerializer().serializeToString(s)],{type:'image/svg+xml'}));
  const img=new Image();img.src=url;
  try{
    await img.decode();
    const ctx=new OffscreenCanvas(width,height).getContext('2d',{willReadFrequently:true});
    ctx.drawImage(img,0,0);
    const data=ctx.getImageData(0,0,width,height).data;
    return maps.map(({x,y,scale,u,v},i)=>{
      let l=cell,t=cell,r=-1,b=-1;
      for(let j=0;j<cell;j++)for(let k=0;k<cell;k++){
        if(data[((v+j)*width+u+k)*4+3]<3)continue;
        l=Math.min(l,k);t=Math.min(t,j);r=Math.max(r,k);b=Math.max(b,j);
      }
      if(l>r||t>b||l===0||r===cell-1||t===0||b===cell-1)throw Error('空白或越界的姿态 '+i+' '+groups[i].outerHTML.slice(0,180));
      return [(u+(l+r+1)/2-x)/scale,(v+(t+b+1)/2-y)/scale,(r-l+1)/scale,(b-t+1)/scale];
    });
  }finally{URL.revokeObjectURL(url);host.remove()}
}
"""


def line(x, y, label, size, color="#1b4843", weight=500, anchor="start"):
    return (f'<text x="{x}" y="{y}" font-size="{size}" fill="{color}" font-weight="{weight}" '
            f'text-anchor="{anchor}">{escape(str(label))}</text>')


def rect(x, y, w, h, fill, radius=0):
    return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{radius}" fill="{fill}"/>'


def stage(width, height, slug):
    return (f'<svg xmlns="{SVG}" xmlns:inkscape="{INK}" xmlns:xlink="{XLINK}" '
            f'width="{width}" height="{height}" viewBox="0 0 {width} {height}" data-body="{slug}" '
            'stroke-linecap="round" stroke-linejoin="round">')


def hint_for(tile):
    if "hint" in tile:
        return tile["hint"]
    keys = sorted({order(k)[0] for k in tile["poses"]})
    return "五条轨道共用" if set(range(5)) <= set(keys) else " · ".join(MODES[i] for i in keys)


def make_tile(row, seq, mark, box, measured, frame):
    x, y, width, height = box
    cx, cy, w, h = measured
    scale = min((width-20)/w, (height-14)/h)
    matrix = row["view"]
    title = row["name"]
    uid = f"{mark}{seq:02d}"
    transform = (f"translate({x+width/2:g} {y+height/2:g}) scale({scale:.7g}) "
                 f"translate({-cx:.6f} {-cy:.6f}) matrix({matrix})")
    attrs = {"id": uid, "data-name": title, "data-box": " ".join(map(str, box)),
             "data-poses": " ".join(sorted(row["poses"], key=order)),
             "data-frames": " ".join(row["poses"][key] for key in sorted(row["poses"], key=order)),
             "data-view": matrix, "transform": transform}
    if frame:
        attrs["data-frame"] = row["frame"]
    else:
        attrs["data-binds"] = " ".join(row["bind"])
    if row.get("clip"):
        attrs["clip-path"] = row["clip"]
    group = ET.Element("g", attrs)
    layer(group, f"{uid}  {title}  /  {hint_for(row)}")
    group.append(row["art"])
    return xml(group)


def compose(page, slug, defs, rows, poses):
    idx = list(SHEETS).index(slug)+1
    title, category, note = SHEETS[slug]
    columns = 6 if slug in {"eyes", "blush", "brows"} else 4 if slug in {"head", "torso", "tail"} else 5
    columns = min(columns, max(len(rows), len(poses), 2))
    cell = {2: 412, 3: 310, 4: 288, 5: 230, 6: 202}[columns]
    cell_h = {2: 238, 3: 226, 4: 242, 5: 222, 6: 187}[columns]
    crop_h = cell_h-80
    gap, left = 14, 46
    w = left*2 + columns*(cell+gap)-gap
    tiles = [*rows, *poses]
    bounds = page.evaluate(MEASURE, stage(1000, 1000, slug)+xml(defs)+grouping(tiles)+"</svg>")
    sea, russet, muted = "#24685c", "#a55437", "#526e69"
    background, text, layers = [], [], []
    text.extend([rect(left, 33, 34, 4, "#cf774c", 2),
                 line(left+46, 41, "序仔    /    身体部件    /    "+category, 16, sea, 600),
                 line(left, 99, title, 39, "#103e39", 700),
                 line(left, 134, note, 16, muted),
                 line(w-left, 43, f"{idx:02d}   /   {len(SHEETS)}", 18, sea, 600, "end"),
                 line(w-left, 99, f"{len(rows)} 格原画     {len(poses)} 格姿态", 19, sea, 600, "end")])
    y, current = 163, 0
    for key, label, mark, collection, extra in (
        ("originals", "部件原画", "A", rows, "同一画法只收一格，左右按画面方向标注"),
        ("examples", "动作姿态", "B", poses, "按实际动作取样，保留镜像、倾斜和关节弯曲"),
    ):
        layers.append(f'<g id="{key}" inkscape:groupmode="layer" inkscape:label="{mark}  {label}">')
        if not collection:
            layers.append("</g>")
            continue
        accent = sea if mark == "A" else russet
        text.extend([rect(left,y+4,27,27,accent,7),line(left+13.5,y+24,mark,16,"#ffffff",700,"middle"),
                     line(left+39,y+26,label,22,weight=650),line(left+153,y+25,extra,15,muted),
                     line(w-left,y+25,f"{len(collection)} 格",16,accent,600,"end")])
        y += 50
        for i, row in enumerate(collection):
            x = left+(i % columns)*(cell+gap)
            top = y+(i // columns)*(cell_h+gap)
            hint = hint_for(row)
            # 用有色纸衬出浅色毛晕与乳白色眉斑，纸张和文字均可整层关闭。
            root = slug == "ears" and "耳根毛" in row["name"]
            paper = "#b5cdc2" if root else "#cee3d9" if slug in ("brows", "nose", "chest") else (
                "#e7eee6" if slug == "blush" else "#fffefa")
            background.append(rect(x,top,cell,cell_h,paper,13))
            text.extend([line(x+14,top+22,f"{mark}{i+1:02}",13,accent,600),
                         line(x+cell/2,top+cell_h-31,row["name"],16,"#163e3a",600,"middle"),
                         line(x+cell/2,top+cell_h-10,hint,13,muted,500,"middle")])
            box = (x+8,top+25,cell-16,crop_h)
            layers.append(make_tile(row,i+1,mark,box,bounds[current],mark=="B"))
            current += 1
        y += math.ceil(len(collection)/columns)*(cell_h+gap)+22
        layers.append("</g>")
    h = y+33
    text.extend([rect(left,y-5,w-2*left,1,"#c9d7ce"),
                 line(left,y+19,"分层 SVG    /    原画与姿态按格放大，尺寸不代表实际比例",14,muted),
                 line(w-left,y+19,"序仔   ·   "+title,14,muted,600,"end")])
    return "\n".join([
        '<?xml version="1.0" encoding="UTF-8"?>', stage(w,h,slug),
        f'<title>序仔 · {title} · 部件原画与动作姿态</title>',
        f'<desc>{note} 原画用于动作装配，姿态用于对照。图注和底纸可单独隐藏。</desc>',
        xml(defs),
        '<g id="paper" inkscape:groupmode="layer" inkscape:label="底纸">',
        rect(0,0,w,h,"#f3f4ed"), *background, '</g>',
        '<g id="labels" inkscape:groupmode="layer" inkscape:label="图注与编号" '
        'font-family="Microsoft YaHei, PingFang SC, Noto Sans CJK SC, sans-serif">',
        *text, '</g>', *layers, '</svg>', ''
    ])


def refresh(check=False):
    library = Library()
    data = library.build()
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        page = browser.new_page()
        snapshot = capture(page, data)
        masters, bindings = read_masters(data, snapshot["used"])
        examples(masters, data, snapshot, bindings)
        results = {}
        for slug, (defs, rows, poses) in masters.items():
            results[slug] = compose(page, slug, defs, rows, poses)
        browser.close()
    # 所有画板都组装成功后再写入。只更新变动的文件，原始矢量路径始终取自各部位 SVG。
    stale = []
    for slug, raw in results.items():
        file = FOLDER / (slug+".svg")
        if file.read_text(encoding="utf-8") != raw:
            stale.append(slug)
            if not check:
                file.write_bytes(raw.encode())
    if check and stale:
        raise SystemExit("请运行 python tools/build_character_body.py 更新身体部件姿态 " + ", ".join(stale))
    print(f"{len(results)} body sheets, {sum(len(r) for _, r, _ in masters.values())} originals, "
          f"{sum(len(p) for _, _, p in masters.values())} pose examples.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="只核对原画、姿态和图注，不写入文件")
    args = parser.parse_args()
    refresh(args.check)
    pack(args.check)
