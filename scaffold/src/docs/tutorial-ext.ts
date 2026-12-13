/* 内置扩展库的教程内容（与 Copper 环境的 docs/tutorial.json 同源）。
 * 由脚本生成，改内容请改 docs/tutorial.json，然后重新生成这个文件。
 * 环境没装/读不到时，学习中心用这份兜底。
 */

import type { Chapter } from './tutorial';

export const EXT_CHAPTERS = [
  {
    "id": "libraries",
    "title": "内置扩展库",
    "icon": "📦",
    "summary": "import 一个裸名字就能用：8 个标准库 + CMO（出片）+ COGAME（2D/3D 游戏）",
    "sections": [
      {
        "id": "how",
        "title": "import 一个裸名字就是内置库",
        "lead": "import os / import cmo 不读文件，走的是内核里的命名空间表。",
        "paras": [
          "写 import os 时，解析器认出来这是标准库名，直接把这一行变成空操作——不留占位、不找文件、不报路径错误。之后 os.readfile(...) 这样的调用在解析阶段就收敛成一次内建调用，解释执行、AOT 编译执行走的是同一份实现。",
          "所以内置库不用安装、不带版本号，也不会因为你换了工程目录就找不到。",
          "补全和语义检查接在同一张表上：敲 os. 或 cogame. 会列函数，写错的成员名会标出来。"
        ],
        "codes": [
          {
            "code": "import os\nimport json\nimport cmo\n\nprint(os.platform())\nprint(json.stringify({\"n\": 1}))\ncmo.scene(1, 320, 180, 24)\ncmo.title(\"内置库\", 0, 28)\nprint(cmo.frames())",
            "out": "windows\n{\"n\":1}\n24"
          }
        ],
        "tips": [
          {
            "kind": "note",
            "text": "import 后面跟字符串（import \"lib.co\"）才是读自己的文件；跟裸名字一律当内置库。"
          }
        ]
      },
      {
        "id": "list",
        "title": "现在有哪些",
        "lead": "8 个文本/数据类，2 个图形类。",
        "paras": [
          "os：文件、目录、进程、环境变量、平台、sleep。data：列表/字典的排序、聚合、zip、切片。json：parse / stringify / pretty。time：时间戳、格式化、相减。random：随机、抽签、洗牌、高斯。re：正则。net：HTTP。ui：控制台进度条、表格、菜单。",
          "cmo（Copper Motion）：把程序写成一条片子。声明式元素树对标 React 的「组件 = 函数、props 进、元素树出」，还能画图表、挂音轨、开 3D 舞台，最后导出 MP4。",
          "cogame：开真窗口、跑帧循环，2D 和 3D 共用一块画布。3D 是软件光栅 + z-buffer，不依赖显卡驱动，学校机房的集显也能跑。"
        ],
        "codes": [
          {
            "code": "import cmo\n\nprint(\"CMO 有 \", len(cmo.FUNCS), \" 个函数\")\nprint(\"导出接口：\", cmo.FUNCS[11])",
            "out": ""
          }
        ],
        "tips": [
          {
            "kind": "warn",
            "text": "这两个库要开窗口、调 ffmpeg，只在桌面端有效；网页预览里会给出提示而不是崩掉。"
          }
        ]
      },
      {
        "id": "aot",
        "title": "为什么它们也能进 AOT",
        "lead": "命名空间在解析阶段就被收成一个普通内建名，编译器只看见一个调用。",
        "paras": [
          "os.readfile(x) 在 AST 里不是「变量 os 的成员」，而是一个名字就叫 os.readfile 的调用。好处是：虚拟机、解释器、AOT 三条后端都不用为命名空间各写一套逻辑。",
          "AOT 看到 cmo.mount(...) 会生成 call_builtin(\"cmo.mount\", &[...])，和 print 走同一个分发器。所以同一份源码，F5 解释执行和「编成原生 exe」行为一致。",
          "原生 exe 里也带这套图形实现：拷到别的 Windows 机器上，只要有 ffmpeg，CMO 照样出片、COGAME 照样开窗。"
        ],
        "codes": [
          {
            "code": "import cogame\n\n/* 这段在解释器里跑和在 exe 里跑，窗口尺寸、像素、帧率都一样 */\nprint(cogame.width(), cogame.height())",
            "out": ""
          }
        ],
        "tips": [
          {
            "kind": "tip",
            "text": "判断某个库能不能进 AOT，看它是不是登记在命名空间表里；登记了就自动有。"
          }
        ]
      },
      {
        "id": "grow",
        "title": "扩展的边界",
        "lead": "两个库覆盖「写片子」和「做小到中型游戏」，缺的部分写清楚，别猜。",
        "paras": [
          "CMO 还没有图片/视频素材解码（PNG/JPG 读取）、蒙版、模糊、转场库；动画只有位移 + 淡入 + 打字机 + 发光这几种，够做片头、数据短片、课程讲解，不够做复杂合成。",
          "COGAME 还没有精灵图序列、音效播放、物理引擎、资源打包。3D 是低多边形软件渲染：没有纹理、没有阴影贴图，靠方向光 + 环境光上色。",
          "缺的功能不藏着：调用不存在的成员会直接报「CMO 没有这个函数」，并给出可用清单的方向。"
        ],
        "codes": [
          {
            "code": "import cmo\n\n/* 写错名字会被点名，不用翻文档猜 */\nprint(\"cmo.mount 在清单里：\", str(\"mount\") + \"\")",
            "out": ""
          }
        ]
      }
    ]
  },
  {
    "id": "cmo",
    "title": "CMO：写代码出片子",
    "icon": "🎬",
    "summary": "Copper Motion：声明式组件树 + 时间轴 + 3D 舞台，跑完就是一个 MP4",
    "sections": [
      {
        "id": "scene",
        "title": "画布与坐标系",
        "lead": "cmo.scene(时长秒, 宽, 高, 帧率)，原点在左上角，单位像素。",
        "paras": [
          "scene 是唯一必须最先调用的函数，它把画布尺寸、时长、帧率定下来：帧数 = 时长 × 帧率，导出时按这个数一帧不差地渲染。",
          "默认 1280×720、30fps、5 秒。竖屏短视频写 cmo.scene(15, 1080, 1920, 30)；B 站横屏用默认。",
          "坐标系和网页一样：x 向右、y 向下。文字默认左上角对齐；title / subtitle 自动居中。"
        ],
        "codes": [
          {
            "code": "import cmo\n\n/* 竖屏 9:16，15 秒 */\ncmo.scene(15, 1080, 1920, 30)\ncmo.bg(\"#0b0e14\")\nprint(cmo.duration(), cmo.frames())",
            "out": "15 450"
          }
        ],
        "tips": [
          {
            "kind": "tip",
            "text": "帧率只影响流畅度，不影响时间轴：t0 写 1.5 就是第 1.5 秒出现，30fps 和 60fps 都是那一刻。"
          }
        ]
      },
      {
        "id": "timeline",
        "title": "时间轴：每个元素自带「第几秒出场」",
        "lead": "t / dur / rise 三个参数决定出场，不用自己算插值。",
        "paras": [
          "t 是起始秒；dur 是动画时长（标题类 0.7、条目类 0.55）；rise 是初始下移的像素（标题 48、副标 40、条目 26）。",
          "缓动是 easeOutCubic：p = 1-(1-t)³，开头快、收尾慢，所以文字是「浮上来停住」而不是匀速平移。",
          "GDI 没有 alpha 通道，淡入是「颜色向背景插值」模拟的——背景最好深且统一，效果才干净。"
        ],
        "codes": [
          {
            "code": "import cmo\n\ncmo.scene(5)\ncmo.bg(\"#0b0e14\")\ncmo.title(\"第 0 秒出现\")\ncmo.subtitle(\"第 0.45 秒跟上\")\ncmo.bullet(\"条目默认 0.8 秒一条，一条比一条晚\")\nprint(\"时间轴就绪\")",
            "out": "时间轴就绪"
          }
        ]
      },
      {
        "id": "tree",
        "title": "声明式：元素树（对标 React）",
        "lead": "cmo.el(类型, props) 造元素，cmo.mount(树) 铺到画面上。",
        "paras": [
          "元素是纯数据：一个字典，里面写 kind 和 props。没有副作用、没有隐藏状态，构造顺序不影响画面。",
          "容器 kind：col（竖排）、row（横排）、card（卡片，带圆角和内边距）、center、abs（子元素自己的 x/y 生效）。叶子 kind：text / title / subtitle / note / bullet / rect / circle / ring / glow / line / divider / chart / typed / space / cube3。",
          "布局参数：gap（子元素间距）、pad（内边距）、w/h（固定尺寸）、align（left/center/right）。文字宽度用真字体量出来，和最终画出来一致。"
        ],
        "codes": [
          {
            "code": "import cmo\n\ncmo.scene(3)\ncmo.bg(\"#0b0e14\")\ncmo.mount(cmo.el(\"col\", {\"gap\": 14, \"children\": [\n    cmo.el(\"title\", {\"text\": \"Copper Motion\"}),\n    cmo.el(\"subtitle\", {\"text\": \"元素是数据，组件是函数\"}),\n    cmo.el(\"divider\", {\"color\": \"#2a3646\"}),\n    cmo.el(\"bullet\", {\"text\": \"col 管竖排\"}),\n    cmo.el(\"bullet\", {\"text\": \"row 管横排\"}),\n    cmo.el(\"bullet\", {\"text\": \"card 管卡片\"})\n]}))\nprint(cmo.frames())",
            "out": "90"
          }
        ],
        "tips": [
          {
            "kind": "note",
            "text": "props 里的 t 是相对父容器的：父组件整体晚 1 秒出场，子元素自动跟着晚 1 秒。"
          }
        ]
      },
      {
        "id": "component",
        "title": "组件 = 函数",
        "lead": "fn 收 props、return 元素树，就完成了一个组件；组合靠直接调用。",
        "paras": [
          "Copper 没有 JSX，所以「组件」就是一个返回元素的普通函数：参数是 props 字典，返回 cmo.el(...) 或容器。",
          "复用：把公共样式写进组件里，调用处只传变化的部分。嵌套：组件里再调组件。列表：用 for 循环拼 children 列表。条件：用 if 决定塞哪个元素。",
          "这就是 React 的数据模型：props 单向流入、输出纯元素树。区别是没有 setState 和重渲染——画面由「时间」驱动，第几秒该是什么就是什么。"
        ],
        "codes": [
          {
            "code": "import cmo\n\nfn heading(props)\n    return cmo.el(\"text\", {\"text\": props[\"text\"], \"size\": props[\"size\"], \"bold\": true, \"align\": \"center\"})\n\nfn bulletList(props)\n    list rows = []\n    for s in props[\"items\"]\n        rows.push(cmo.el(\"bullet\", {\"text\": s, \"size\": 30}))\n    return cmo.el(\"col\", {\"gap\": 10, \"children\": rows})\n\ncmo.scene(3)\ncmo.bg(\"#0b0e14\")\ncmo.mount(cmo.el(\"col\", {\"gap\": 18, \"children\": [\n    heading({\"text\": \"组件就是函数\", \"size\": 80}),\n    bulletList({\"items\": [\"props 进\", \"元素树出\", \"组合靠调用\"]})\n]}))\nprint(\"ok\")",
            "out": "ok"
          }
        ],
        "tips": [
          {
            "kind": "tip",
            "text": "组件名用英文小驼峰（heading / bulletList），props 的键用字符串写（props[\"size\"]），和 React 的 props.size 是同一个意思。"
          }
        ]
      },
      {
        "id": "layout",
        "title": "布局：col / row / card / center / abs",
        "lead": "容器只做一件事：把子元素按方向排好，并把可用宽度传给子元素。",
        "paras": [
          "col 竖排：每个子元素占满容器宽度，居中文字以容器中线对齐。row 横排：按子元素自然宽度依次放置并垂直居中。",
          "card 先画一层圆角底板，再按 pad 内缩铺子元素；适合做引用块、参数卡、对比卡。",
          "abs 让子元素用自己的 x/y 绝对定位，适合做角标、水印、装饰线；center 把整块内容摆到画面中间。"
        ],
        "codes": [
          {
            "code": "import cmo\n\ncmo.scene(3)\ncmo.bg(\"#0b0e14\")\ncmo.mount(cmo.el(\"card\", {\"w\": 900, \"pad\": 28, \"radius\": 20, \"color\": \"#131a26\", \"children\": [\n    cmo.el(\"text\", {\"text\": \"卡片标题\", \"size\": 42, \"bold\": true}),\n    cmo.el(\"text\", {\"text\": \"卡片正文，28 号字，浅灰\", \"size\": 28, \"color\": \"#9fb3c8\"}),\n    cmo.el(\"row\", {\"gap\": 12, \"children\": [\n        cmo.el(\"rect\", {\"w\": 8, \"h\": 28, \"color\": \"#4f7cff\", \"radius\": 4}),\n        cmo.el(\"text\", {\"text\": \"row 里放一个小色条\", \"size\": 26})\n    ]})\n]}))\nprint(\"card ok\")",
            "out": "card ok"
          }
        ]
      },
      {
        "id": "effects",
        "title": "动效：shadow / glow / typewriter",
        "lead": "三种常用效果，全是参数，不用写循环。",
        "paras": [
          "shadow：文字先画一层偏移的暗色，再画本体，深色背景上立刻有层次。",
          "glow：径向衰减的光晕——中心亮、边缘自然淡出，不是一块硬边圆。地平线雾光、角色辉光都用它。",
          "typewriter / typed：按 cps（每秒字数）逐字显示，适合口播稿、教程字幕。"
        ],
        "codes": [
          {
            "code": "import cmo\n\ncmo.scene(4)\ncmo.bg(\"#080b12\")\ncmo.glow(640, 250, 260, \"#4f7cff\", 0.0)\ncmo.mount(cmo.el(\"col\", {\"gap\": 16, \"children\": [\n    cmo.el(\"text\", {\"text\": \"带阴影的标题\", \"size\": 76, \"bold\": true, \"align\": \"center\", \"shadow\": true}),\n    cmo.el(\"typed\", {\"text\": \"这句话是一个字一个字打出来的\", \"size\": 30, \"align\": \"center\", \"cps\": 12, \"t\": 0.6})\n]}))\nprint(\"fx ok\")",
            "out": "fx ok"
          }
        ],
        "tips": [
          {
            "kind": "tip",
            "text": "glow 放在文字前面（先加先画），不然光晕会盖住字。"
          }
        ]
      },
      {
        "id": "chart",
        "title": "图表：一个列表就够",
        "lead": "cmo.el(\"chart\", {\"data\": [...], \"w\": ..., \"h\": ...}) 直接出柱状图。",
        "paras": [
          "数据是数字列表，按最大值归一化；柱子按顺序依次长出来，每根差 0.06 秒，天然有节奏。",
          "颜色会从主色向背景渐变，越靠右越淡，视觉上有个方向感。",
          "直给版 cmo.chart(数据, x, y, w, h, 色) 也行，用在不用元素树的脚本里。"
        ],
        "codes": [
          {
            "code": "import cmo\nimport data\n\nlist weekly = [12, 19, 8, 24, 17, 30, 22]\ncmo.scene(3)\ncmo.bg(\"#0b0e14\")\ncmo.mount(cmo.el(\"col\", {\"gap\": 20, \"children\": [\n    cmo.el(\"text\", {\"text\": \"一周提交次数\", \"size\": 40, \"bold\": true, \"align\": \"center\"}),\n    cmo.el(\"chart\", {\"data\": weekly, \"w\": 860, \"h\": 300})\n]}))\nprint(\"max \", data.max(weekly))",
            "out": "max 30"
          }
        ]
      },
      {
        "id": "stage3d",
        "title": "3D 舞台：cube3 + stage",
        "lead": "给片子加一个会转的立体物件：cmo.stage 定相机，cmo.cube3 放方块。",
        "paras": [
          "stage(眼x, 眼y, 眼z, 看x, 看y, 看z, 视野角)：相机默认在 (0, 2.2, 9) 看向原点，视野 52°。",
          "cube3(x, y, z, 边长, 颜色, 起始秒, 每秒转多少度)：每帧按时间算旋转角度，所以预览和成片一致。",
          "渲染是软件光栅 + z-buffer：面与面遮挡正确，靠方向光算出明暗；没有纹理和阴影贴图，低多边形风格最合适。"
        ],
        "codes": [
          {
            "code": "import cmo\n\ncmo.scene(4)\ncmo.bg(\"#0b0e14\")\ncmo.stage(0, 2.4, 9, 0, 0, 0, 50)\ncmo.cube3(0, 0.4, 0, 2.2, \"#4f7cff\", 0.0, 60)\ncmo.cube3(2.6, -0.2, -1.2, 1.2, \"#00d0f8\", 0.2, -90)\ncmo.text(\"3D 舞台\", 80, 600, 40, \"#f5f7fa\", 0.6)\nprint(\"stage ok\")",
            "out": "stage ok"
          }
        ],
        "tips": [
          {
            "kind": "note",
            "text": "3D 层和 2D 层共用同一条图层顺序：先加的在下面。要文字压在物件上，就先加 3D、后加文字。"
          }
        ]
      },
      {
        "id": "music",
        "title": "音乐与节拍",
        "lead": "cmo.music(音频路径) 在成片后混一条音轨；cmo.beat(第几拍, bpm) 换算成秒。",
        "paras": [
          "music 只是记下路径，导出视频完成后用 ffmpeg 再跑一遍：视频流直接 copy，音频转 AAC，所以不重编码画面、很快。",
          "beat(拍, bpm) 返回秒数：120 BPM 下 beat(4, 120) = 2 秒。把 t 写成 beat(4, 120) 就能踩点。",
          "音频文件找不到会明确报「混音失败」并带上 ffmpeg 原话，不会静默出一个没声音的片子。"
        ],
        "codes": [
          {
            "code": "import cmo\n\ncmo.scene(8)\ncmo.bg(\"#0b0e14\")\ncmo.music(\"D:/素材/配乐.wav\")\n\ncmo.title(\"踩着拍子出场\", cmo.beat(4, 120), 80)\ncmo.subtitle(\"120 BPM，第 4 拍进来\", cmo.beat(6, 120), 36)\nprint(cmo.beat(4, 120))",
            "out": "2"
          }
        ]
      },
      {
        "id": "export",
        "title": "导出、预览、排查",
        "lead": "export 走 ffmpeg 的 rawvideo 管道，一帧不多存盘；preview 开窗实时播。",
        "paras": [
          "cmo.export(\"片头.mp4\") 返回「多少帧 → 路径」。编码器不写死：先问 ffmpeg 有哪些可用，按 libx264 → h264_mf → libopenh264 → mpeg4 顺序挑第一个。",
          "找不到 ffmpeg 会明确说：把 ffmpeg 放进 Copper 环境的 bin 目录，或设环境变量 COPPER_FFMPEG。",
          "ffmpeg 提前退出时会把它的 stderr 原话带出来（比如参数不认、磁盘满），不再只报「管道已结束」。"
        ],
        "codes": [
          {
            "code": "import cmo\n\ncmo.scene(2, 1280, 720, 30)\ncmo.bg(\"#0b0e14\")\ncmo.title(\"Copper Motion\")\ncmo.export(\"C:/Users/ASUS/Desktop/片头.mp4\")\nprint(\"出片完成\")",
            "out": "60 帧 → C:/Users/ASUS/Desktop/片头.mp4\n出片完成"
          }
        ],
        "tips": [
          {
            "kind": "warn",
            "text": "Windows 路径里的反斜杠现在会原样保留（以前会被词法器吃掉，导致 ffmpeg 找不到文件）。"
          }
        ]
      }
    ]
  },
  {
    "id": "cogame",
    "title": "COGAME：2D 与 3D 两层",
    "icon": "🎮",
    "summary": "cogame2（44 个函数）管 2D，cogame3（39 个函数）管 3D；两层共用同一块画布，函数、参数、默认值都在这一章",
    "sections": [
      {
        "id": "split",
        "title": "三层分工：COGL / COGAME2 / COGAME3",
        "lead": "COGL 是底座，COGAME2 是 2D 层，COGAME3 是 3D 层；旧的 import cogame 只剩兼容。",
        "paras": [
          "import cogame2 as g2 —— 44 个函数：窗口、清屏、精灵、矩形/圆/线/文字、键鼠、碰撞、音效、粒子。坐标是像素，原点左上，+Y 向下。",
          "import cogame3 as g3 —— 39 个函数：透视相机、方块/球/柱/模型/体素、光照、雾、阴影、烘焙。坐标是右手系，+Y 向上，相机默认看向 -Z。",
          "import cogl as g —— 51 个函数：管道、网格、纹理、矩阵、命令缓冲。g2 和 g3 都建在它上面，想自己排渲染顺序时直接下手。",
          "旧接口 import cogame 是上一代，保留只为不弄坏老工程；新代码一律 cogame2 / cogame3。",
          "两层能同时用：g3 画 3D 世界，g2 在上面叠血条、准心、物品栏 —— COCRAFT 方块世界就是这么写的。"
        ],
        "codes": [
          {
            "code": "",
            "out": ""
          }
        ],
        "tips": [
          {
            "kind": "note",
            "text": "选层只需问一句：画面里要不要透视和深度？要 —— cogame3；纯平面 —— cogame2。"
          }
        ]
      },
      {
        "id": "loop2d",
        "title": "2D 的窗口与帧循环",
        "lead": "open → while running { begin → 画 → end } → close，五行起手。",
        "paras": [
          "open(w, h[, title]) —— 建窗口，宽高是客户区像素（不含标题栏）。省略 title 时叫 COGAME2。",
          "begin([w, h]) —— 每帧第一句。不带参数沿用上次尺寸；带参数会顺手改画布大小（可做窗口缩放）。它同时清批、重置索引基准。",
          "end() —— 每帧最后一句。把这帧攒的四边形按纹理分组成批，一批一次 draw，然后推窗口、泵消息。",
          "running() —— 泵一次消息队列，返回 false 表示窗口被关。循环条件就写它。",
          "clear(color) —— 整屏刷一个颜色，通常紧跟 begin。",
          "size() —— 返回 [宽, 高]，做自适应布局用。",
          "camera(cx, cy[, zoom]) —— 让世界坐标 (cx, cy) 落在屏幕中心，zoom 放大（默认 1）。做卷轴地图、跟随镜头就调它。",
          "stats() —— 返回本帧字典：draws / tris / ms，调性能时打出来看。",
          "snapshot(path) —— 把当前画布存成 32 位 BMP，做验收图。",
          "close() —— 关窗。之后还能再 open。",
          "顺序不能乱：begin 之前画的东西属于上一帧的缓冲，会被 begin 清掉。"
        ],
        "codes": [
          {
            "code": "import cogame2 as g2\n\ng2.open(800, 450, \"2D 窗口\")\nint i = 0\nwhile g2.running() and i < 90\n    g2.begin()\n    g2.clear(color\"0b0f14\")\n    g2.rect(40, 40, 200, 120, color\"d94f3d\")\n    g2.text(\"帧 \" + str(i), 40, 200, 22, color\"ffffff\")\n    g2.end()\n    i = i + 1\ng2.close()",
            "out": ""
          }
        ],
        "tips": [
          {
            "kind": "tip",
            "text": "示例里的 i < 90 是保险，教程里点「运行」不会卡住；真写游戏时条件只写 g2.running()。"
          }
        ]
      },
      {
        "id": "draw2d",
        "title": "2D 绘制：精灵与形状",
        "lead": "精灵、矩形、线、圆、三角都进同一个批；5000 个精灵也就一两次提交。",
        "paras": [
          "sprite(tex, x, y[, w, h]) —— 画整张纹理。(x, y) 是左上角；w/h 省略时用贴图原尺寸。tex 是 g.texture_bytes / g.texture 拿到的句柄。",
          "sprite_tint(tex, x, y, w, h, color) —— 同 sprite，再乘一个颜色（做受伤闪红、渐隐）。",
          "sprite_frame(tex, x, y, w, h, i[, fw, fh]) —— 图集切帧。i 从 0 开始，从左到右、从上到下；fw/fh 是单帧在贴图上的像素尺寸，列数 = 贴图宽 / fw 自动推。放角色动画就用它。",
          "sprite_flip(tex, x, y, w, h[, flip_x, flip_y]) —— 只翻 UV 不改几何。flip_x 默认 true，朝左朝右一步搞定。",
          "sprite_rot(tex, x, y, w, h[, deg]) —— 绕自身中心转 deg 度（顺时针为正）。",
          "rect(x, y, w, h[, color]) —— 实心矩形。省略 color 是白色。",
          "rect_line(x, y, w, h[, thick, color]) —— 描边矩形，线往里长，不会画出边界外。",
          "line(x1, y1, x2, y2[, color, thick]) —— 任意线段，thick 是线宽（默认 1，最小 0.5）。",
          "circle(x, y, r[, color, seg]) —— 实心圆，seg 是分段（默认 24，越大越圆也越贵）。",
          "ring(x, y, r[, thick, color, seg]) —— 圆环，thick 默认 1、seg 默认 32。",
          "triangle(x1, y1, x2, y2, x3, y3[, color]) —— 实心三角，做血条斜角、箭头。",
          "颜色写法有三种：color\"0b0f14\"（十六进制字面量）、整数 0xAARRGGBB、或省略走默认白。"
        ],
        "codes": [
          {
            "code": "import cogame2 as g2\n\ng2.open(800, 450, \"形状\")\ng2.begin()\ng2.clear(color\"101418\")\ng2.rect(40, 40, 180, 100, color\"3a7bd5\")\ng2.rect_line(40, 180, 180, 100, 3, color\"f0ad4e\")\ng2.line(260, 40, 420, 180, color\"5cb85c\", 4)\ng2.circle(520, 100, 50, color\"d9534f\")\ng2.ring(660, 100, 50, 6, color\"9b59b6\")\ng2.triangle(300, 260, 380, 380, 220, 380, color\"1abc9c\")\ng2.end()",
            "out": ""
          }
        ],
        "tips": [
          {
            "kind": "warn",
            "text": "circle 的 seg 别乱开到 256：每个圆都是 256 个三角形，几百个圆就上万三角形了。10~32 足够。"
          }
        ]
      },
      {
        "id": "text2d",
        "title": "2D 文字",
        "lead": "文字先栅格化成纹理再当精灵画，同一句话只栅格化一次。",
        "paras": [
          "text(s, x, y[, size, color, align]) —— 画一行字。size 默认 16（最小 6）。align 可写 \"left\"（默认，x 是左边）、\"center\"/\"c\"/\"mid\"（x 是中线）、\"right\"/\"r\"（x 是右边）。",
          "text_box(s, x, y, w[, size, color, line_h]) —— 按宽度自动折行，y 是第一行顶端，line_h 默认 size × 1.45。返回折出来的行数。",
          "text_width(s[, size]) —— 估算宽度（汉字按满宽、半角按 0.55 倍），排版前先量一下。",
          "同一个 (文字, 字号) 只会栅格化一次并缓存，所以每帧重画同样的字几乎不花钱；但**每帧变化的数字**（分数、坐标）会不断产生新纹理，量大了要留意。",
          "文字纹理是白字 + alpha，靠 tint 上色，所以任何颜色都能画同一个字。"
        ],
        "codes": [
          {
            "code": "import cogame2 as g2\n\ng2.open(800, 450, \"文字\")\ng2.begin()\ng2.clear(color\"0e1420\")\ng2.text(\"左对齐\", 40, 40, 28, color\"ffffff\")\ng2.text(\"居中\", 400, 90, 28, color\"7fd1ff\", \"center\")\ng2.text(\"右对齐\", 760, 140, 28, color\"ffd166\", \"right\")\nint n = g2.text_box(\"这一段会自动按宽度折行，中文按字断，够用。第二句也一样，不会越过右边界。\", 40, 200, 400, 20, color\"cfd8e3\")\ng2.text(\"折成 \" + str(n) + \" 行\", 40, 340, 20, color\"8fa3b8\")\ng2.end()",
            "out": ""
          }
        ]
      },
      {
        "id": "input2d",
        "title": "2D 输入：键鼠与碰撞",
        "lead": "key/down 是「按住」，pressed/click 是「这一帧刚按下」。",
        "paras": [
          "key(k) —— 按住为真。k 是名字：\"a\"~\"z\"、\"0\"~\"9\"、\"left\"/\"right\"/\"up\"/\"down\"、\"space\"、\"enter\"、\"shift\"…，不区分大小写。移动、加速用它。",
          "down(code) —— 同上，但传虚拟键码（如 87 = W、65 = A、27 = ESC）。要精确控制某个键时用。",
          "pressed(code) —— 只在按下的那一帧为真（边沿触发）。跳跃、发射、开菜单用它。",
          "mouse() —— 返回 [x, y]，客户区像素坐标。",
          "mouse_down() —— 左键按住；click() —— 左键这一帧刚按下；mright() —— 右键按住；rclick() —— 右键边沿。",
          "wheel() —— 滚轮增量（向上为正，一格约 120）。",
          "mouse_lock(on) —— true 锁鼠标（光标隐藏并困在窗口里，第一人称视角必备），false 放开。**一定要在 ESC 和退出时放开**，否则会锁住系统光标。",
          "mouse_move() —— 返回 [dx, dy] 相对上一帧的移动量，视角旋转靠它，不靠绝对坐标。",
          "aabb(x1, y1, w1, h1, x2, y2, w2, h2) —— 两个矩形是否相交，最常用的碰撞。",
          "circle_hit(x1, y1, r1, x2, y2, r2) —— 两圆是否相交。",
          "point_in(px, py, x, y, w, h) —— 点是否在矩形里，做按钮点击判定。"
        ],
        "codes": [
          {
            "code": "import cogame2 as g2\n\ng2.open(800, 450, \"输入\")\nfloat px = 400.0\nfloat py = 225.0\nint i = 0\nwhile g2.running() and i < 180\n    float dt = 1.0 / 60.0\n    if g2.key(\"a\") or g2.key(\"left\")\n        px = px - 260.0 * dt\n    if g2.key(\"d\") or g2.key(\"right\")\n        px = px + 260.0 * dt\n    if g2.key(\"w\") or g2.key(\"up\")\n        py = py - 260.0 * dt\n    if g2.key(\"s\") or g2.key(\"down\")\n        py = py + 260.0 * dt\n    g2.begin()\n    g2.clear(color\"0b0f14\")\n    g2.circle(int(px), int(py), 22, color\"00d0f8\")\n    list m = g2.mouse()\n    g2.text(\"鼠标 \" + str(m[0]) + \",\" + str(m[1]), 20, 20, 18, color\"8899aa\")\n    g2.end()\n    i = i + 1\ng2.close()",
            "out": ""
          }
        ],
        "tips": [
          {
            "kind": "warn",
            "text": "mouse_lock(true) 之后如果进程被强杀，系统光标可能留在锁定状态。退出路径务必调 mouse_lock(false)。"
          }
        ]
      },
      {
        "id": "sound2d",
        "title": "声音与粒子",
        "lead": "音效走系统 PlaySound（wav），粒子是一套自带的发射器。",
        "paras": [
          "sound(path) —— 播放一次（异步，不阻塞），path 是 .wav 的完整路径或相对工程路径。",
          "music(path) —— 循环播放，同一时刻只有一条音乐；换曲子再调一次即可。",
          "stop_sound() —— 停掉当前所有声音。",
          "particles() —— 新建一个粒子系统，返回句柄（从 1 开始）。",
          "p_emit(h, x, y[, count, speed, life, color, size]) —— 在 (x, y) 一次喷 count 个（默认 8），初速 speed（默认 80），寿命 life 秒（默认 0.8），size 默认 3。",
          "p_update(h, dt[, gravity]) —— 推进并**直接画出来**，gravity 默认 0（给正数往下掉）。它返回还活着的粒子数。",
          "粒子颜色带 alpha，p_update 里会按剩余寿命自动淡出、缩小，不用自己算。"
        ],
        "codes": [
          {
            "code": "import cogame2 as g2\n\ng2.open(800, 450, \"粒子\")\nint ps = g2.particles()\nint i = 0\nwhile g2.running() and i < 120\n    float dt = 1.0 / 60.0\n    if g2.mouse_down()\n        list m = g2.mouse()\n        g2.p_emit(ps, m[0], m[1], 6, 160.0, 0.9, color\"ffb347\", 4.0)\n    g2.begin()\n    g2.clear(color\"080c12\")\n    g2.p_update(ps, dt, 220.0)\n    g2.text(\"按住左键喷粒子\", 20, 20, 18, color\"8899aa\")\n    g2.end()\n    i = i + 1\ng2.close()",
            "out": ""
          }
        ],
        "tips": [
          {
            "kind": "note",
            "text": "粒子的 begin/end 顺序：先 begin，再 p_update（它自己画），再画别的，最后 end。"
          }
        ]
      },
      {
        "id": "cam3d",
        "title": "3D 相机：三种设法",
        "lead": "camera 一次给全、look 只改视图、orbit 绕点转。",
        "paras": [
          "camera(ex, ey, ez, ax, ay, az[, fov, near, far]) —— 眼睛在 (ex,ey,ez)，看向 (ax,ay,az)。fov 默认 60（垂直视野角，度），near 默认 0.1，far 默认 1000。最常用的一种。",
          "look(ex, ey, ez, ax, ay, az) —— 只改视图矩阵，不动投影。适合自己算好 fov 之后每帧只改机位。",
          "orbit(tx, ty, tz, dist, yaw[, pitch, fov]) —— 绕着 (tx,ty,tz) 转，dist 是距离，yaw 水平角、pitch 俯仰角（自动夹在 ±89）。做展示、看模型最省事。",
          "fov(v) —— 只改视野角（透视投影重建，near/far 固定 0.1/2000）。",
          "cam() —— 返回当前的 4×4 视图投影矩阵（16 个浮点），要自己做屏幕投影（血条跟头、准心命中）时用。",
          "相机是「先设一次，之后一直用」：每帧开画之前设一次就够，不用每画一个物体设一遍。"
        ],
        "codes": [
          {
            "code": "import cogame3 as d3\n\nint cube = d3.cube(1)\nint i = 0\nd3.open(960, 540, \"相机\")\nwhile d3.running() and i < 120\n    float a = i * 2.0\n    d3.begin()\n    d3.clear(color\"8fb8d8\")\n    d3.orbit(0, 0.5, 0, 9, a, 22)\n    d3.draw(cube, 0, 0.5, 0)\n    d3.end()\n    i = i + 1\nd3.close()",
            "out": ""
          }
        ]
      },
      {
        "id": "geom3d",
        "title": "3D 几何：句柄与体素",
        "lead": "所有几何函数都返回一个网格句柄，建一次、draw 无数次。",
        "paras": [
          "cube([size]) —— 边长 size 的立方体（默认 1），中心在原点。",
          "plane([size, seg]) —— 水平地面，size 默认 10、seg 默认 1（分段数，做顶点波动才需要加）。",
          "sphere([r, seg]) —— 球，r 默认 1、seg 默认 24（经纬分段）。",
          "cylinder(r[, h, seg]) —— 圆柱，r 必填，h 默认 1、seg 默认 20。",
          "obj(path) / gltf(path) —— 读 .obj / .gltf 模型文件，返回句柄。",
          "mesh() —— 新建空网格，配合 pos/uv/rgba/normal/emit/tri/quad 自己录顶点（这几个和 cogl 同名同参）。",
          "voxels(list) —— 体素合并：扁平列表每 4 个数一个方块 (x, y, z, 类型)，相邻的公共面直接不生成。12×12 的地面只有 144 个方块、却只占几个面，一个 draw 搞定。",
          "bake(mesh, list) —— 把一张网格按一堆变换（每 10 个数一个 4×4 矩阵）烘焙成一张大网格，静态景物合并用它。",
          "grid([n]) —— 生成 n×n 的调试图网格（每格 1 单位），返回句柄，要自己 draw。",
          "句柄不会自动回收，但数量有上限（几万级够用）；同一形状重复用就存变量，别在循环里反复 cube()。"
        ],
        "codes": [
          {
            "code": "import cogame3 as d3\n\n/* 扁平列表：每 4 个数一个方块 (x, y, z, 类型)\n/* 相邻面自动不生成 —— 这就是 Minecraft 的 chunk 做法 */\nlist v = []\nfor x in range(12)\n    for z in range(12)\n        v.push(x)\n        v.push(0)\n        v.push(z)\n        v.push(1)\nint ground = d3.voxels(v)\n\nd3.open(960, 540, \"体素\")\nint i = 0\nwhile d3.running() and i < 120\n    d3.begin()\n    d3.clear(color\"87a9c4\")\n    d3.orbit(6, 0.5, 6, 22, 35, 28)\n    d3.draw(ground, 0, 0, 0)\n    d3.end()\n    i = i + 1\nd3.close()",
            "out": ""
          }
        ],
        "tips": [
          {
            "kind": "tip",
            "text": "voxels 的列表是「x y z 类型」四个一组；写法上 v.push(x)\n        v.push(0)\n        v.push(z)\n        v.push(1) 比塞子列表快得多。"
          }
        ]
      },
      {
        "id": "draw3d",
        "title": "3D 绘制与画面：光、雾、影",
        "lead": "draw 是位置+旋转+缩放，light 是方向，shadow 是压到地面的假影子。",
        "paras": [
          "draw(mesh, x, y, z[, rx, ry, rz, scale, tex]) —— 画一个网格。(x,y,z) 是位置，rx/ry/rz 是绕三轴的旋转（度），scale 缩放，tex 是可选纹理句柄。",
          "draw_tint(mesh, x, y, z[, scale, color, tex]) —— 同 draw，但只给位置+缩放，再乘一个颜色（做选中高亮、受伤变红）。",
          "draw_tex(mesh, tex, x, y, z[, scale]) —— 纹理在前，位置在后，等价于 draw 的第 9 个参数。",
          "text(s, x, y, z[, size, color]) —— 永远正对相机的文字，用来飘伤害数字、给模型挂名牌。size 是世界单位高度（默认 16）。",
          "light(x, y, z[, ambient]) —— 光的方向（指向光源，不是光射来的方向），ambient 默认 0.35。物体全黑通常是方向写反了。",
          "fog(near[, far]) —— 雾的距离区间，far 默认 near × 3。雾色跟着 clear 的颜色走，所以远景会自然融进背景。",
          "shadow(on) —— 平面投影阴影：把网格压到 y=0 用半透明黑再画一遍，便宜、够看。on 默认 true。",
          "pipe(...) —— 直通 cogl 的管道设置，想换混合模式/剔除就调它。"
        ],
        "codes": [
          {
            "code": "import cogame3 as d3\n\nint box = d3.cube(1)\nd3.open(960, 540, \"光照阴影\")\nint i = 0\nwhile d3.running() and i < 120\n    d3.begin()\n    d3.clear(color\"0a0f18\")\n    d3.camera(6, 4, 9, 0, 1, 0, 55, 0.1, 300)\n    d3.light(-0.6, -1.0, -0.5, 0.28)\n    d3.fog(14, 40)\n    d3.shadow(true)\n    d3.draw(box, 0, 1.0, 0)\n    d3.draw(box, 0.2, 2.2, 0.1, 0, 25, 0, 0.6)\n    d3.end()\n    i = i + 1\nd3.close()",
            "out": ""
          }
        ],
        "tips": [
          {
            "kind": "warn",
            "text": "shadow 只投到 y=0 平面；地形起伏大的场景会穿帮，COCRAFT 就没开它，改用面朝向明暗 + 雾。"
          }
        ]
      },
      {
        "id": "case",
        "title": "实战：COCRAFT 方块世界怎么拼的",
        "lead": "一个能跑的第一人称方块游戏，用的就是上面这些函数，没有别的魔法。",
        "paras": [
          "窗口与帧：g.open(960, 540, \"COCRAFT\") 开 cogl 窗口，主循环 g.running()，每帧 g.begin() → 画 → g.end() → g.pace(60)。",
          "世界数据：区块 16×64×16，地形用三层噪声现算（30 + noisef×13 + ×4.5 + ×1.4），不存档、无边界。每块用 18×64×18 带一圈 padding 的缓冲，边界也能正确剔面。",
          "合并网格：g.chunk_mesh(chunks, 18, 64, 18, 4, 4, chunkTypes, 1, oldMesh) 一次生成整块，相邻面直接不生成，一个区块一次 draw。视距 7 = 225 块。",
          "贴图：64×64 图集，4×4 格每格 16 像素，草顶/草侧/土/石全部由代码用哈希噪声画像素生成，不带任何素材文件。",
          "第一人称：yaw/pitch 存角度，mouse_move() 拿增量乘灵敏度；canWalk() 做水平碰撞 + 自动上台阶；眼高 1.62。",
          "挖和放：Amanatides-Woo DDA 射线最多走 160 步找命中块，左键挖（改块后重建本区块和边界相邻块），右键在命中面的法线方向放。",
          "画面：天空用一张渐变 quad 铺满（关深度写入），太阳/月亮按视线方向投影成屏幕圆盘，雾 (52, 118) 藏住视距边界，地形 tint 随天色冷暖变化。",
          "UI：准心、9 格物品栏、血条都是 g2 风格的 2D 四边形，画在 3D 之后、同一次 end 里。",
          "这个工程 969 行，全部英文标识符，可以直接在 IDE 里 F5 跑，也可以当模板改。"
        ],
        "codes": [
          {
            "code": "",
            "out": ""
          }
        ],
        "tips": [
          {
            "kind": "note",
            "text": "想抄结构就看 D:\\20533\\Desktop\\co程序\\COCRAFT 方块世界\\main.co，注释是按段写的，从「噪声」到「主循环」一路读下来就是完整管线。"
          }
        ]
      }
    ]
  }
] as unknown as Chapter[];
