# 变更记录

记录用户可见的变化与重要的内部重构，格式参考 Keep a Changelog。

## 未发布

### 重构

- `src/` 从 30 个平铺文件改为按领域分目录：`config`、`commands`、`icons`、
  `services`、`notify`、`shell`、`pet`、`island`，依赖方向单向无环。
- 新增 `src/commands.rs` 集中跨模块共享的命令 ID 与窗口消息常量，消除宠物窗口、
  主岛、停靠与轮廓之间的循环引用。
- 停靠拆成两层：`src/config/dock.rs` 只保留 `Edge` 与 `Position` 纯数据，
  `src/island/dock.rs` 保留拖拽吸附交互。
- `src/island/mod.rs` 拆成窗口与消息循环、绘制辅助、集成测试三份。
- `src/pet/animation/` 与 `src/pet/posture/` 的测试拆成同目录的 `tests.rs`，
  源码单文件最大行数从 2319 降到 1264。
- `eyes.rs` 与 `pose_map.rs` 移入 `build/`：它们只被烘焙示例通过 `#[path]`
  引入，不属于应用模块树。
- Python 烘焙脚本从 `examples/` 移入 `tools/`，路径解析统一到 `tools/paths.py`。
- 文档目录改用英文名：`规范/` → `specs/`、`docs/产品说明/` → `docs/product/`、
  `docs/工程说明/` → `docs/engineering/`、`docs/经验教训/` → `docs/lessons/`，同步更新全部路径引用。
- 美术素材统一到根目录 `art/`：原画与配套提示词放 `art/original/`，衍生图片按用途放 `art/derived/`（头像、电脑图标、预览图）；`gongxudao-poses.png` 从 `assets/` 迁到 `art/original/` 并同步构建与烘焙示例路径，项目根目录不再堆放图片。
- 文档收口：`docs/product/`、`docs/engineering/`、`docs/lessons/` 各自只保留一个 `README.md`，全部主题按章节追加，不再按模块或单条经验拆文件；文档总数从 43 降到 14，`specs/` 继续保留独立规范文件。文档只保留当前最新结论，变更与历史冲突或反复调整时直接改写正文并删除过时内容；`docs/README.md` 写明单文件维护门槛：仅当单文件超过约 600 行且检索明显困难时才考虑拆分。
- 全部模块补齐 `//!` 职责说明。

### 变更

- 展示名调整：窗口与界面名称统一为「共序岛」，桌宠名称统一为「序仔」。
- 主岛改为 32 DIP 高的紧凑胶囊：日历压成两行，天气与未读入口改为单行小胶囊，时钟、图标、设备徽标与字号一并收紧，减少遮挡；宽度随各栏内容自动收窄。
- 序仔改为独立分层窗口，支持「钻入主岛」与「自由活动」两种状态：钻入时只露头部缩在胶囊左端、不增加主岛高度；自由活动时以 72 DIP 完整身形悬浮桌面，可拖到任意位置并保存，可拖出、拖回或通过右键菜单切换；钻入时收到新消息会临时探出完整身形喊话，结束后钻回。
- 消息列表展开的卡片高度按正文实际排版增长，展开区域不出现滚动条，正文过长时通过
  消息列表自身的滚动查看。USER32 的列表框行高按字节存储（上限 255 像素），更高的
  卡片由若干连续行组成，视觉上仍是一张卡片。
- 喊话气泡停留时间延长并改为固定真实时间：气泡停留由约 2.1 秒延长到固定 3.2 秒真实时间，
  不随动画倍速变化；喇叭举起与收起仍按统一动画倍速播放（各 0.5 动画秒）。
- 主岛日历下行的节气／节日提示不再整行使用辅助灰：连接文字保持辅助灰，
  节气／节日名称与剩余天数改用青绿色并保留字重强调。

### 新增

- 主岛天气区域只显示彩色天气图标、天气文字与温度，不显示城市名；
  单击天气区域在正下方弹出天气卡片：当前天气、城市名（BigDataCloud 反向地理编码，
  取不到时只显示经纬度）、两位小数经纬度与未来 7 天预报
  （星期、彩色图标、天气名、最高／最低温、降水概率、最大风速）。
- `scripts/check.ps1`：一键自检格式、编译、测试、Python 语法与文档引用。
- `scripts/check-docs.ps1`：校验 Markdown 相对链接与反引号里的仓库内路径。
- `.github/workflows/ci.yml`：推送到 main 与发起 PR 时在 windows-latest 上跑自检。
- `specs/文件管理.md`：目录职责、依赖方向与新增文件的落点。
- `tools/requirements.txt`：烘焙脚本的 Python 依赖与版本约束。
- `tools/paths.py` 支持 `GONGXUDAO_ASSETS` 环境变量，可把烘焙读写目录改到临时副本。

### 修复

- `config::settings::tests::saves_and_replaces_existing_settings` 改用项目内
  `target/` 下的临时目录。工作目录带低完整性标签时进程无法写系统临时目录，
  该测试会因此假失败。
- 清零 `cargo clippy --all-targets` 的全部告警：结构体字面量替代 `Default` 后逐字段
  赋值、`as_chunks` 替代 `chunks_exact`、合并相同分支、去掉测试里的重复导入等。
  GDI 绘制辅助函数的参数表镜像 Win32 调用，保留
  `#[allow(clippy::too_many_arguments)]` 并注明理由。CI 的 clippy 步骤改为
  `-D warnings`，告警即失败。
- 烘焙脚本兼容 NumPy 2.x：`ease()` 的标量返回值、坐标场边界与正弦项显式转成
  Python float，恢复 NumPy 1.x 的标量类型提升行为；`tools/bake_upper.py` 与
  `tools/bake_grounded_middle.py` 不再因 float64 坐标场报错。
- 托盘图标、主岛窗口图标与设置窗口图标恢复为资源 ID 1。此前为清 clippy 告警把
  `1usize as *const u16` 换成 `std::ptr::dangling::<u16>()`，它的值是 `u16` 的对齐
  （2），加载不到组图标，程序启动时因「无法加载共序岛托盘图标。」直接退出。
- 消息列表展开的长正文此前被截断：`LB_SETITEMHEIGHT` 传入超过 255 像素的行高会被
  USER32 拒绝，展开卡片因此只显示前几行正文。现在卡片按正文高度切成多行。

### 已知问题

- 烘焙管线依赖 OpenCV 4.x：OpenCV 5.x 下光流结果改变，能跑完的脚本产出的图集与
  已提交素材最大像素差达 255。依赖版本见 `tools/requirements.txt`，升级前先用
  `GONGXUDAO_ASSETS` 在临时副本上比对。
- `grounded-middle-transitions.png` 重跑后有 4 个字节（3 个图格）差 1，其余 12 张
  图集逐字节一致。其中两个图格是帧采样时刻偏了 1e-7~1e-6（弧长累加用的 float32 求和
  与原环境不同），一个图格的取整前数值恰好是 3.5、落在取整边界上。OpenCV
  4.10、4.13、4.14 下输入与渲染逐位一致，换版本消不掉。
