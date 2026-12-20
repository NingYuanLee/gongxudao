"""把分层原画的可动部件和笔锋宽度打包给本地审稿页，不改母稿和程序图集。"""
import argparse
import base64
import gzip
import hashlib
import json
import math
import re
from xml.etree import ElementTree as ET

import cv2
import numpy as np

from character_body import BodyLibrary, INDEX, JOINTS, index_code
from paths import ROOT

SOURCE = ROOT / "art/original/character"
OUTPUT = ROOT / "art/derived/character/motion-data.js"
MOODS = "calm joy anger sad laugh surprise fear cry".split()
# 每格还原到同一 600 单位画布，静止时按原画次序叠加。
SHEETS = [
    ("expressions", 480, list(range(8)), MOODS),
    ("review/follow", 480, [8, 9, 1, 2], "r"),
    ("ground", 600, range(3, 8), "g"),
    ("review/up", 480, range(10, 17), "u"),
    ("review/outer", 600, range(17, 26), "o"),
    ("review/outer-up", 600, range(26, 33), "h"),
]
IDENTITY = np.eye(3)
NUMBER = re.compile(r"-?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][-+]?\d+)?")
REF = re.compile(r"url\(#([-\w:.]+)\)")


def affine(expr):
    matrix = IDENTITY
    for op, args in re.findall(r"([a-zA-Z]+)\(([^)]+)\)", expr or ""):
        a = list(map(float, NUMBER.findall(args)))
        m = np.eye(3)
        if op == "translate":
            m[:2, 2] = (a + [0])[:2]
        elif op == "scale":
            m[0, 0], m[1, 1] = a[0], a[-1]
        elif op == "matrix":
            m[:2] = np.array(a).reshape(3, 2).T
        elif op == "rotate":
            c, s = math.cos(math.radians(a[0])), math.sin(math.radians(a[0]))
            m[:2, :2] = [[c, -s], [s, c]]
            if len(a) == 3:
                m[:2, 2] = a[1:] - m[:2, :2] @ a[1:]
        elif op == "skewX":
            m[0, 1] = math.tan(math.radians(a[0]))
        else:
            raise ValueError(op)
        matrix = matrix @ m
    return matrix


def flatten(d):
    """仅采样可动部件的贝塞尔外缘和墨线，水彩与五官始终使用原始矢量路径。"""
    path, seq = [], []
    x = y = 0.
    for cmd, raw in re.findall(r"([MmLlHhVvCcQqZzAa])([^MmLlHhVvCcQqZzAa]*)", d):
        op = cmd.upper()
        if op in ("M", "Z") and seq:
            if op == "Z":
                seq.append(seq[0])
                x, y = seq[0]
            path.append(np.array(seq))
            seq = []
        if op == "Z":
            continue
        n = {"M": 2, "L": 2, "H": 1, "V": 1, "C": 6, "Q": 4, "A": 7}[op]
        v = list(map(float, NUMBER.findall(raw)))
        for start in range(0, len(v), n):
            a = v[start:start + n]
            if op == "A":
                # 原稿的圆笔头由两个半圆封口。它们和变宽笔画共用同一条复合路径。
                rx, ry, _, _, sweep, xx, yy = a
                if cmd.islower():
                    xx, yy = x + xx, y + yy
                if not (math.isclose(rx, ry) and math.isclose(math.hypot(xx - x, yy - y), 2 * rx)):
                    raise ValueError("轮廓测量暂只支持半圆笔头")
                cx, cy = (xx + x) / 2, (yy + y) / 2
                angle = math.atan2(y - cy, x - cx)
                for k in range(1, 12):
                    t = angle + (1 if sweep else -1) * math.pi * k / 12
                    seq.append((cx + rx * math.cos(t), cy + ry * math.sin(t)))
                x, y = xx, yy
            elif op == "H":
                x = a[0] + (x if cmd.islower() else 0)
            elif op == "V":
                y = a[0] + (y if cmd.islower() else 0)
            else:
                if cmd.islower():
                    a = [b + (x, y)[i % 2] for i, b in enumerate(a)]
                end_x, end_y = a[-2:]
                if op in ("Q", "C"):
                    count = max(3, min(32, math.ceil(math.dist((x, y), a[-2:]) / 4)))
                    for k in range(1, count):
                        t = k / count
                        u = 1 - t
                        if op == "Q":
                            i, j, l, r = u*u, 2*u*t, 0, t*t
                        else:
                            i, j, l, r = u**3, 3*u*u*t, 3*t*t*u, t**3
                        seq.append((i*x + j*a[0] + l*a[2] + r*end_x,
                                    i*y + j*a[1] + l*a[3] + r*end_y))
                x, y = end_x, end_y
            seq.append((x, y))
    if seq:
        path.append(np.array(seq))
    return path


