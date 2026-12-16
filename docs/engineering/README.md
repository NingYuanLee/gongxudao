# 工程说明

记录实现方式、模块边界、素材管线与构建发布，只保留最新状态；过时内容直接清理，踩坑与复盘记入 `../lessons/README.md`。新增模块、全局状态或调试开关时必须在此登记。文档维护规则见 [docs/README.md](../README.md)。

## 主题与源码

| 主题 | 主要源码 |
| --- | --- |
| 主岛与界面 | `src/island/mod.rs`、`src/island/paint.rs`、`src/island/information.rs`、`src/island/device_shelf.rs`、`src/island/scrollbar.rs`、`src/island/dock.rs`、`src/shell/mod.rs`、`src/shell/silhouette.rs`、`src/shell/material.rs`、`src/shell/tray.rs`、`src/commands.rs`、`src/pet/overlay.rs` |
| 角色与行为 | `src/pet/animation/mod.rs`、`src/pet/posture/mod.rs`、`src/pet/atlas.rs`、`src/pet/mod.rs`、`src/pet/behavior.rs`、`build/eyes.rs`、`build/pose_map.rs` |
| 通知 | `src/notify/notifications.rs`、`src/notify/sources.rs`、`src/notify/system_notifications.rs`、`src/island/notification_window.rs` |
| 信息与服务 | `src/services/calendar.rs`、`src/services/weather.rs`、`src/services/geocode.rs`、`src/island/weather_window.rs`、`src/icons/weather_icon.rs`、`src/services/bluetooth.rs`、`src/services/battery_badge.rs`、`src/services/codex.rs`、`src/services/screen.rs` |
| 图标与设置 | `src/icons/island_icons.rs`、`src/config/settings.rs`、`src/config/theme.rs`、`src/config/dock.rs`、`src/island/settings_window.rs`、`src/island/scrollbar.rs` |
| 性能 | `src/pet/performance.rs`、`src/pet/atlas.rs` |
| 构建与发布 | `build.rs`、`build/`、`examples/`、`tools/`、`scripts/`、`.github/workflows/ci.yml`、`install.ps1`、`package.ps1`、`windows/app.manifest` |

## 全局状态

以下静态单例跨模块共享，新增时必须登记并说明锁顺序。

| 状态 | 位置 | 用途 |
| --- | --- | --- |
| `SETTINGS` | `src/config/settings.rs` | 读取并缓存 `settings.ini`，`save` 时整体替换 |
| `STORE` | `src/notify/notifications.rs` | 消息模型、未读统计与系统通知去重状态 |
| 来源登记表 | `src/notify/sources.rs` | 各消息来源的名称与接收状态，设置页按它逐行显示 |
| 天气缓存 | `src/services/weather.rs` | 最近一次成功天气与刷新状态 |
| 图标缓存 | `src/icons/island_icons.rs`、`src/icons/weather_icon.rs`、`src/services/battery_badge.rs` | 按主题、尺寸、状态缓存的绘制结果，均为有界缓存 |
| `STATE` | `src/island/dock.rs` | 线程局部的拖动状态 |

## 目录结构与依赖方向

目录职责、依赖方向与新增文件的落点见《specs/文件管理.md》。源码依赖方向为 `config` ← `commands` ← `icons` / `services` / `notify` / `shell` ← `pet` ← `island`，只允许自下而上引用。

## 线程模型

- UI 线程负责窗口、消息循环与角色逐帧合成；帧调度由 `src/pet/performance.rs` 的高精度等待定时器驱动。
- 天气、蓝牙、Windows 通知同步与 Codex 问答在后台线程执行，通过消息或快照回到 UI 线程，不阻塞角色绘制。

## 主岛与界面

### 窗口层级

| 窗口 | 源码 | 职责 |
| --- | --- | --- |
| 主岛顶层窗口 | `src/island/mod.rs` | `WS_POPUP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW`，承载背景、时钟、日历、天气与未读入口的 GDI 内容缓冲与合成根视觉 |
| 设备行分层窗口 | `src/island/device_shelf.rs` | 独立透明分层窗口（`WS_POPUP | WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT`，主岛为 owner），用 `UpdateLayeredWindow` 提交预乘 BGRA 的设备图标与百分比，透明区不拦截鼠标；无设备或主岛隐藏时同步隐藏 |
| 序仔分层窗口 | `src/pet/mod.rs` | 独立顶层透明窗口（`WS_POPUP | WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE`，主岛为 owner），每帧把预乘 BGRA 像素通过 `UpdateLayeredWindow` 提交，透明像素不参与鼠标命中 |
| 轮廓分层窗口 | `src/shell/silhouette.rs` | 独立的透明分层窗口，只承载主岛半透明抗锯齿边缘与极轻外阴影；仅在尺寸、缩放或悬浮／停靠状态变化时重建，不进入每帧合成 |
| 设置窗口 | `src/island/settings_window.rs` | 原生顶层窗口，系统标题栏，左侧分类右侧内容 |
| 消息悬浮窗与气泡窗 | `src/island/notification_window.rs` | 跟随主岛停靠边定位、约束在显示器工作区内，适配深浅主题 |
| 天气卡片窗 | `src/island/weather_window.rs` | 锚定在主岛天气区域正下方，展示当前天气与未来 7 天预报，适配深浅主题 |
| 托盘图标 | `src/shell/tray.rs` | 通知区入口，图标取自可执行文件的组图标资源 ID 1（`src/commands.rs` 的 `APP_ICON`），资源管理器重启后重建 |

