"""项目路径解析：向上查找 Cargo.toml 定位仓库根目录。

烘焙脚本不再依赖自身所在的目录深度，放在仓库任意位置都能找到 assets/。
设置环境变量 GONGXUDAO_ASSETS 可以把读写目录改到别处，用于在不改动正式素材的
前提下验证烘焙管线。
"""
import os
from pathlib import Path


def repo_root() -> Path:
    for candidate in Path(__file__).resolve().parents:
        if (candidate / "Cargo.toml").is_file():
            return candidate
    raise RuntimeError("找不到仓库根目录（缺少 Cargo.toml）")


ROOT = repo_root()
ASSETS = Path(os.environ.get("GONGXUDAO_ASSETS") or ROOT / "assets")