def outline(d, edge):
    """在原稿轮廓的法线上量笔宽。测量掩码只用于计算，输出是坐标和宽度。"""
    ring = max(flatten(d), key=len)
    if not np.allclose(ring[0], ring[-1]):
        ring = np.vstack((ring, ring[0]))
    distances = np.r_[0, np.linalg.norm(np.diff(ring, axis=0), axis=1).cumsum()]
    count = max(88, min(416, round(distances[-1] / 2.3)))
    arc = np.arange(count) * distances[-1] / count
    pos = np.column_stack([np.interp(arc, distances, c) for c in ring.T])
    scale = 5
    origin = np.floor(ring.min(0)) - 13
    mask = np.zeros(tuple(np.ceil((ring.max(0) - origin + 13) * scale).astype(int)[::-1]), np.uint8)
    for el in edge.iter("path"):
        if "transform" in el.attrib:
            continue
        # 扣窗前爪的墨色定义在轮廓组上。漏掉继承色会把整圈笔宽量成零。
        fill = el.get("fill", edge.get("fill", "black")).lower()
        stroke = el.get("stroke", "none").lower()
        lines = [np.rint((c - origin) * scale).astype(np.int32) for c in flatten(el.get("d", "")) if len(c) > 1]
        if fill in ("#0b3535", "#0a3434", "#103636", "#103331", "#102928", "#0b3333"):
            for line in lines:
                cv2.fillPoly(mask, [line], 255)
        if stroke != "none":
            pen = max(1, round(float(el.get("stroke-width", "1")) * scale))
            cv2.polylines(mask, lines, False, 255, pen)
    tan = np.roll(pos, -1, 0) - np.roll(pos, 1, 0)
    normals = tan[:, ::-1] * [-1., 1.] / np.maximum(.01, np.linalg.norm(tan, axis=1, keepdims=True))
    rays = (pos - origin)[:, None] * scale + normals[:, None] * np.arange(-34, 35)[None, :, None]
    x, y = np.rint(rays).astype(int).transpose(2, 0, 1)
    marks = mask[y, x] > 0
    # 笔画可能偏向毛色内侧，也可能偏向外侧。只沿法线量离轮廓最近的一段墨，
    # 跳过旁边的褶线、第二个毛尖，额外记录笔心相对底色边界的有符号偏移。
    axis = np.arange(marks.shape[1])
    nearest = np.where(marks, abs(axis - 34), 99).argmin(axis=1)[:, None]
    left = np.where(~marks & (axis < nearest), axis, -1).max(axis=1) + 1
    right = np.where(~marks & (axis > nearest), axis, len(axis)).min(axis=1) - 1
    active = marks[:, 24:45].any(axis=1)
    weights = np.where(active, np.clip((right - left) / scale, .2, 8.2), 0.)
    winding = np.sign(np.sum(pos[:, 0] * np.roll(pos[:, 1], -1) - pos[:, 1] * np.roll(pos[:, 0], -1)))
    inset = (left + right - 68) * winding / (2 * scale)
    inset = np.clip(inset, -.5 * weights, .5 * weights)

    def smooth(values):
        return (np.roll(values, -1) + 2 * values + np.roll(values, 1)) / 4

    return dict(ring=np.round(np.column_stack((pos, smooth(weights))), 2).ravel().tolist(),
                inset=np.round(smooth(inset), 1).tolist())


def xml(node):
    return ET.tostring(node, encoding="unicode", short_empty_elements=True)


def source_svg(path):
    tree = ET.parse(path).getroot()
    for el in tree.iter():
        el.tag = el.tag.split("}")[-1]
        el.tail = None
        if el.text and el.text.isspace():
            el.text = None
        for key in list(el.attrib):
            if key.startswith("{"):
                del el.attrib[key]
    return tree


