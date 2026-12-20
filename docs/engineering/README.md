# 工程说明

记录实现方式、模块边界、素材管线与构建发布，只保留最新状态；过时内容直接清理，踩坑与复盘记入 `../lessons/README.md`。新增模块、全局状态或调试开关时必须在此登记。文档维护规则见 [docs/README.md](../README.md)。

## 主题与源码

| 主题 | 主要源码 |
| --- | --- |
| 主岛与界面 | `src/island/mod.rs`、`src/island/paint.rs`、`src/island/information.rs`、`src/island/information/tests.rs`、`src/island/panel.rs`、`src/island/device_shelf.rs`、`src/island/scrollbar.rs`、`src/island/dock.rs`、`src/shell/mod.rs`、`src/shell/silhouette.rs`、`src/shell/material.rs`、`src/shell/tray.rs`、`src/commands.rs`、`src/pet/overlay.rs` |
| 角色与行为 | `src/pet/animation/mod.rs`、`src/pet/posture/mod.rs`、`src/pet/atlas.rs`、`src/pet/mod.rs`、`src/pet/behavior.rs`、`src/pet/reaction.rs`、`src/config/follow.rs`、`src/pet/character/`、`src/pet/scene_menu/`、`src/pet/glide.rs`、`build/eyes.rs`、`build/pose_map.rs` |
| 通知 | `src/notify/notifications.rs`、`src/notify/sources.rs`、`src/notify/system_notifications.rs`、`src/island/notification_window.rs`、`src/island/bubble.rs` |
| 剪贴板 | `src/services/clipboard/mod.rs`、`src/services/clipboard/images.rs`、`src/island/clipboard_window.rs`、`src/icons/island_icons.rs` |
| 信息与服务 | `src/services/calendar.rs`、`src/services/weather.rs`、`src/services/geocode.rs`、`src/island/weather_window.rs`、`src/icons/weather_icon.rs`、`src/services/bluetooth.rs`、`src/services/battery_badge.rs`、`src/services/agent/`、`src/island/assistant/`、`src/cli/`、`src/services/screen.rs` |
| 图标与设置 | `src/icons/mod.rs`、`src/icons/time_cards.rs`、`src/icons/time_cards/almanac.rs`、`src/icons/island_icons.rs`、`src/config/settings.rs`、`src/config/theme.rs`、`src/config/dock.rs`、`src/island/settings_window.rs`、`src/island/settings_window/content.rs`、`src/icons/panels.rs`、`src/island/scrollbar.rs` |
| 性能 | `src/pet/performance.rs`、`src/pet/atlas.rs` |
| 构建与发布 | `build.rs`、`build/`、`examples/`、`tools/`、`scripts/`、`.github/workflows/ci.yml`、`install.ps1`、`package.ps1`、`windows/app.manifest` |

## 全局状态

以下静态单例跨模块共享，新增时必须登记并说明锁顺序。

| 状态 | 位置 | 用途 |
| --- | --- | --- |
| `SETTINGS` | `src/config/settings.rs` | 读取并缓存 `settings.ini`，`save` 时整体替换 |
| `STORE` | `src/notify/notifications.rs` | 消息模型、未读统计与系统通知去重状态 |
| 剪贴板历史 | `src/services/clipboard/mod.rs` | 文本与图片条目、本地持久化、容量上限与监听开关，界面按快照读取 |
| 来源登记表 | `src/notify/sources.rs` | 各消息来源的名称与接收状态，设置页按它逐行显示 |
| 天气缓存 | `src/services/weather.rs` | 最近一次成功天气与刷新状态 |
| 图标动画时钟 | `src/icons/mod.rs` | 进程内单调时钟，按 `ANIMATION_FPS = 15` 量化为图标动画节拍；只在 UI 线程读取 |
| `READOUT` | `src/island/time_cards/mod.rs` | UI 线程上本轮番茄的阶段、秒数、运行与到点状态。绘制、命中与序仔共用，重置、解除到点提醒或窗口销毁时清空 |
| `LAST` | `src/icons/time_cards/almanac.rs` | 主岛只缓存当前一张岁时图标，键为名称、主题和像素尺寸。卡片和目录有独立底色，不占用此缓存 |
| 设备图标缓存 | `src/services/battery_badge.rs` | 按主题、尺寸、类别、陈旧状态缓存设备图标，为有界缓存 |
| `ROWS` | `src/icons/panels.rs` | 每个 UI 线程最多复用 4 枚 48 px 以内的行操作图标，按形状、尺寸和颜色区分，最多 36 KiB，无锁且不含用户数据 |
| `STATE` | `src/island/dock.rs` | 线程局部的拖动状态 |

## 目录结构与依赖方向

目录职责、依赖方向与新增文件的落点见《specs/文件管理.md》。源码依赖方向为 `config` ← `commands` ← `icons` / `services` / `notify` / `shell` ← `pet` ← `island`，只允许自下而上引用。

## 线程模型

- UI 线程负责窗口、输入、行为选择、时间推进与分层窗口提交。`src/pet/performance.rs` 的高精度等待定时器驱动刷新。`xuzai-motion` 线程计算分层姿态，`xuzai-paint` 线程绘制画面。两个后台线程都不持有窗口句柄。
- 天气、蓝牙、Windows 通知同步与 本机代理调用在后台线程执行，通过消息或快照回到 UI 线程，不阻塞角色绘制。
- 剪贴板监听线程持有独立的 `HWND_MESSAGE` 消息窗，用 `AddClipboardFormatListener` 接收 `WM_CLIPBOARDUPDATE`，在后台读取、解析并保存到本地后向主岛投递 `CLIPBOARD_CHANGED`，不阻塞角色绘制与 UI 线程。

## 主岛与界面

### 窗口层级

| 窗口 | 源码 | 职责 |
| --- | --- | --- |
| 主岛顶层窗口 | `src/island/mod.rs` | `WS_POPUP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW`，承载背景、时钟、日历、天气与未读入口的 GDI 内容缓冲与合成根视觉 |
| 设备行分层窗口 | `src/island/device_shelf.rs` | 独立透明分层窗口（`WS_POPUP | WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT`，主岛为 owner），用 `UpdateLayeredWindow` 提交预乘 BGRA 的设备图标与百分比，透明区不拦截鼠标；无设备或主岛隐藏时同步隐藏 |
| 序仔分层窗口 | `src/pet/mod.rs` | 独立顶层透明窗口（`WS_POPUP | WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE`，主岛为 owner），每帧把预乘 BGRA 像素通过 `UpdateLayeredWindow` 提交，透明像素不参与鼠标命中 |
| 轮廓分层窗口 | `src/shell/silhouette.rs` | 独立的透明分层窗口，只承载主岛半透明抗锯齿边缘与极轻外阴影；仅在尺寸、缩放或悬浮／停靠状态变化时重建，不进入每帧合成 |
| 设置窗口 | `src/island/settings_window.rs` | 原生顶层窗口，系统标题栏，左侧分类右侧内容 |
| 消息悬浮窗 | `src/island/notification_window.rs` | 跟随主岛停靠边定位、约束在显示器工作区内，适配深浅主题 |
| 剪贴板面板 | `src/island/clipboard_window.rs` | 跟随主岛停靠边定位、约束在显示器工作区内，适配深浅主题；展示并操作文字与图片条目 |
| 喊话气泡层 | `src/island/bubble.rs` | 独立透明分层窗口（`WS_POPUP | WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT`，主岛为 owner），按序仔窗口位置逐帧摆放，以 `UpdateLayeredWindow` 提交九宫格气泡（含尖角与对角铃铛）与居中文字，透明区不拦截鼠标 |
| 天气卡片窗 | `src/island/weather_window.rs` | 锚定在主岛天气区域正下方，展示当前天气与未来 7 天预报，适配深浅主题 |
| 托盘图标 | `src/shell/tray.rs` | 通知区入口，图标取自可执行文件的组图标资源 ID 1（`src/commands.rs` 的 `APP_ICON`），资源管理器重启后重建 |

### 渲染与合成

- 文字与图标使用 GDI 缓冲绘制；角色在 CPU 上逐像素合成（含双线性采样、眼睛、部位微动作）。
- Windows 11 使用 Windows Composition 的 Host Backdrop。背景、主岛文字和轮廓共用同一条几何裁切路径。GDI 清空轮廓外像素，角色由独立分层窗口逐帧提交。
- `src/shell/material.rs` 优先用 D3D11 WARP 上传已经画好的时钟和图标，避免为低频更新的小块界面常驻一套硬件驱动上下文。上传设备或绘制表面无法创建时重试硬件设备。桌面合成器仍负责毛玻璃和轮廓裁切。
- 主岛小窗与趴窗角色共用 44 DIP 方形画布。`src/island/paint.rs` 的 `draw_perch` 始终先画左端木窗，按物理边长与底色缓存木拱、内壁、新芽、窗台和一张可复用的布帘画布。`src/island/curtain.rs` 沿窗洞内壁裁剪左右布幅，布料、褶皱、绣纹与下摆的贝塞尔控制点共用收拢和飘动曲线。角色窗口只提交活动部分的预乘 BGRA，门框、门帘和空白仍由主岛接收输入。
- 主岛沿用同一块原生绘制缓冲。按尺寸、缩放、主题、日期、天气、未读数、剪贴板是否有内容和计时栏布局保留一份静态底图。时钟、飘动的门帘和活动图标单独合成。横向收放时按实际位置重画。缓存与窗口一起释放。
- `GongxudaoMaterialActive` 窗口属性直接反映合成后端实际状态，回退和退出时移除。
- 不通过整体窗口透明度淡化内容，也不抓取桌面或持续截屏来模拟磨砂。
- 主岛几何使用五次 Bézier 连接直边（端点曲率为零），按子像素覆盖率生成透明抗锯齿；吸附后贴边两角改为外扩的反向内凹角。
- 截图前隐藏主岛时同时隐藏序仔分层窗口与设备行分层窗口，截图后恢复显示；`--debug-regions` 下序仔回到屏幕中央并显示区域辅助层。

### 消息循环与调度

- `island::run` 配合 `PeekMessageW` 和 `performance::FrameClock` 调度。帧到期或上一帧就绪时先执行 `pet.tick()` 与 `island.notification_frame()`，再处理消息。
- 角色按每秒 60 次调度。鼠标静止 1.25 秒且跟随站稳后，`RestPaint` 将各关节相对上次提交的累计变化按实际尺寸折算为像素。普通站姿只在变化小于 0.30 像素且间隔不足 92 毫秒时合并。表情保留 0.18 像素、48 毫秒和相位差限制。可见通道及相位完全相同时每半秒保底重画一次，趴窗不计被遮挡的尾巴。输入与已绘制帧仍逐拍处理，眨眼、明显摆动、鼠标移动、转身、拖拽、回家、点播和消息立即提交。帧间隔用双精度秒计算，避免长时间运行后相邻时刻取整重合。
- 在原有帧循环内比较 `icons::frame_index()`，每秒最多推进 15 次图标动画。展开时只更新有动画的内容。收起且序仔趴窗、没有到点提醒时，图标节拍不提交主岛重绘。天气卡片只刷新有图标的实况和预报区域。设置窗口可见、未最小化且位于 `Page::Weather` 时只重绘实况图标。隐藏主岛时不绘制图标，显示时从真实时间恢复相位。计时中的番茄在此节拍检查截止时间。
- `src/commands.rs` 的 `ACTION`、`RELAYOUT` 等自定义消息由主循环统一分发。托盘占 `WM_APP + 5..=7`，主题、消息列表分别占 `+9`、`+11`。信息卡片的 `CLOSE_CARDS` 与 `FOLLOW_PANELS` 占 `+12..=13`，序仔指针按下、移动、抬起占 `+14..=16`。`CLIPBOARD_CHANGED` 占 `+17`，`SYSTEM_NOTICES_READY` 占 `+18`，番茄区域点击 `TIMER_TAP` 占 `+19`。新增编号先排除已占用范围。
- `src/island/information.rs` 的 `Layout::spans` 统一提供农历、时间、天气、消息和剪贴板的命中范围与浮窗锚点。`src/island/dock.rs` 在同一区域按下和释放、且未超过拖动阈值时投递对应命令。`CLOSE_CARDS` 收起浮窗，主岛位置改变时 `FOLLOW_PANELS` 重新定位浮窗和设备行。
- 右键菜单新增 `APP_PET_FREE`：按序仔当前状态显示「自由活动」或「钻回主岛」，由 `Island::action` 切换并保存。洞外第一次双击用 `src/pet/passage/play.rs` 选择同一显示器内的新落点，避开主岛和工作区边缘。边蜷身边移动、滚动、舒展与落脚坐标按同一已绘制帧交付。停稳后把「卖萌」的一段交给情景单次播放。从第一次双击开始到卖萌收势结束，均可双击叫回。`play.rs` 跟踪本次滚动及其单次卖萌。控制器切回跟随后，等第一帧跟随姿态提交到窗口，才按单调时钟计时 6 秒。后续跟随帧不刷新期限，动画倍速只影响表演时长。再次双击与菜单回岛共用 `return_home`。二次双击先调用 `shyHome` 低头搓爪，再用慢速回家。途中被叫回先以当前转角舒展落脚。菜单保留常速直接滚回。超时、进出主岛自动清除标记。
- 剪贴板入口使用 `OPEN_CLIPBOARD`（`src/commands.rs`）：`Layout::hit` 判定状态板最右侧剪贴板图标命中，`src/island/dock.rs` 在未移动的松手时投递该动作，`src/island/mod.rs` 打开或收起剪贴板面板并与消息列表、天气卡片互斥；剪贴板监听线程投递 `CLIPBOARD_CHANGED = WM_APP + 17` 让主岛刷新图标、面板和设置页状态，避开托盘与既有自定义消息编号。
- 进程声明 `DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2`，逻辑坐标经 `scale(n, dpi)` 换算。

### 布局与停靠