### 渲染与合成

- 文字与图标使用 GDI 缓冲绘制；角色在 CPU 上逐像素合成（含双线性采样、眼睛、部位微动作）。
- Windows 11 使用 Windows Composition 的 Host Backdrop：背景、主岛文字与轮廓作为主岛合成树合成，整个主岛合成树裁切到与主岛共用的几何路径；GDI 内容缓冲同时清空轮廓外像素。序仔不再作为主岛合成树的子纹理，不再绘制在主岛子窗口中；它由独立分层窗口逐帧提交，透明区不出现矩形底色。
- 钻入状态通过 `BodyArt::paint_head` 绘制耳朵、面部与脸颊两侧的一对小爪子（爪子素材 `assets/tuck-paw.png` 从 `art/original/gongxudao-poses.png` 的站姿前爪裁出，保留爪背、深色轮廓、奶油色爪尖与两条趾线、不露肉垫，并把腕部裁切口补成同色描边的闭合圆顶；绘制时按约 26 世界单位宽（约 7.2 DIP，约为正面脸宽的 1/4）缩小，轴心 `(0.5, 0.20)`，挂点取 `head.joint(0.66, 0.96)` 与 `head.joint(0.34, 0.96)`，两侧各向外下端倾斜 0.25 弧度，左侧水平镜像；两只爪子画在头部后方、随头部挂点移动，上部收在脸颊下缘后并让爪尖略微垂出胶囊下缘；`BodyArt::paint_head_only` 只绘制头部，供胶囊内约束测试使用），把身体姿态归正为站立挂点并用固定视口裁剪头部（`src/pet/posture/mod.rs` 的 `HEAD_VIEW_X = 17.5`、`HEAD_VIEW_Y = -10`、`HEAD_VIEW_SIZE = 160`，在带透明余量的 44 DIP 方形头部窗口内放大头部，可见头部约 28 DIP 宽并保留全部方向与耳朵微动作余量），缩进 32 DIP 胶囊的所选插槽（默认左端）；头部可见像素收在 32 DIP 胶囊内，爪子允许略微溢出胶囊轮廓但必须留在 44 DIP 头部窗口内且不被窗口裁切；自由活动时按 72 DIP 完整绘制；钻入喊话时临时按 72 DIP 完整绘制并放在主岛旁的工作区空位，结束后恢复到当前插槽的头部与爪子。分层窗口使用 `UpdateLayeredWindow` 提交预乘 BGRA，原生合成与 GDI 回退路径表现一致。
- `GongxudaoMaterialActive` 窗口属性直接反映合成后端实际状态，回退和退出时移除。
- 不通过整体窗口透明度淡化内容，也不抓取桌面或持续截屏来模拟磨砂。
- 主岛几何使用五次 Bézier 连接直边（端点曲率为零），按子像素覆盖率生成透明抗锯齿；吸附后贴边两角改为外扩的反向内凹角。
- 截图前隐藏主岛时同时隐藏序仔分层窗口与设备行分层窗口，截图后恢复显示；`--debug-regions` 下序仔回到屏幕中央并显示区域辅助层。

### 消息循环与调度

- `ui::run` 使用 `PeekMessageW` 加 `performance::FrameClock`：帧到期或上一帧就绪时先执行 `pet.tick()` 与 `island.notification_frame()`，再处理消息。
- 自定义消息：`ACTION`（菜单与设置动作）、`RELAYOUT`（重新布局）、`THEME_CHANGED`、`NOTICES_CHANGED`，以及天气卡片用的 `CLOSE_WEATHER` 与 `FOLLOW_WEATHER`（`src/commands.rs`）。序仔分层窗口的按下、移动、抬起通过 `PET_POINTER_DOWN`、`PET_POINTER_MOVE`、`PET_POINTER_UP`（`WM_APP + 14..=16`）投递到主岛消息循环；新增自定义消息必须避开托盘占用的 `WM_APP + 5..=7`、主岛占用的 `+9`、`+11` 与天气卡片占用的 `+12`、`+13`：消息循环按编号先于窗口过程匹配，撞值会把托盘回调吞掉。
- 主岛动作新增 `OPEN_WEATHER`（`src/commands.rs`）：`src/island/paint.rs` 的 `weather_hit` 判定天气区域命中，`src/island/dock.rs` 在未移动的松手时投递该动作，`src/island/mod.rs` 切换天气卡片；未命中天气区域的单击投递 `CLOSE_WEATHER` 收起卡片，主岛 `WM_WINDOWPOSCHANGED` 投递 `FOLLOW_WEATHER` 让天气卡片与设备行跟随。设备行在 `RELAYOUT`、设备快照更新、主题切换和主岛显示／隐藏时重新定位或同步隐藏。
- 右键菜单新增 `APP_PET_FREE`：按序仔当前状态显示「自由活动」或「钻回主岛」，由 `Island::action` 切换并保存。
- 进程声明 `DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2`，逻辑坐标经 `scale(n, dpi)` 换算。