def classify(key):
    """按画面部位配对。方向翻转在装配时按实际屏幕位置处理。"""
    for pattern, role in (
        (r"(?:front-|angled-|side-)?ear([LR])", "ear"),
        (r"(?:front-|angled-|side-)?tuft", "tuft"),
        (r"ear-flow|ear-edge", "root"),
        (r"(?:(?:front|side|angled|pose\d+)-head|raised\d+|side-skull|dome\d+)", "head"),
        (r"(?:.+-face-)?dot([LR])|spot([LR01])|brow(Left|Right)", "spot"),
        (r"(?:.+-face-)?eye([LR])|(?:gaze|reach)\d([LR])|watch-\d-(left|right)", "eye"),
        (r".+-face-nose", "nose"),
        (r"(?:.+-face-)?mouth|smile|lips", "mouth"),
        (r"tear([LR])", "tear"),
        (r"cheek-marks|flush|flash", "accent"),
        (r"(?:front|angled|side|rest)-tail|sweep\d|fan|bushy-tail", "tail"),
        (r"(?:front|angled|side)-foot([LR])|p\d-hind([LR])|knee([LR])", "foot"),
        (r"p\d-haunch", "footL"),
        (r"(?:front|angled|side)-body|p\d-trunk|rest-trunk", "body"),
        (r"(?:front|angled|side)-arm([LR])|p\d-fore([LR])|reach([LR])", "arm"),
        (r"front-bib|angled-belly|(?:rest|p\d)-chest", "chest"),
        (r"angled-bib", "bib"),
        (r"brass-bell-\w+", "bell"),
        (r"cloth-\w+", "scarf"),
        (r"nape", "nape"),
        (r"outer-shoulder", "shoulder"),
    ):
        match = re.fullmatch(pattern, key)
        if match:
            side = next((c for c in match.groups() if c), "")
            return role + ({"0": "L", "1": "R"}.get(side, side[:1].upper()))
    return None

def mark_parts(layer, role):
    """保留需要独立运动的内层，在外轮廓变形时继续使用原画的水彩笔触。"""
    base = edge = None
    for el in layer.iter("g"):
        key = el.get("id", "")
        part = ""
        if role.startswith("eye"):
            if key.endswith(("-iris", "-spark", "-pupil", "-globe")):
                part = "ball"
            elif key.endswith("-white"):
                part = "white"
            elif key.endswith("-lid"):
                part = "lid"
        elif role == "body" and key.endswith("-belly"):
            part = "belly"
        elif role == "scarf" and key.endswith(("-tie", "-bib", "-roll")):
            part = key.split("-")[-1]
        elif role == "horn" and key in ("side-ribbon", "side-charm"):
            part = key[5:]
        elif role == "head" and re.search(r"-blush[LR]$", key):
            part = "blush" + key[-1]
        elif role == "mouth" and key.endswith("-tongue"):
            part = "tongue"
        if part:
            el.set("data-detail", part)
        if key.endswith(("-base", "-fill")) and base is None:
            base = el.find("path")
        if key.endswith(("-ink", "-line")) and (edge is None or key.endswith("-side-body-ink")):
            edge = el
    if role in ("scarf", "bell", "horn", "nape", "veil", "accent", "mouth", "root"):
        return
    if base is None or edge is None:
        return
    d = base.get("d", "")
    if not d or "a" in d or len(d) < 38:
        return
    base.set("data-base", "")
    edge.set("data-ink", "")
    for el in layer:
        if el.get("clip-path") and edge not in el.iter():
            el.set("data-boundary", "")
    return d, edge


