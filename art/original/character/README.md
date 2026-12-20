# 序仔角色素材库

从 [设定与部件](index.html) 进入。共序岛桌宠与[活动姿态](index.html#actions)共用分层 SVG 原画和动作脚本。右键主岛或序仔可以直接选择「跟随鼠标」「消息通知」「情景演绎」「桌面蹴鞠」。[桌面蹴鞠](index.html#cuju) 可对照蜷身、滚动、入洞与重新探窗的分层动作。

修改原画、分层索引或动作目录后，在项目根目录执行 `python tools/bake_character.py` 更新桌宠数据，执行 `python tools/bake_character.py --check` 复核。重新构建后，程序可在没有素材目录、Python 和浏览器的电脑上独立播放。素材页和桌宠各自的生成步骤见[工程说明](../../../docs/engineering/README.md#素材与烘焙)。

## 裸模定稿

[五视图分层母稿](neutral.svg) · [按视角与部位查看](index.html#vector) · [造型基准](../../../specs/造型基准.md)

无配饰站姿以 `neutral.svg` 为准。原画布 2172 × 724，五个主组依次为正面（front）、半侧（angled，斜前）、全侧（side）、半背（rear，斜后）、全背（back，背面）。后续绘制和穿戴试配对齐对应主组。量取定稿尺寸和颜色时使用原画布。

各部件按需分为 01 底色、02 水彩与毛流、03 细节、03b 褶皱与叠压、03c 毛束叠层、04 墨线，05 五官独立于头部底色。底色和水彩使用部件轮廓裁切，深青墨线位于裁切组上方。褶皱线沿肩毛叠层、肘内侧和趾缝等受力位置成组收尖，与外轮廓分开编辑。耳根、呆毛、脸颊和尾巴的叠毛可单独编辑。

耳廓靠外的深青线接到头部剪影，内耳折线收在奶油色耳毛里。正面、全侧、背面及半侧近耳的根部用毛束与水彩衔接。半侧远耳位于额顶之后，保留有收笔的头部遮挡线，转向正面或全侧时逐渐收去。

半背以全背为基础转向，画面右侧的耳尖与颊毛高于左侧。近耳露出耳背，耳根由后脑毛束遮接，呆毛露出范围由 rear-plume-window 裁切。右颊覆毛单独保存在 rear-cheek-locks 图层，遮住鼻尖和下颌，乳白毛束接向颈部。半背与全背后颈使用短毛束和薄色衔接，尾根墨线在与臀毛相接处收细。

半侧画面左侧的眼睛、眉斑和颊毛略高于右侧。由后向前依次为躯干、远侧前肢、腹毛、胸前叠毛、近侧前肢。全侧腹毛单独分层并沿躯干裁切，近侧前肢在腹毛上方，完全遮住的远侧前肢省略。前肢按肩、肘、腕和趾部分段控制曲率，墨线叠加填充路径表现笔压变化。

半侧尾巴收在身体后方，尾尖上扬。半背尾巴从臀部向左展开，尾尖横卷。两张斜向站姿的脚距分别比正面、全背窄。腿脚分层处不描封口线，保留脚底、腿间和遮挡轮廓。全侧、半背与全背后脚不画趾缝。

修改外形时同步调整底色、裁切路径与墨线，分别在浅色和深色背景检查接缝。笔触是填充路径，不能直接更换 Illustrator 原生画笔。背面及侧面仅绘制可见部件。动画使用独立姿态定位与分层部件。

## 量体与色谱

[SVG 裸模量体档案](dimensions.html) 记录定稿的五视图轮廓、五官、肢体、围度与取色点。正面从 y=75 到 y=602，全高 527。按原画布渲染，以不透明度达到一半的像素取边界。单独部件只保留目标组、祖先变换与裁切定义后测量。色样取完整合成图上 3 × 3 像素的逐通道中位数。原始读数随页保存，页面直接引用 SVG 显示标记。母稿变更后须重新测量。

[五官特写与耳形实测](features.html) 记录两张正面位图的主要识别特征与五版位图的耳缘。标框、取样轮廓和折算全高仅适用于各自的位图。

[查看量线、特写与取色点](measure.html)，可按目标全高换算并导出 CSV。使用八情绪原图的平静正面和抬掌两格，纵深参考待审全侧图。图量、遮挡推定、试配尺寸和椭圆围度分开标记。原画改版后需重新定位和取色。

## 身体部件

[按部位看五条原画轨道](index.html#motion) · [睡觉时的耳朵](index.html?part=ears&bodyMode=4&bodyPose=4#motion) · [心情前肢](index.html?part=arms&bodyMode=3#motion) · [骑车屈膝](index.html?part=legs&bodyMode=4&bodyPose=31#motion)

18 张分层 SVG 共用 270 格原画，另有 408 格姿态对照。可以通过原画轨道、姿态或关键词查找。点一格放大，用左右方向键翻看，在「使用姿态」里选择动作后点「看对应分层」。半背和全背的静态画法可在背影视图中对照。

| 部位 | 分层母稿 |
| --- | --- |
| 头部 | [头型与颊毛](review/body/head.svg)、[耳朵与耳根](review/body/ears.svg)、[呆毛](review/body/tuft.svg) |
| 五官 | [乳白色眉斑](review/body/brows.svg)、[眼睛](review/body/eyes.svg)、[腮红](review/body/blush.svg)、[鼻头与口鼻毛](review/body/nose.svg)、[嘴形与舌尖](review/body/mouth.svg)、[泪珠与表情线](review/body/marks.svg) |
| 躯干 | [后颈毛](review/body/neck.svg)、[躯干](review/body/torso.svg)、[胸腹毛](review/body/chest.svg)、[尾巴](review/body/tail.svg) |
| 四肢 | [肩部](review/body/shoulders.svg)、[前肢](review/body/arms.svg)、[腕爪与掌垫](review/body/paws.svg)、[后腿](review/body/legs.svg)、[后脚](review/body/feet.svg) |

- A 层为动作装配读取的原画。每格用 `data-binds` 标明姿态和部位。修改格内局部笔触即可更新共用它的动作。外层变换只管拼版，保留组名、标记、裁切和渐变。左右按画面方向标注。着地时从膝盖连到爪尖的整条腿收在后腿稿里。
- B 层为姿态对照。转向和镜像引用同页原画，弯肘、翻腕和屈膝等变形保留取样时的曲线。调整动作请修改关节参数，再刷新对照。底纸和图注可以单独隐藏。
- 整姿稿保留层序、定位与穿戴。已定稿的正面 25 格拆分放在「正面组合与位图对照」中，供还原尺寸和位置。配饰、道具及场地见[配饰与道具](index.html#gear)。

## 分层查看

[分层查看](index.html#rig) 与动画台使用同一份 SVG 原画。按原画轨道和姿态切换，可选单个图层、组合多层，或按头、身体、穿戴和道具筛选。排在前面的图层靠近观众。选择「放大所选」按可见内容取景，再点「导出所选图层」即可另存带原画笔触、渐变和裁切的独立 SVG。下方的[透明拼图](#透明拼图)仅供位图对照。

[做饭的道具组合](index.html?layers=4&pose=9&clip=cookB&at=423&only=props#rig)可以分别开关灶台、锅柄、锅身与近侧锅沿、铲子和煎蛋。选择「全部显示」可核对两只腕爪与握柄的遮挡。各组情景的原地动作与转场均可在播放台点「拆看此帧」进入。拖动分层页的进度条时会保留所选部件。复制地址可以重开对应动作和时刻。

## 活动姿态

[模式、姿态与动画](index.html#actions) 支持拖动、逐帧、暂停、倒放、循环和放大。转场循环会原路往返。「接下段」把终点设为新的起始姿态。「连播示例」按当前模式演示一组动作，切换模式即停止。

- [跟随鼠标](index.html#actions) 有 33 种姿态。动画栏按转场、表情、微动作和小窗分类。选定表情或微动作后可在圆盘上切换编号，动作和暂停进度保留。点「完整身形」和「主岛小窗」检查两个视图。尾巴在窗后，试播摆尾时显示完整身形。点「此帧 SVG」可导出当前画面，刷新地址可恢复姿态、动作和取景范围。
- [右侧着地 · 悲](index.html?from=18&clip=expression&face=7&at=480#actions)和[侧身仰望 · 胡须](index.html?from=26&clip=whiskers&tuck=1&at=240#actions)展示斜视和单眼的局部动作。开启「圆盘跟随」后滑过编号会沿路线折返。选择终点可查看任意转场，未单独编排的方向按相邻姿态串联。
- [消息通知](index.html#call) 可看完整通知，也可分别检查举起、持筒和收起。喇叭使用已定稿侧视，折肘握筒的前爪见[腕爪与掌垫](review/body/paws.svg)，气泡与提示线见[通知分层稿](review/call.svg)。气泡显示「主人，有新消息！」，静音停留 3.2 秒。 [番茄到点](index.html?from=2&clip=timerAlarm#call) 有独立的[双铃闹钟](review/pomodoro-alarm.svg)，可预览举钟、连续摇铃、收回和与系统喊话的双向切换。
- [正面表情转场](index.html#moods) 可从八种表情中的任一种转到另外七种。选择「原地」可检查弯眼轻笑、蹙眉、轻叹、笑眼轻颤、惊跳、缩耳和泪珠滑落等细节。拖动「恐」到「乐」的过渡，可近看上眼线收拢、眉斑转动和眉下褶线放松。
- [情景演绎](index.html#scenes) 包括日常、居家、兴趣与专注、运动、心情五组，共 40 个姿态、80 段动作。选择「本组连播」从当前格开始，依次看每个姿态的两段动作与相邻转场。前四组共用 992 条有向转场，心情组内另有 56 条。桌宠点播时可以任意切换五组。
  - [心情](index.html#feelings) 在八种表情上加入肩、腰、四肢、尾巴和配饰动作。「对照表情」可以在同一进度下并排观看表情和全身表演，放大、倒放和拖动均同步。
- [桌面蹴鞠](index.html#cuju) 可慢放直门进球、[角门](review/cuju-corner.svg)进球或碰壁未进。暂停后可拖动进度条，导出当前分层 SVG。四重残影与[淡出的草簇](review/cuju-turf.svg)跟随球路，[撞痕、冲击线](review/cuju-impact.svg)与碰撞序号分开显示。[进球记分牌、弧光与星芒](review/cuju-score.svg) 可分层编辑。进球示例为正中洞口的 100 分、碰撞 0 次，桌宠按本球实际记录绘制质量、得分和碰撞总数。

审稿时可用「试配」对照通知和前四组情景中的五官，保持身体、道具和当前进度。侧脸只画可见的五官，背面不补眼睛。桌宠中的表情和微动作偏好只在跟随鼠标时生效。

| 心情 | 原地动作一 | 原地动作二 |
| --- | --- | --- |
| 平静 | 安静呼吸 | 伸个懒腰 |
| 喜 | 掩嘴偷笑 | 歪头招手 |
| 怒 | 叉腰跺脚 | 抱臂扭头 |
| 哀 | 垂肩叹气 | 低头搓爪 |
| 乐 | 蹬地欢跳 | 捧腹大笑 |
| 惊 | 后仰收爪 | 轻拍胸口 |
| 恐 | 抱尾发抖 | 躲进尾巴 |
| 悲 | 抬爪拭泪 | 低头抽泣 |

心情沿用[八表情母稿](expressions.svg)的定位与穿戴，五官、躯干、肩肘、腕爪、后脚和尾巴取自[身体部件](index.html?bodyMode=3#motion)。点「导出八姿态 SVG」可生成 2400 × 1200 的分层静态工作稿，按上表顺序从左到右分两排。动画的手势和节拍保存在 [motion-feelings.js](motion-feelings.js)，请在源稿或动作文件上修改。导出的静态图无需回放脚本。

### 情景演绎

原地动作允许迈步、折返或起跳，首尾回到同一落脚位置。以[搬东西](index.html?from=12#scenes)为例，第一段抱箱挪步，第二段屈膝放下再重新抱起。可以拖动时间轴核对箱底接地、腕爪松开和起身的先后。

| 分类 | 姿态 | 动作文件 |
| --- | --- | --- |
| [日常](index.html?from=0#scenes) | 溜达、无聊、卖萌、[悠闲](index.html?from=3&clip=restB#scenes)、购物、[喝水](index.html?from=7#scenes)、[干饭](index.html?from=8#scenes)、[搬东西](index.html?from=12#scenes) | [散步与休闲](motion-scene-daily.js)、[躺椅](motion-scene-leisure.js)、[饮食](motion-scene-home.js)、[搬运](motion-scene-tasks.js) |
| [居家](index.html?from=4#scenes) | [睡觉](index.html?from=4#scenes)、[上厕所](index.html?from=5&clip=looB#scenes)、[做饭](index.html?from=9&clip=cookB#scenes)、[打扫房间](index.html?from=10#scenes)、[整理物品](index.html?from=11#scenes)、浇花、[泡澡](index.html?from=28#scenes)、[洗衣服](index.html?from=29#scenes) | [翻身与低趴](motion-scene-travel.js)、[厨具与整理](motion-scene-home.js)、[打扫](motion-scene-tasks.js)、[侧身与转向](motion-scene-angle.js)、[马桶、浴桶与洗衣](motion-scene-leisure.js) |
| [兴趣与专注](index.html?from=14#scenes) | 学习、工作、娱乐、打游戏、听音乐、画画、拍照、观星 | [兴趣与专注](motion-scene-interests.js)、[坐姿](motion-scene-seat.js)、[工作](motion-scene-tasks.js)、[背向画架与望远镜](motion-scene-back.js) |
| [运动](index.html?from=22#scenes) | 举哑铃、跑步、跳绳、拍篮球、踢足球、打羽毛球、[游泳](index.html?from=30#scenes)、[骑自行车](index.html?from=31#scenes) | [运动](motion-scene-sports.js)、[跑步与转向](motion-scene-travel.js)、[游泳与骑行](motion-scene-active.js) |

在[动作目录](motion-scene-list.js)中改分类、名称、时长和说明。[装配脚本](motion-scene-rig.js)从[身体部件](index.html?bodyMode=4#motion)调取角色原画，从[情景道具母稿](review/scene-props.svg)调取物件和场地，按关节、握点和前后遮挡组合。选「导出本组 SVG」可另存本组停留姿态，每格 768 × 728，保留独立的肩、肘、腕、配饰和道具图层。单独摆放的道具在源稿中按组命名，调整拼版位置不会移动角色手上的物件。

在情景演绎下（含心情），拖到想检查的位置，点「此帧 SVG ↓」可另存单张分层稿。原地动作、转场、倒放和放大试播均可使用。开启表情对照时只导出全身心情。文件名末尾表示千分进度，例如[篮球穿网](index.html?from=25&clip=basketB&at=632#scenes)的 `0632` 对应 63.2%，此时篮球位于篮板与前沿之间。情景的 `at` 参数与进度条共用 0 至 1000 的刻度，手动暂停、逐帧或拖动松手后，复制地址即可重新打开并停在该位置。

检查转身时可对比[左右扫地](index.html?from=10&clip=sweepA&at=265#scenes)、[抱箱调头](index.html?from=12&clip=carryA&at=450#scenes)和[跟随鼠标 · 半侧转全侧](index.html?from=1&to=17#transition)。运动细节可看[划水](index.html?from=30&clip=swimA&at=125#scenes)、[张嘴换气](index.html?from=30&clip=swimB&at=472#scenes)、[坐姿蹬踏](index.html?from=31&clip=cycleA&at=125#scenes)、[离座加速](index.html?from=31&clip=cycleB&at=458#scenes)和[背身投篮出手](index.html?from=25&clip=basketB&at=448#scenes)。

换场细节可对比[盘腿转伸脚](index.html?from=14&to=17&at=430#scenes)、[从凳子上站起](index.html?from=15&to=0&at=220#scenes)和[骑车后落脚](index.html?from=31&to=0&at=196#scenes)。[画完收笔](index.html?from=19&to=0&at=270#scenes)时观察右腕，[离开浴桶](index.html?from=28&to=0&at=151#scenes)时看身体怎样从泡沫后露出。[跑步折返](index.html?from=23&clip=runA&at=288#scenes)时星星沿额头移动，飘带经过耳后。

可以直接打开[扫进簸箕](index.html?from=10&clip=sweepB#scenes)或[打扫房间转到跳绳](index.html?from=10&to=24#scenes)。`from` 和 `to` 按目录从 0 计数，`clip` 是当前姿态的动作编号。手选动作或转场后，地址会同步更新，可复制链接或刷新回到同一段。开启「本组连播」会保留开始前的地址。

### 试播与打包

动画按分层 SVG 计算，默认 1.25 倍速。已指定的复合路线共用 1.5 秒基准时长，默认约 1.2 秒。00 到 04 经 02、03，回正经 05。00 到 06 经 08、07，回正同样经 05。桌宠按同一份动作目录选路，鼠标命中、方向缓冲和消息时序由桌宠控制。

在项目根目录运行 `python tools/build_character_body.py`，从各部位 A 层原画重排母稿，重新取样 B 层动作并更新审稿页。需要 Python、NumPy、OpenCV、Playwright 与 Chromium。仅更新动画台分层数据和母稿索引时，运行 `python tools/build_character_motion.py`。两个命令均可加 `--check` 核对同步状态。重新加载页面即可离线查看。

跟随鼠标页按实际方向显示三层圆盘。点击中心 00 或任意扇区选择姿态。中圈 01、外圈 17 从正右顺时针排列。选过渡时，青绿表示起点，浅金表示途经区域，砖红表示终点。键盘左右键沿圈移动，上下键切换内外圈，Home 回到中心，回车或空格选定。

[展开姿态圆盘](index.html#wheel) 可直接按方向查看 33 个分层 SVG 姿态，默认选中 13。上方可切换全部、中圈或外圈。宽屏下指向缩略图或用方向键移动焦点，右侧同步显示大图和审稿状态。点击姿态或按回车、空格回到对应编号。按 Esc 关闭并保留原选择。窄屏默认单独显示当前一圈。

[半侧站立与微倾](review/follow.svg) 每格 480 × 600，从左至右为 08、09、01、02。对照栏中央的 00 直接引用平静表情。四格后爪地线为格内第 565 行（从 0 起），与正面一致。每个姿态独立分组，脚掌固定，躯干和头部分开转动。画面向左的两格整体镜像，组内左右名称沿用镜像前的母稿。

[四脚着地对照](index.html#ground) 打开后选中 05。横排两端是 02 与 08，两格站姿左右各留 60 单位，与着地姿态共用地线。[分层定稿](ground.svg) 从左至右为 03、04、05、06、07，每格 600 × 600，主组为 `g03` 至 `g07`。每格保留独立静态稿。动画台按前肢、后爪、躯干、胸腹毛、头和配饰分别生成中间画面。

03、04、06、07 的远侧前肢在胸腹毛后方，近侧前肢挡住部分胸毛。05 从正面看，胸毛叠在两侧肩部上方。左右转向时身体互为镜像，呆毛弯向和眼睛、鼻头及铃铛的高光单独处理。左右标签按画面方向标记。隐藏领巾时一并隐藏胸腹毛水彩图层中的「巾下投影」。

[抬头跟随对照](index.html#up) 打开后选中 13。两端附 09、01 供对照。[分层草稿](review/up.svg) 从左至右为 10–16，主组为 `u10` 至 `u16`，每格 480 × 600。10 与 09、16 与 01 分别共用半侧身体和四肢，抬头露出的颈侧短毛在领巾后方。11–15 保持 00 的后爪位置，肩部和前爪轻微跟随。头部、左右耳、呆毛、眉斑、眼白、虹膜、瞳孔、高光、腮红、鼻头和嘴巴可分开编辑。

[外圈侧站与伏地](index.html#outer) 打开后选中 21。[分层草稿](review/outer.svg) 按 17–25 排列，主组为 `o17` 至 `o25`，每格 600 × 600。17、25 使用全侧穿戴站姿。18、19 以 03 的身体为基础，20 以 04 为基础，22–24 对应 06、07。21 单独分出两侧外展的后膝、伏地的前肢、胸腹毛和侧卷尾。

[外圈仰望](index.html#outer-up) 打开后选中 29。对照栏两端附 25 与 17，便于查看相邻侧站。[分层草稿](review/outer-up.svg) 从左到右为 26–32，主组为 `h26` 至 `h32`，每格 600 × 600。26、32 侧身，27、31 半侧，28–30 正面偏转或直望上方。头部、耳朵、呆毛、眉斑、眼睛、口鼻、颏下毛、四肢、尾巴、领巾和金铃分层。各格后爪地线为第 565 行（从 0 起）。

## 正面表情与活动部件

[八表情分层 SVG](expressions.svg) · [表情对照](index.html#expression) · [正面部件拼图](parts.svg) · [身体部件与正面对照](index.html#motion)

两份分层 SVG 已定稿。表情以定稿正面为底，使用相同的站姿、领巾和金铃。每格 480 × 600，四列两行，依次为平静、喜、怒、哀、乐、惊、恐、悲。各格独立分组，展开头部可分别调整耳朵、呆毛、腮红与五官。睁眼时眼珠组可继续展开虹膜、瞳孔与高光。怒、惊的符号及悲的左右泪痕独立成层。表情页点击任一格放大，再次点击返回八格。

部件拼图按五列五行排布，每格 240 × 240，各自缩放以便编辑。画面左右按观察者方向标记。第一行是躯干、胸腹毛、尾巴、领巾和金铃。第二行是左右脚、左右前肢和呆毛。第三行是左右耳、头部底稿和左右腮红。第四、五行分别是左右眼白、眼珠、眼睑及乳白色眉斑，末格分别是鼻头和嘴巴。脚踝上端的封口墨线已遮掉。

展开「正面组合与位图对照」，选择部件可开关显示。组合使用裸模原画布坐标，图层叠放次序与各格中心和缩放数据在 index.html 中。缩放值仅用于还原尺寸。穿戴或裸模母稿变更后，须重新核对拆分与表情稿。位图的区域分层和微动作采样单列为对照。

## 配饰与道具

[主岛小窗](index.html?item=window#gear) 固定在主岛最左端。点左图试开[门帘](review/island-curtain.svg)，两幅帘子的褶皱、爪印和新芽绣纹随风轻摆。[木拱、新芽和窗台](review/island-window.svg) 与序仔分开绘制。弯腕扣沿的爪背收在[腕爪与掌垫 A04](review/body/paws.svg#A04)。选方向后可轻点试播，也可以从[主岛探窗](index.html?from=0&clip=perch#actions)进入[分层查看](index.html?layers=0&pose=0&clip=perch#rig)，单独检查窗台遮挡和领巾、前爪、颊毛的叠放。

在正面 00 试播[爬出小窗](index.html?from=0&clip=climbOut#actions)和[钻回小窗](index.html?from=0&clip=climbIn#actions)。[爬窗动作](motion-climb.js)分别控制重心、前爪松扣、抬腿、帘布开合、落地和收尾，支持拖动进度和导出此帧的分层 SVG。画册把窗框固定在原地，桌面端再按实际窗位和目标位置安排移动路线。

桌面自动溜达复用[侧身行走](motion-scene-travel.js)的分层原画与步态。左右脚的落点来自实际路程。选好新位置后使用情景演绎已有的入场、原地动作和退场。

[情景道具](index.html#gear) 只读取[道具母稿](review/scene-props.svg)中的 88 件道具、场地与局部动效。母稿分日常、居家、兴趣与专注、运动四区，复用的分件只绘制一次。可按分类、姿态或名称查找。同一个物件只列一次，「用于」列出引用它的全部姿态。选中[低座自行车](index.html?item=cycle#gear)、[搓衣板](index.html?item=washboard#gear)等可单看分件、导出 SVG，点「看组合」查看它与同场道具的相对位置。选择具体姿态时直接显示整组道具，可继续勾选后导出组合。也可以从[情景演绎](index.html#scenes)点「本姿态道具」直接打开，如[骑自行车](index.html?propsOf=31#gear)。六视图配饰在同一页单独切换。

[后腿](review/body/legs.svg)与[后脚](review/body/feet.svg)在动作中和座具、脚蹬等道具对齐。可直接打开[学习的屈膝与盘腿收脚](index.html?layers=4&pose=14&only=body#rig)、[工作的侧坐屈腿](index.html?layers=4&pose=15&only=body#rig)或[悠闲的斜躺舒腿](index.html?layers=4&pose=3&only=body#rig)。切换「只看身体」和「只看道具」时，页顶的母稿链接随当前分件更新。复制地址或刷新页面可保留筛选与进度。

[红领巾定稿](accessories/scarf.svg) · [金铃定稿](accessories/bell.svg) · [通知喇叭定稿](accessories/megaphone.svg) · [五视图试配](fitting.html) · [切换查看六视图](index.html?item=scarf#gear)

领巾画布 930 × 530，单格 310 × 265。依次为正面、半侧、全侧、半背、全背和俯视。每个视角按可见部件从后向前分组，组内分底色、水彩笔触、折痕和墨线。试配页按格引用前五组，沿裸模下巴和后颈轮廓遮挡领口。修改头颈时同步检查试配页的遮罩。试配页可分别查看裸模、仅戴领巾和挂上金铃的效果。程序继续读取原有素材。

领巾定稿的每个视角都有独立的 `-tie` 组。组内 `-knot` 为后结，`-L` 和 `-R` 以全背为准，分别是横展和下垂的带尾。两条带子从同一结心伸出，转身时保持各自的身份。正面整组隐藏，半侧隐藏远带并沿领圈遮住结心。全侧、半背、全背和俯视可分别调整两条带子的叠压。

金铃画布 960 × 640，单格 320 × 320。上排为正面、半侧、全侧，下排为全背、俯视、仰视。挂环、铃壳、腰线、铃口与高光独立分层，完全遮挡的部位省略。试配页在正面、半侧和全侧分别以铃身中心定位，半侧和全侧随布面整体倾斜，半背与全背隐藏金铃。

通知喇叭画布 960 × 640，单格 320 × 320。上排为正对扩音口、斜前、全侧，下排为斜后、正对吹口、斜俯视。扩音筒、金圈与内壁、吹口与束环、握把、红结和握把侧铃按遮挡关系分组。握把上的铃铛随道具绘制，与胸前金铃分开维护。打开[配饰与道具](index.html#gear)，选择通知喇叭后可切换单个视角。

位图参考为[红领巾](review/accessories/scarf.png)、[胸前金铃](review/accessories/bell.png) 和[通知喇叭](review/accessories/megaphone.png)。同名提示词对应位图，各图独立放大，不能直接比较实物尺寸。

## 原画与设计

- [面部对照](index.html#depth) 可按方向查看[眉斑稿](review/brow-spots.png) 和 [裸模定稿](neutral.svg)。[测量对照位图](review/neutral.png) 与[位图提示词](review/neutral.prompt.txt) 用于核对五官测量和水彩笔触。
- [原始造型基准](../gongxudao-poses.png) 包含八种正面情绪和不同的肢体动作，是现有身份、配色、头身比例和应用图标的依据。
- [原亮度对照](review/form.png) 和 [造型提示词](review/form.prompt.txt) 保留原亮度。[调色稿](review/base.png) 与 [绘制提示词](review/base.prompt.txt) 用于核对颈肩、胸毛和腰臀。首页可切换毛色并叠看穿戴稿，暂不用于程序。
- [中性站姿五视图](review/turnaround.png) 用于穿戴前期对照，配套 [提示词](review/turnaround.prompt.txt)。穿戴造型以[分层五视图](fitting.html)为准。请勿直接将此图裁作游戏图集。
- [四脚着地参考](../reference/ground/ground-user-reference-four-legs.png) 用于核对原始意图。位图中的全侧站轮廓、领巾边缘和毛色差异仅供对照。
- 制作输入就地引用。[正面脸稿](../../../assets/rig-face-center.png)、[左右耳和尾巴](../../../assets/rig-source-2.png)、[眼区遮罩](../../../assets/calibrated-rig-eyes.png) 及各方向身体和脸稿均可从网页的“源图索引”打开。方向源图索引从 0 开始，与区域编号分开。

## 可编辑工作副本

用支持 OpenRaster 的绘图软件打开 [character.ora](../../derived/character/character.ora)。先另存再改。文件有 40 个组，默认只显示 00，切换姿态时关闭上一组。00–32 为平静表情的全部区域，另有 7 个正面表情组。每组从下向上是尾巴、身体与衣饰、画面左耳、画面右耳、脸与眼睛。眼球与眼皮在脸内合成，四肢、领巾、铃铛随身体层导出。此副本不能直接回写程序。

## 透明拼图

以下拼图和 ORA 工作副本取自位图对照工具。新版分层 SVG 从[分层查看](index.html#rig)导出。

统一从左到右、从上到下排列。区域图格为 448 × 448 像素，192 单位的世界画布四边各加 16 单位留白，按 2 像素每单位导出。世界坐标 (x,y) 映射到图格内 (2x+32,2y+32)。各层按原位置叠放，不要单独裁边或居中。

| 图表 | 读取方式 |
| --- | --- |
| [正面八表情](../../derived/character/expressions.png) · [头部八表情](../../derived/character/faces.png) | 4 × 2，平静、喜、怒、哀、乐、惊、恐、悲 |
| [十六向头部](../../derived/character/heads.png) | 4 × 4，对应中圈 01–16，视线沿各区中心方向 |
| [拆分示例](../../derived/character/layers.png) | 6 × 4，行依次为 00、01、17、03，列为合成和从下到上的五层 |
| [尾巴](../../derived/character/regions-tail.png) · [身体](../../derived/character/regions-body.png) · [左耳](../../derived/character/regions-ear-left.png) · [右耳](../../derived/character/regions-ear-right.png) · [脸](../../derived/character/regions-face.png) | 每层 11 × 3，00–32，行号为区域编号整除 11，列号为余数，均从 0 开始 |
| [微动作](../../derived/character/controls.png) | 5 × 11，依次为左耳、右耳、尾巴、横向视线、纵向视线、眨眼、呆毛、胡须、鼻尖、呼吸、领巾。每行五个参数样本，眨眼从睁眼到闭眼，其余以中间格为中性姿态 |
| [后腿拆分](../../derived/character/hind-legs.png) | 烘焙骨架原尺寸 192 × 192，每格不加留白。首格为固定支撑层，其余为近侧腿在 0、30%、52%、78%、100% 的采样 |

## 更新

从仓库根目录运行 `python tools/export_character_sheets.py`。需要 Cargo、Python、NumPy 和 OpenCV。命令重建衍生拼图与分层文件，校验各层叠合结果，不改原画、图集或正在运行的程序。人工修订须单独保存，确认后再更新对应的制作输入。新图登记到[原图清单](../../../specs/原图清单.md)。