### 布局与停靠

- `src/island/information.rs` 落地「中心时钟 · 双翼信息板」布局：左翼并排两个两行日历区域、中央时钟主轴、右翼单行状态板（天气与未读，垂直居中）；测量结果按日、DPI、天气、未读数、钻入／自由状态与插槽缓存，不进入宠物渲染循环。
- 主岛主体高度为 `src/island/mod.rs` 的 `BODY_HEIGHT = 32` 逻辑像素（`layout` 与命中区共用）。钻入态头部与两侧爪子由 `src/pet/mod.rs` 的 `TUCK_X = 1`、`TUCK_Y = -6`、`TUCK_SIDE = 44` 绘制（方形窗口上下各 6 DIP 为透明余量；头部仍收在 32 DIP 胶囊内，爪子可略微溢出胶囊轮廓但仍留在窗口内；DPI 换算对负偏移对称舍入），插槽由 `src/config/dock.rs` 的 `PetSlot` 选择：左端插槽 `LEFT_TUCKED = 51` 起排，右端插槽尾部 `RIGHT_TUCKED = 51`，区块之间插槽 `SLOT_WIDTH = 56`（`SLOT_GAP = 6` 两侧留白）可插入在公历–农历（`CALENDAR_REGION_GAP = 10` 撑开为 `SLOT_WIDTH`）、日历–时钟、时钟–状态板；显示天气时可插在天气–未读之间，天气隐藏时该插槽退化为状态板左侧；公历或农历区域为空时，公历–农历插槽退化为日历–时钟插槽；自由态 `FREE_SIDE = 72`，信息区 `LEFT_FREE = 12` 起排。`Layout::pet_x` 是当前插槽头部相对胶囊左侧的逻辑位置，主岛布局计算后通过 `pet::set_tuck_x` 传给序仔窗口。左侧日历拆分为左右并排的两个两行区域：左区域上行显示不带年份的月日（如「12月16日」）、下行显示星期，统一使用 10 DIP 500 `DATE` 样式与主文字色；右区域上行显示青绿农历、下行显示节气／节日提示（连接文字使用辅助灰色，节气／节日名称与剩余天数使用青绿色，`HINT_STYLES` 以 400／600／700 字重区分关键词）。两区域均占 14 DIP 行高、顶边分别为 `2` 与 `16`，两区域间距 `CALENDAR_REGION_GAP = 10`；区域宽度取各自两行的较宽者，`lunar_x` 为右区域起点，`gregorian_width` 与 `lunar_zone_width` 缓存区域宽度；月日与星期在左区域内水平居中，农历与节气提示在右区域内水平居中（`centered_offset` 取区域宽与行宽差的一半）。时钟去掉上方星期，时分使用 28 DIP Segoe UI 600、秒数使用 11 DIP Segoe UI 500，二者共用按数字墨迹上下边界计算的光学居中基线（`clock_baseline`，用 `GetGlyphOutlineW` 按 DPI 测量后取整，失败回退 26 DIP）；左右翼与时钟间距 `BOARD_GAP = 16`。右侧单行状态板中线为 `16`，`icons::island_icons::SIDE = 16`、`TOP = 8`，天气与未读间距 `MODULE_GAP = 10`；未读入口宽度随「未读 N」实测。天气未开启（`weather::View` 的 `compact` 为空且无图标）时 `weather_width = 0`，不绘制天气图标或文字，未读入口直接接在 `weather_x` 后并省略 `MODULE_GAP`，主岛随之收窄，`weather_hit` 不命中，`toggle_weather` 不弹出卡片。
- `src/island/device_shelf.rs` 是主岛下方的无背景设备行：透明分层窗口由主岛持有（owner 为主岛），以预乘 BGRA 直接提交像素，透明区零 alpha 且鼠标点击穿透。每台已连接设备只绘制类别图标（14 DIP，由 `battery_badge::device_texture` 输出透明预乘 BGRA）与电量百分比（10 DIP 600，按阈值着色），不绘制电池图形；每项间距 `ITEM_GAP = 12`、图标与文字间距 `ICON_TEXT_GAP = 3`、行高 `ROW_HEIGHT = 20`。图标和文字外带约 1 DIP、较低不透明度的主题底色对比描边，避免浅色或深色壁纸吞没内容，但不形成底板。设备行以主岛主体为基准水平居中，位于主体下方 `SHELF_GAP = 3` DIP；下方工作区放不下时翻到主体上方，并约束在工作区水平范围内。宽度按设备标签物理像素实测，超出可用宽度时以 `fit_devices` 保留能放下的设备并在末尾绘制「+N」；无设备时隐藏窗口且不占位。`Window::sync` 在尺寸、位置、主题、DPI 与设备快照均未变化时跳过分层提交。
- `src/island/dock.rs` 在 `WM_LBUTTONDOWN` 记录主岛拖动起点，`WM_MOUSEMOVE` 期间移动主岛窗口，松手后按 `nearest` 计算最近边缘与 fraction 并保存；未移动的松手才触发轻点、未读入口点击或天气卡片。主岛拖动时同步平移钻入／探出的序仔窗口。
- 序仔拖拽由 `src/island/mod.rs` 的 `pet_pointer_down/move/up` 处理：按下后移动超过 4 DIP 阈值，钻入状态切换为自由活动并缩窄主岛；松手时自由序仔与主岛主体（外扩约 12 DIP）相交则钻回并恢复主岛宽度，否则约束到所在显示器工作区，保存 `pet_free`、`pet_x`、`pet_y`。钻回时 `information::nearest_slot` 用自由态布局的插槽锚点（左端、公历–农历、日历–时钟、时钟–状态板、天气–未读、右端）比较序仔中心横向位置，选择最近插槽并保存 `pet_slot`；右键菜单「钻回主岛」复用上次保存的插槽。首次自由活动默认放在主岛右侧工作区内。`src/config/dock.rs` 提供 `PetPosition` 与 `PetSlot`；`src/config/settings.rs` 对 `pet_x`、`pet_y` 成对校验并在无效时回退，`pet_slot` 无效时独立回退 `left`。
- `src/island/scrollbar.rs` 用覆盖窗口裁切原生滚动条的直接绘制。

