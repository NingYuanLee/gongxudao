"""序仔的身体母稿。部位按解剖位置归类，装配使用姿态名和部件名，不依赖拼版顺序。"""
import json
import re

from paths import ROOT

FOLDER = ROOT / "art/original/character/review/body"
INDEX = ROOT / "art/derived/character/body-index.js"
# 顺序沿用母稿页码。分区只用于浏览，不参与遮挡次序。
SHEETS = {
    "head": ("头型与颊毛", "头部", "正面、半侧、全侧、俯仰和背影，半背外翻颊毛可单独调整。"),
    "ears": ("耳朵与耳根", "头部", "区分左右耳、耳背和耳根毛，保留内耳及毛尖的层次。"),
    "tuft": ("呆毛", "头部", "从发根到毛尖，保留半背近耳的遮挡窗口。"),
    "brows": ("乳白色眉斑", "五官", "按画面方向核对远近大小、倾斜和表情中的眉位。"),
    "eyes": ("眼睛", "五官", "眼白、虹膜、瞳孔、高光和眼睑按原画分层。"),
    "blush": ("腮红", "五官", "左右面颊的底色、泛红和短笔触随头型定位。"),
    "nose": ("鼻头与口鼻毛", "五官", "鼻尖高光和口鼻周围的乳白色毛晕分开绘制。"),
    "mouth": ("嘴形与舌尖", "五官", "闭口、咧嘴、轻叹、笑与张口，舌尖保留在对应口型内。"),
    "marks": ("泪珠与表情线", "五官", "眼角泪滴、蹙眉和惊讶的提示笔触。"),
    "neck": ("后颈毛", "躯干", "仰头时从头后露出的颈毛，随头部朝向转动。"),
    "torso": ("躯干", "躯干", "站立、前倾、着地、低趴和背影的胸腰与髋部轮廓。"),
    "chest": ("胸腹毛", "躯干", "胸口、腹毛前缘和侧腹浅色毛，保留与躯干交界的裁切。"),
    "shoulders": ("肩部", "四肢", "肩峰与肩毛衔接躯干和前肢，随抬臂改变朝向。"),
    "arms": ("前肢", "四肢", "整臂、上臂与肩肘到爪尖的连贯动作。"),
    "paws": ("腕爪与掌垫", "四肢", "握爪、腕部、爪尖与掌垫，按动作核对伸爪和翻掌方向。"),
    "legs": ("后腿", "四肢", "露膝、屈腿、伸腿与运动中的髋膝变化。"),
    "feet": ("后脚", "四肢", "站立、前后叠脚、盘腿收脚和抬脚时的足形。"),
    "tail": ("尾巴", "躯干", "尾根、尾身和乳白尾尖，以及抱尾、垂尾和摆尾的弧度。"),
}
JOINTS = ("carry", "mantle", "sleeve", "mitt", "bean", "kick", "wrapTail", "lowTail", "ledgeGrip",
          "scene-haunch", "scene-tuck", "scene-bentLeg", "scene-reclineLeg")
ROLES = {
    "head": "head", "cheek": "head", "ear": "ears", "root": "ears", "tuft": "tuft",
    "spot": "brows", "eye": "eyes", "blush": "blush", "nose": "nose", "veil": "nose",
    "mouth": "mouth", "tear": "marks", "accent": "marks", "nape": "neck", "body": "torso",
    "chest": "chest", "bib": "chest", "belly": "chest", "shoulder": "shoulders",
    "mantle": "shoulders", "arm": "arms", "sleeve": "arms", "carry": "paws", "mitt": "paws",
    "bean": "paws", "ledgeGrip": "paws", "scene-haunch": "legs", "scene-bentLeg": "legs", "scene-reclineLeg": "legs",
    "foot": "feet", "kick": "feet", "scene-tuck": "feet", "tail": "tail", "lowTail": "tail",
    "wrapTail": "tail",
}


def sheet_for(slot):
    """一体画到膝盖的着地腿收在后腿页。喜、乐和悲的强调笔触是面颊泛红。"""
    pose, *_, role = (slot if "." in slot else "." + slot).split(".")
    role = re.sub("[LR]$", "", role)
    if role == "foot" and pose.isdigit() and int(pose) in (*range(3, 8), *range(18, 25)):
        return "legs"
    if role == "accent" and pose in ("m1", "m4", "m7"):
        return "blush"
    return ROLES[role]


def index_code(catalog):
    data = json.dumps(catalog, ensure_ascii=False, separators=(",", ":"))
    return ("// 由 tools/build_character_motion.py 从各部位母稿生成，仅含索引与拼版坐标。\n"
            f"window.XzBody={data};\n")


class BodyLibrary:
    """从独立文件取局部画法。原画与动作示例分层，示例和图注不进入播放器。"""

    def __init__(self, load):
        self.drawings = {}
        self.used = set()
        self.index = {}
        self.tiles = {}
        for key, (name, group, note) in SHEETS.items():
            sheet = load(f"review/body/{key}", body=True)
            if sheet.get("data-body") != key:
                raise ValueError(f"{key}.svg 缺少或误标了部位")
            originals = sheet.find("g[@id='originals']")
            examples = sheet.find("g[@id='examples']")
            if originals is None or not len(originals) or examples is None:
                raise ValueError(f"{key}.svg 缺少部件原画或姿态分层")
            items = []
            for tile in [*originals, *examples]:
                bindings = tile.get("data-binds", "").split()
                if tile in originals:
                    if not bindings or len(tile) != 1 or tile[0].tag != "g":
                        raise ValueError(f"{key}.svg 请为每格原画保留一组局部笔触和来源")
                    for slot in bindings:
                        if sheet_for(slot) != key or slot in self.drawings:
                            raise ValueError(f"{key}.svg 部位错误或重复收录 {slot}")
                        self.drawings[slot] = tile[0]
                elif bindings:
                    raise ValueError(f"{key}.svg 的动作示例不能替换部件原画")
                item = dict(name=tile.attrib["data-name"], box=list(map(int, tile.attrib["data-box"].split())),
                            poses=tile.get("data-poses", "").split())
                if tile.get("data-frames"):
                    item["frames"] = tile.get("data-frames").split()
                if bindings:
                    item["bind"] = bindings
                    for slot in bindings:
                        self.tiles[slot] = item
                if tile.get("data-frame"):
                    item["frame"] = tile.get("data-frame")
                items.append(item)
            self.index[key] = dict(name=name, group=group, note=note, items=items,
                                   size=[int(sheet.attrib[k]) for k in ("width", "height")])
        # 腮红和腹毛回到原层位。保留父组本来的遮挡、局部坐标和笔触顺序。
        for parent in list(self.drawings.values()):
            for group in parent.iter("g"):
                for i, child in enumerate(group):
                    if slot := child.get("data-insert"):
                        if slot.count(".") != 2 or child.tag != "g" or len(child):
                            raise ValueError(f"无效的内层装配位 {slot}")
                        group[i] = self[slot]

    def __getitem__(self, slot):
        if slot not in self.drawings:
            raise ValueError(f"缺少身体部件 {slot}，请核对 {sheet_for(slot)}.svg")
        self.used.add(slot)
        return self.drawings[slot]

    def record(self, slot, index):
        self.tiles[slot]["art"] = index
        return index

    def check(self):
        extra = self.drawings.keys() - self.used
        if extra:
            raise ValueError(f"未使用的身体原画 {sorted(extra)}")