- `src/island/information.rs` 将主岛分为日历、时钟、状态板。番茄与倒计时跟在秒数后面，合并在时钟区内。状态板依次为可选天气、未读入口、剪贴板。按日、DPI、天气、未读数及是否显示番茄缓存测量结果。
- 主岛主体高度为 `src/island/mod.rs` 的 `BODY_HEIGHT = 32` 逻辑像素（`layout` 与命中区共用）。小窗和趴窗姿态共同使用 `src/pet/mod.rs` 的 `TUCK_X = 1`、`TUCK_Y = -6`、`TUCK_SIDE = 44`。上下各留 6 DIP，头部收在 32 DIP 内，爪尖可以越过下沿。DPI 换算对负偏移对称舍入。小窝固定在最左端，右边留 6 DIP 再排日历，`CALENDAR_X = 51`。序仔切换为 72 DIP 自由身形、临时演出或离开小窝均不改变留白。左侧日历拆分为左右并排的两个两行区域：左区域上行显示不带年份的月日（如「12月16日」）、下行显示星期，统一使用 10 DIP 500 `DATE` 样式与主文字色；右区域左侧显示所处节气或当日传统节日的图标，右侧是农历与节气／节日提示。名称与图标使用同一套配色，`HINT_STYLES` 以 400／600／700 字重区分关键词。两区域均占 14 DIP 行高、顶边分别为 `2` 与 `16`，两区域间距 `CALENDAR_REGION_GAP = 10`；区域宽度取各自两行的较宽者，`lunar_x` 为右区域起点，`gregorian_width` 与 `lunar_zone_width` 缓存区域宽度；月日与星期在左区域内水平居中，农历与节气提示在右区域内水平居中（`centered_offset` 取区域宽与行宽差的一半）。时钟去掉上方星期，时分使用 28 DIP Segoe UI 600、秒数使用 11 DIP Segoe UI 500，二者共用按数字墨迹上下边界计算的光学居中基线（`digit_baseline`，用 `GetGlyphOutlineW` 按 DPI 测量后取整，失败回退 26 DIP）；左右翼与时钟间距 `BOARD_GAP = 16`。右侧单行状态板中线为 `16`，`icons::island_icons::SIDE = 24`、`TOP = 4`，天气与未读间距 `MODULE_GAP = 10`；未读入口宽度随「未读 N」实测；状态板最右侧追加常驻剪贴板图标，`clipboard_x = unread_x + unread_width + MODULE_GAP`、`clipboard_width = SIDE = 24`，`base_width` 相应增加 `MODULE_GAP + SIDE = 34` DIP，图标状态取 `services::clipboard` 是否有历史记录。天气未开启（`weather::View` 的 `compact` 为空且无图标）时 `weather_width = 0`，不绘制天气图标或文字，未读入口直接接在 `weather_x` 后并省略 `MODULE_GAP`，主岛随之收窄，`Layout::hit` 跳过天气，`toggle_weather` 不弹出卡片。
- `src/island/device_shelf.rs` 是主岛下方的无背景设备行：透明分层窗口由主岛持有（owner 为主岛），以预乘 BGRA 直接提交像素，透明区零 alpha 且鼠标点击穿透。每台已连接设备只绘制类别图标（14 DIP，由 `battery_badge::device_texture` 输出透明预乘 BGRA）与电量百分比（10 DIP 600，按阈值着色），不绘制电池图形；每项间距 `ITEM_GAP = 12`、图标与文字间距 `ICON_TEXT_GAP = 3`、行高 `ROW_HEIGHT = 20`。图标和文字外带约 1 DIP、较低不透明度的主题底色对比描边，避免浅色或深色壁纸吞没内容，但不形成底板。设备行以主岛主体为基准水平居中，位于主体下方 `SHELF_GAP = 3` DIP；下方工作区放不下时翻到主体上方，并约束在工作区水平范围内。宽度按设备标签物理像素实测，超出可用宽度时以 `fit_devices` 保留能放下的设备并在末尾绘制「+N」；无设备、主岛收起或正在收放时隐藏窗口且不占位。`Window::sync` 在尺寸、位置、主题、DPI 与设备快照均未变化时跳过分层提交。
- `src/island/dock.rs` 在 `WM_LBUTTONDOWN` 记录主岛拖动起点，`WM_MOUSEMOVE` 期间移动主岛窗口，松手后按 `nearest` 计算最近边缘与 fraction 并保存；未进入拖动的门洞点击经 `HOME_TAP` 转交主岛，信息入口保留单击。主岛拖动时同步平移钻入／探出的序仔窗口。
- `src/island/home.rs` 管理门帘开度和信息区的收放。木框、门帘和窗内序仔的点击按屏幕坐标合并识别双击，再执行 `TOGGLE_ISLAND`（228），主岛按当前进度平滑改变真实窗口宽度，信息层在门洞右缘裁剪、平移。收起后宽度为 46 DIP，隐藏入口没有点击热区。番茄到点后仅为图标和剩余秒数临时扩宽，解除后恢复。收放不改角色模式，顶部或底部停靠尽量保留入口横坐标，右侧停靠保持右边缘。
- `src/island/pet_input.rs` 通过 `pet_pointer_down/move/up` 保留抓点。长按成立前移动超过 4 DIP 时离开窗台。仅在洞外先停留 560 毫秒则保留捕获，持续放大，抬起和取消都走回弹，跳过点击和甩球。拖动松手时，以 72 DIP 角色核心的中心与 44 DIP 固定左窗中心的距离判断，28 DIP 内转背拉帘爬回。信息区沿用普通松手逻辑。自动选择落点仍须避让整条主岛。首次自由活动默认放在主岛右侧。角色的入窗和出窗沿 `src/pet/passage.rs` 中的 `distance` 折返，`curtain_opening` 从已显示的角色帧读取进度。快速甩球跳过爬窗末帧时对开度变化限速。
- `src/pet/glide.rs` 的 `Sampler` 留存末尾 100 ms 的物理坐标，用与松手点相隔至少 20 ms 的最早样本计算速度，按 DPI 换算成 DIP/s。普通滑行和三档蹴鞠都调用 `Glide::launch`，按拖拽力度缩放，低于 80 DIP/s 放下，高于 2400 DIP/s 按比例限速。`Tuning::from_settings` 默认力度 1，阻尼 2000 DIP/s²，恢复系数 75%。每个子步最长 1/120 秒，按匀减速积分路程。零阻尼匀速，零力度不起滑。碰墙时用接触点的切线反射并按恢复系数损耗速度。速度低于 10 DIP/s 时停稳。滑行中实时应用阻尼和恢复系数，力度在下次出手生效。`free_pos` 逐帧跟随浮点位置，静止放下立即保存，运动中由 `take_landed` 或进球回岛保存落点。
- `src/island/scrollbar.rs` 用透明命中的同级窗口覆盖原生滚动条。列表导航由系统计算最终位置，合并平滑滚动的中间重画。等高、无悬停、没有待重绘像素且选中项未改变时通过 `ScrollWindowEx` 复用已有行。展开的消息、键盘选择变化或整页移动时绘制完整列表。

## 角色与行为

### 角色动画

#### 状态机

- `src/pet/animation/mod.rs` 保留三层圈、方向缓冲、视线、呼吸、耳尾、眨眼和偷看的时钟。`src/pet/behavior.rs` 将区域与方向映射为 00–32，管理各模式的视线与姿态目标。
- `src/config/follow.rs` 将十二种微动作映射到素材键。跟随时只屏蔽关闭的通道，横纵扫视只改变自主眼动，指针视线独立计算。转身和偷看时也传递眨眼、左右耳、呆毛和尾巴开关。`src/pet/reaction.rs` 用角色宽度对指针速度归一化，计算采样线段与角色的最近距离，按系统双击间隔区分点击。短暂回应叠在手动或自动表情之上。
- `src/pet/character/playback.rs` 按目标姿态选择路线，复合转场沿原路线的剩余分段播放。换向时比较回到起点和走完本段的剩余距离。从演出回到跟随时收回道具，再取最新鼠标方向。消息、心情与情景各有自己的动作进度。
- `src/pet/passage.rs` 保存从窗台到落点的进度。先收好道具或转正，再播放[爬窗动作](../../art/original/character/motion-climb.js)。起步、松爪、屈膝和收尾各自有时间段。根据从窗台到落点的向量调整视线、松爪顺序与对侧后脚的抬起时刻。中途反向沿当前动作退回，同一次出入只选一次脚本。再次双击或右键回岛由 `src/pet/passage/roll.rs` 调用分层蜷身动作，从第一拍起把收身、连续加减速的路程与滚动转角交给同一绘制帧。球心对齐左端洞口，触沿时定向挤压和回弹，保持蜷身缩入。在洞外拖动时，以正常尺寸和原始抓取点独立计算洞口命中。按住进入后 `reach` 驱动快速转背、缩身和拉帘，停在起跳之前。离开时从最近显示的进度反播，指针位置与预览偏移分开。松手仍在洞口才把已显示的进度和转身方向交给 `Entry::Pull`，继续越沿、闭帘、开帘和探头。预览期间不改停靠偏好，不计一次蹴鞠。确认小球缩入或背影淡出已显示后，保持角色不可见，依次合帘、停顿、开帘，再切到 44 DIP 的 `homeRise` 趴窗动作，由小弹大再回稳。原自由活动位置单独保存。`rollHome` 按蜷身半径和路程确定转角，同步送出 `HomeStep` 和转角，绘制跟不上时限制动作领先幅度。通知接管时舍弃排队中的回程画面，解除后从实际显示位置接续。回家与球局、球门、特效、计分相互独立。普通爬窗时，桌面目标距离只延长腾空时间，贴顶时向下绕开主岛，贴底时提前抬脚。
- `src/pet/wander.rs` 收到 `pet_wander` 请求后进入情景演绎。先走到目的地，再从五组 80 段动作中选一段，排除上次的同一姿态。心情和其他情景以轨道和姿态编号共同区分。`Playback::finish_scene` 在片段首次到达末帧时收尾。手动点播回到跟随，自由溜达继续选下一站。
- `src/pet/character/menu.rs` 用同一份 `State` 生成四个互斥的一级菜单及设置页的四个下拉菜单。「跟随鼠标」始终提供表情单选和微动作复选，只在情景演绎或桌面蹴鞠期间提供「恢复跟随」。「消息通知」只有喊话命令，喊话期间禁止再次点播。「桌面蹴鞠」用独立命令控制开局、拖动偏好与积分页。原画目录的 99 个片段分为 12 项微动作、7 段表情、16 段心情和其他 64 段情景。平静使用中性五官，自动表情按互动和静止时长选择。
- `src/pet/scene_menu/mod.rs` 在自由状态下按角色窗口的可见像素判断悬停。五个分类与「对话」共用一圈。对话走独立命令，分类和情景沿用同一份动作目录，按姿态配对 A、B，图标主体和右上角分别转发原有的 `PET_CLIP_FIRST` 系列命令。播完时若已展开下一个分类，只移除选中标记和返回按钮。拖动、惯性、爬窗、桌面蹴鞠、自由溜达和通知接管期间关闭菜单。
- `src/pet/scene_menu/layout.rs` 在当前显示器的工作区内摆放图标，沿角色、分类和情景之间的连线保留可通过的空隙。停留 160 毫秒后弹出分类，移入分类 115 毫秒后展开，切换分类等待 180 毫秒，离开 260 毫秒后收起。时间独立于动画倍速。
- `src/icons/scene.rs` 用 SVG 路径和圆头笔触绘制图标。`src/pet/scene_menu/render.rs` 在序仔和分类的悬停等待期间分批绘制下一组图标，按缩放、明暗和选中状态复用图块。`src/pet/scene_menu/window.rs` 只在激活时创建一个不抢焦点的分层窗口，透明区允许点击穿透，按下和松开命中同一目标才派发命令。关闭时释放窗口和绘制缓存。
- `src/pet/mod.rs` 按显示器缩放提交目标尺寸。趴窗用 44 DIP，爬窗脚本用 72 DIP，完整角色固定按 600 画稿单位对应 72 DIP。心情和情景在四边分别增加 9 和 15 DIP 的透明空间。只在靠近工作区边界时平滑让位。命中、抓点、吸附、通知气泡和保存坐标始终使用核心区域。
- 后台返回画面时一同交付动作进度、步幅、屏幕坐标和绘制尺寸。UI 线程按收到的这一帧定位和调整 DIB，再调用 `UpdateLayeredWindow`。临时演出和自由溜达都不保存临时位置。

#### 分层矢量与内存

- `src/pet/character/engine.rs` 读取内嵌的矢量包，在独立 QuickJS 上下文中执行编译时收集的动作脚本。`nodes.js` 提供脚本用到的本地 SVG 节点操作，`player.js` 对接跟随时钟、单独表情、钻入和点播。脚本不读取消息正文、任意外部代码、浏览器或用户文件。
- [motion-perch.js](../../art/original/character/motion-perch.js) 在 33 个跟随方向、转场与偷看之间复用同一个窗台坐标。颊毛、耳朵和口鼻的位置控制头部朝向及两侧肩腕的透视。前胸按窗台上缘裁切，斜领巾、金铃、弯腕和颊毛依次遮挡。轻点回应按经过的动画时间累加进度，持续一个动画秒。连续轻点仍按原规则切换表情，肩颈回弹期间避免跳回起点。
- [前肢装配](../../art/original/character/motion-feeling-rig.js) 在桌面端按路径交给 `geometry.rs` 批量变换上臂和腕爪的贝塞尔控制点，坐标与动画台一致，取整到小数点后两位。腕口收褶和尾巴沿用原脚本。常规测试逐阶段对照骑行两条计算路径的 SVG 输出，并覆盖负数恰好在两档之间时的舍入。
- `ink.rs` 按弧长和切向匹配毛尖、笔锋、轮廓和脚掌。每帧直接交接数值路径。`paint.rs`、`render.rs`、`composite.rs` 负责渐变、裁切、明度蒙版、叠色和预乘透明度。原生轮廓直接借用当前帧的曲线。对相邻帧重复出现的 SVG 路径，最多复用 64 条几何数据，变换、颜色和遮罩每帧单独计算。常规画面按实际尺寸两倍绘制，四个预乘颜色通道分别在 16 位内做整数插值和取整，再采样成 Windows 使用的 BGRA。
- 洞外长按由 `src/pet/hold.rs` 控制体型，`art/original/character/motion-puffer.js` 按停留与松手计时摆动双腕，驱动吞咽、腹毛起伏和口边气流。松手从最后一帧的吸气相位与尺寸继续。按下期间只收膨胀帧，松手后丢弃仍在排队的吸气帧。放气、压扁、上弹和恢复原尺寸在同一个角色装配中完成。后台较慢且关键姿态尚未显示时，下一次提交暂时保留该姿态。每个保留点有独立的最晚放行时刻，不在消息线程上同步等待。横纵比例随 `Frame` 传给绘制器，姿态采样仍用原始核心尺寸。显示与落点都取绘制完成的同一帧。长按画布超过 256 px 时直接按显示像素栅格化矢量图，恢复后释放大尺寸笔触缓存。按住起步时以每秒 2.5 倍原尺寸的增长率放大，额外速度在约 0.44 秒内衰减至初值的三分之一左右，之后继续减速，趋近四倍、工作区短边和 1024 px 画布三者中的最小限制，预留回弹空间。
- 每个阶段只保留最近一个待处理请求。换动作时解除旧图层的父子循环引用，再装配新动作。脚本堆上限 96 MiB。桌面端按最近使用顺序保留 5 套姿态、20 组曲线采样、32 组毛色边界和 40 组轮廓匹配。情景转身分别缓存七个朝向的两脚和尾巴的横坐标。关闭角色窗口时唤醒并回收两条线程。
- 读取姿态坐标时只需轮廓和边界。静态引用由原生绘制器处理。克隆活动细节和测量部件时才展开脚本节点，最近使用的原画节点树最多保留 48 棵。轮廓点用连续的双精度数值存储，变换、外框和摆尾越界检查在 `geometry.rs` 中计算。
- 笔触和符号首次可见时按当前变换采样。每行仅存首尾有色像素之间的区段及两侧各一个可用的透明邻点。双线性采样仍按原画布坐标取色。缓存按展开尺寸计入 28 MiB 预算，使笔触疏密不影响淘汰顺序和后续采样倍率。每绘制 30 帧，释放超过 90 帧没用到的笔触。放气归位的最后一帧仍复用放大期间的水彩笔触。回到常规姿态时仅淘汰大画布下新生成的高分辨率笔触，普通笔触继续使用。屏幕缩放变化时重置采样缓存。画布尺寸不匹配或连续 15 帧未复用的临时图层会被释放。
- `src/pet/posture/`、`src/pet/atlas.rs` 和 `build/atlas_pack.rs` 用于位图对照和离线烘焙测试。十张过渡图集在测试首次读取时打包，正式构建不读取这些图集。

#### 素材与烘焙

从仓库根目录执行 `python tools/bake_character.py`。工具通过 `tools/build_character_motion.py` 装配 30 张分层 SVG，使用 Playwright 的 Chromium 测量边界，并从动作目录导出菜单、时长及跟随路线。生成的 `assets/character/motion.bin` 采用 `XZV3` 格式。首段单独存放小窗 SVG，主岛首次绘制可直接解压，后面依次为动作数据、矢量图层和水彩笔触。动作数据将每个部件的节点树保存为单独的 JSON 文本，轮廓按横坐标、纵坐标、笔宽、内缩量四项一组排列。`assets/character/actions.json` 同步记录目录和原画摘要。用 `python tools/bake_character.py --check` 校验。修改动作脚本后重新编译，改动原画、路线或菜单时一并再生成数据。网页另用 `python tools/build_character_motion.py` 更新动画台数据。

[SVG 量体页](../../art/original/character/dimensions.html) 将原画布实测记录叠加在裸模上，换算值可导出 CSV。[试配页](../../art/original/character/fitting.html) 分别裁取已定稿的领巾和金铃。下颌与后颈路径遮挡领口，金铃在领巾上方独立定位。母稿更改后需重新测量并核对遮挡路径。两页均不写入程序图集。