## 角色与行为

### 角色动画

#### 状态机

- `src/pet/animation/mod.rs`：三层圈半径常量 `INNER_RADIUS`、`MIDDLE_RADIUS`，`DIRECTIONS = 16`，每个方向保留 1.5° 边界缓冲；`Aim` 负责方向选择与残差，`Follower` 负责头／身体的延迟跟随（历史队列 `delayed_aim`），`GroundRoute` 负责复合路径的时长预算与可逆播放。
- `RigPose` 汇总头、身体、眼神、眨眼、呼吸、耳朵等独立通道，以及 `side_pose`、`ground_pose`、`center_head_transition` 等过渡状态。
- `src/pet/posture/mod.rs`：部件挂点、绘制顺序与遮挡关系；`BodyArt` 负责姿态原画与过渡原画的合成，并绘制喇叭部件。
- `src/pet/mod.rs`：每帧 `tick` 经 `behavior::Controller` 取得姿态，合成后写入 DIB 并由 `UpdateLayeredWindow` 提交到独立分层窗口；喊话期间按 `Announcement` 的进度绘制喇叭。钻入状态用 `BodyArt::paint_head` 绘制头部与脸颊两侧的小爪子（身体姿态归正为站立挂点，按固定视口裁剪耳朵、面部与爪子），自由活动时按 72 DIP 完整绘制，钻入喊话时临时按 72 DIP 完整绘制并停靠到主岛旁。

#### 图集与内存

- `build/atlas_pack.rs` 在构建时把十份过渡图集按帧无损打包成 `.lqa`（预乘 BGRA，遮罩同样无损），生成到 Cargo `OUT_DIR`，不修改原始美术素材。
- `src/pet/atlas.rs` 直接索引可执行文件中的压缩帧，只展开当前需要的帧；身体、面部与眼部元数据使用有界缓存。原始 PNG 保留用于制作与重建。
- 格子边长写在 `.lqa` 头部，运行时按头部解包（`PackedAtlas::cell()`、`frame_bounds()` 都从它换算），所以图集可以逐张从 96 换到 256，不必一次性全换；`Sprite::at` 那条非打包素材的路径仍按 192 分格。非打包素材（`calibrated-rig-*`、`aligned-rig-parts`、`rig-front-*`）不在迁移范围内。

#### 素材与烘焙

素材分类与逐文件读取方见《specs/原图清单.md》。造型基准与设计原画统一放 `art/original/`，衍生图片放 `art/derived/`；构建与烘焙脚本直接读取的图集、过渡帧与中间素材留在 `assets/`。

