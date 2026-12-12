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
            "code": "import cmo\n\nfn 标题(props)\n    return cmo.el(\"text\", {\"text\": props[\"text\"], \"size\": props[\"size\"], \"bold\": true, \"align\": \"center\"})\n\nfn 列表(props)\n    list 行 = []\n    for s in props[\"items\"]\n        行.push(cmo.el(\"bullet\", {\"text\": s, \"size\": 30}))\n    return cmo.el(\"col\", {\"gap\": 10, \"children\": 行})\n\ncmo.scene(3)\ncmo.bg(\"#0b0e14\")\ncmo.mount(cmo.el(\"col\", {\"gap\": 18, \"children\": [\n    标题({\"text\": \"组件就是函数\", \"size\": 80}),\n    列表({\"items\": [\"props 进\", \"元素树出\", \"组合靠调用\"]})\n]}))\nprint(\"ok\")",
            "out": "ok"
          }
        ],
        "tips": [
          {
            "kind": "tip",
            "text": "组件名可以是中文，props 的键用字符串写（props[\"size\"]），和 React 的 props.size 是同一个意思。"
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
            "code": "import cmo\nimport data\n\nlist 周 = [12, 19, 8, 24, 17, 30, 22]\ncmo.scene(3)\ncmo.bg(\"#0b0e14\")\ncmo.mount(cmo.el(\"col\", {\"gap\": 20, \"children\": [\n    cmo.el(\"text\", {\"text\": \"一周提交次数\", \"size\": 40, \"bold\": true, \"align\": \"center\"}),\n    cmo.el(\"chart\", {\"data\": 周, \"w\": 860, \"h\": 300})\n]}))\nprint(\"max \", data.max(周))",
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
    "title": "COGAME：开窗做游戏（2D + 3D）",
    "icon": "🎮",
    "summary": "一个真窗口、一条帧循环、一套 2D 绘制 + 一套软件 3D，够写中大型游戏骨架",
    "sections": [
      {
        "id": "loop",
        "title": "开窗与帧循环",
        "lead": "open → while running → 画 → flip → close，五行就是最小游戏。",
        "paras": [
          "cogame.open(宽, 高, \"标题\") 开一个客户区正好这么大的窗口，内部是一块 32 位 DIB，所有绘制都落在内存里，flip 时一次性贴到窗口。",
          "running() 泵一次消息队列，返回 false 表示窗口被关掉了——循环条件写它，点右上角 × 就能正常退出。",
          "close() 关窗口。忘记关也不会残留：进程结束时系统会收，但养成写的习惯。"
        ],
        "codes": [
          {
            "code": "import cogame\n\ncogame.open(480, 320, \"最小游戏\")\nint i = 0\nwhile cogame.running() and i < 60\n    cogame.clear(\"#101820\")\n    cogame.rect(20 + i * 6, 140, 40, 40, \"#00d0f8\")\n    cogame.flip()\n    i = i + 1\ncogame.close()\nprint(\"跑了 \", i, \" 帧\")",
            "out": "跑了 60 帧"
          }
        ],
        "tips": [
          {
            "kind": "warn",
            "text": "示例里加了 i < 60 的保险，教程里点「运行」不会卡住；真写游戏时条件只写 cogame.running()。"
          }
        ]
      },
      {
        "id": "input",
        "title": "输入：键盘与鼠标",
        "lead": "key 是「按住」，hit 是「这一帧刚按下」；鼠标四个函数。",
        "paras": [
          "cogame.key(\"左\") / key(\"a\") / key(\"space\")：方向键和 WASD 都认，不区分大小写。按住就一直 true，适合移动。",
          "cogame.hit(\"space\")：只在按下的那一帧 true，适合跳跃、发射、确认。",
          "鼠标：mx() / my() 是客户区坐标，mouse() 是左键按住，click() 是这一帧刚按下（消费掉）。"
        ],
        "codes": [
          {
            "code": "import cogame\n\ncogame.open(480, 320, \"输入\")\nint x = 220\nint i = 0\nwhile cogame.running() and i < 90\n    if cogame.key(\"左\")\n        x = x - 4\n    if cogame.key(\"右\")\n        x = x + 4\n    cogame.clear(\"#101820\")\n    cogame.rect(x, 140, 40, 40, \"#4f7cff\")\n    cogame.text(\"x = \" + str(x), 16, 16, 22, \"#9fb3c8\")\n    cogame.flip()\n    i = i + 1\ncogame.close()",
            "out": ""
          }
        ]
      },
      {
        "id": "draw2d",
        "title": "2D 绘制与效果",
        "lead": "rect / circle / ring / line / text 是基础，alpha_rect / alpha_circle 做半透明。",
        "paras": [
          "rect 支持圆角（第六个参数），circle / ring 画实心圆和圆环，line 带宽度。text 最后一个参数 true 是粗体。",
          "半透明：alpha_rect(…, 透明度) 和 alpha_circle(…) 是硬边的平涂混色；glow(…) 走径向衰减，做粒子光点、地平线雾光、角色辉光。",
          "pixel(x, y, 色) 直接写一个像素；做残影、扫描线、噪声这类效果时最省。vgrad(上色, 下色) 铺竖直渐变背景。"
        ],
        "codes": [
          {
            "code": "import cogame\n\ncogame.open(480, 320, \"效果\")\ncogame.vgrad(\"#0b1220\", \"#16233a\")\ncogame.alpha_rect(40, 40, 400, 240, \"#000000\", 0.25)\ncogame.ring(120, 120, 46, 6, \"#4f7cff\")\ncogame.circle(240, 120, 26, \"#00d0f8\")\ncogame.glow(360, 120, 40, \"#ff9f43\", 0.5)\ncogame.line(60, 220, 420, 220, \"#2a3646\", 2)\ncogame.text(\"alpha / glow / vgrad\", 60, 240, 24, \"#ffffff\", true)\ncogame.snapshot(\"C:/Users/ASUS/Desktop/效果.bmp\")\ncogame.flip()\ncogame.close()",
            "out": ""
          }
        ]
      },
      {
        "id": "time",
        "title": "时间：dt / time / fps",
        "lead": "速度要乘 dt，动画才和帧率无关。",
        "paras": [
          "dt() 返回上一帧到这一帧的秒数（上限 0.25，避免卡顿后瞬移）。写「每秒 200 像素」就是 x = x + 200 * dt()。",
          "time() 是开窗到现在的秒数，做周期性动画（呼吸、旋转、闪烁）很方便：sin(time() * 2)。",
          "fps() 给当前帧率，调试面板上打出来，掉帧一眼看见。"
        ],
        "codes": [
          {
            "code": "import cogame\nimport math\n\ncogame.open(480, 320, \"dt\")\nfloat x = 0.0\nint i = 0\nwhile cogame.running() and i < 90\n    x = x + 220.0 * cogame.dt()\n    if x > 480.0\n        x = 0.0\n    cogame.clear(\"#101820\")\n    cogame.circle(int(x), 160 + int(math.sin(cogame.time() * 3.0) * 40.0), 18, \"#00d0f8\")\n    cogame.flip()\n    i = i + 1\ncogame.close()",
            "out": ""
          }
        ],
        "tips": [
          {
            "kind": "tip",
            "text": "移动/物理一律乘 dt；只有像素级特效（噪点、抖动）可以直接按帧算。"
          }
        ]
      },
      {
        "id": "camera3d",
        "title": "3D：相机",
        "lead": "camera(视野, 近平面, 远平面) + look(眼, 看) 就有一台透视相机。",
        "paras": [
          "右手坐标系：+x 向右、+y 向上、+z 朝屏幕外。相机默认看向 -z。",
          "look(ex, ey, ez, tx, ty, tz)：眼睛在哪、看向哪。up(x, y, z) 改「上方向」，默认 (0, 1, 0)。",
          "camera 同时清一次深度缓冲；clear3 也会清，所以每帧开头调 clear3 最稳。"
        ],
        "codes": [
          {
            "code": "import cogame\n\ncogame.open(560, 360, \"3D 相机\")\ncogame.camera(58, 0.1, 500)\ncogame.look(6, 4.2, 8, 0, 0.8, 0)\ncogame.clear3(\"#0b1220\")\ncogame.plane(0, 60, \"#16202e\")\ncogame.grid(0, 60, 4, \"#22303f\")\ncogame.cube(0, 0.8, 0, 1.6, \"#4f7cff\")\ncogame.snapshot(\"C:/Users/ASUS/Desktop/3d.bmp\")\ncogame.flip()\ncogame.close()",
            "out": ""
          }
        ]
      },
      {
        "id": "transform3d",
        "title": "3D：变换栈与图元",
        "lead": "push / translate / rotate / scale / pop，和 OpenGL 的老式矩阵栈一个手感。",
        "paras": [
          "reset() 把模型矩阵清成单位阵；push()/pop() 保存与恢复，适合「父物体带一堆子物体」（车带轮子、玩家带武器）。",
          "rotate(\"y\", 45) 绕轴转，轴写 x / y / z；scale(2) 等比，也可以 scale(x, y, z)。",
          "图元：cube(x,y,z,边长,色)、box(x,y,z,宽,高,深,色)、sphere(x,y,z,半径,色,分段)、plane(y,尺寸,色)、grid(y,尺寸,步长,色)、tri3(9 个数, 色)、line3(6 个数, 色, 宽)、text3(文本, x,y,z, 字号, 色)。"
        ],
        "codes": [
          {
            "code": "import cogame\n\ncogame.open(560, 360, \"3D 变换\")\ncogame.camera(55, 0.1, 500)\ncogame.look(0, 3.4, 9, 0, 0.8, 0)\ncogame.clear3(\"#0b1220\")\ncogame.grid(0, 40, 4, \"#22303f\")\n\nfor i in range(4)\n    cogame.push()\n    cogame.translate(-4.5 + i * 3.0, 0.9, 0)\n    cogame.rotate(\"y\", i * 24)\n    cogame.cube(0, 0, 0, 1.4, \"#4f7cff\")\n    cogame.pop()\n\ncogame.reset()\ncogame.translate(0, 3.0, 0)\ncogame.sphere(0, 0, 0, 0.9, \"#00d0f8\", 16)\ncogame.snapshot(\"C:/Users/ASUS/Desktop/变换.bmp\")\ncogame.flip()\ncogame.close()",
            "out": ""
          }
        ]
      },
      {
        "id": "shading",
        "title": "3D：z-buffer、光照、剔除",
        "lead": "遮挡是逐像素深度测试，明暗是兰伯特，背面剔除默认开着。",
        "paras": [
          "每个三角形进光栅前先算世界空间法线，dot(法线, 反光方向) 得到亮度；亮度 = ambient + (1 - ambient) × 最大值。",
          "cull(true) 剔背面（默认）；画地面这类双面片就 cull(false)，或者直接用 plane（它自己会画正反两面）。",
          "light(x, y, z) 改光的方向，ambient(0.32) 改环境光。物体全黑通常是法线反了，或者光方向写成了 +y。",
          "fog(雾色, 起始距离, 全雾距离) 按距离把远景淡进雾色：大场景靠它藏住远平面边界，也顺手盖掉远处深度抖动；fog() 不带参数就关掉。",
          "球体用的是逐顶点点法线 + 逐像素插值 + 高光，所以是光滑球；方块这类平面体仍是硬边面法线，符合预期。"
        ],
        "codes": [
          {
            "code": "import cogame\n\ncogame.open(560, 360, \"光照\")\ncogame.camera(55, 0.1, 500)\ncogame.look(4, 3.2, 7, 0, 1.0, 0)\ncogame.light(-0.6, -1.0, -0.5)\ncogame.ambient(0.28)\ncogame.clear3(\"#0a0f18\")\ncogame.plane(0, 40, \"#141d2a\")\ncogame.cube(0, 1.0, 0, 2.0, \"#4f7cff\")\ncogame.sphere(2.6, 1.0, 0, 1.0, \"#ff9f43\", 18)\ncogame.snapshot(\"C:/Users/ASUS/Desktop/光照.bmp\")\ncogame.flip()\ncogame.close()",
            "out": ""
          }
        ]
      },
      {
        "id": "structure",
        "title": "写大一点的游戏：结构建议",
        "lead": "状态、更新、绘制三段分开；碰撞先用 AABB，够九成场景。",
        "paras": [
          "推荐骨架：open → 初始化状态 → while running { 读输入 → 更新（乘 dt）→ clear3/clear → 画 → flip } → close。画的时候只读状态，出问题好定位。",
          "把实体写成字典列表（x, y, z, vx, vy, 血, 类型），更新循环遍历一次，绘制循环再遍历一次——加敌人、加子弹都只是往列表里 push。",
          "碰撞：cogame.aabb(ax, ay, aw, ah, bx, by, bw, bh) 判定 2D 矩形；3D 场景先用水平距离 + 高度区间，别上真正的网格碰撞，性能不划算。",
          "窗口别开太大：软件渲染 800×600 很稳，1080p 会吃 CPU；3D 场景三角形控制在几万以内。"
        ],
        "codes": [
          {
            "code": "import cogame\n\ncogame.open(720, 460, \"接方块 3D\")\ncogame.camera(55, 0.1, 400)\ncogame.look(0, 5.5, 9, 0, 0.4, 0)\n\nfloat 板x = 0.0\nfloat 块x = 0.0\nfloat 块y = 8.0\nint 分 = 0\nint i = 0\nwhile cogame.running() and i < 240\n    float dt = cogame.dt()\n    if cogame.key(\"左\")\n        板x = 板x - 6.0 * dt\n    if cogame.key(\"右\")\n        板x = 板x + 6.0 * dt\n    if 板x < -3.4\n        板x = -3.4\n    if 板x > 3.4\n        板x = 3.4\n\n    块y = 块y - 2.4 * dt\n    if 块y < 0.35\n        if 块x > 板x - 1.2 and 块x < 板x + 1.2\n            分 = 分 + 1\n        块y = 8.0\n        块x = -3.0 + (分 * 37) % 60 / 10.0\n\n    cogame.clear3(\"#0a0f18\")\n    cogame.plane(0, 40, \"#131c29\")\n    cogame.grid(0, 40, 2, \"#1e2a3a\")\n    cogame.cube(板x, 0.25, 0, 2.6, \"#00d0f8\")\n    cogame.cube(块x, 块y, 0, 0.9, \"#ff6b6b\")\n    cogame.text3(\"分数 \" + str(分), -6.5, 8.0, -2.0, 26, \"#ffffff\", true)\n    cogame.flip()\n    i = i + 1\ncogame.close()\nprint(\"得分 \", 分)",
            "out": ""
          }
        ],
        "tips": [
          {
            "kind": "note",
            "text": "3D 里「板子」用一个扁方块比真做物理便宜得多，手感也够。"
          }
        ]
      },
      {
        "id": "debug",
        "title": "截图、导出与排查",
        "lead": "snapshot 存 BMP 当验收图；没开窗就画会直接点出正确写法。",
        "paras": [
          "snapshot(路径) 把当前画布存成 32 位 BMP（无依赖），做教程配图、CI 对比都靠它。BMP 可以用 ffmpeg 一行转 PNG。",
          "没开窗就画会报「还没有窗口：先 cogame.open(宽, 高, \"标题\")」，不是静默丢帧。",
          "画完不 flip 是看不到的：flip 才把内存里的画布贴到窗口，并处理消息（包括点 × 关闭）。"
        ],
        "codes": [
          {
            "code": "import cogame\n\ncogame.open(480, 320, \"截图\")\ncogame.clear(\"#101820\")\ncogame.text(\"一帧画面\", 40, 40, 30, \"#00d0f8\", true)\ncogame.snapshot(\"C:/Users/ASUS/Desktop/shot.bmp\")\ncogame.flip()\ncogame.close()\nprint(\"已截图\")",
            "out": "已截图"
          }
        ]
      }
    ]
  }
] as unknown as Chapter[];