[序仔角色素材库](../../art/original/character/index.html) 默认读取[无配饰五视图母稿](../../art/original/character/neutral.svg)。测量用位图、配套提示词及待审穿戴稿在同目录的 `review/` 下。修改母稿后需重新生成桌宠资源。[使用说明](../../art/original/character/README.md) 记录图层、图格坐标和顺序。

[表情对照](../../art/original/character/index.html#expression) 用同一份分层 SVG 显示整身或头部。链接片段 `#heads` 只隐藏躯干和配饰。每个表情的部件均有独立 ID。[正面部件查看](../../art/original/character/index.html#motion) 按 `coords` 保存的中心坐标及单格在母稿中的边长恢复 25 个部件，再按 `zOrder` 从后向前叠加。两个页面按需加载，均不接入运行时。

[活动姿态](../../art/original/character/index.html#actions) 用 [motion-catalog.js](../../art/original/character/motion-catalog.js) 登记模式、起始姿态、路线、片段和时长。跟随、通知和情景共用五条原画轨道，按起点合计 1,788 个条目，分别为跟随鼠标 559、消息通知 26、正面表情与局部动作 75、心情 72、其余情景 1,056。同一微动作在不同姿态上分别登记。选择终点时优先使用指定的有向路线，其他组合由相邻分段串联。圆盘跟随只在审稿页开启，换向时从当前进度折返或到达下一分段边界后改道。桌宠按同一份目录选择分段，鼠标命中和切换时机由桌宠控制。 [桌面蹴鞠](../../art/original/character/index.html#cuju) 用第六条实时轨道，收身幅度、转角、碰壁压缩与入洞大小由物理状态提供，不计入固定片段。

[打包工具](../../tools/build_character_motion.py) 将整姿、身体部件、穿戴和道具分层 SVG 去重，保存图层次序、画面方向、局部变换、渐变、剪裁、笔锋宽度、笔心相对底色边缘的偏移和源文件摘要。沿轮廓法线测量最近一段墨迹，保留圆弧形笔头，避开相邻的毛尖和褶线。运行 `python tools/build_character_motion.py` 更新 `art/derived/character/` 中的 `motion-data.js` 和 `body-index.js`，加 `--check` 可检查同步状态。动画台按需加载本地脚本，用浏览器内置的 `DecompressionStream` 解压。水彩笔触组以独立的 SVG 复用，离线打开无需本地服务。

外圈上方七格的整姿文件为 [outer-up.svg](../../art/original/character/review/outer-up.svg)。27、31 各有独立的头部投影与五官位置，左右方向在局部画布镜像。角色装配时从身体部件母稿取笔触，再按这一整姿文件放置。审稿、桌面和趴窗共用这些静态姿态。

- [motion-rig.js](../../art/original/character/motion-rig.js) 装配部件。水彩缓存保留独立的毛色面及其局部变换。[motion-curves.js](../../art/original/character/motion-curves.js) 按曲率展开手稿，按弧长取样并复用结果。[motion-markings.js](../../art/original/character/motion-markings.js) 让额纹、尾尖、爪色、趾缝和腹毛各自沿同一条边界运动。腮红随原画的镜像方向配对。半侧及伏地的胸腹底色和水彩分别读取，与全侧躯干内的腹毛共用一条变形轮廓。
- 头部 SVG 的 `data-crown` 保存颅顶露边的原始曲线。装配时把这条线放在两只耳朵后方，前层保留耳根的毛流及远耳遮挡笔触。转头中间帧用单一形变轮廓的上沿，静态原画、抖耳和垂耳共用遮挡顺序。
- [motion-shapes.js](../../art/original/character/motion-shapes.js) 沿轮廓对齐笔锋和毛尖，分别控制形变、着地掌面与前后遮挡。端点显示原画，过渡中每个部位只保留一套变形轮廓，前后层交接沿用同一部位的局部裁片。[motion-face.js](../../art/original/character/motion-face.js) 对齐眼角、上睑、虹膜、高光与嘴形。眨眼和切换眼型时按眼角分开上下睑，用正在收拢的眼白裁切虹膜。乳白色眉斑按椭圆的轴向与半径变换，独立调整眉下褶线的深浅。[motion-scarf.js](../../art/original/character/motion-scarf.js) 控制巾角、翻领、绳结和铃孔。
- [motion-paths.js](../../art/original/character/motion-paths.js) 管理有向分段、视线先行、落爪、迈步和偷看。[motion-idle.js](../../art/original/character/motion-idle.js) 处理原地动作。[motion-call.js](../../art/original/character/motion-call.js) 以同一握点驱动前爪和喇叭。[motion-player.js](../../art/original/character/motion-player.js) 把实际时间换算为片段进度，调速保留当前进度，喊话时长单独固定。
- [主岛小窗](../../art/original/character/index.html?item=window#gear) 可点按空窝试开[独立门帘](../../art/original/character/review/island-curtain.svg)或选择探窗方向。`motion-perch.js` 从母稿按绝对坐标读出布面控制点，按桌面端的同一公式绘制开合、飘动和进球后的掀帘。跟随模式的「主岛探窗」按每个方向登记，提供轻点试播、逐帧查看和分层 SVG 导出。正面 00 还可试播[爬出小窗](../../art/original/character/index.html?from=0&clip=climbOut#actions)和[钻回小窗](../../art/original/character/index.html?from=0&clip=climbIn#actions)，可拖动进度并导出独立图层。桌宠使用实际鼠标和轻点事件驱动同样的关节。
- [心情](../../art/original/character/index.html#feelings) 的八个停留姿态由 [motion-feeling-rig.js](../../art/original/character/motion-feeling-rig.js) 按脚底、髋、肩、肘和腕的位置装配。[motion-feelings.js](../../art/original/character/motion-feelings.js) 编排 16 段原地动作和 56 条有向转场。五官复用[表情和微动作](../../art/original/character/index.html#moods)的轨迹，按同一进度并排对照。桌宠的跟随偏好不会覆盖喊话或情景演出，离线原画可独立试配。
- [跟随表情](../../art/original/character/motion-face.js) 借两眼连线校正倾角，单眼时沿用头部朝向。眼、眉斑和泪痕跟随当前姿态的可见侧。鼻头下方和下巴轮廓之间的空间约束动态嘴形。动画台和桌宠共用 [followRig](../../art/original/character/motion-perch.js) 与 [局部动作](../../art/original/character/motion-idle.js)。动画台从当前姿态生成八种表情及十二项微动作，支持完整身形、小窗、保留进度换向、直达地址和分层 SVG 单帧导出。
- [情景演绎](../../art/original/character/index.html#scenes) 的[目录](../../art/original/character/motion-scene-list.js)把心情作为第五组，合计 40 姿态、80 段动作。前四组有 64 段原地动作，另按起点、终点生成 992 个有向组合。分组与姿态编号独立，便于保留动作地址。[装配脚本](../../art/original/character/motion-scene-rig.js)计算表情、握点、肩肘与重心。[行走与低趴](../../art/original/character/motion-scene-travel.js)、[侧背身](../../art/original/character/motion-scene-turn.js)按进出进度与正面衔接。跟随和情景的转身共用部件轮廓与毛色插值。[朝向插值](../../art/original/character/motion-scene-angle.js)处理侧身转背面时颊毛对五官的遮挡。扫地和搬箱时头先行、腰随后、尾根稍晚横过后腰。原地动作按绝对进度计算落点，位移随动作结束归零。
- [日常](../../art/original/character/motion-scene-daily.js)、[居家](../../art/original/character/motion-scene-home.js)、[兴趣与专注](../../art/original/character/motion-scene-interests.js)、[运动](../../art/original/character/motion-scene-sports.js)分别编排手势和道具轨迹。[坐姿](../../art/original/character/motion-scene-seat.js)、[工作及家务](../../art/original/character/motion-scene-tasks.js)、[躺椅和卫浴](../../art/original/character/motion-scene-leisure.js)、[背向动作](../../art/original/character/motion-scene-back.js)、[游泳和骑行](../../art/original/character/motion-scene-active.js)处理不同的受力和遮挡。脚底、跳跃和背后的物件各用独立坐标，手持物与腕爪共用肩部变换。侧身动作先按握点求肘腕，松开后以肩部为参照收爪。直接跳到松手之后时仍先计算同一个松手姿态。 分组由 [情景目录](../../art/original/character/motion-scene-list.js) 指定，与编排脚本独立。分组变化保留姿态编号，用 `tools/bake_character.py` 同步原生目录，`scene_menu_svg_sheet` 同步图标审稿页。
- 盘腿、伸脚和起身时，脚跟的位置由坐姿和站姿共同求出。侧坐、斜躺和离开车座时，膝盖收向腹毛后方，脚背沿一条毛边翻回站姿。出浴时泡沫与木桶前后沿一起下降，按水面高度裁出身体。跑步折返时发带边缘按镜像方向配准，星星与飘带分在头部前后。
- 划水把头和贴伏的呆毛放在前层水纹下，保留耳尖、涟漪和换气泡。抬头时按口鼻高度安排开口，合嘴后下潜。骑行的座面中心为 (240, 397)，中轴为 (310, 426)，曲柄半径为 20，双脚相差半周。起身时髋部抬起，躯干绕髋部前倾，膝点根据髋踝的位置弯曲，手掌始终贴着车把。背身投篮时，右臂下缘沿上臂曲线延伸进背毛，躯干的反向裁切保留身体外侧的笔锋。
- [身体部件](../../art/original/character/index.html#motion)使用 [body-library.js](../../art/original/character/body-library.js) 和 [索引](../../art/derived/character/body-index.js)。[部位表](../../tools/character_body.py)将姿态和部件名映射到 `review/body/` 的 18 张母稿。整姿 SVG 提供画序、外层变换和穿戴。身体取自 `originals` 中各格 `data-binds` 对应的局部笔触，编译时沿 `data-insert` 把腮红、口鼻细节与侧腹毛放回遮罩和原层位，重新测量笔宽。姿态表按编号取件，关节通过 `bodyParts` 取用握爪、肩肘、尾巴和额外腿脚。拼版矩阵、例图、编号与图注都不写进动画图层。
- 修改身体原画或关节动作后运行 `python tools/build_character_body.py`。它读取 A 层，[取样工具](../../tools/character_body_samples.py)通过 Chromium 装配五条原画轨道的原始矢量，记录各起始姿态的部件用法。每段原地动作另取 14 个进度点，核对偷看、折返等动作短暂出现的用件。有可见笔触后才登记回看时刻。比较镜像、朝向、长宽比、肘腕角度与翻掌量后，[拼版工具](../../tools/build_character_body.py)刷新 B 层并打包。B 层的普通转向使用同页引用，关节弯曲使用当前曲线。只用透明度测量可见边界，原画保留水彩路径与编辑图层。加 `--check` 核对拼版、姿态和数据。素材库按 `part`、`bodyMode`、`bodyPose` 和 `bodyFind` 恢复筛选。单帧按当前模式编号取图。
- [分层查看](../../art/original/character/index.html#rig)和[配饰与道具](../../art/original/character/index.html#gear)共用 [motion-library.js](../../art/original/character/motion-library.js)。[道具母稿](../../art/original/character/review/scene-props.svg)只收带 `data-prop` 的 88 件道具、场地和局部动效。道具库按 `props` 取件，用 `usage` 对照实际使用姿态。分层页单看身体部位可打开该部位母稿，组合查看可进入对应姿态的身体部件列表。地址中的 `only=body` 和 `only=props` 分别恢复身体和道具筛选。单独导出时移除未选图层，保留祖先变换和所需的定义。
- [motion-feeling-sheet.js](../../art/original/character/motion-feeling-sheet.js) 按源稿装配静态姿态或指定进度的全身画面。导出转身时直接读取领巾、金铃和眼部的水彩笔触。遮挡正在变化时，拆出前景副本及其局部裁切，重排内部引用，保留渐变、蒙版与笔触分层。心情和情景的缩略图按需缓存为独立 SVG，避免播放时跟着主舞台重绘。分层导出稿由浏览器生成，项目不保存副本。
- 装有 Python Playwright、Chromium、NumPy 和 OpenCV 时，可运行 `python tools/check_character_motion.py --frames` 检查路线、时长、交互、布局、转身时的眼线与毛色边界、眉斑尺寸、起坐时双脚的唯一性、出浴遮挡、松手腕向、发带换向、肩腰与尾根接点、心情和情景缩略图、分组连播、扫帚握点、书脊对齐、投篮臂与背部接缝、篮球穿网、足球与前爪间距、位移复位、餐具和锅柄接触、放扇腕向、撕纸时机、车把与踏板、离座前倾、划水深度和张口时机、表情替换、身体和道具母稿的分类、分件与动作的对应关系、分组和单帧导出、图层筛选、首尾姿态、画面变化和反向拖动。省略 `--frames` 跳过逐条抽帧。

跟随圆盘的中心 00 取平静表情。`followSheets` 定义各组对照顺序和源文件，`showPose` 按原画列号裁格。`review/follow.svg` 的列序为 08、09、01、02。[四脚着地对照](../../art/original/character/index.html#ground) 选中 05，03–07 顺序取自 `ground.svg`，每格 600 × 600。[抬头跟随对照](../../art/original/character/index.html#up) 选中 13，10–16 顺序取自 `review/up.svg`。[外圈侧站与伏地](../../art/original/character/index.html#outer) 选中 21，17–25 顺序取自 `review/outer.svg`，每格 600 × 600。[外圈仰望](../../art/original/character/index.html#outer-up) 选中 29，26–32 顺序取自 `review/outer-up.svg`，每格 600 × 600，对照栏附 25 和 17。所有 480 × 600 的站姿左右各留 60 单位对齐地线。跟随圆盘的 33 个姿态均取自分层 SVG。[分层查看](../../art/original/character/index.html#rig)与动画台共用分层 SVG，位图对照另见[透明拼图](../../art/original/character/README.md#透明拼图)。

[展开姿态圆盘](../../art/original/character/index.html#wheel) 与编号圆盘、对照栏共用 `showPose`，按同一角度排列缩略图。`drawWheel` 在弹窗打开或切换圈层时生成扇区，`inspectZone` 只更新大图，选定后才切换 `activePose`。关闭后清空弹窗图层。

#### 位图对照与烘焙工具

运行 `python tools/export_character_sheets.py` 时，`src/pet/posture/model_sheets.rs` 通过显式导出测试分离绘制层。筛选开关只编译进测试，用线程局部变量隔离其他绘制。导出时会检查边界并逐组校验五层按透明度合成后的预乘通道误差不超过 3/255。输出放在 `art/derived/character/`，程序不读取它们。

素材读取方见《specs/原图清单.md》。应用图标从 `art/original/gongxudao-poses.png` 生成。`tools/bake_bubble.py` 读取 `art/derived/announcement-bubble/announcement-bubble-cutout.png` 生成九切片。以下工具用于位图对照。

| 脚本 | 作用 | 依赖 |
| --- | --- | --- |
| `examples/bake_rig.rs` | 读取 `rig-face-*`、`rig-source-*`、`transition-source-*`、`front-transition-source-*`、`body-transition-source-*` 与 `rig-head-up-inbetweens`，打包 `rig-*` 图集并分离瞳孔遮罩 | 无 |
| `examples/bake_directions.rs` | 读取 `direction-source-0..3`，生成 `gongxudao-compass.png` 与 `gongxudao-compass-eyes.png` | 无 |
| `examples/bake_frames.rs` | 读取 `art/original/gongxudao-poses.png`，生成 `gongxudao-motion.png` | 无 |
| `tools/bake_upper.py` | 生成 `calibrated-rig-*`、`direct-down-body`、`aligned-rig-parts`、`adjacent-turn-*`、`low-turn-back`、`standing-turn-back` 等（含全侧身近侧后腿收细） | NumPy、OpenCV |
| `tools/bake_grounded_middle.py` | 生成 `grounded-middle-transitions.png` | NumPy、OpenCV |
| `tools/bake_half_side.py`、`bake_center_head.py` | 生成半侧身（含近侧后腿加宽）与中心头部过渡图集 | NumPy、OpenCV |
| `tools/refined_grounded_limbs.py`、`rear_leg_rig.py`、`check_rear_leg_rig.py`、`fur_palette.py` | 局部重绘后腿拼装（固定远侧支撑腿、近侧腿轮廓融合、前肢遮罩保护与加粗）、后腿绑定校验与毛色校正 | NumPy、OpenCV |
| `tools/bake_bubble.py` | 读取透明气泡原画，对半透明边缘做描边色去污，定位主体矩形并切出九宫格 9 片（左下角块含尖角、右上角块含领结铃铛）与 `layout.json`，按 0.5 倍写入 `assets/announcement-bubble/` | NumPy、OpenCV、Pillow |

更新 `assets/rig-source-*.png` 或 `assets/rig-face-*.png` 等烘焙源图后运行 `cargo run --release --example bake_rig` 重建图集。

Python 烘焙脚本通过 `tools/paths.py` 解析路径，默认读写 `assets/`；设置环境变量 `GONGXUDAO_ASSETS` 可以把读写目录改到临时副本，用于验证管线而不覆盖已提交素材。依赖版本见 `tools/requirements.txt`：光流结果随 OpenCV 版本变化，版本不同产出的图集不会与已提交素材一致。脚本已在 NumPy 2.x 下跑通，四个脚本产出的 13 张图集里 12 张与已提交素材逐字节一致。

#### 位图对照的素材替换约束

- 25 的身体素材使用 17 的同源左右镜像，统一毛色、毛丝与单只支撑脚轮廓；相关相邻过渡同步使用这份素材。
- 17、25 的毛色校正只调整明暗，保留轮廓、阴影层次、白毛、红领巾与金铃。
- 局部重绘的参考图保存在 `art/original/reference/ground/ground-user-reference-four-legs.png`，重绘结果在 `assets/ground-limbs-refined-right.png`；新原画不直接覆盖 17、25 的整身站姿。
- 侧身比例由 `tools/bake_upper.py` 的 `side_shape` 统一处理。在 192 单位局部画布中，半侧身和全侧身共用收臀曲线，腹侧按转身进度收紧。半侧身另收下腹，全侧身在原收腿曲线中保留小腿厚度。通过 `tools/bake_half_side.py` 的 `pin_contacts` 固定后趾，01↔17 与 09↔25 的迈步段使用实际端点，四个中间画稿随转身变化。按 `direct_down_body()`、`tools/bake_half_side.py`、`tools/bake_grounded_middle.py` 的顺序更新三张图集。
- `tools/refined_grounded_limbs.py` 的 `tucked_torso` 只作用于躯干，臀缘向内最多 3.2 个单位、腹线采样向下最多 4.4 个单位。前腿在高分辨率源图上沿分界向两侧展开，近侧和远侧局部倍率分别为 1.35、1.30，向爪趾渐退。后腿分层保留原有脚掌标定，近侧小腿按 1.18 倍调整并沿原描边收回脚跟，远侧支撑层在初始化时把小腿按 1.15 倍加厚，到脚踝恢复原宽。支撑层在全侧身下趴时固定，半侧身按位置配准站姿和落地后爪，隔离前腿轮廓。
- `chest_key` 用原姿态表的包围盒定位去腿稿第四格的完整胸腹，按后爪高度为腹线留出活动空间。半侧身和全侧身下趴的 `lower_body` 从站姿分离收起的近侧前肢，修补底下的胸毛，用肩点和爪心对齐站姿和落地前肢。前 41% 随肩移动，随后转腕，在 90% 完成翻转。前肢在独立坐标内配准轮廓，远侧前肢在胸后，近侧前肢在胸前。躯干配准领巾结和铃铛。半侧身后脚锁定接触点，全侧身保留固定支撑脚与骨架退步。头颈横向使用整段平滑插值，纵向在进度 8% 后跟进。正面下趴只在第一段配准前爪，接近后脚时解除约束。`tools/check_rear_leg_rig.py` 在左右四条下趴路径中检查爪心周围的描边和浅色毛。
- 喇叭素材 `assets/notification-megaphone.png`（1536×1024）运行时降采样一次后挂到原 rig，不替换整只角色。

### 行为模式

`Controller::update` 仅在跟随时读取鼠标。通知、情景和蹴鞠瞄准共用回正目标，切换模式时重置偷看与扫视计时。跟随表情用独立时钟采样，转身时只替换有对应位置的五官，沿用转场自身的进度。完成转身后重新起拍。消息通知、情景演绎和桌面蹴鞠使用各自的五官与道具。

自由溜达沿用情景演绎。跟随本身没有静止后出发的计时器。路线在当前显示器工作区里选择，给道具预留画布，检查整段路径与主岛的交叠，优先避开最近三个停留点。行走前先转到 17 或 25。[侧身行走](../../art/original/character/motion-scene-travel.js)复用溜达动画的身体、脚掌、手臂、耳尾和配饰。平均每步 5.4 DIP，单步 0.205 动画秒。支撑脚固定，摆动脚从上一个落点走到下一个，窗口沿双脚间的中点移动，起步和收步各留半步。

采到鼠标位移就取消后续行程并恢复跟随。行进中按最后显示的脚位收步，表演中按原路线收道具。原先在岛内的从此处钻回原窗。原先自由活动的停在当前位置。手动点播、拖动、惯性滑行、桌面蹴鞠、隐藏、区域调试和持续通知期间不触发自由溜达。

### 桌面蹴鞠

- 拖动超过 4 DIP 后，`src/island/pet_input.rs` 按 `cuju_auto` 偏好创建本局。菜单命令 225 手动开局或结束，226 切换自动开局，227 打开积分页。手动开局与自动拖动复用一个洞口。消息通知抢占时回收洞口，停止滚动，结束后回到跟随。在原始指针消息中读取 `GetMessagePos` 和 `GetMessageTime`。转发时保留坐标和毫秒时间，按下时开始采样，抬起点也参加移动和阈值判定。用无符号回绕差计算手势内的时间跨度，避免积压消息在同一轮处理时丢失初速度。
- `src/pet/cuju/field.rs` 在工作区四边与四角选点，避开主岛和序仔，跨屏拖动重新选点。`src/pet/cuju/portal.rs` 旋转木窗使窗台朝外，四角使用[扇形原画](../../art/original/character/review/cuju-corner.svg)。门框宽度分别为角色绘图区的 1.4 和 13/12。所有特效层穿透鼠标，随主岛隐藏。
- `src/pet/cuju/feedback.rs` 只接收计分簿本次接受的 `Goal`。质量、分数和碰撞次数分别取自积分页共用的 `grade()`、`points()` 与 `bounces`，碰撞总数不受 10 分加分上限影响。计分签和碎金、叶片、弧光共用[分层原画](../../art/original/character/review/cuju-score.svg)。桌面端编译时嵌入图层并用 `src/pet/caption.rs` 填入本球文字，离线审稿台从 `motion-data.js` 读取同图层的正中示例。
- 飘分与木窗共用 `portal::Layer` 管理两扇独立的鼠标穿透窗口。文字优先放在洞口上方，按工作区和主岛矩形为整段动画留白，只有粒子随洞口转向。计分签生成一次，星芒在前 0.8 秒内消散，停留时跳过合成，第 1.63 秒开始淡出，约 2.05 秒后销毁。主岛隐藏、新消息或新一局会提前收起。回岛与恢复跟随无需等待提示结束。
- `Glide::advance_traced` 在每个物理子步给出连续线段。`src/pet/cuju/ball.rs` 比较首面墙与入洞交点，按较早的事件截断。两面墙同时接触只记一次。按累计距离滚转，压缩时使不透明毛边贴住墙，再反向拉伸、回稳。撞墙短暂停住以显示压缩峰值，等待最多 115 ms。
- 瞄准时锁定 `cuju_difficulty`。开挂、标准、挑战三档直门半宽分别为角色绘图区边长的 0.76、0.62、0.44 倍，角门圆弧半径为 1.15、1.035、0.947 倍。正面在门线上量偏差，贴墙横切或反弹后从侧面滚入也按进入开口的时刻截断，拱顶向场内延伸 0.30 倍并逐渐收窄。角门按线段与四分之一圆的首次交点判定。只在门外掠过、已在洞内向外离开都不会得分。
- [弧线引导](../../src/pet/cuju/assist.rs)只将当前步长映射到位置和切线。离手或反弹后，取当前速度与洞心减球心的向量做点积。点积为负时整段使用普通滑行，直至下次触墙。非负时沿速度切线入弯，曲率逐渐增加再回落到零，沿出弯切线直滚。触墙时丢弃前一段的决定，用实际触点和经过碰撞损耗的反射速度重新判断。与标准档共用力度、路程积分、停稳和碰撞响应。用实际扫过的线段判球，残影沿走过的弧长回采。
- [挑战风标](../../art/original/character/review/cuju-wind.svg)的角度和加速度从同一个 Wind 取值。开局只取一个随机方向，风力按设置锁定，跨屏重新摆球门时保留。每个积分子步前后各施加半步风力。风标随球局收起，不另开动画定时器。
- `src/pet/cuju/effects.rs` 从实际球体绘制四重残影，在 385–1405 DIP/s 区间逐渐增强。每面墙按需分配窄画布，`src/pet/cuju/ink.rs` 读取[撞击分层笔触](../../art/original/character/review/cuju-impact.svg)。撞痕留到停稳或进球，冲击光持续 225 ms。`src/pet/cuju/effects/digits.rs` 仅显示本球碰撞序号，约 830 ms 上浮淡出，最多同时显示四个数字。
- `src/pet/cuju/effects/turf.rs` 沿实际球路按距离错落放置[草簇](../../art/original/character/review/cuju-turf.svg)，间距为 44–56 DIP，高速时拉开间距。每簇独立按出现时间在 530 ms 内淡出，折返不会点亮旧草。每局最多复用 15 个 36 DIP 的透明小画布，停稳、进球和中断时释放。
- `src/pet/cuju/effects/journey.rs` 按连续交付的滚开或回家帧实测方向、速度和路程，复用蹴鞠的四重残影与草簇。前后两个位置必须在同一次滚动中，停住时只推进已有草簇的淡出。搓爪、站立、拉帘和通知不生成新轨迹。
- [实时关节](../../art/original/character/motion-cuju.js) 复用身体毛流、折耳、前爪和卷尾，`cujuRise` 使用 44 DIP 小窗与窗台遮挡。出手首帧就推进位置，收身与位移并行。短球从停下时的收身进度展开，进球先显示球体再缩小，进球时缩入洞口，`Pet::take_goal` 隐藏上一帧并保存回岛状态，`src/pet/cuju/burrow.rs` 在球门处起土 140 毫秒，按真实时间以 1080 DIP/s 从进球点向当前小窗中心前进，到窗边下沉 120 毫秒。按出发时的缩放换算每秒像素数。俯视土脊及碎土沿行进方向绘制，投影按屏幕光向偏移，短土纹按走过的地面间距分段回落。起伏只改变形状。下沉后即销毁临时图层，再起拍 `cujuRise`，新通知可以提前接管。未进球时停稳即销毁洞口，收回滚转并展开。[审稿台](../../art/original/character/cuju-preview.js) 提供直门、角门进球和反弹未进三条慢放示例及分层 SVG 导出。
- `src/services/cuju.rs` 将每次有效发射与对应进球分别追加到 `%LOCALAPPDATA%\Gongxudao\cuju.log`。进球带出手序号、当地显示日期与时间、准度和反弹次数。按出手序号查最近 100 次，保留未进球的分母。清空时先删除积分文件，再重置统计并作废在途序号。读取失败时标明未保存。积分页使用 `LBS_NODATA` 原生虚拟列表。新进球到达时，用户若正在浏览旧记录，则调整顶行以保持原内容。

### 消息通知与举钟

`Pet::announce` 取消自动目的地、手动点播或正在进行的蹴鞠，保留当前脚位并加快收回道具，回正后举起喇叭。喊话期间拒绝切换模式和新点播，允许更改下次跟随的偏好。普通通知结束时回到跟随并重计静止时长。番茄到点期间只允许新系统通知插播，喇叭收回后检查待确认提醒。

`src/pet/alarm.rs` 保存番茄钟的举起幅度与振铃进度。[举钟动作](../../art/original/character/motion-alarm.js) 由肩、肘、握点、脚掌、钟体和双铃共同驱动。每轮 1.8 动画秒，`Frame::inset` 额外留出 5 DIP 以容纳跳起的耳尖。切换喇叭时收起番茄钟并冻结振铃进度，若用户已解除，播完喇叭直接回到跟随。

## 通知

### 通用模型

`src/notify/notifications.rs` 的 `Center` 是与来源无关的消息存储：

- 消息按新到旧存入 `Arc<VecDeque<Message>>`，容量 100。读者克隆共享引用，更新时按需复制。超出时从最旧的已读消息开始淘汰。
- `revision` 标记列表变化，`alert_revision` 标记需要提醒的新消息。`last_system_alert` 单独记录最近的系统提醒版本。同轮收到普通消息不会盖掉系统插播请求。`record_timer()` 只记入消息中心，持续动作由计时器驱动。
- `src/island/notification_window.rs` 的标题行与箭头共用详情开关。展开成功后用消息 ID 标记该条已读，刷新主岛、消息计数和圆点。仅打开窗口、滚动、收起详情或刷新列表不改变阅读状态。
- 系统通知以 `ID + 创建时间` 组合键去重，避免 ID 复用造成误去重；`known_system` 与 `system_read` 记录已见与已读状态，容量截断在新增之前完成，避免超容量快照反复产生新 ID。
- `Announcement` 在角色落脚转正后开始。举起和放下喇叭各用 0.5 动画秒，气泡停留 3.2 秒真实时间。倍速变化保留当前阶段和手腕位置。

### 消息来源登记

`src/notify/sources.rs` 登记消息来源，Windows 系统通知只是其中一种：

- `SOURCES` 按顺序给出每个来源的标识与名称；设置页按这个顺序逐行显示，左侧是名称，右侧是授权开关。
- 每个来源占用两个控件 ID：先是授权开关，再是状态行，从 `SOURCE_CONTROL_BASE` 起两两一组。来源增减只改登记表，页面结构不变。
- 接收状态存在来源登记表里：Windows 来源由 `system_notifications.rs` 的控制器在开始同步与停止同步时写入；主岛每帧比对状态位，变化时重绘开关。
- `src/notify/` 内部的引用方向是 `notifications.rs`（消息存储）← `sources.rs`（来源登记）← `system_notifications.rs`（Windows 来源），符合《specs/文件管理.md》的分层要求。

### 系统通知来源

`src/notify/system_notifications.rs` 使用 `UserNotificationListener`：

- 所有阻塞的 WinRT 调用在可取消的后台 worker 中执行，不在角色渲染或 UI 线程等待。
- 后台约每秒同步一次，取到快照后投递 `SYSTEM_NOTICES_READY`，主线程接收后立即处理。定时器和菜单返回时也检查待处理快照。首次同步和普通内容变更不会触发新消息提醒。
- 授权只在用户打开该来源的授权开关时由 UI 线程申请；快照带 `complete` 与 `skipped` 标记，不完整时不会清空既有列表。
- 共序岛自身的通知不回灌，避免提醒循环。
- 触发与内容层只决定何时提交请求、提交什么内容，不为每个来源各写一套角色动作、弹窗和恢复跟随逻辑。
- 真实 Windows 测试通知由独立临时测试来源产生，只清理自身通知与快捷方式，不清除其他应用通知。

### 界面

`src/island/notification_window.rs` 按版本更新可见列表。已读操作只重绘计数和对应行，展开只增删当前详情需要的行。用正文 `EDIT` 的实际换行数和字体高度计算内容高度，超出系统 255 px 单行上限时分为连续几行，共用一个消息编号。滚动条属于列表。展开中有新消息到达时，保留阅读位置相对标题的偏移，折叠后清除正文控件内容。 标题按下与抬起核对同一消息 ID。展开后按客户区高度和实际详情高度计算仍能容纳的前置行数，保留尽可能多的上下文。

`src/island/bubble.rs` 负责喊话气泡，使用独立透明分层窗口（`GongxudaoAnnouncementBubble`，宿主为主岛），截图时与主岛、序仔分层窗口、设置窗口一起隐藏，完成后恢复先前显示状态，退出时清理。钻入状态下喊话期间，角色层临时改为 72 DIP 完整绘制并停靠到主岛旁，结束后回到原来的小窗；持久状态、自由位置与主岛布局不变。

- 素材：`art/derived/announcement-bubble/announcement-bubble-cutout.png` 是一整张带尖角与对角铃铛的透明气泡原画，经 `tools/bake_bubble.py` 生成 `assets/announcement-bubble/` 的九宫格 `body-top-left`、`body-top`、`body-top-right`、`body-left`、`body-center`、`body-right`、`body-bottom-left`、`body-bottom`、`body-bottom-right` 与布局元数据 `layout.json`（`body_height = 746`、`top_margin = 9`），由 `include_bytes!` / `include_str!` 嵌入并在首次显示时解码为预乘 BGRA。烘焙脚本在原画中定位主体矩形，按主体高度上下各 34%、左右各 42% 取奶油内部切线（源像素列 `1168/1797/3673/4319`、行 `660/1186/1663/2376`）切成九格，并校验珊瑚红/金色铃铛像素全部位于右上角块、尖角像素全部位于左下角块且不越过底边条；九片按 0.5 倍写入主素材（96 DPI 下左/右列宽约 24 DIP、上行高约 20 DIP、下行高约 27 DIP）。运行时以 `BODY_BASE_DIP = 56` 对齐主体高度换算固定列宽与行高（`Grid` 取九片解码后的主尺寸），四角角块、四边条与中心按目标尺寸做面积平均重采样；只有中列与中行参与伸缩，尖角和铃铛固定在角块内不变形。
- 排版：文本用 GDI 字体（Microsoft YaHei UI 14 DIP、600 字重）和 `DrawTextW` 白字蒙版测量与绘制，颜色固定为深青色（适配奶油纸面与深浅主题）；`MAX_TEXT_WIDTH = 240 DIP` 内自动换行，左右文本内边距 `HPAD = 16 DIP`，最小中心宽 `MIN_CENTER_WIDTH = 24 DIP`；气泡总宽 = `max(文字宽 + 2*HPAD, 左右列宽 + MIN_CENTER_WIDTH)`，总高 = 上行高 + 文字高 + 下行高，中列宽 = 总宽 − 左右列宽，中行高 = 文字高；文字画在上下固定行之间的中行并水平居中。左右列宽按朝向互换，左侧放置时对整张气泡位图做 `Canvas::flip_horizontal`（尖角与铃铛对角互换），文字仍正常从左到右绘制。
- 定位与跟随：`notification_frame` 每帧读取序仔窗口矩形和该矩形所在显示器工作区，调用 `bubble.update(visible, pet_rect, work)`。`place` 优先把气泡窗口放在序仔右侧（窗口左缘与序仔右缘留 `PET_GAP = 2 DIP`，原图左下尖角贴近序仔、右上铃铛在对角），右侧放不下改放左侧（窗口右缘与序仔左缘留同样间隙，整张镜像后右下尖角指向序仔、左上铃铛在对角），两侧都放不下时选空间较大的一侧并钳制进工作区；气泡主体（按 `layout.json` 的 `body_height` 与 `top_margin` 换算，不含尾尖与窗口透明边）垂直中心对齐序仔窗口高度的 38% 后钳制在工作区内。窗口位图缓存按 (DPI, 尖角朝向) 复用，位置未变化时跳过 `UpdateLayeredWindow`。

USER32 把列表框行高存放在一个字节里：`LB_SETITEMHEIGHT` 传入超过 255 像素的值会返回 `LB_ERR`（`ERROR_INVALID_PARAMETER`），`WM_MEASUREITEM` 给出的高度按 256 取模（1444 变成 164）。因此一张卡片由 `split_card` 切成若干连续的行：首行放标题，其余行均分正文，每行都不超过 255 像素；这些行共用同一个消息 id，绘制时后续行只铺正文底色，标题与按钮只画在首行。详情框按首行标题下沿到末行下沿铺满整张卡片，列表滚动时同步重新定位。

## 剪贴板

- `src/services/clipboard/mod.rs` 负责剪贴板监听、读取解析、历史存储与本地持久化：
  - 后台线程创建 `HWND_MESSAGE` 消息窗并调用 `AddClipboardFormatListener`，收到 `WM_CLIPBOARDUPDATE` 后检查监听开关与自身写回序号（`GetClipboardSequenceNumber` 等于上次写回后的序号时忽略），再重试打开剪贴板读取；有变化时向主岛投递 `CLIPBOARD_CHANGED`。
  - 记录前检查排除标记：存在 `ExcludeClipboardContentFromMonitorProcessing` 格式或 `CanIncludeClipboardHistory` 为 0 时跳过；文字读 `CF_UNICODETEXT`，空白或超过 `MAX_TEXT_CHARS = 20_000` 字符跳过；图片依次尝试 `CF_DIBV5`、`PNG` 与 `CF_DIB`，解析为 RGBA 后跳过非法、单边超过 `MAX_IMAGE_SIDE = 10_000` 或总像素超过 `MAX_IMAGE_PIXELS = 24_000_000` 的图片。
  - 图片以 PNG 编码写入 `%LOCALAPPDATA%\Gongxudao\clipboard\img-<id>.png`，索引 `index.json` 由 `serde_json` 保存（文字内联）；每次变更先写同目录临时文件再原子替换，并清理未被索引引用的图片文件。容量为文字 100 条、图片 30 张、总字节 50MB，超出按时间从旧到新淘汰；重复内容只移到最前，不新增条目；图片编码后超过 20MB 的跳过。
  - `History` 用写锁顺序处理加载、去重和原子提交，在另一个短锁内发布 `Snapshot`。主岛、面板、复制入口只读取已发布的 `Arc<[Entry]>`，不等待磁盘或图片解码。自身写回与监听读取继续由 `WRITE_GATE` 串行化。新记录写盘失败时保留在内存，删除或清空的索引写入失败时恢复先前记录。只清理匹配 `img-<数字>.png` 的未引用文件，清理失败和未提交索引分开提示。
  - `src/services/clipboard/images.rs` 将原图和索引都保存成功后，历史中只保留文件路径、长度、内容摘要和等比缩略图。原图保存失败时留在内存中，下次更新索引时重试。去重先比较长度和摘要，再核对完整字节。容量继续按原始 PNG 字节数计算。
  - 重启时按行解码本应用保存的 RGBA8 图片，缩略图最大 192 × 128 像素，按预乘透明度双线性采样。写回时按需读取选中原图并校验，丢失或变化时保留系统剪贴板原内容。两种 DIB 格式共用一次像素翻转和通道变换，各自附加格式头后交给系统。
- `src/island/clipboard_window.rs` 使用「文本」「图片」分段控件。文本按 58 DIP 等高行排布。图片由 `src/island/clipboard_window/grid.rs` 按图片列表的实际行宽分成四列。横纵间距均为 5 DIP，格角半径 7 DIP。按列边界分摊取整误差，避免固定边长额外占用两侧空间。绘制和命中共用圆角区域与右上角删除区域。选择与浏览位置按条目 ID 保留，原生列表负责整行滚动。`src/island/clipboard_window/preview.rs` 在停留后显示独立、不激活的预览窗，在工作区内避开整个剪贴板面板。首次悬停 280 ms 后显示大图。卡片固定位置和尺寸，跨格与滚动仅切换图像、原始尺寸与字节数。连续浏览期间共用一个后台解码线程，队列只保留最新请求。已过期的本机 PNG 在逐行采样时终止，独立结果通道隔离过期帧。离开整个宫格时回收。单击或 Enter 写回，Delete 或「×」删除单条。隐藏时按版本延后同步。

## 信息与服务

### 时钟与日历

- `src/services/calendar.rs` 使用 MIT 开源库 `tyme4rs` 离线计算农历、传统节日与二十四节气，按公历日期缓存，不进入角色每帧渲染循环。查询范围 1901–2100 年，超出范围保留公历时钟并提示农历暂不可用。
- 日历以所选时区当前显示的公历日为准，不显示交节时分。下行按「大雪→3天→冬至」拆为五段，仅名称使用各自图标的强调色，箭头、数字与一般文字在暗色主题用白色，浅色主题用深色。节气或节日当天改为「当天是…」，测量与绘制使用同一份分段。`CalendarInfo::emblem()` 优先取当天节日名，平日取当前节气。
- 时区转换在 `src/config/settings.rs`：枚举 `EnumDynamicTimeZoneInformation` 得到可选时区，使用 `SystemTimeToTzSpecificLocalTimeEx` 按地区规则处理夏令时，不修改系统时区。
- 启动时在显示窗口和启动帧时钟之前先解析当天日历，避免首次使用的日历计算卡住第一帧。

### 岁时小贴士与番茄时钟

- `src/island/information.rs` 让绘制、点击和浮窗定位共用农历及节气提示、时分秒、天气、消息和剪贴板的实测列宽。按下只记录一个目标，移动超过阈值即转为拖动，松手时不打开窗口。公历与间隙可拖动主岛，门洞独立收放。
- `src/island/time_cards/` 按需创建一扇原生工具窗口。主岛动作 208 与 209 切换岁时卡和番茄时钟。卡片随主岛翻转和避让屏幕边界，截图时隐藏，支持 Esc、键盘和可编辑的时长输入。倒计时环由 `src/icons/time_cards.rs` 按尺寸绘制，不加载外部图片。
- `src/icons/time_cards/almanac.rs` 以名称对应 24 个节气与 13 个传统节日。`src/icons/time_cards/almanac/scenery.rs` 在 112 单位圆窗内绘制天空、远山和水岸，按各自重心将前景叠在窗沿外。主岛与 22 DIP 目录使用简化构图，48、66 DIP 首页卡片和 110 DIP 详情加上物候、器物细节，底色随控件状态绘制。
- `src/services/calendar/guide.rs` 以所选时区的公历日为基准，按节气和农历节日两条时间线取日期。传统节日按当年的实际日期排序，处理清明与上巳的先后、同日、闰月和除夕跨年。首页保留当前节气，今天另有不同节日时增加今日卡片。再比较严格晚于今天的两类日期，展示最早的一项。清明、冬至同日同名，交节当天用节日图案与合并说明，次日恢复节气，两个目录分别保留独立图案。跨年时按真实日期进入下一年。介绍与建议保存在 `src/services/calendar/guide/stories.rs`，离线可读。节气含义参考[中国农业博物馆](https://www.ciae.com.cn/list/zh/solar.html)和[香港天文台](https://www.weather.gov.hk/sc/gts/time/24solarterms.htm)，节俗核对[中国非物质文化遗产网](https://www.ihchina.cn/project_details/10144)、[福州档案信息网](https://daj.fuzhou.gov.cn/zz/wszt/tslm/msfq/202304/t20230407_4581710.htm)等资料。
- `src/services/pomodoro.rs` 用 `Instant` 截止时间和暂停时长表示进度。`State::sample` 向主岛同步计时卡片的剩余整秒数。只有倒计时显示的秒数改变时才重绘进度区域。收起卡片或切换视图时仍检查到期，到期只结算一次，`State::Ringing(Phase)` 持有待切换的阶段，确认后才进入下一段待机。时长按专注、短休息、长休息的顺序存入 `pomodoro_minutes`，缺失或无效的单项独立回退。进度和轮次仅在本次运行内保留。
- 开始、重置或解除到点提醒时，若倒计时显示状态有变化，用 `RELAYOUT` 重新计算可见岛宽、浮窗锚点和点击区域。暂停、继续和跳秒时只更新绘制。主时钟与倒计时各自按数字字形墨迹计算基线，用最宽的数字组合定宽。主时钟保持原有的主色和次色，只有倒计时使用 `phase_color`。首次启动每段时先更新状态和按钮再收起卡片。番茄和倒计时与主时钟共用 `OPEN_POMODORO`。
- `src/island/alarm.rs` 在到点时取消拖拽并锁定序仔。单击番茄区在双击等待期后开关卡片。双击番茄或序仔按同一目标、消息时间戳和系统双击范围识别。双击和卡片的「关闭提醒」共用 `dismiss_alarm()`，单纯收起卡片或标已读不解除提醒。

### 天气与定位

- `src/services/weather.rs`：UI 线程初始化 WinRT 公寓（`Apartment::ui`），网络与定位在后台线程执行，带超时与取消检查，不阻塞角色逐帧渲染。
- 定位使用 Windows 定位 API，首次授权必须由前台界面发起；程序不修改系统隐私开关，没有定位数据或未授权时返回明确错误，不使用 IP 推测位置。
- 天气请求通过 HTTPS 发送给 Open-Meteo，只携带两位小数的经纬度，不落盘保存坐标或位置历史。请求除当前实况外同时取 `daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,wind_speed_10m_max` 与 `forecast_days=7`，`timeformat=unixtime`，按定位地点的日期切分「今天」与后续 6 天。
- `src/services/geocode.rs`：把同一组两位小数经纬度通过 HTTPS 发给 BigDataCloud 的 `reverse-geocode-client`（无需 API Key），只取 `city`，缺失时退回 `principalSubdivision`，再缺失则不返回地名。失败或超时不影响天气本身，`View.place` 保持为空。
- `View` 除图标与陈旧标记外，还携带 `compact`（主岛状态板显示的天气文字与温度，不含城市名）、`place`、`coordinates` 与 `daily`（每天的星期、图标、天气名、高低温、降水概率与最大风速）；`place` 与 `coordinates` 只供天气卡片显示地点，刷新失败时保留上一次成功数据并标记待更新。
- `src/island/weather_window.rs` 按主岛天气列和显示器工作区定位。卡片用 `WS_EX_NOACTIVATE`，不抢键盘焦点。`weather::view()` 返回共享的 `Arc<View>`，卡片与设置页用弱引用识别更新。`Current` 提供实况温度、体感、风速及湿度。动画期间只让 44 DIP 实况图标和 22 DIP 预报图标失效。同帧相同的预报图标只绘制一次。窗口被遮挡后再露出时按实际更新区补画文字。
- `src/island/information.rs` 的天气列宽度按「天气文字 + 温度」的实际文字宽度自适应，长天气文字与负温度不被固定宽度截断。
- `src/icons/weather_icon.rs` 按天气代码与昼夜标识本地绘制彩色图标，按主题、尺寸、状态与当前相位渲染单帧，不做静态缓存；不依赖表情字体、不下载图片、不进入宠物每帧绘制，由图标动画节拍触发重绘。

### 蓝牙设备

- `src/services/bluetooth.rs`：连接状态取自 Windows 蓝牙设备接口（AEP），电量取自设备属性（PnP）；同一设备的多服务节点（耳机音频、免提等）合并为一条记录。不配对、不主动连接、不修改蓝牙开关，也不启动 PowerShell。
- 后台每 60 秒刷新，设备变化时重查；读取失败保留旧列表并标记未更新，成功后移除已不存在的设备。设备标识仅用于本次内存查询，不写入文件。
- 未连接设备不展示缓存电量；已连接但未上报有效电量的设备显示「未提供电量」；合法的 0% 不当作未知，超过 100 的值不当作有效电量。
- `src/services/battery_badge.rs` 负责设备快照、`meter` 电量标签与分级颜色，以及设备类别图标的透明预乘 BGRA 缓存（按边长、类别、陈旧状态与主题做有界缓存）；不再绘制电池图形，独立于宠物每帧动画。设备行容量计算与无背景绘制在 `src/island/device_shelf.rs`。

### 序仔对话、定时任务与本机工具

- [代理适配](../../src/services/agent/provider.rs)按已知的可执行程序、npm 包入口、本机安装登记和桌面套件随附的 CLI 检测。只查路径与包结构，不在检测时执行启动脚本、登录或安装软件。区分可用入口和仅安装了桌面端的程序。`GONGXUDAO_CODEX_EXE` 和 `GONGXUDAO_AGENT_EXE` 指向可信的绝对 EXE 路径。 首次打开设置、对话和点按「重新检测」时共用后台检测请求。完成后通过 `AGENT_READY` 唤醒主线程，按稳定键刷新下拉选项，保留正在编辑的文字。显式 `provider_list` 仍返回本次检测的结果。
- [Windows 入口检测](../../src/services/agent/installed.rs)查找发布的命令名、npm 入口、Windows 当前用户和计算机安装记录。DeepSeek Harness 桌面版从 dsh 所在位置校验运行时与资源包，通过该程序的 Node 入口运行 headless。WorkBuddy 按数字版本号降序查找配套 CLI，优先用配套 Node。只有 mcode-tools 的 MiniMax 桌面端不接受任务。代理选择和定时任务用稳定键保存，不向新选择的代理附带另一服务的历史。
- [执行器](../../src/services/agent/mod.rs)使用独立请求目录、文件流与 Windows 作业对象。每步最长 180 秒，整个请求最多 14 次调用。普通聊天没有图片文件。主屏图像最长边为 1600 像素，截图与输入时隐藏共序岛窗口。直接执行前核对屏幕尺寸、外部窗口、点击区域、焦点和按键状态，目标变化、用户停止或 Windows 拒绝输入时中止。工具分发和桌面输入均不进入模态确认循环。
- [消息协议](../../src/services/agent/dialogue.rs)按本次范围生成提示词，只有完整的单个工具对象可以触发操作。对话与定时任务在执行前重复校验工具名和参数，当前任务只能用自己勾选的键。输入材料视为数据。任务可用静默结果，只做表演时不让文字通知抢占动作。
- [助手控制器](../../src/island/assistant/mod.rs)在 UI 线程处理工具，后台代理只通过通道返回结果。右键菜单和第六枚悬停按钮共用对话入口。洞外双击滚去卖萌，途中及表演结束后 6 秒内再双击低头搓爪回岛。洞外按住 560 毫秒进入 `src/pet/hold.rs` 控制的放大与弹性回缩，保持鼠标捕获到抬起，取消时清除待判的点击。番茄到点双击优先解除提醒。序仔回复单独记入消息中心，使用[信笺](../../art/original/character/review/island-letter.svg)和[双爪捧信动作](../../art/original/character/motion-letter.js)。系统通知使用喇叭，番茄持续提醒优先于新回信。
- [对话信笺](../../src/island/assistant/chat.rs)按窗口 DPI 和主题缓存手绘日夜林景，捧信角色来自原动画，首次后台装配，收起时释放大幅背景。[消息气泡](../../src/island/assistant/chat/transcript.rs)按实际文本行高定位，保留可复制的只读编辑控件。长回复只移动可见行，滚动位置不受输入框焦点影响。
- [计划配置](../../src/config/assistant.rs)保存到 `%LOCALAPPDATA%\Gongxudao\assistant.json`。任务按 id 管理，含名称、时间、代理、提示词、勾选工具键、开关及最近状态。首次提供五条关闭的示例。每日和仅下次按主岛时区匹配分钟，间隔按 UTC 秒数越过漏掉的周期。领取和保存成功后才启动代理。鼠标静止每段只触发一次，移动时取消待办及尚在运行的闲时请求。
- [命令行](../../src/cli/main.rs)与 [MCP](../../src/cli/mcp.rs) 复用[工具目录](../../src/services/tools.rs)。本机管道禁止远程连接，双方检查实际进程及同目录程序路径，设置长度上限，只将唤醒消息投给 UI。主程序不开放网络端口。命令行用 `gxd guide` 读取说明，`gxd tools` 输出名称和 JSON Schema，`gxd mcp` 通过标准输入输出服务客户端。

## 图标与设置

### 图标

- `src/icons/mod.rs` 提供图标动画节拍：`ANIMATION_FPS = 15`，`frame_index()` 取单调时钟经过的节拍序号，`seconds_at(frame)` 换算成秒，`seconds_now()` 取当前秒数；测试与预览用显式相位调用绘制函数。
- `src/icons/time_cards.rs` 在 24 DIP 画布内分开绘制果实与叶冠，运行时每 2.4 秒循环一次，暂停时固定姿态并画出双竖线。到点后番茄与「00:00」以 15 帧/秒的图标节拍持续跳动，点击范围保持不变。计时独立于序仔的播放速度。
- `src/icons/island_icons.rs` 是功能图标的统一绘制层：`palette(light)` 提供暖金、雾蓝、青玉、珊瑚、珊瑚暗部等语义色，`mix` 混合颜色，`rounded`、`ellipse`、`stroke` 计算圆角矩形、椭圆与圆头折线距离，`render(side, light, muted, draw)` 在 24 单位设计画布上按覆盖率合成剪影（支持闭包内按像素取色，用于流动渐变与淡入淡出）并按 `side` 像素等比缩放，`blit` 写入设备上下文。
- `megaphone_texture(side, light, unread, seconds)` 与 `draw_megaphone` 绘制消息喇叭：用 `stroke` 组合手绘小写 `z`／`a`／`b`／`c` 笔画并加同色系深色描边，字母沿喇叭口向右上方飘出并淡入淡出：空闲时只保留单个 `z` 字，未读时三枚 `a`／`b`／`c` 按相位错开；喇叭本体按空闲／未读切换青绿／珊瑚红，并用 `inv_rotate` 绕 `TILT_PIVOT_X = 8`、`TILT_PIVOT_Y = 11.7` 作整体刚体旋转：空闲时略向下并以 `SLEEP_PERIOD = 6.4` 秒慢速循环飘出单个 `z` 字，未读时略向上并以 `UNREAD_PERIOD = 2.0` 秒循环飘出 `a`／`b`／`c` 字，飘字起点同步取旋转后的喇叭口位置，两种状态都在旋转基线上轻摆。主岛消息图标与天气图标显示边长 `SIDE = 24`、顶边 `TOP = 4`，位于右侧单行状态板并共用垂直中线，图形路径仍按 24 单位设计坐标（`CANVAS`）等比缩放到 `SIDE`；设备类别图标由 `battery_badge::device_texture` 以 14 DIP 输出透明预乘 BGRA，供设备行分层窗口合成。
- `src/icons/weather_icon.rs` 复用 `island_icons` 的 `render`、`palette`、`rounded`、`mix`、`ellipse`、`stroke` 与 `blit`；每个天气类型按自己的周期把秒数归一化为循环相位，`texture_at(side, icon, muted, light, seconds)` 渲染单帧且每帧按相位直接重算，`draw(dc, dpi, x, y, size, icon, muted, seconds)` 在指定 DIP 位置 Blit；主岛 24 DIP、天气卡片当前 44 DIP 与预报 22 DIP、设置页 32 DIP 共用同一套路径与动画。
- `src/services/battery_badge.rs` 只描述设备类别形状并直接输出带 alpha 的预乘像素，保持有界缓存，不参与动画。
- 图标不增加角色图集，天气与消息图标不进入序仔逐帧动画；百分比、点击范围与图形边界独立处理。

### 设置与主题

- `src/config/settings.rs`：配置保存在 `%LOCALAPPDATA%\Gongxudao\settings.ini`，逐行解析键值并对每个字段独立回退默认值；`save_to` 先写临时文件再 `persist`，避免写坏配置。可选倍速来自 `SPEEDS`，时区来自系统枚举。序仔状态保存为 `pet_free`，收放状态保存为 `island_collapsed`（缺省展开），不再读写旧位置键 `pet_slot`。自由活动位置保存为成对的 `pet_x`、`pet_y`（`config::dock::PetPosition`）；任一坐标无效或缺失时位置回退为空，其余字段仍独立生效。拖拽惯性参数保存为 `drag_strength`、`drag_damping`、`drag_restitution`：`drag_strength` 只接受 `DRAG_STRENGTHS`（0–2.00，默认 1.00，0 表示松手即停）中的档位；`drag_damping` 经 `parse_drag_damping` 只接受不小于 0 的 `u32` 整数（单位 DIP/s²，默认 2000，0 表示不减速）；`drag_restitution` 经 `parse_drag_restitution` 只接受 0–100 的 `u8` 整数（单位 %，默认 75，100 表示完全弹性碰撞）。无效或缺失的值各自回退默认，不影响其他设置。`cuju_auto` 控制拖动时是否布置球门，缺省开启。`cuju_difficulty` 保存进球难度，缺省标准。`cuju_wind` 是 0–4000 DIP/s² 的整数，默认 720。`pomodoro_minutes` 保存专注、短休息和长休息的分钟数，缺省为 25、5、15。剪贴板监听开关保存为 `clipboard_enabled`（默认 `true`，仅 `true` 时开启）。
- `src/config/follow.rs` 的 `follow_face` 保存固定表情编号 0–7，省略时自动。`follow_micro_off` 保存逗号分隔的关闭项素材键。忽略未知键和重复键，旧配置默认全开。两项各自回退，保存失败时不改正在使用的偏好。
- `src/config/theme.rs`：调色板与 `Choice`（亮浅色、暗深色、跟随系统），`Monitor` 监视 Windows 应用颜色模式并在 `WM_TIMER` 中触发主题刷新。
- `src/island/panel.rs` 统一设置、天气、消息、剪贴板和时间卡片的明暗层次、字体、圆角、操作反馈、列表布局与局部缓冲。设置保留系统标题栏和窗口操作。非空列表由原生控件自己重绘，父窗口按裁剪区绘制外围。高度不足一行时保留可用区域，其他情况按物理像素安排整行。
- `src/island/settings_window.rs` 管理导航、控件和输入，`src/island/settings_window/content.rs` 负责统一布局和绘制。首次打开只排版当前页。切换分类时按需排版新页，保留旧页控件和编辑状态。窗口大小或 DPI 改变时重新计算当前页，其余页面下次打开再计算。切页时重绘原、新导航项与正文，重复点当前页直接返回。DPI 变化才替换共享字体。时钟仅在对应页面刷新数字，天气仅在页面可见且窗口未最小化时刷新图标。蓝牙设备列表沿用设备类别图标与电量分级，设备快照未变时保留原列表。 `src/island/settings_window/scores.rs` 在进入积分页、可见数据修订号改变时更新统计与列表。滚动中只绘制可见行，空状态按剩余空间居中。点击清空直接清除记录，仍能恢复时同一按钮提供撤销。
- `src/island/settings_window/preview.rs` 在首次查看主题时后台合成木窗和趴窗姿态，直接使用程序的矢量原稿。预览在本地绘制昼夜山景和小型状态栏，不改全局主题。消息喇叭按帧计算各飘字的位置和色彩，只在笔画覆盖范围内计算轮廓。
- 倍速、代理和拖拽力度采用原生下拉框。阻尼、挑战风力和恢复系数在失焦、回车、关闭或 Esc 时校验，非法输入回退到上次保存值。主题可由预览卡片、下拉框或右键菜单切换。剪贴板页显示监听开关、容量和清空操作。
- 修改后立即生效并写入配置，没有主题配置时默认暗深色。`island::run` 处理 `--settings`、`--quit` 和已有实例复用。`src/main.rs` 中的 `region_debug_enabled` 读取 `--debug-regions`。

## 性能

在隔离主岛上运行 `native_home_toggle`。模拟洞外长按约 4.25 秒后松手。96 DPI 下窗口宽度是 72 → 200 → 72 px，216 DPI 下是 162 → 450 → 162 px。按实际显示的画面检查放气、压扁、上弹、恢复原尺寸和原坐标。洞内长按 5 秒保持趴窗与原尺寸。后台同时编译时，两次松手到归位分别经过约 0.74 秒和 1.03 秒。此项每拍固定推进约 16 毫秒，实际用时还包含线程排队和绘制，不能当作常规桌面时延。另用七种交付间隔和不同起始偏移复测，最慢每十拍接收一次成图，仍能按序显示上述四个阶段。完全没有新画面时也会退出放大状态。

本机运行 `python tools/build_character_motion.py --check`，分层 SVG 去重后得到 42 组基础姿态和 344 个矢量部件。40 个情景姿态（含八种心情）由基础原画、局部图层和关节参数装配。情景缩略图首次选择分类后逐张创建，切换分类后可以复用。

本机用 Playwright 的无头 Chromium 149 打开离线动画台，窗口 1366 × 820，设备像素比 1，速度 1×。每项都从独立地址进入，等本组缩略图解码后，先预热 24 帧，再连续 90 次在相邻的 `requestAnimationFrame` 回调之间调用 `player.seek`，等步长走完整段。下表单位为毫秒。求帧耗时包含进度条和 SVG 属性更新，刷新间隔还受浏览器绘制及调度影响。

| 动画 | 求帧中位数 | 求帧第 95 百分位 | 刷新间隔中位数 | 刷新间隔第 95 百分位 |
| --- | ---: | ---: | ---: | ---: |
| 跟随 00 → 01 | 3.4 | 4.1 | 33.3 | 50.1 |
| 跟随 01 → 17 | 3.6 | 5.2 | 33.4 | 66.7 |
| 左右扫地 | 4.2 | 5.1 | 33.3 | 50.1 |
| 抱箱挪步 | 3.0 | 4.2 | 33.3 | 49.9 |
| 抬头换气 | 1.1 | 2.5 | 16.7 | 33.4 |
| 站起来加速 | 1.4 | 1.7 | 33.2 | 33.4 |
| 背身投篮 | 2.7 | 5.4 | 33.3 | 66.6 |
| 表情和微动作 恐 → 乐 | 1.3 | 2.2 | 33.4 | 50.0 |
| 心情 恐 → 悲 | 2.1 | 2.8 | 33.3 | 50.0 |
| 泡澡 → 溜达 | 2.7 | 3.5 | 33.3 | 50.0 |
| 大步往返 | 0.4 | 3.9 | 33.3 | 50.0 |
| 打游戏 → 溜达 | 1.6 | 3.1 | 33.3 | 50.0 |

这些数据只覆盖动画台已装配好的单个片段。首次解析、导出和跨段装配未计入。比较心情单人和并排对照时，应单独记录各自的间隔与求帧耗时。桌宠与动画台共用动作计算脚本，独立测量桌面绘制和交付间隔。

位图对照工具的四脚着地前爪连续性检查采用 192×192 身体图集，在半侧身与全侧身左右四条路径各取 5 帧。以爪心为中心取 20×18 像素，检查不透明的深色描边及浅色爪心在 20 个采样窗口中是否同时存在。该检查只验证前爪局部可见性，不代表运行时帧率。

### 实现

- `src/pet/performance.rs` 使用高精度单次等待定时器与 `MsgWaitForMultipleObjectsEx` 共同等待 UI 消息，以固定截止时间调度约 60 次／秒绘制；忙碌或休眠恢复时跳过过期的调度时刻，避免积压后突发补绘，动画仍按实际经过时间推进。旧版 Windows 不支持高精度标志时回退到普通等待定时器。
- 每次角色合成后通过 `UpdateLayeredWindow` 提交独立分层窗口，主岛合成树不再包含角色纹理。主岛画布保留可复用的底图和遮罩，时间、门帘、天气、喇叭与计时反馈在各自区域刷新。尺寸、主题、布局和内容变化时重新绘制对应区域。
- 主线程按窗口节拍提交，动作求值与绘图各自只处理最新请求。保留原画、支撑脚、遮挡顺序、路线和倍率。`fresh_frames` 单独统计实际交付的新画面，避免把同一幅画面的重复提交计为新动作帧。
- 蹴鞠只在完整收身的滚转阶段缓存一份按当前 DPI 双倍绘制的球体，复用透明水彩笔触的稀疏存储。离开该姿态或分辨率改变即释放。转角、回弹和入洞缩放仍从当帧的分层 SVG 变换读取。`warm_rotation_matches_direct_vector_paint` 对照直画和复用在旋转、碰壁压缩和缩入时的通道差。
- 轮廓与外阴影按尺寸缓存，只在几何或主题变化时重建，不进入每帧合成。
- `FrameProfile` 仅在设置 `GONGXUDAO_PROFILE_PATH` 时采集，正常启动不采集、不写报告。

### 主岛重绘和跟随调度

同一台 Windows x64 电脑上交替运行优化前后两个带正式清单的独立 release 程序。用 `native_board_paint` 分别测试趴窗、离岛合帘和收起，预热后每轮重绘 180 次，三轮分别取中位数与第 95 百分位，再对三轮取中位数。以下单位为微秒，包含主岛绘制和原生提交，不包含桌面合成器与显示器刷新。

| 缩放 | 状态 | 原中位 | 新中位 | 原 P95 | 新 P95 |
| --- | --- | ---: | ---: | ---: | ---: |
| 100% | 趴窗 | 839 | 88 | 1174 | 146 |
| 100% | 合帘 | 854 | 92 | 1160 | 170 |
| 100% | 收起 | 39 | 11 | 117 | 34 |
| 250% | 趴窗 | 3526 | 424 | 4559 | 724 |
| 250% | 合帘 | 3519 | 431 | 4711 | 727 |
| 250% | 收起 | 149 | 17 | 270 | 50 |

缓存会占用少量常驻空间。以 240 DPI 趴窗的一次复测为例，主岛独立进程的私有提交量为 10.40 MiB，对照为 8.72 MiB。此进程只负责主岛绘制，整机运行开销需单独采样。

`resting_follow_pixels` 使用内嵌的角色数据，在 250% 缩放下固定 33 个方向，错开动作相位。每个方向各取 30 拍，分别用 110 px 的小窗与 180 px 的完整形象比较合并后的画面和每拍都绘制的参考。每次只对两张图中至少一张有色的像素计算 RGBA 平均绝对误差，单个通道满值 255。小窗合并 613/990 拍，合并帧的误差 P95 为 2.769、最大 3.947。完整形象合并 256/990 拍，误差 P95 为 0.707、最大 2.572。本项只测站稳后的像素变化，关闭了会触发转头的偷看，不能换算为实际帧率。

`native_pet_cost` 在主屏 216 DPI（225%）下使用正式清单和隔离的隐藏窗口，先预热 2.1 秒，再固定指针 7 秒、连续移动 4 秒。交替运行两版各三次，取每段的中位数。后台同时进行视频渲染和角色逐帧核验，属于高负载对照。对照版只合并相邻两拍。新版静置时测试进程每秒累计 CPU 时间从 768.64 降至 660.66 毫秒，实际交付从 28.57 降至 23.00 帧，输入采样均为每秒约 60 次。移动时不合并绘制，实际交付分别为每秒 18.25 和 18.98 帧。CPU 时间累加测试进程的所有线程，不是整机 CPU 百分比。视频压制时的数字不能代表普通桌面的空闲成本。

### 内存实测

2026-12-19，在同一台 Windows x64 电脑上对比本轮改动前后的 release 测试程序。两版均使用 216 DPI、1.75 倍速、双倍栅格化、原生背景合成和独立配置。关闭天气、系统通知、剪贴板监听，未启动溜达，加载相同的 30 张合成 PNG，共 14.66 MiB，含一张 3840 × 2160 图片。新版测试程序嵌入与正式包相同的分段堆清单。

先趴窗 9 秒，自由跟随 10 秒，依次点播乐、骑行、学习、打游戏、做饭、观星、泡澡和投篮，再恢复跟随并回窗 10 秒。两版使用同一组命令和时间间隔。新版点播情景后自动收尾，个别阶段包含恢复跟随的画面。约每 0.24 秒用 psutil 取样，表中各阶段取最后 12 个样本的中位数。专用工作集按 `uss` 记录当前独占的物理页，私有提交量按 `private` 记录，单位均为 MiB。

| 阶段 | 原专用工作集 | 新专用工作集 | 原私有提交量 | 新私有提交量 |
| --- | ---: | ---: | ---: | ---: |
| 初次趴窗 | 33.8 | 24.8 | 37.7 | 27.5 |
| 自由跟随 | 49.8 | 29.5 | 53.2 | 33.0 |
| 点播骑行后 | 60.4 | 45.6 | 63.2 | 49.0 |
| 点播泡澡后 | 76.3 | 49.8 | 80.4 | 52.9 |
| 一轮点播后回窗 | 57.4 | 33.3 | 61.4 | 36.2 |

系统报告的整轮私有提交峰值从 86.7 MiB 降到 59.5 MiB。缩放、驱动、输入、窗口与服务状态会影响数字。完整工作集还包含共享的系统页面，不能直接和专用工作集相比。

在独立进程中复测角色渲染，避免其他单元测试影响进程计数。正式包通过应用清单启用分段堆，直接运行 Cargo 测试时堆设置可能不同。两种测试均在主动收集脚本垃圾前记录回窗读数。

- `cargo test --locked --release character_memory_profile -- --ignored --nocapture --test-threads=1` 在 225% 缩放下绘制 991 帧，连续三轮切换心情、情景和朝向，最后趴窗 210 帧。可将 `GONGXUDAO_ART_CHECK` 指向已有测试目录导出 PNG。该项基准在独立 release 测试进程中使用正式清单，未开启图片导出。私有提交峰值 55.5 MiB，回窗后 36.8 MiB，其中笔触与临时图层合计 0.67 MiB。最后 210 帧静态探窗像素一致。
- `cargo test --locked --release character_activity_memory -- --ignored --nocapture --test-threads=1` 在 250% 缩放下用固定随机种子和固定时间步模拟出窗、行走、表演和回窗。默认 8 个停靠点，`GONGXUDAO_MEMORY_STOPS` 可指定 1 至 256 个。当前五组情景的默认路线共 1,824 帧，每 12 帧采集一次私有提交量，中位数为 42.83 MiB，P95 为 46.15 MiB，进程记录的峰值为 47.1 MiB。回到小窗并继续 200 帧后为 37.2 MiB。该测量覆盖角色渲染，不含主岛、服务和弹窗。

Windows x64，主岛 216 DPI（225%），从原快捷方式启动正式包。新进程稳定后用 psutil 每秒取样一次，共 30 次。独占工作集中位数 31.57 MiB，范围 29.27–34.39 MiB。含共享页的总工作集中位数 80.94 MiB，范围 78.64–83.72 MiB。私有提交量中位数 35.38 MiB，范围 33.08–38.24 MiB。采样期间没有发起代理请求。数据只覆盖共序岛主进程，不能据此推算其他缩放比例、持续表演、长时间运行或外部代理的内存用量。

### 对话与定时任务实测

在隔离的 Windows 测试进程中，`native_assistant_workflow` 分别在 96、216 DPI 运行。对话信笺客户区为 480 × 400 和 1080 × 900 px。核对日夜林景、编辑、按钮命中、中文输入法组合、长回复滚动和新对话。收到回信后连续取两帧，隐藏输入光标后对比，检查等待状态是否残留。用 160 行中文消息检查底部、向上滚动以及 Home 和 End 键。

测试使用合成图片和本地代理，在隔离的任务目录中验证了五条起始任务、保存和试跑、各组工具选择、启停、删除及撤销、取消、静默和捧信。新适配程序的标准输入、独立角色文件、最终答复文件与文字输出由测试程序回显验证。本机检查另用 DSH 与 WorkBuddy 的帮助入口，以及百炼命令行连接临时回环服务收发合成文本。没有向真实模型发送请求，也没有对用户窗口注入输入。代理启动速度和模型延迟取决于具体服务。

在安装目录中以 `gxd mcp` 启动本机服务。协商协议版本 2025-11-25 后，`tools/list` 返回 46 个互不重复的工具。用 `tools/call` 查询 `island_status`、`timer_get`、`pet_actions` 均成功。连续查看与操作电脑的两个工具只供支持图片的主动对话使用，未出现在此工具清单。

### 桌面蹴鞠实测

`cuju_desktop_rounds` 设置 `GONGXUDAO_RELEASE_PROFILE=1` 后，向隔离的原生窗口回放中心位置的甩球，挑战风力设为零。每次用时 60 ms，分别移动 84 DIP 和 12 DIP。以 16 ms 步长同时检查物理位置和 `GetWindowRect`。96、240 DPI 的三档均在首帧移动，首次采样分别走过 24、59 个物理像素。12 DIP 的轻甩按默认阻尼滑行 10 DIP，停稳后收回洞口、保存位置，计一次尝试、零进球。时间采样包含测试线程的 16 ms 等待，不包含显示器刷新。

Windows x64，独立 release 测试进程，正式清单，`cuju_frame_review` 先单独记录首次站立，再分别绘制 49 帧收身、滚动和探头。三组保持同一 300% 取样比例，主体为 216 px，探头为 132 px。在执行脚本前计时，栅格化后停止，PNG 编码在计时之外。机器同时在执行其他验证。

| 阶段 | 单帧中位数 | P95 | 最慢一帧 |
| --- | ---: | ---: | ---: |
| 收身 | 34.16 ms | 47.05 ms | 59.89 ms |
| 滚动 | 9.26 ms | 15.74 ms | 18.00 ms |
| 探头 | 16.30 ms | 23.40 ms | 59.66 ms |

首次单独装配完整站姿并建立水彩缓存耗时 1.51 秒，和已显示角色的动作分开计时。滚动组结束时，笔触及球体缓存共 8.60 MiB，探头组结束时降至 1.48 MiB。另用一套空缓存先绘制趴窗，再直接收身。第一次绘制完整身体 385.12 ms，后续 24 帧最长 50.45 ms。两条路径的 216 px 最终蜷身图轮廓透明度完全相同，RGBA 通道绝对差均值为 0.112（0–255）。这些耗时涵盖分层动画求值与栅格化，屏幕刷新间隔另测。

在四边四角、三档缩放、三种起点、24 个出手角度和四组速度与阻尼下，`assisted_routes_obey_energy_and_gate_contacts_on_every_edge` 回放 6,912 局，逐步核对速度、活动边界、进球与停稳。双反弹用例中，抛出段和首次反弹后的背向段与标准档的位置、速度、触墙时机逐帧一致，第二次反射朝向洞口后才转弯。另以 60 Hz 回放 15 条 `assisted_route_review` 轨迹，排除碰撞反射和零速帧，最大相邻速度方向变化为 9.46°，正射为 0°。

地下回程的计时测试覆盖 54、270、1080、2160 和 4320 DIP，每步分别模拟 8、16、37 毫秒。总时长等于 0.14 秒起土、路程除以 1080 和 0.12 秒下沉之和，允许相差一次采样。用 `mound_review` 导出八个方向与全程的透明窗口帧，用 `cuju_desktop_rounds` 确认回程中角色隐藏、图层可穿透且抵达后释放。

### 左端小窝与主岛收放

在隔离窗口运行 `native_home_toggle`，验证单击、跨窗口双击、滚动卖萌、过期后重新计时、二次双击搓爪回家、仅洞口吸附、信息区放下、拖动取消与紧凑番茄提醒。默认位置、四边停靠和中途折返共采样 194 次，以 1/60 秒步进动画，计时从更新收放进度到 `UpdateWindow` 返回。96 DPI 下主岛宽度为 46–428 px，布局与提交中位 8.15 ms，P95 为 12.42 ms。240 DPI 下为 115–1070 px，中位 12.50 ms，P95 为 18.53 ms。DWM 隐藏测试窗，计时不含显示器刷新。

在隔离桌面用打包程序测试拖回，240 DPI、1.25 倍速下三次按住抵达洞口，约 0.26–0.31 秒进入拉帘等待，两次移出约 0.21–0.23 秒回到手边。最后一次松手约 0.33 秒入窗，未增加蹴鞠次数。

在独立桌面直接启动打包程序测试双击回家。在 0.5 倍速下，首次双击过去 6.35 秒仍在演出，可以再次双击叫回。在 1.25 倍速下，恢复跟随 5.47 秒时可叫回，6.19 秒时开始新一轮。在 3 倍速下，恢复跟随 5.62 秒时也可叫回。从菜单直接点播卖萌不打开叫回期限。

设置 `GONGXUDAO_ROLL_ART=1` 时另外导出原生窗口实际收到的鼓肚、放气、搓爪、蜷身、滚回、转背拉帘、缩入、合帘及弹出帧。滚回测试以 96、120、144、192、240、288 DPI 检查靠边与跨屏的起落点、滚转方向、缩入比例与探头回弹。拖回命中测试以 96–288 DPI 的八种比例覆盖负坐标、展开及收起。

`src/shell/silhouette.rs` 复用同高度、缩放及停靠边对应的两个端部，包含完整模糊半径，水平只补齐恒定的直边。窄于参考宽度时按实宽绘制。`src/shell/material.rs` 的材质可用时只更新裁剪几何。用 `stretching_only_the_straight_span_preserves_coverage_and_shadow` 核对两种算法的遮罩与阴影逐像素相同。设置 `GONGXUDAO_HOME_PREVIEW=1` 后单独运行 `information_previews` 可检查合帘、趴窗、展开、收起与到点提醒。

### 飘分与番茄图标实测

Windows x64，独立 release 测试进程，正式应用清单。以下数据只计绘制到内存的耗时，未计初始化、PNG 编码、窗口提交或屏幕刷新。

- `cuju_rebound_review` 在 144 px 角色位图上合成 51 帧，按每步 1/60 秒模拟。第 6 和 22 帧撞墙，第 50 帧停下，轮廓宽度在 58–97 px 之间。隐藏窗口中只计贴边、草簇和残影合成的 P95 为 4.17 ms。
- `cuju_score_review` 在四边与四角分别连续绘制 63 个采样点，每档 504 帧，包含正式播放时跳过的静止帧。96、144、216、288 DPI 下平均每帧分别为 0.130、0.243、0.472、0.733 ms。实际播放按真实时间取样，变化时最高 30 帧/秒。
- `countdown_icon_review` 每档 218 帧，覆盖亮暗两种主题、每种三个完整周期和暂停。24、36、54、60、72 px 的单帧 P95 分别为 0.084、0.101、0.150、0.130、0.131 ms。通过 `native_island_countdown` 在关闭天气、序仔在岛内的独立配置上验证，96 DPI 的主岛从 428 px 增至 507 px，240 DPI 从 1070 px 增至 1260 px。暂停和继续都未重新排版。

### 桌面交付与渲染耗时

2026-12-19，Windows x64，216 DPI（225%），动画速度为 1.75 倍。独立配置关闭天气、系统通知、剪贴板监听，未启用定时任务，历史为空。每项从新进程采集 600 个 UI 提交间隔。骑行测试在显示小窗后立即点播一次，统计含出窗、骑行、收道具、回窗及随后趴窗。

| 测试内容 | 新画面交付率 | 交付间隔 P95 | 最长交付间隔 | UI 提交耗时 P95 |
| --- | ---: | ---: | ---: | ---: |
| 主岛探窗 | 59.56 帧/秒 | 17.105 ms | 41.027 ms | 0.245 ms |
| 点播「迎风骑行」并自动回窗 | 60.68 帧/秒 | 17.944 ms | 50.279 ms | 0.400 ms |

`fresh_fps` 使用实际收到新画面的次数除以总采样时间。窗口切换和尺寸变化可能额外触发提交，测试计数可超过屏幕刷新率。`draw_p95_ms` 只覆盖主线程处理和分层窗口提交。交付间隔包含后台装配、绘制等待和系统调度，显示器扫描输出未测量。实际结果随处理器频率和系统负载变化。

`perch_profile` 在 99 × 99 像素正面趴窗上测量脚本装配与栅格化，启用眨眼、视线、呼吸和领巾变化。基准测试预热 30 帧后计时 300 帧，单帧中位数 1.983 ms，P95 为 2.296 ms，最慢 2.688 ms。该测试不计窗口提交。

- `climb_review` 检查 162 px 下的 242 帧爬出与钻回。同一缩放下的基准测试中，单帧脚本与绘制合计中位数 6.33 ms，P95 为 15.91 ms，最长 165.4 ms，包含首次装配。288 px 导图放在整轮计时之后，避免反复换尺寸清空笔触缓存。`automatic_outing_review` 在 216 px 下用固定种子跑两个停靠点与回程，包含左右行走 443 帧。设置 `GONGXUDAO_ART_CHECK` 后可在 `outing/` 下生成 60 帧/秒、1.75 倍速的 1,185 张角色画面、窗框和 `route.csv` 屏幕坐标。
- `padded_action_review` 验证心情与情景循环、进场和退场，108 px 核心区域共抽样 4,956 帧。`perch_review` 检查方向、表情、回弹和转头。设置 `GONGXUDAO_ART_CHECK` 可以导出实装合成图。相同变量也可让 `information_previews` 生成日历之后、左端、右端和亮暗两套主题的紧凑实尺寸预览。

### 原生弹窗实测

同一台 Windows x64 电脑、250% 缩放、暗色主题。用嵌入正式清单的独立 release 测试进程运行 `native_panel_review`，各跑十轮，轮换先后顺序。两版使用同一组合成数据（100 条消息、100 条文字、30 张图片、七日预报和两台蓝牙设备），不连接真实数据源。各轮在调用结束后执行 `GdiFlush`。除首次操作外，先取单轮样本中位数，再取十轮中位数。表中单位为毫秒，计时不含屏幕输出。

| 操作 | 每轮次数 | 改动前 | 改动后 |
| --- | ---: | ---: | ---: |
| 首次打开设置，含控件创建和首次时区读取 | 1 | 215.29 | 226.22 |
| 设置页轮换（两版共同的 9 页） | 36 | 34.31 | 22.32 |
| 重选同一设置页 | 20 | 25.90 | 0.006 |
| 天气卡片重新打开 | 12 | 22.47 | 15.20 |
| 天气图标刷新 | 48 | 12.55 | 2.19 |
| 消息窗口重新打开并完整重绘 | 12 | 17.17 | 15.58 |
| 消息详情展开与收起 | 20 | 27.14 | 6.77 |
| 消息列表滚动 | 32 | 2.18 | 0.92 |
| 剪贴板重新打开并完整重绘 | 12 | 13.49 | 14.37 |
| 文字与图片切换 | 24 | 22.15 | 16.82 |
| 文字列表滚动 | 32 | 3.55 | 1.51 |

首次将顶行从 0 跳到 15，消息耗时由 344.50 降到 5.27 ms，文字由 350.80 降到 7.57 ms。另在 96 和 240 DPI 下分别对这三个列表做十次滚动，60 次局部更新都与同位置完整重画的像素一致。

首次打开设置的耗时波动较大，原版范围 154–425 ms，新版范围 154–320 ms，中位数增加约 11 ms。首次切换分类由 31.62 变为 31.17 ms。剪贴板重新打开并强制重画时中位数增加约 0.9 ms。实际主岛会先读时区，窗口合成和运行负载也会影响体验。

再将四窗轮流打开、隐藏 16 次。关闭后的进程私有提交量中位数由 8.605 变为 8.345 MiB，扣除各轮创建窗口前的基线再取中位数，增量由 1.060 降到 0.695 MiB。进程私有提交峰值中位数由 9.060 降到 8.665 MiB。窗体隐藏后 GDI 对象由 18 变为 16，USER 对象由 68 变为 72。测试只运行窗口及合成数据，不能据此推算整个桌宠占用的物理内存。

### 悬停菜单实测

`menu_previews` 通过实装绘制路径生成 96、144、216 和 240 DPI 下的 44 张图，覆盖五个分类、对话、两种主题、贴边和角落。`scene_menu_svg_sheet` 导出 47 个分层图标，`menu_window_interaction` 核对真实窗口命中。 同一隔离进程在 216 DPI 下预热单枚图标耗时 P95 为 5.92 ms，分类首次合成、二级展开与悬停重绘的中位数依次是 0.50、1.12 和 3.31 ms。这里只计缓存绘制阶段。

`menu_memory_profile` 在独立 release 进程中按 216 DPI 轮换分类与主题。五组各预热一轮后私有提交量为 3.69 MiB。开关菜单 32 次，展开期间最高 8.34 MiB，关闭后中位数 4.07 MiB，最后一次为 4.09 MiB。每轮释放后 GDI 和 USER 对象数量均回到起始值。该测试不包含角色和主岛的常驻内存。

`menu_window_interaction` 用临时 Windows 窗口检查角色可见像素、空白穿透、左右键按住、移出取消、两段动作与恢复跟随命令。测试注入按键状态，不移动系统鼠标。日志中的 `system hit test available true` 表示系统也命中了测试窗口。锁屏或遮挡时，测试会为角色注入已核实的命中点。用 `GONGXUDAO_ART_CHECK` 指定审稿目录可导出[分层图标](../../art/derived/character/scene-icons.svg)、[分类](../../art/derived/character/scene-categories.png)、[心情](../../art/derived/character/scene-feelings.png)和[运动展开预览](../../art/derived/character/scene-menu.png)。图标来自 `src/icons/scene.rs` 的同一组笔触。

### 主岛图标实测

在 Windows x64 的独立 release 测试进程运行 `icon_timing`。八种天气图标与消息喇叭的空闲、未读状态各取 45 个相位，间隔为 1/15 秒。记录生成像素缓冲所需的时间，未计 GDI 位图提交、主岛排版、窗口合成和显示器输出。以下各尺寸均为晴夜的 P95 最高。

| 位置 | 边长（物理像素） | 晴夜中位数（µs） | P95（µs） |
| --- | ---: | ---: | ---: |
| 主岛（96 DPI） | 24 | 84 | 88 |
| 天气预报（96 DPI） | 22 | 71 | 72 |
| 设置页（96 DPI） | 32 | 148 | 155 |
| 当前天气（96 DPI） | 44 | 277 | 285 |
| 主岛（216 DPI） | 54 | 415 | 432 |
| 天气预报（216 DPI） | 50 | 357 | 415 |
| 设置页（216 DPI） | 72 | 735 | 745 |
| 当前天气（216 DPI） | 99 | 1397 | 1546 |

- 24 px 消息喇叭空闲中位数 221 µs，未读 540 µs。54 px 空闲 1195 µs，未读 2661 µs。
- 同帧生成雷雨图标与未读喇叭时，24 px 中位数 620 µs，P95 为 654 µs。54 px 中位数 2648 µs，P95 为 3000 µs。
- `frame_index()` 连续调用一万次，平均 59 ns。沿用主循环节拍，天气卡片、设置天气页隐藏或最小化时跳过对应图标的刷新。

### 复测

```powershell
python tools/build_character_body.py --check
python tools/bake_character.py --check
python tools/check_character_motion.py --frames
cargo test --release --locked character_script_smoke -- --nocapture
cargo test --release --locked character_all_routes -- --ignored --nocapture --test-threads=1
cargo test --release --locked follow_sheets -- --ignored --nocapture --test-threads=1
cargo test --release --locked local_motion_coverage -- --ignored --nocapture --test-threads=1
cargo test --release --locked resting_follow_pixels -- --ignored --nocapture --test-threads=1
cargo test --release --locked native_pet_cost -- --ignored --nocapture --test-threads=1
cargo test --release --locked scene_menu -- --include-ignored --nocapture --test-threads=1
cargo test --release --locked wander_cursor_and_notification_interruptions -- --ignored --test-threads=1
cargo test --release --locked cuju_frame_review -- --ignored --nocapture --test-threads=1
cargo test --release --locked cuju_score_review -- --ignored --nocapture --test-threads=1
cargo test --release --locked cuju_desktop_rounds -- --ignored --nocapture --test-threads=1
cargo test --release --locked countdown_icon_review -- --ignored --nocapture --test-threads=1
cargo test --release --locked native_island_countdown -- --ignored --nocapture --test-threads=1
cargo test --release --locked native_time_cards -- --ignored --nocapture --test-threads=1
cargo test --release --locked native_panel_review -- --ignored --nocapture --test-threads=1
cargo test --release --locked icon_timing -- --ignored --nocapture
```

`GONGXUDAO_ART_CHECK` 指向已有目录时，原生角色测试可以保存实装画面。`follow_sheets` 在两种形态、33 个方向和八个表情中各取三帧，共 1,584 帧。`local_motion_coverage` 检查 759 个可见组合，小窗里的尾巴被窗台遮住。`wander_cursor_and_notification_interruptions` 还会验证单击、双击、快速掠过、迅速靠近和恢复固定表情的实际提交帧。离线动画台的 `--frames` 检查 1,788 段的运动、起止图与反向定位。 `cuju_frame_review` 输出收身、滚动、小窗各 49 帧。`cuju_rebound_review` 逐帧合成撞墙、数字与独立淡出的草簇。`almanac_emblem_review` 导出圆窗小图和详情，`cuju_score_review` 与 `countdown_icon_review` 将进球效果和图标逐相位样张写入 `GONGXUDAO_ART_CHECK`。同时设置 `GONGXUDAO_TIMER_PREVIEW=1` 后，`information_previews` 会输出含专注、两种休息、暂停、最后一秒、持续提醒与空闲的主岛预览。`native_home_toggle`、`cuju_glancing_records`、`cuju_desktop_rounds`、`native_time_cards` 和 `native_island_countdown` 需要将 LOCALAPPDATA 指向 target 下单独的新目录，关闭剪贴板、系统消息和天气数据源，避免接触真实记录。

`native_assistant_workflow` 使用隔离的 LOCALAPPDATA，在该目录编译只读标准输入的测试程序。它通过本地合成输入核对对话、任务及权限，不依赖登录。需要验证 IPC 时，将带清单的测试程序复制到专用审稿目录并命名为 `gongxudao.exe`，同目录放同次构建的 `gxd.exe`。仅运行该项测试，禁止拿正式程序目录作测试目录。

`native_panel_review` 默认使用临时目录。导图时将测试进程的 `LOCALAPPDATA` 指向项目 `target` 下的隔离目录，关闭真实数据源，设置 `GONGXUDAO_PANEL_ART=yes`。用 `GONGXUDAO_PANEL_EDGES=1` 检查紧凑窗口、空列表和长消息，`GONGXUDAO_PANEL_NAV=1` 检查滚轮与翻页，`GONGXUDAO_PANEL_PIXELS=1` 对照整窗重绘，`GONGXUDAO_PANEL_96=1` 只改变测试线程的缩放环境。计时不启用导图和逐像素核对。更多说明见[性能经验](../lessons/README.md#性能)。

宣传与审稿只用生成的内容。在同样的隔离环境下将 `GONGXUDAO_ART_CHECK` 指向项目 `target` 下的独立绝对路径。单独运行 `export_launch_shots`，用 `GONGXUDAO_SHOTS` 指定空格分隔的动作名、核心边长、帧数组合，例如 `wave:736:74`。用 `launch_strips` 导出固定日期、天气、蓝牙电量与倒计时的透明主岛图层。要替换示例剪贴板图片，在 `target` 内准备 30 张图片，按「photo-N.png」命名，N 从 0 到 29，将绝对目录传给 `GONGXUDAO_SHOT_IMAGES` 并单独运行 `native_panel_review`。启用 `GONGXUDAO_FILM=1` 后，`native_assistant_workflow` 额外导出离线模拟对话，`cuju_score_review` 额外导出独立球门与得分图层。以上导出都在测试构建内。不得使用真实历史、桌面截图或用户提示词作为演示数据。

## 构建与发布

### 工具链

Rust stable（MSVC 工具链）、Visual Studio C++ Build Tools、Windows SDK。格式化使用 `rustfmt.toml` 固定的配置，`rustfmt` 与 `clippy` 组件用 `rustup component add rustfmt clippy` 安装。

### 构建期处理

`build.rs` 在编译时完成三件事：

- `build/character.rs` 按素材页中的加载顺序收集动作脚本，写入 Cargo 的 `OUT_DIR`。可执行文件同时内嵌动作脚本、矢量数据和索引。
- `build/app_icon.rs` 从 `art/original/gongxudao-poses.png` 生成多尺寸透明图标并嵌入程序。
- 嵌入 `windows/app.manifest`，明确普通用户权限（`asInvoker`、`uiAccess=false`），避免正常启动时的管理员权限请求。清单同时为支持分段堆的系统指定 `SegmentHeap`，减少重复装配动作和临时图层造成的堆内存滞留。

### 安装与打包

- `package.ps1` 生成 `dist/gongxudao-版本号-windows-x64.zip` 便携包和同名 `.sha256` 校验文件。打包前核对两个 EXE 的文件说明、产品名、原始文件名和产品版本，再用隔离副本验证主程序十种内嵌图标尺寸、程序文件图标与任务栏头像，失败时不生成新包。
- 两个发布脚本共用 `build/install_tools.ps1`，复制同批 `gxd.exe`，根据它的 `guide` 输出生成共序岛工具说明。便携包包含主程序、命令行工具、使用说明、工具手册和许可证。文件版本由 Cargo 版本统一生成。
- `package.ps1`：生成 `dist/gongxudao-版本号-windows-x64.zip` 便携包。打包前把 EXE 单独复制到临时目录，验证十种内嵌图标尺寸、程序文件图标与任务栏头像的像素一致性，验证失败不生成新包。
- 两个发布脚本共用 `build/install_tools.ps1`，复制同批 `gxd.exe`，并根据它的 `guide` 输出生成共序岛工具说明。便携包包含两个程序、使用说明和工具手册。
- 程序未做发行者数字签名；权限声明只用于避免管理员提示，不会把未签名程序变成已验证发行者。

### 测试

当前 `cargo test --locked` 包含主程序的 307 项常规测试和 `gxd` 的 3 项测试。另有 55 项需要单独选择，涵盖可见窗口、需授权的外部服务、审稿图与性能测量。用 `cargo test --locked -- --list --ignored` 仅列出这些测试。

需要真实环境的测试用 `--ignored` 显式运行：

```powershell
cargo test --locked system_notification_live_sync -- --ignored --nocapture --test-threads=1
cargo test --locked icon_animation_preview -- --ignored --nocapture --test-threads=1
cargo test --release --locked render_timing -- --ignored --nocapture
```

### 自检与 CI

- `scripts/check.ps1`：一键自检格式、编译、测试、Python 脚本语法与文档引用，任何一步失败立即中止并返回非零退出码。
- `scripts/check-docs.ps1` 在进入目录之前跳过 `target/`、`dist/`、隐藏目录和重解析目录。一次遍历收集 Markdown 和文件索引，校验相对链接与反引号中的仓库文件。含通配符或格式串的路径跳过。
- `.github/workflows/ci.yml`：推送到 `main` 与发起 PR 时在 `windows-latest` 上运行自检；`cargo clippy --all-targets` 目前只提示不阻断。

### 调试开关

| 开关 | 作用 |
| --- | --- |
| `--debug-regions` | 开启区域检查视图（需先退出当前实例） |
| `--settings` | 直接打开设置窗口，已运行时复用现有实例 |
| `--quit` | 请求已有实例正常退出 |
| `GONGXUDAO_CODEX_EXE` | 指定 `codex.exe` 绝对路径 |
| `GONGXUDAO_AGENT_EXE` | 可信自定义代理路径。按 UTF-8 标准输入输出交换文字，获准的图片通过 `GONGXUDAO_IMAGE` 交给子进程 |
| `GONGXUDAO_PROFILE_PATH` | 采集 600 个绘制间隔并写入报告，仅此显式诊断启动会写文件 |
| `GongxudaoMaterialActive` | 窗口属性，反映合成后端实际是否生效 |