| 脚本 | 作用 | 依赖 |
| --- | --- | --- |
| `examples/bake_rig.rs` | 读取 `rig-face-*`、`rig-source-*`、`transition-source-*`、`front-transition-source-*`、`body-transition-source-*` 与 `rig-head-up-inbetweens`，打包 `rig-*` 图集并分离瞳孔遮罩 | 无 |
| `examples/bake_directions.rs` | 读取 `direction-source-0..3`，生成 `gongxudao-compass.png` 与 `gongxudao-compass-eyes.png` | 无 |
| `examples/bake_frames.rs` | 读取 `art/original/gongxudao-poses.png`，生成 `gongxudao-motion.png` | 无 |
| `tools/bake_upper.py` | 生成 `calibrated-rig-*`、`direct-down-body`、`aligned-rig-parts`、`adjacent-turn-*`、`low-turn-back`、`standing-turn-back` 等 | NumPy、OpenCV |
| `tools/bake_grounded_middle.py` | 生成 `grounded-middle-transitions.png` | NumPy、OpenCV |
| `tools/bake_half_side.py`、`bake_center_head.py` | 生成半侧身与中心头部过渡图集 | NumPy、OpenCV |
| `tools/refined_grounded_limbs.py`、`rear_leg_rig.py`、`check_rear_leg_rig.py`、`fur_palette.py` | 局部重绘拼装、后腿绑定校验与毛色校正 | NumPy、OpenCV |

更新 `assets/rig-source-*.png` 或 `assets/rig-face-*.png` 等烘焙源图后运行 `cargo run --release --example bake_rig` 重建图集。

Python 烘焙脚本通过 `tools/paths.py` 解析路径，默认读写 `assets/`；设置环境变量 `GONGXUDAO_ASSETS` 可以把读写目录改到临时副本，用于验证管线而不覆盖已提交素材。依赖版本见 `tools/requirements.txt`：光流结果随 OpenCV 版本变化，版本不同产出的图集不会与已提交素材一致。脚本已在 NumPy 2.x 下跑通，四个脚本产出的 13 张图集里 12 张与已提交素材逐字节一致。

#### 素材替换约束

- 25 的身体素材使用 17 的同源左右镜像，统一毛色、毛丝与单只支撑脚轮廓；相关相邻过渡同步使用这份素材。
- 17、25 的毛色校正只调整明暗，保留轮廓、阴影层次、白毛、红领巾与金铃。
- 局部重绘的参考图保存在 `art/original/ground-user-reference-four-legs.png`，重绘结果在 `assets/ground-limbs-refined-right.png`；新原画不直接覆盖 17、25 的整身站姿。
- 喇叭素材 `assets/notification-megaphone.png`（1536×1024）运行时降采样一次后挂到原 rig，不替换整只角色。

### 行为模式

`src/pet/behavior.rs` 的 `Controller` 是角色注意力的唯一入口，通知展示与消息来源都通过它，而不是直接写入鼠标跟随通道。

- `set_mode` 幂等：重复请求不会重启动作或改变注视目标。
- `update` 在跟随模式调用 `Animation::update`，在通知模式调用 `Animation::update_held`，后者不读取鼠标坐标。
- `face_front_for_notification` 让角色连续回到正面站姿后再交由喊话时序驱动。
- `playback_speed`、`debug_region` 透传给 `Animation`。

测试覆盖：跟随模式与原 `Animation` 逐帧等价、通知模式忽略鼠标且重复进入不重启、接地动作按原路线完成后才保持、恢复跟随时使用最新鼠标位置。

## 通知

### 通用模型

`src/notify/notifications.rs` 的 `Center` 是与来源无关的消息存储：

- `VecDeque` 保存消息，容量 100；超出时优先淘汰已读消息。
- `revision` 标记列表变化，`alert_revision` 标记需要提醒的新消息，渲染与气泡据此判断是否触发喇叭。
- 系统通知以 `ID + 创建时间` 组合键去重，避免 ID 复用造成误去重；`known_system` 与 `system_read` 记录已见与已读状态，容量截断在新增之前完成，避免超容量快照反复产生新 ID。
- `Announcement` 统一喊话时序：身体回到正面后喇叭在 0.5 动画秒内举起，气泡停留固定 3.2 秒真实时间（不随动画倍速变化），再用 0.5 动画秒收起；取消时从当前进度在 0.45 动画秒内放下。渲染与气泡共用同一进度。

### 消息来源登记

`src/notify/sources.rs` 登记消息来源，Windows 系统通知只是其中一种：

- `SOURCES` 按顺序给出每个来源的标识与名称；设置页按这个顺序逐行显示，左侧是名称，右侧是授权开关。
- 每个来源占用两个控件 ID：先是授权开关，再是状态行，从 `SOURCE_CONTROL_BASE` 起两两一组。来源增减只改登记表，页面结构不变。
- 接收状态存在来源登记表里：Windows 来源由 `system_notifications.rs` 的控制器在开始同步与停止同步时写入；主岛每帧比对状态位，变化时重绘开关。
- `src/notify/` 内部的引用方向是 `notifications.rs`（消息存储）← `sources.rs`（来源登记）← `system_notifications.rs`（Windows 来源），符合《specs/文件管理.md》的分层要求。

### 系统通知来源

`src/notify/system_notifications.rs` 使用 `UserNotificationListener`：