class Library:
    def __init__(self):
        self.art = []
        self.parts = {}
        self.defs = {}
        self.poses = {}
        self.hashes = {}

    def load(self, name, body=False):
        path = SOURCE / (name + ".svg")
        self.hashes[name] = hashlib.sha256(path.read_bytes()).hexdigest()
        tree = source_svg(path)
        if body and any(el.tag in ("image", "script", "foreignObject") or "data-prop" in el.attrib
                        for el in tree.iter()):
            raise ValueError(f"{name}.svg 只接受独立身体矢量稿")
        # 半背颊毛是“蒙版 → 渐变”两级引用。先对依赖重命名，再按内容去重，
        # 否则独立导出只带走蒙版，保留下来的填色仍在寻找母稿里的原 ID。
        raw = {el.attrib.pop("id"): el for el in tree.findall("defs/*")}
        refs = {}
        visiting = set()

        def resolve(key):
            if key in refs:
                return refs[key]
            if key in visiting or key not in raw:
                raise ValueError(f"{name}: 无法解析的定义 {key}")
            visiting.add(key)
            el = raw[key]
            remap(el)
            desc = xml(el)
            if desc not in self.defs:
                uid = "mx" + str(len(self.defs))
                el.set("id", uid)
                self.defs[desc] = (uid, xml(el))
            refs[key] = self.defs[desc][0]
            visiting.remove(key)
            return refs[key]

        def remap(node):
            for el in node.iter():
                for k, v in el.items():
                    if "url(#" in v:
                        el.set(k, REF.sub(lambda m: f"url(#{resolve(m[1])})", v))

        for child in tree:
            if child.tag != "defs" and (not body or child.get("id") == "originals"):
                remap(child)
        return tree

    def body_part(self, slot):
        """同一部位可以绑定多个姿态。仅编译局部原画，不把拼版矩阵乘到关节上。"""
        node = self.body[slot]
        base, edge = node.find(".//path[@data-base]"), node.find(".//g[@data-ink]")
        if (base is None) != (edge is None):
            raise ValueError(f"{slot} 的轮廓缺少底色或墨线")
        measured = (base.attrib["d"], edge) if base is not None else None
        if slot == "rear.head":
            # 半背颊毛盖在颅顶上。沿颊毛的外缘量转身轮廓，跳过帽形颅顶的内缝。
            locks = self.body["rear.cheek"][-1]
            perimeter = locks.find("path").get("d") + "L244 361" + measured[0].split("244 361", 1)[1]
            edges = ET.Element("g")
            edges.extend([edge, locks])
            measured = (perimeter, edges)
        return self.body.record(slot, self.register(node, slot, measured, body=True))

    def placed(self, slot, role, layer):
        if role in ("scarf", "bell"):
            return self.register(layer, role)
        return self.body_part(f"{slot}.{role}")

    def register(self, node, role, measured=None, body=False):
        if not body:
            measured = mark_parts(node, role)
        for item in node.iter():
            item.attrib.pop("id", None)
        raw = xml(node)
        if raw not in self.parts:
            self.parts[raw] = len(self.art)
            data = {"svg": raw}
            # 头顶的露边单独压在双耳之后。抖耳时只露出没有被耳朵盖住的部分。
            crown = node.find(".//path[@data-crown]")
            if crown is not None:
                data["crown"] = crown.attrib["data-crown"]
            if measured:
                data.update(outline(*measured))
            self.art.append(data)
        return self.parts[raw]

    def pose(self, g, index, offset):
        prefix = g.get("id") + "-"
        layers = {}
        # 侧面腹毛在躯干裁剪区内，轮廓在腹毛上面，作为同一片躯干保留。
        for trunk in g.findall(".//g"):
            body = trunk.find(f"g[@id='{prefix}side-body']")
            if body is not None:
                while trunk[list(trunk).index(body)+1].get("id") != prefix + "side-armL":
                    sub = trunk[list(trunk).index(body)+1]
                    trunk.remove(sub)
                    body.append(sub)
        def walk(el, parent):
            key = el.get("id", "").removeprefix(prefix)
            role = classify(key)
            matrix = parent @ affine(el.get("transform"))
            if key == "bushy-tail" and any(x.get("id", "").endswith(("-angled-tail", "-side-tail")) for x in el):
                role = None
            if role:
                if role.endswith(("L", "R")) and np.linalg.det(parent[:2, :2]) < 0:
                    role = role[:-1] + ("R" if role.endswith("L") else "L")
                if role in layers:
                    raise ValueError((index, key, role))
                el.attrib.pop("transform", None)
                uid = self.placed(index, role, el)
                layers[role] = [uid, *np.round(matrix[:2].T.ravel(), 7).tolist()]
                return
            for child in el:
                if child.tag == "g":
                    walk(child, matrix)
                elif child.tag in ("path", "ellipse"):
                    if key not in ("muzzle", "snout"):
                        raise ValueError(f"未分组的笔触 {index} / {key}: {xml(child)[:120]}")
                    layers["veil"] = [self.body_part(f"{index}.veil"), *np.round(matrix[:2].T.ravel(), 7).tolist()]
        walk(g, offset)
        for k in ("body", "armL", "tail", "head", "scarf", "bell", "tuft", "earL",
                  "earR", "nose", "mouth", "eyeL", "spotL", "footL", "footR"):
            if k not in layers and not (k in ("eyeL", "armL", "spotL") and k[:-1]+"R" in layers):
                raise ValueError(f"{index} 缺少 {k}")
        self.poses[str(index)] = layers

    def rear_views(self):
        """取五视图的两张背影。保留半背耳根的遮挡窗口与外翻颊毛，领巾沿用试配页的坐标。"""
        fox = self.load("neutral")
        scarves = self.load("accessories/scarf")
        for name, center, sx, sy in (("rear", 1517, 1526, 344), ("back", 1931, 1926, 346)):
            source = fox.find(f"g[@id='{name}']")
            base = affine(f"translate({296-center} -36)")
            layers = {}

            def add(role, el, parent):
                local = affine(el.attrib.pop("transform", None))
                matrix = (parent @ local)[:2].T.ravel()
                layers[role] = [self.placed(name, role, el), *np.round(matrix, 7).tolist()]

            for child in source.findall("g"):
                key = child.get("id", "").removeprefix(name + "-")
                if key:
                    add(key, child, base)
                    continue
                # 半背的两耳、颅顶、呆毛和颊边各自独立，头的透视矩阵只乘一次。
                view = base @ affine(child.get("transform"))
                cheek = ET.Element("g")
                for piece in child.findall("g"):
                    key = piece.get("id", "").removeprefix(name + "-")
                    if key.startswith("ear"):
                        add(key, piece, view)
                    elif key == "crown":
                        add("head", piece, view)
                    elif piece.find("g[@id='rear-tuft']") is not None:
                        add("tuft", piece, view)
                    else:
                        cheek.append(piece)
                add("cheek", cheek, view)
            scarf = scarves.find(f"g[@id='{name}']")
            scarf.attrib.pop("transform")
            add("scarf", scarf, base @ affine(f"translate({sx} {sy})"))
            order = ("footL", "footR", "body", "armR", "scarf", "earL", "earR",
                     "head", "tuft", "cheek", "tail")
            if set(layers) != set(order) - ({"cheek"} if name == "back" else set()):
                raise ValueError((name, layers.keys()))
            self.poses[name] = {k: layers[k] for k in order if k in layers}

    def scene_sheet(self, sheet, marker):
        """每份情景母稿只收一类分件。拼版变换留在母稿，动画采用组内坐标。"""
        tree = self.load(f"review/{sheet}")
        index = {}
        other = "data-limb" if marker == "data-prop" else "data-prop"
        if tree.find(f".//*[@{other}]") is not None:
            raise ValueError(f"{sheet}.svg 只接受 {marker}，不能混入 {other}")
        for node in tree.iter():
            if marker not in node.attrib and not node.get("id", "").startswith("scene-"):
                continue
            name = node.get(marker)
            if not name or not node.get("data-title"):
                raise ValueError(f"{sheet}.svg 的 {node.get('id')} 缺少 {marker} 或名称")
            key = f"scene-{name}"
            if node not in tree or node.tag != "g" or node.get("id") != key:
                raise ValueError(f"{sheet}.svg 的 {key} 必须是同名顶层组")
            if key in index:
                raise ValueError(f"{sheet}.svg 部件重名 {key}")
            node.attrib.pop("transform", None)
            node.set("data-sheet", sheet)
            index[key] = self.register(node, key)
        if not index:
            raise ValueError(f"{sheet}.svg 缺少 {marker} 分件")
        return index

    def build(self, *, include_window=True):
        self.body = BodyLibrary(self.load)
        for name, width, zones, keys in SHEETS:
            tree = self.load(name)
            for col, n in enumerate(zones):
                mood = name == "expressions"
                key = keys[col] if mood else f"{keys}{n:02}"
                x, y = (col % 4, col // 4) if mood else (col, 0)
                offset = affine(f"translate({(600-width)//2 - x*width} {-600*y})")
                self.pose(tree.find(f"g[@id='{key}']"), f"m{n}" if mood and n else n, offset)
        self.rear_views()
        horn = self.load("accessories/megaphone").find("g[@id='side']")
        horn.attrib.pop("transform")
        props = {"horn": self.register(horn, "horn")}
        body_parts = {"carry": self.body_part("carry")}
        call = self.load("review/call")
        for name in ("bubble", "signal"):
            part = call.find(f"g[@id='{name}']")
            part.attrib.pop("transform")
            for child in part.iter("g"):
                if child.get("id") in ("pendant", "knot"):
                    child.set("data-detail", child.get("id"))
            props[name] = self.register(part, name)
        alarm = self.load("review/pomodoro-alarm").find("g[@id='alarm']")
        props["tomatoAlarm"] = self.register(alarm, "tomatoAlarm")
        letter = self.load("review/island-letter").find("g[@id='letter']")
        props["islandLetter"] = self.register(letter, "islandLetter")
        for name in JOINTS:
            if name != "carry" and not name.startswith("scene-"):
                body_parts[name] = self.body_part(name)
        props.update(self.scene_sheet("scene-props", "data-prop"))
        for name in JOINTS:
            if name.startswith("scene-"):
                body_parts[name] = self.body_part(name)
        # 小窗是主岛道具。将背板和窗台分别装配在肩颈的前后，不混入情景分件。
        if include_window:
            window = self.load("review/island-window")
            for layer in ("window-frame", "window-sprig", "window-sill"):
                node = window.find(f"g[@id='{layer}']")
                if node is None:
                    raise ValueError(f"主岛小窗缺少 {layer} 图层")
                node.set("data-sheet", "island-window")
                props[layer] = self.register(node, layer)
            curtain = self.load("review/island-curtain").find("g[@id='window-curtain']")
            if curtain is None or [wing.get("data-wing") for wing in curtain] != ["left", "right"]:
                raise ValueError("主岛门帘缺少左右布幅")
            for path in curtain.iter("path"):
                if re.search(r"[^MLQCZ0-9., +\-]", path.get("d", "")):
                    raise ValueError("门帘活动路径须使用绝对坐标的 M/L/Q/C/Z")
            curtain.set("data-sheet", "island-curtain")
            props["window-curtain"] = self.register(curtain, "window-curtain")
        self.body.check()
        overlap = props.keys() & body_parts.keys()
        if overlap:
            raise ValueError(f"道具与身体部件重名 {sorted(overlap)}")
        refs = {k for item in self.art for k in REF.findall(item["svg"])}
        definitions = dict(self.defs.values())
        todo = list(refs)
        while todo:
            nested = set(REF.findall(definitions[todo.pop()])) - refs
            refs.update(nested)
            todo.extend(nested)
        used = "".join(s for k, s in self.defs.values() if k in refs)
        assert len(refs) == used.count(' id="')
        return dict(poses=self.poses, art=self.art, defs=used, props=props,
                    bodyParts=body_parts, sources=self.hashes)


def pack(check=False):
    library = Library()
    data = library.build()
    # 审稿台可在 file:// 下离线装配进球提示。桌面直接编译同一份 SVG，无须加载第二套动作。
    for part in ("score", "corner", "impact", "turf", "wind"):
        data["cuju" + part.title()] = (SOURCE / f"review/cuju-{part}.svg").read_text(encoding="utf-8")
    index = index_code(library.body.index)
    raw = json.dumps(data, separators=(",", ":"), ensure_ascii=False).encode()
    # file:// 不能 fetch 同目录 SVG 的 DOM，普通脚本可离线载入这一份去重的矢量部件。
    packed = base64.b64encode(gzip.compress(raw, compresslevel=7, mtime=0)).decode("ascii")
    code = ("// 由 tools/build_character_motion.py 从分层 SVG 生成，请编辑原画后重新打包。\n"
            f"window.motionLayers='{packed}';\n").encode()
    if check:
        if not INDEX.is_file() or INDEX.read_text(encoding="utf-8") != index:
            raise SystemExit("身体部件索引已过期，请运行 python tools/build_character_motion.py")
        current = OUTPUT.read_text(encoding="utf-8").split("'")[1]
        if gzip.decompress(base64.b64decode(current)) != raw:
            raise SystemExit("动画图层已过期，请运行 python tools/build_character_motion.py")
    else:
        OUTPUT.parent.mkdir(exist_ok=True, parents=True)
        OUTPUT.write_bytes(code)
        INDEX.write_bytes(index.encode())
    print(f'{len(data["poses"])} poses, {len(data["art"])} unique vector components, {len(code):,} bytes.')


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="只核对，不覆盖审稿页的分层数据")
    pack(parser.parse_args().check)