- 所有阻塞的 WinRT 调用在可取消的后台 worker 中执行，不在角色渲染或 UI 线程等待。
- 采用后台定期同步（约每秒）兼容未打包程序的事件订阅限制。
- 授权只在用户打开该来源的授权开关时由 UI 线程申请；快照带 `complete` 与 `skipped` 标记，不完整时不会清空既有列表。
- 共序岛自身的通知不回灌，避免提醒循环。
- 触发与内容层只决定何时提交请求、提交什么内容，不为每个来源各写一套角色动作、弹窗和恢复跟随逻辑。
- 真实 Windows 测试通知由独立临时测试来源产生，只清理自身通知与快捷方式，不清除其他应用通知。

### 界面

`src/island/notification_window.rs` 提供消息列表悬浮窗与喊话气泡：跟随主岛停靠边定位、约束在显示器工作区内、适配深浅主题；截图时与主岛、序仔分层窗口、设置窗口一起隐藏，完成后恢复先前显示状态，退出时清理。钻入状态下喊话期间，角色层临时改为 72 DIP 完整绘制并停靠到主岛旁，结束后恢复只露头；持久状态、自由位置与主岛布局不变。展开卡片的高度按正文实际排版计算，不设上限；详情框不带滚动条，只有列表自身保留主题滚动条。

USER32 把列表框行高存放在一个字节里：`LB_SETITEMHEIGHT` 传入超过 255 像素的值会返回 `LB_ERR`（`ERROR_INVALID_PARAMETER`），`WM_MEASUREITEM` 给出的高度按 256 取模（1444 变成 164）。因此一张卡片由 `split_card` 切成若干连续的行：首行放标题，其余行均分正文，每行都不超过 255 像素；这些行共用同一个消息 id，绘制时后续行只铺正文底色，标题与按钮只画在首行。详情框按首行标题下沿到末行下沿铺满整张卡片，列表滚动时同步重新定位。

## 信息与服务

### 时钟与日历

- `src/services/calendar.rs` 使用 MIT 开源库 `tyme4rs` 离线计算农历、传统节日与二十四节气，按公历日期缓存，不进入角色每帧渲染循环。查询范围 1901–2100 年，超出范围保留公历时钟并提示农历暂不可用。
- 日历以所选时区当前显示的公历日为准查询对应中国历法日，不显示交节时分。
- 时区转换在 `src/config/settings.rs`：枚举 `EnumDynamicTimeZoneInformation` 得到可选时区，使用 `SystemTimeToTzSpecificLocalTimeEx` 按地区规则处理夏令时，不修改系统时区。
- 启动时在显示窗口和启动帧时钟之前先解析当天日历，避免首次使用的日历计算卡住第一帧。

### 天气与定位

- `src/services/weather.rs`：UI 线程初始化 WinRT 公寓（`Apartment::ui`），网络与定位在后台线程执行，带超时与取消检查，不阻塞角色逐帧渲染。
- 定位使用 Windows 定位 API，首次授权必须由前台界面发起；程序不修改系统隐私开关，没有定位数据或未授权时返回明确错误，不使用 IP 推测位置。
- 天气请求通过 HTTPS 发送给 Open-Meteo，只携带两位小数的经纬度，不落盘保存坐标或位置历史。请求除当前实况外同时取 `daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,wind_speed_10m_max` 与 `forecast_days=7`，`timeformat=unixtime`，按定位地点的日期切分「今天」与后续 6 天。
- `src/services/geocode.rs`：把同一组两位小数经纬度通过 HTTPS 发给 BigDataCloud 的 `reverse-geocode-client`（无需 API Key），只取 `city`，缺失时退回 `principalSubdivision`，再缺失则不返回地名。失败或超时不影响天气本身，`View.place` 保持为空。
- `View` 除图标与陈旧标记外，还携带 `compact`（主岛状态板显示的天气文字与温度，不含城市名）、`place`、`coordinates` 与 `daily`（每天的星期、图标、天气名、高低温、降水概率与最大风速）；`place` 与 `coordinates` 只供天气卡片显示地点，刷新失败时保留上一次成功数据并标记待更新。
- `src/island/weather_window.rs`：天气卡片的原生顶层窗口，定位与主题沿用 `src/island/notification_window.rs` 的做法，锚定在主岛天气区域正下方并约束在显示器工作区内；内容随 `weather::view()` 变化重绘（按可见内容签名判断是否需要重绘），不自行发起网络请求。窗口带 `WS_EX_NOACTIVATE`，弹出与点击都不抢焦点；右上角关闭按钮收起卡片，主岛移动时由 `FOLLOW_WEATHER` 消息重新定位。
- `src/island/information.rs` 的天气列宽度按「天气文字 + 温度」的实际文字宽度自适应，长天气文字与负温度不被固定宽度截断。
- `src/icons/weather_icon.rs` 按天气代码与昼夜标识本地绘制彩色图标，按尺寸、图标、静音与亮暗模式做有界缓存（24 条），不依赖表情字体、不下载图片、不进入宠物每帧绘制。

### 蓝牙设备

- `src/services/bluetooth.rs`：连接状态取自 Windows 蓝牙设备接口（AEP），电量取自设备属性（PnP）；同一设备的多服务节点（耳机音频、免提等）合并为一条记录。不配对、不主动连接、不修改蓝牙开关，也不启动 PowerShell。
- 后台每 60 秒刷新，设备变化时重查；读取失败保留旧列表并标记未更新，成功后移除已不存在的设备。设备标识仅用于本次内存查询，不写入文件。
- 未连接设备不展示缓存电量；已连接但未上报有效电量的设备显示「未提供电量」；合法的 0% 不当作未知，超过 100 的值不当作有效电量。
- `src/services/battery_badge.rs` 负责设备快照、`meter` 电量标签与分级颜色，以及设备类别图标的透明预乘 BGRA 缓存（按边长、类别、陈旧状态与主题做有界缓存）；不再绘制电池图形，独立于宠物每帧动画。设备行容量计算与无背景绘制在 `src/island/device_shelf.rs`。

### 屏幕助手

- `src/services/codex.rs` 从 PATH 或已安装的 Windows 版 Codex 桌面应用定位 CLI；`GONGXUDAO_CODEX_EXE` 可指定 `codex.exe` 的绝对路径。
- 每次问答使用独立临时会话，依次尝试 Windows 临时目录、`%LOCALAPPDATA%\Gongxudao\Cache` 和程序所在目录，在第一个可用位置准备本次请求；调用结束或正常退出时清理临时文件。所有位置不可写时，结果框列出失败位置与原因。
- `src/services/screen.rs` 截取主屏幕；截图前隐藏主岛、设置窗口、消息悬浮窗与喊话气泡，完成后恢复先前显示状态。
- 问答在后台线程执行，等待期间可关闭设置窗口或按 Esc 隐藏，重新打开后仍能看到结果。

## 图标与设置

### 图标

- `src/icons/island_icons.rs` 是功能图标的统一绘制层：`palette(light)` 提供暖金、雾蓝、青玉、珊瑚等语义色，`rounded` 计算圆角矩形距离，`render(side, light, muted, draw)` 在 24 单位设计画布上按覆盖率合成实心剪影并按 `side` 像素等比缩放，`blit` 写入设备上下文。
- `draw_bell` 绘制通知铃并按尺寸、主题与未读状态缓存；主岛天气与通知图标显示边长 `SIDE = 16`、顶边 `TOP = 8`，位于右侧单行状态板并共用垂直中线，图形路径仍按 24 单位设计坐标（`CANVAS`）等比缩放到 `SIDE`；设备类别图标由 `battery_badge::device_texture` 以 14 DIP 输出透明预乘 BGRA，供设备行分层窗口合成。
- `src/icons/weather_icon.rs` 复用 `render` 与 `blit`；`src/services/battery_badge.rs` 只描述设备类别形状并直接输出带 alpha 的预乘像素。
- 所有图标本地绘制并有界缓存，不增加角色图集、不进入每帧动画重绘；百分比、点击范围与图形边界独立处理。

### 设置与主题

- `src/config/settings.rs`：配置保存在 `%LOCALAPPDATA%\Gongxudao\settings.ini`，逐行解析键值并对每个字段独立回退默认值；`save_to` 先写临时文件再 `persist`，避免写坏配置。可选倍速来自 `SPEEDS`，时区来自系统枚举。序仔状态保存为 `pet_free`，钻入插槽保存为 `pet_slot`（`left`／`after_gregorian`／`after_calendar`／`after_clock`／`after_weather`／`right`，无效回退 `left`），自由活动位置保存为成对的 `pet_x`、`pet_y`（`config::dock::PetPosition`）；任一坐标无效或缺失时位置回退为空，其余字段仍独立生效。
- `src/config/theme.rs`：调色板与 `Choice`（亮浅色、暗深色、跟随系统），`Monitor` 监视 Windows 应用颜色模式并在 `WM_TIMER` 中触发主题刷新。
- `src/island/settings_window.rs`：设置窗口的分类、控件与绘制；`src/island/scrollbar.rs` 提供滚动条覆盖窗口。
- 切换左侧分类时用一次 `RedrawWindow(RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW)` 同步画完父窗口与全部子控件：整页只呈现一帧，菜单高亮不会逐个重画造成闪烁。
- 设置窗口的字体按 DPI 缓存（`FONT_PROP` 存字体、`DPI_PROP` 存对应 DPI），只有 DPI 变化才重建并重设字体；换页时不再逐个重设字体，避免所有控件被无谓重绘。
- 修改后立即生效并写入配置；没有主题配置时默认暗深色。命令行 `--settings`、`--quit`、`--debug-regions` 在 `ui::run` 入口处理，已运行实例会被复用。

## 性能

### 实现

- `src/pet/performance.rs` 使用高精度单次等待定时器与 `MsgWaitForMultipleObjectsEx` 共同等待 UI 消息，以固定截止时间调度约 60 次／秒绘制；忙碌或休眠恢复时跳过过期的调度时刻，避免积压后突发补绘，动画仍按实际经过时间推进。旧版 Windows 不支持高精度标志时回退到普通等待定时器。
- 每次角色合成后通过 `UpdateLayeredWindow` 提交独立分层窗口；主岛合成树不再包含角色纹理。时钟与 Codex 流程保留原有计时规则。
- `src/pet/atlas.rs` 按帧无损存储并只展开当前帧，缓存保持有界。
- 优化范围限定为图集内存、帧调度与绘制开销：保留全部原画、过渡帧、脚位、遮挡顺序、区域路线、动作时长及用户保存的倍速与时区，不能用删帧、降低角色画质或修改动作来掩盖性能问题。
- 轮廓与外阴影按尺寸缓存，只在几何或主题变化时重建，不进入每帧合成。
- `FrameProfile` 仅在设置 `GONGXUDAO_PROFILE_PATH` 时采集，正常启动不采集、不写报告。

### 最新实测

2026-12-15，安装版（32 DIP 胶囊、序仔独立分层窗口）开启一次显式诊断，正常显示（钻入主岛）、DPI 216，采集 600 个绘制间隔：

| 指标 | 数值 |
| --- | ---: |
| 应用端平均绘制频率 | 60.14 帧/秒 |
| 绘制间隔中位数 | 16.680 ms |
| 绘制间隔 P95 | 17.030 ms |
| 超过 25 ms 的间隔 | 3 / 600 |
| 角色合成及分层窗口提交中位数 | 0.323 ms |
| 角色合成及分层窗口提交 P95 | 0.443 ms |
| 采样后工作集 | 约 108.1 MiB（含原生图形设备资源） |

数据来自应用端计时，不代表显示器扫描输出；负载包含天气、蓝牙、位置恢复与采样期间的桌面操作。内存会随访问不同压缩帧、眼部缓存和系统分页波动，不把单次采样当作固定上限。

### 复测

```powershell
cargo test --release --locked render_timing -- --ignored --nocapture
```

历史对比与三次渲染复盘见[性能经验](../lessons/README.md)。

## 构建与发布

### 工具链

Rust stable（MSVC 工具链）、Visual Studio C++ Build Tools、Windows SDK。格式化使用 `rustfmt.toml` 固定的配置，`rustfmt` 与 `clippy` 组件用 `rustup component add rustfmt clippy` 安装。

### 构建期处理

`build.rs` 在编译时完成三件事：

- `build/atlas_pack.rs` 把十份过渡图集按帧无损打包成 `.lqa` 写入 `OUT_DIR`。
- `build/app_icon.rs` 从 `art/original/gongxudao-poses.png` 生成多尺寸透明图标并嵌入程序。
- 嵌入 `windows/app.manifest`，明确普通用户权限（`asInvoker`、`uiAccess=false`），避免正常启动时的管理员权限请求。

### 安装与打包

- `install.ps1`：在当前用户构建缓存中编译，安装到 `%LOCALAPPDATA%\Programs\Gongxudao\gongxudao.exe`，更新根目录「共序岛」快捷方式，并把同源多尺寸 ICO 部署到安装目录的 `Icons` 文件夹（文件名使用内容哈希，减少旧图标缓存）。
- `package.ps1`：生成 `dist/gongxudao-版本号-windows-x64.zip` 便携包。打包前把 EXE 单独复制到临时目录，验证十种内嵌图标尺寸、程序文件图标与任务栏头像的像素一致性，验证失败不生成新包。
- 程序未做发行者数字签名；权限声明只用于避免管理员提示，不会把未签名程序变成已验证发行者。

### 测试

`cargo test --locked` 编译全部目标并运行 134 项常规测试并全部通过，另有 14 项需显式运行。

需要真实环境的测试用 `--ignored` 显式运行：

```powershell
cargo test --locked system_notification_live_sync -- --ignored --nocapture --test-threads=1
cargo test --release --locked render_timing -- --ignored --nocapture
```

### 自检与 CI

- `scripts/check.ps1`：一键自检格式、编译、测试、Python 脚本语法与文档引用，任何一步失败立即中止并返回非零退出码。
- `scripts/check-docs.ps1`：校验 Markdown 相对链接可达、反引号里引用的仓库内文件存在；含通配符或格式串的路径跳过。
- `.github/workflows/ci.yml`：推送到 `main` 与发起 PR 时在 `windows-latest` 上运行自检；`cargo clippy --all-targets` 目前只提示不阻断。

### 调试开关

| 开关 | 作用 |
| --- | --- |
| `--debug-regions` | 开启区域检查视图（需先退出当前实例） |
| `--settings` | 直接打开设置窗口，已运行时复用现有实例 |
| `--quit` | 请求已有实例正常退出 |
| `GONGXUDAO_CODEX_EXE` | 指定 `codex.exe` 绝对路径 |
| `GONGXUDAO_PROFILE_PATH` | 采集 600 个绘制间隔并写入报告，仅此显式诊断启动会写文件 |
| `GongxudaoMaterialActive` | 窗口属性，反映合成后端实际是否生效 |
