/* 由 scripts/gen-tutorial-ide.mjs 从 copper_env/docs/tutorial-cogl.json + tutorial-cogame2.json + tutorial-cogame3.json 生成，勿手改。 */

import type { Chapter } from './tutorial';

export const GFX_CHAPTERS: Chapter[] = [
  {
    "id": "cogl-intro",
    "title": "COGL：显式图形",
    "icon": "🎛",
    "summary": "资源是句柄、命令是 draw、同步默认自动；一帧到底发生了什么",
    "sections": [
      {
        "id": "cogl-intro-why",
        "title": "它跟 COGAME 不是一回事",
        "lead": "COGAME 是「我要一个精灵」，COGL 是「我要这条管线、这张网格、这次绘制」。",
        "paras": [
          "COGL 只认四样东西：管道（怎么画）、网格（画什么形状）、纹理（贴什么图）、矩阵（摆在哪）。再加一个命令缓冲（这一帧画几次）。没有场景树、没有节点、没有自动排序——全部由你决定，也意味着没有任何一层在偷偷花你的时间。",
          "绝大多数游戏不用直接写 COGL：COGAME2 / COGAME3 就是建在它上面的。但你想要自定义渲染顺序、后处理、或者只是想知道底下在干什么，就从这里开始。",
          "为什么有两个 COGAME：旧的那个（import cogame）是上一代接口，保留是为了不弄坏老工程；新工程一律用 cogame2 / cogame3，句柄、颜色、坐标系都跟 COGL 对齐，混用同一个纹理不会有问题。",
          "写法和 OpenGL 一个思路，但不用背 GL_ 常量、不用管绑定槽位、不用手动同步。导入就一句 import cogl as g。"
        ],
        "codes": [
          {
            "code": "import cogl as g\n\ng.open(960, 540, \"第一帧\")\nwhile g.running() {\n    g.begin()\n    g.clear(color\"101418\")\n    g.end()\n}",
            "lang": "copper"
          }
        ],
        "tips": [
          {
            "kind": "note",
            "text": "g.end() 做完三件事：跑光栅、推到窗口、处理窗口消息。返回值是false 就说明窗口被关了，循环自然退出。"
          }
        ]
      },
      {
        "id": "cogl-intro-frame",
        "title": "一帧的五个阶段",
        "lead": "录制 → 清屏 → 顶点变换与裁剪 → 按屏幕带并行光栅 → 呈现。",
        "paras": [
          "begin() 清空命令缓冲，之后每次 draw 只是往缓冲里塞一条记录，不碰像素。这段是纯数据操作，几万条也就是几毫秒。",
          "end() 才真正干活：先按命令顺序做顶点变换、近远平面裁剪、投影到屏幕，把三角形按 32 行一条的横带分桶；然后每条带一条线程扫自己那片像素，各写各的颜色和深度，全程不加锁。",
          "所以 draw 的数量几乎只受「顶点变换 + 分桶」影响，像素成本取决于画面覆盖面积——重叠越少越快。这也是为什么体素游戏要把一整块区块合并成一张网格。"
        ],
        "codes": [
          {
            "code": "import cogl as g\n\ng.open(960, 540, \"统计\")\nm = g.mesh()\ng.quad(m, -1, -1, 2, 2)\np = g.pipe(\"flat\")\ncam = g.ortho(-4, 4, 4, -4, -1, 1)\n\ng.begin()\ng.clear(color\"0b0f14\")\nfor i in range(1000) {\n    g.draw(p, m, g.mul(cam, g.trans(i % 40 - 20, i / 40 - 12, 0)), 0)\n}\ng.end()\nst = g.stats()\nprint(str(st[\"draws\"]) + \" draws, \" + str(st[\"tris\"]) + \" tris, \" + str(st[\"ms\"]) + \" ms\")",
            "lang": "copper"
          }
        ]
      },
      {
        "id": "cogl-intro-caps",
        "title": "先问设备能干什么",
        "paras": [
          "g.caps() 返回一个字典：backend（现在跑的是哪套后端）、threads（光栅用几条线程）、max_texture、以及几个能力开关。写依赖特性的代码之前先看一眼，别在弱机上开不可能的东西。",
          "g.threads(n) 可以手动改光栅线程数。老机器上留 2 条往往比全开更稳，因为渲染线程和游戏逻辑在抢同一个 CPU。",
          "g.size() 是当前画布尺寸，g.frames() 是已经画过多少帧——计时、做动画曲线都用得上。"
        ],
        "codes": [
          {
            "code": "import cogl as g\n\nc = g.caps()\nprint(c[\"backend\"] + \" / \" + str(c[\"threads\"]) + \" threads\")\ng.threads(4)",
            "lang": "copper"
          }
        ],
        "tips": [
          {
            "kind": "warn",
            "text": "backend 现在报的是 soft-tile（多线程软件光栅）。换成 GPU 后端时这个字符串会变，但你的代码一行都不用改。"
          }
        ]
      }
    ]
  },
  {
    "id": "cogl-res",
    "title": "资源：网格、纹理、管道",
    "icon": "🧱",
    "summary": "顶点怎么录、贴图怎么进显存、管道决定画得像不像",
    "sections": [
      {
        "id": "cogl-res-mesh",
        "title": "网格是一串顶点加一串索引",
        "lead": "像 OpenGL 那样用状态机录顶点：先摆位置，再给 UV 和颜色，最后 emit。",
        "paras": [
          "m = g.mesh() 拿一个空网格。pos(m, x, y, z) 设当前顶点的位置，uv(m, u, v) 设纹理坐标，rgba(m, r, g, b, a) 设顶点色（0..1），normal(m, nx, ny, nz) 设法线，emit(m) 把它推进去并返回索引。",
          "这三个设置是「粘」的：设一次，后面每个 emit 都带着，直到你改。录一片同色方块就只写一次 rgba。",
          "tri(m, a, b, c) 加一个三角形索引。不写索引也能画——网格会按顶点顺序三个一组当成三角形。",
          "常用形状有现成的：quad 加一个四边形、cube 加一个立方体（六面独立法线和 UV）、mesh_data 直接灌一段扁平数组（每 12 个数一个顶点）。"
        ],
        "codes": [
          {
            "code": "import cogl as g\n\nm = g.mesh()\ng.rgba(m, 1.0, 0.6, 0.2, 1.0)\ng.uv(m, 0, 0)\ng.pos(m, -1, -1, 0)\na = g.emit(m)\ng.uv(m, 1, 0)\ng.pos(m, 1, -1, 0)\nb = g.emit(m)\ng.uv(m, 1, 1)\ng.pos(m, 1, 1, 0)\nc = g.emit(m)\ng.tri(m, a, b, c)",
            "lang": "copper"
          }
        ],
        "tips": [
          {
            "kind": "tip",
            "text": "网格建一次就能一直用。每帧重建网格是常见的新手浪费——除非它就是会变（比如 2D 的精灵批）。"
          }
        ]
      },
      {
        "id": "cogl-res-tex",
        "title": "纹理：一张图就是一个句柄",
        "paras": [
          "g.texture(path\"res/图.png\") 读文件、解码、转成 0xAARRGGBB 放进显存，返回句柄。PNG、JPG、BMP 都认，没装解码器时会退回 ffmpeg。",
          "g.texture_solid(color\"ff8800\") 生成 1×1 纯色纹理，画纯色面片时比顶点色更省事。g.texture_size(h) 查尺寸，g.texture_free(h) 释放。",
          "纹理坐标是 0..1，左上角是 (0,0)。采样默认双线性，要像素风就把管道的 bilinear 关掉。"
        ],
        "codes": [
          {
            "code": "tex = g.texture(path\"res/atlas.png\")\nw = g.texture_size(tex)\nprint(str(w[0]) + \"x\" + str(w[1]))",
            "lang": "copper",
            "snippet": true
          }
        ]
      },
      {
        "id": "cogl-res-pipe",
        "title": "管道：四件套决定画出来的样子",
        "lead": "flat 纯色、tex 贴图、lit 光照、texlit 贴图加光照。",
        "paras": [
          "g.pipe(\"texlit\") 返回管道句柄。管道里记着：要不要背面剔除、要不要深度测试、要不要写深度、要不要混合、采样是否双线性、整体色调。",
          "g.pipe_set(p, \"cull\", true) 开背面剔除（默认关，因为 2D 四边形经常正反都看）；\"blend\" 开半透明；\"depth\" 关掉深度测试就变成画家算法；\"tint\" 给整体乘一个颜色。",
          "半透明的正确顺序是「远到近画」——不开深度写的时候，谁后画谁在上面。COGL 不会替你排序，因为排序本身就要花时间，很多场景其实不需要。"
        ],
        "codes": [
          {
            "code": "import cogl as g\n\np = g.pipe(\"texlit\")\ng.pipe_set(p, \"cull\", true)\n\nglass = g.pipe(\"tex\")\ng.pipe_set(glass, \"blend\", true)\ng.pipe_set(glass, \"depth_write\", false)",
            "lang": "copper"
          }
        ]
      }
    ]
  },
  {
    "id": "cogl-math",
    "title": "矩阵与相机",
    "icon": "📐",
    "summary": "16 个数一个句柄，乘法顺序就是「先做什么」",
    "sections": [
      {
        "id": "cogl-math-basic",
        "title": "四个矩阵就够开局",
        "paras": [
          "g.ident() 单位阵；g.trans(x,y,z) 平移；g.rot(ax,ay,az, deg) 绕轴转；g.scale(x,y,z) 缩放。四个都是句柄（整数），不是列表——传列表每帧解析几百个浮点太贵。",
          "g.mul(a, b) 返回 a×b。顺序很重要：顶点先被右边的矩阵作用，再被左边的。所以 model 要写在右边，相机和投影在左边。",
          "g.mat_get(h) 把 16 个数取回成列表（列主序），调试、存盘、或者自己算特殊变换时用得上。"
        ],
        "codes": [
          {
            "code": "import cogl as g\n\nm = g.mul(g.trans(2, 0, 0), g.rot(0, 1, 0, 45))\nprint(g.mat_get(m))",
            "lang": "copper"
          }
        ],
        "tips": [
          {
            "kind": "warn",
            "text": "帧内新建的矩阵句柄在 end() 之后会被回收（Cmd 里已经拷了副本）。跨帧使用的相机矩阵要在 begin() 之前建好。"
          }
        ]
      },
      {
        "id": "cogl-math-camera",
        "title": "透视、正交、看哪",
        "paras": [
          "g.persp(fovy, aspect, near, far)：fovy 是垂直视角（度），aspect 一般是 宽/高，near/far 是能看见的最近最远距离。near 别给 0.0001，深度精度会烂掉。",
          "g.ortho(l, r, b, t, n, f)：2D 和阴影用。要「原点在左上、Y 向下」，就写 ortho(0, w, h, 0, -1, 1)。",
          "g.look(ex,ey,ez, ax,ay,az, ux,uy,uz)：相机在哪、看哪、头顶朝哪。up 默认 (0,1,0)，俯视到正上方时要换一个，否则会翻转。",
          "投影 × 视图 就是「相机矩阵」，一般每帧算一次，所有 draw 共用。"
        ],
        "codes": [
          {
            "code": "import cogl as g\n\nproj = g.persp(60, 16 / 9, 0.1, 500)\nview = g.look(0, 3, 8, 0, 0, 0, 0, 1, 0)\ncam = g.mul(proj, view)",
            "lang": "copper"
          }
        ]
      },
      {
        "id": "cogl-math-clip",
        "title": "近平面裁剪：以前会整片消失的地方",
        "lead": "三角形跨过相机平面时，要裁掉一半再画，不能整片丢掉。",
        "paras": [
          "相机后面的顶点投影出来是翻的，直接画会糊满屏幕；整片丢掉又会让贴着墙时墙突然消失。正确做法是在裁剪空间里把三角形按 z+w>0（近）和 w-z>0（远）切开，剩下的多边形再重新三角化。",
          "COGL 在顶点阶段就做完了这件事，stats 里的 clipped 是「整片都在相机后被丢掉」的数量——它一直涨说明你的模型在相机背后，不是渲染坏了。",
          "自己写渲染器时最容易漏的就是这一步，症状是「走到墙边，墙没了」。"
        ],
        "codes": [
          {
            "code": "import cogl as g\n\nst = g.stats()\nprint(\"被裁掉 \" + str(st[\"clipped\"]) + \" 片\")",
            "lang": "copper"
          }
        ]
      }
    ]
  },
  {
    "id": "cogl-draw",
    "title": "绘制与深度",
    "icon": "🖌",
    "summary": "draw 的四个参数、深度怎么判、颜色怎么混",
    "sections": [
      {
        "id": "cogl-draw-call",
        "title": "g.draw(管道, 网格, 矩阵, 纹理)",
        "paras": [
          "四个参数按位置给：第一个管道句柄，第二个网格句柄，第三个模型矩阵（或 模型×相机 的完整 mvp），第四个纹理句柄（不贴图给 0）。",
          "一次 draw 就是一条命令。同样的网格换个矩阵再 draw 一次就是第二个物体——这就是「实例化」最朴素的写法，几万个方块也就是几万条命令。",
          "要在画之前改管道参数？改的是句柄本身，之前录进缓冲的命令已经带着当时的值，所以放心改。"
        ],
        "codes": [
          {
            "code": "g.begin()\ng.clear(color\"87ceeb\")\ng.draw(p, cube, g.mul(cam, g.trans(0, 0, 0)), 0)\ng.draw(p, cube, g.mul(cam, g.trans(2, 0, 0)), 0)\ng.end()",
            "lang": "copper",
            "snippet": true
          }
        ]
      },
      {
        "id": "cogl-draw-depth",
        "title": "深度：0 近 1 远",
        "paras": [
          "开了 depth_test 的管道，像素只有在比已有深度更近时才写。默认深度写开、测试开，所以不透明物体随便怎么排序都对。",
          "半透明物体要关掉 depth_write、开 blend，并且从远到近画。混在一起会出现「玻璃后面的东西被玻璃挡掉」。",
          "g.clear 会同时把深度清成最远。只清颜色不清深度是有意为之的用法很少，但真要就自己控制。"
        ],
        "tips": [
          {
            "kind": "note",
            "text": "深度是 32 位浮点，near 给太小会让远处两个面互相闪（z-fighting）。near/far 的比例控制在 1:1000 以内最稳。"
          }
        ]
      },
      {
        "id": "cogl-draw-color",
        "title": "颜色：6 位不透明，8 位带 alpha",
        "paras": [
          "color\"101820\" 是 #RRGGBB，自动补成不透明；color\"80ff0000\" 是 #AARRGGBB，alpha 在前。也可以直接给整数 0xAARRGGBB。",
          "顶点色乘纹理再乘管道 tint，三层相乘。想让贴图变暗就调顶点色，想整体染色就调 tint，不要改贴图本身。",
          "颜色字符串在编译期就变成整数了，运行时没有解析成本。"
        ],
        "codes": [
          {
            "code": "g.clear(color\"101418\")\ng.pipe_set(p, \"tint\", color\"ffcc88\")\ng.draw(p, m, cam, tex)",
            "lang": "copper",
            "snippet": true
          }
        ]
      },
      {
        "id": "cogl-draw-blend",
        "title": "混合：发光和阴影只差一个模式",
        "lead": "管道开了混合之后，还能选怎么混：over 是普通透明，add 是加色（越叠越亮），mul 是正片叠底（越叠越暗）。",
        "paras": [
          "g.pipe_set(管道, \"blend\", \"add\") 做加色：火光、爆炸、激光、UI 高光都这么来，黑色等于不画，叠几层就自然烧白。",
          "g.pipe_set(管道, \"blend\", \"mul\") 做正片叠底：阴影、染色玻璃、地面暗部。灰度 0.5 的 mul 贴图盖下去，底图整体暗一半。",
          "g.pipe_set(管道, \"blend\", \"none\") 关混合；g.pipe_set(管道, \"nearest\", true) 关双线性，像素画放大才是硬边。",
          "加色和正片叠底都按 src 的 alpha 当强度：alpha 0 完全不改底色，alpha 1 全量叠上。"
        ],
        "codes": [
          {
            "code": "import cogl as g\n\ng.offline(64, 64)\nmvp = g.ortho(0, 64, 64, 0, -1, 1)\n\np = g.pipe(\"flat\")\ng.pipe_set(p, \"blend\", \"add\")\ng.pipe_set(p, \"depth\", false)\ng.pipe_set(p, \"depth_write\", false)\nm = g.mesh()\ng.rgba(m, 1.0, 0.0, 0.0, 0.5)\ng.quad(m, 0, 0, 64, 64)\n\ng.begin()\ng.clear(color\"000000\")\ng.draw(p, m, mvp, 0)\ng.draw(p, m, mvp, 0)\ng.end()\n\nq = g.stats()\nprint(\"draws\", q[\"draws\"])",
            "lang": "copper"
          }
        ],
        "tips": [
          {
            "kind": "warn",
            "text": "开混合的管道一定要把深度写入关掉（blend 与 depth_write 同时开会把后面的东西挡掉），半透明物体还得从远到近排。"
          }
        ]
      }
    ]
  },
  {
    "id": "cogl-perf",
    "title": "性能：draw 数和像素数",
    "icon": "⚡",
    "summary": "5 万 draw 的实测口径、批处理、什么时候该合并网格",
    "sections": [
      {
        "id": "cogl-perf-budget",
        "title": "两个预算：命令数 和 像素数",
        "lead": "同一台机器，5 万个不重叠小方块 15 ms；5 万个糊在一起的方块 1000 ms。差在像素。",
        "paras": [
          "命令成本 ≈ 每条 draw 的顶点变换 + 分桶，跟画多大无关。960×540 下 5 万条 draw、10 万三角形、每条 2 个三角形，实测最好成绩 15.5 ms——刚好卡在 60fps 预算里。",
          "像素成本 ≈ 覆盖面积 × 重叠层数。半透明和关深度写的重叠最贵，因为每个像素都要混合、都不能提前退出。",
          "所以优化顺序永远是：先减少重叠和过度绘制，再减少 draw 数，最后才想 shader 里的那几条指令。"
        ],
        "codes": [
          {
            "code": "import cogl as g\n\nst = g.stats()\nprint(str(st[\"ms\"]) + \" ms / \" + str(st[\"fps\"]) + \" fps\")",
            "lang": "copper"
          }
        ]
      },
      {
        "id": "cogl-perf-batch",
        "title": "合并网格：体素游戏的关键一招",
        "paras": [
          "一个 16×16×16 的区块，逐方块画是 4096 条 draw；合并成一张网格（相邻面不生成）通常只剩几百个面、一条 draw。这不是优化，这是体素游戏能不能跑的分界线。",
          "COGAME3 的 d3.voxels 就是干这个的：给它一串 (x,y,z,1)，它返回一张已经剔掉内部面的网格。改一个方块就重建那一个区块的网格，别整张重建。",
          "静态场景（房子、树、地形）都该合并；会动的（角色、掉落物）才逐个体 draw。"
        ],
        "codes": [
          {
            "code": "import cogame3 as d3\n\ncells = []\nfor x in range(16) {\n    for z in range(16) {\n        cells.push(x)\n        cells.push(0)\n        cells.push(z)\n        cells.push(1)\n    }\n}\nchunk = d3.voxels(cells)",
            "lang": "copper"
          }
        ]
      },
      {
        "id": "cogl-perf-thread",
        "title": "线程数不是越多越好",
        "paras": [
          "光栅按屏幕带分给多条线程，每帧临时起线程、画完就收。4 核机器给 4 条；如果游戏逻辑也在跑，给 2~3 条反而帧时间更稳。",
          "g.threads(n) 随时可改。笔记本插电和用电池可以给不同值。",
          "别在渲染线程里做游戏逻辑（比如在 band 里改世界）——那是数据竞争，COGL 的线程只碰像素。"
        ]
      }
    ]
  },
  {
    "id": "cogl-debug",
    "title": "调试与出图",
    "icon": "🔍",
    "summary": "离屏渲染、存图、统计、常见画面问题的对照表",
    "sections": [
      {
        "id": "cogl-debug-offline",
        "title": "不开窗口也能画",
        "lead": "g.offline(w, h) 之后所有绘制照常，只是不显示。",
        "paras": [
          "离屏模式用来做截图工具、素材生成、CI 里跑渲染测试。g.snapshot(path\"out.bmp\") 把当前像素存成 32 位 BMP，g.save 存当前缓冲（不重画）。",
          "注意 snapshot 存的是「上一次 end 之后」的画面。要保证是最新的，就在 end 之后立刻存。",
          "离屏也一样走多线程光栅，性能和开窗口一致。"
        ],
        "codes": [
          {
            "code": "import cogl as g\n\ng.offline(640, 360)\np = g.pipe(\"lit\")\nm = g.cube(1)\ng.begin()\ng.clear(color\"101418\")\ng.draw(p, m, g.mul(g.persp(60, 16/9, 0.1, 50), g.look(3, 2, 3, 0, 0, 0, 0, 1, 0)), 0)\ng.end()\ng.snapshot(path\"out.bmp\")",
            "lang": "copper"
          }
        ]
      },
      {
        "id": "cogl-debug-symptoms",
        "title": "画面不对时先查这五条",
        "paras": [
          "全黑：clear 之后有没有 draw？管道的 mesh 句柄对不对？相机是不是在物体背后（看 stats 的 clipped）？",
          "上下颠倒：投影用的是 +Y 朝上，屏幕是 +Y 朝下，翻转由渲染器统一处理；如果你自己拼了正交矩阵，注意 ortho(0,w,h,0) 这种「底大于顶」的写法。",
          "模型不见了：near 太大、far 太小、或者矩阵乘法顺序反了（相机乘到了模型右边）。",
          "面是黑的：lit 管道需要法线，法线全是 0 就只剩环境光。cube 自带法线，自己录的网格要 normal()。",
          "闪：两个面深度几乎一样（z-fighting），把 near 调大或把物体挪开一点。"
        ]
      },
      {
        "id": "cogl-debug-metrics",
        "title": "stats 里每个数都有人管",
        "paras": [
          "draws 是这一帧提交的绘制数，tris 是实际送进光栅的三角形数（裁剪后的），verts 是顶点总数，clipped 是被整片丢掉的，ms 是这一帧渲染耗时，fps 是它的倒数。",
          "tris 远小于 draws×每网格三角形数，说明大量三角形被屏幕外剔除了，正常。clipped 一直涨说明相机方向有问题。",
          "把 ms 打到屏幕上做调试 HUD 是常规做法：s.text(str(st[\"ms\"]), 8, 8, 14, color\"00ff88\")。"
        ],
        "codes": [
          {
            "code": "import cogl as g\n\nst = g.stats()\nprint(\"draws=\" + str(st[\"draws\"]) + \" tris=\" + str(st[\"tris\"]) + \" ms=\" + str(st[\"ms\"]))",
            "lang": "copper"
          }
        ]
      }
    ]
  },
  {
    "id": "g2-start",
    "title": "COGAME2：第一屏",
    "icon": "🕹",
    "summary": "三行代码出现一块画布，begin/end 之间随便画",
    "sections": [
      {
        "id": "g2-start-hello",
        "title": "最小可跑的一屏",
        "lead": "s.begin(宽, 高) 定画布，中间画东西，s.end() 呈现。",
        "paras": [
          "import cogame2 as s 之后，整个 2D 层就一个命名空间。坐标单位是像素，原点在左上角，Y 往下长——写 2D 最省心的那种约定。",
          "s.begin(800, 450) 会顺手把画布设成这个尺寸（还没开窗口就开一个），并重置成「全屏正交、没有相机偏移」的状态。要相机就再调 s.camera。",
          "s.clear(color\"0b0f14\") 清屏。剩下所有绘制都夹在 begin 和 end 之间，end 一次性提交、跑光栅、推窗口。"
        ],
        "codes": [
          {
            "code": "import cogame2 as s\n\ns.begin(800, 450)\ns.clear(color\"0b0f14\")\ns.rect(300, 180, 200, 90, color\"d94f3d\")\ns.end()",
            "lang": "copper"
          }
        ],
        "tips": [
          {
            "kind": "note",
            "text": "s.end() 返回 false 表示窗口被关掉了。循环写法是 while s.running() { … }，running 会读这个状态。"
          }
        ]
      },
      {
        "id": "g2-start-loop",
        "title": "游戏循环该长什么样",
        "paras": [
          "标准骨架：while 里 begin → clear → 更新 → 画 → end。更新放前面，画用更新后的状态，别反过来。",
          "s.dt 没有直接给，用 time 命名空间算两次循环的差；简单的固定步长游戏也可以直接按帧算。",
          "窗口消息在 end 里处理，所以只要循环一直在跑，窗口就不会假死。"
        ],
        "codes": [
          {
            "code": "import cogame2 as s\nimport time\n\nx = 0\nlast = time.millis()\nwhile s.running() {\n    now = time.millis()\n    dt = (now - last) / 1000\n    last = now\n    x = x + 200 * dt\n    if x > 800 {\n        x = 0\n    }\n    s.begin(800, 450)\n    s.clear(color\"0b0f14\")\n    s.rect(x, 200, 40, 40, color\"7bd389\")\n    s.end()\n}",
            "lang": "copper"
          }
        ]
      },
      {
        "id": "g2-start-camera",
        "title": "滚动世界：相机",
        "paras": [
          "s.camera(cx, cy) 让世界坐标 (cx, cy) 落在屏幕正中。角色在地图上跑、镜头跟着走，就是每帧 s.camera(player_x, player_y)。",
          "第三个参数是缩放：s.camera(x, y, 2) 是放大两倍，0.5 是拉远。缩放围绕屏幕中心。",
          "相机只影响之后画的图元，已经画完的不会跟着动——这就是为什么每帧都要重新画一遍。"
        ],
        "codes": [
          {
            "code": "s.begin(800, 450)\ns.clear(color\"101820\")\ns.camera(px, py, 1.5)\ns.rect(px - 16, py - 16, 32, 32, color\"ffffff\")\ns.end()",
            "lang": "copper",
            "snippet": true
          }
        ]
      }
    ]
  },
  {
    "id": "g2-shapes",
    "title": "画什么：矩形、圆、线、字",
    "icon": "🔷",
    "summary": "五个图元覆盖 90% 的 2D 界面；文字自带缓存",
    "sections": [
      {
        "id": "g2-shapes-rect",
        "title": "矩形是万物的起点",
        "paras": [
          "s.rect(x, y, w, h, color) 画实心矩形。UI 面板、血条、按钮底、像素风角色都能用它拼出来。",
          "s.rect 的坐标是左上角，和屏幕坐标一致。要居中就把 x 减半宽、y 减半高。",
          "带描边的面板：先用深色画大一圈的矩形，再画里面的浅色——比写描边函数省事。"
        ],
        "codes": [
          {
            "code": "s.rect(40, 40, 240, 120, color\"1f2a36\")\ns.rect(42, 42, 236, 116, color\"25313f\")",
            "lang": "copper",
            "snippet": true
          }
        ]
      },
      {
        "id": "g2-shapes-circle",
        "title": "圆和环",
        "paras": [
          "s.circle(x, y, r, color) 是实心圆，第四个参数之后还能给段数（默认 24）。段数越高越圆，也越贵；半径小的时候 12 段就够。",
          "s.ring(x, y, r, thick, color, seg) 是圆环，用来画准心、光环、选中圈。thick 是环宽。",
          "圆实际上是一堆三角形拼的，所以它和矩形一样走批处理，不会因为「形状复杂」变慢。"
        ],
        "codes": [
          {
            "code": "s.circle(400, 225, 80, color\"f2c14e\")\ns.ring(400, 225, 100, 3, color\"ffffff66\")",
            "lang": "copper",
            "snippet": true
          }
        ]
      },
      {
        "id": "g2-shapes-line",
        "title": "线：粗细分得清",
        "paras": [
          "s.line(x1, y1, x2, y2, color, thick) 画一条有宽度的线，端点不收口（是矩形条），做连接线、准星、网格线都行。",
          "线宽小于 1 会被抗锯齿抹成半透明，想让像素风干脆就固定 1，并且关掉纹理的双线性（走 s.rect 拼更可控）。",
          "大量线段（比如画网格）用 s.line 逐条画也不慢——它们进同一个批。"
        ],
        "codes": [
          {
            "code": "for i in range(10) {\n    s.line(0, i * 40, 800, i * 40, color\"22303c\", 1)\n}",
            "lang": "copper",
            "snippet": true
          }
        ]
      },
      {
        "id": "g2-shapes-text",
        "title": "文字：第一次慢，之后是贴图",
        "lead": "同一句话同一个字号只栅格化一次，之后就是画一张图。",
        "paras": [
          "s.text(\"文字\", x, y, size, color) 把字画到 (x, y)，size 是字号。第一次遇到这句话会用系统字体渲染成纹理并缓存，后面直接复用。",
          "文字纹理是白字带 alpha，颜色靠 tint 上色，所以同一句话换颜色不会重新栅格化。",
          "s.text_width(s, size) 估宽度（按字数×字号），用来居中或排版。"
        ],
        "codes": [
          {
            "code": "s.text(\"分数：1200\", 24, 20, 20, color\"ffffff\")\nw = s.text_width(\"COGAME2\", 28)\ns.text(\"COGAME2\", (800 - w) / 2, 200, 28, color\"7bd389\")",
            "lang": "copper",
            "snippet": true
          }
        ],
        "tips": [
          {
            "kind": "warn",
            "text": "每帧变化的文字（分数、计时）会不停新建纹理。数字类 HUD 要么按位数分段画，要么接受这点开销（几十个字符串还是很快的）。"
          }
        ]
      },
      {
        "id": "g2-shapes-layout",
        "title": "排版：居中、折行、描边",
        "lead": "文字要对齐、要折行，框要描边——这三件事每天都用，所以都给了一行。",
        "paras": [
          "s.text 的第六个参数是锚点：省略或 \"left\" 时 x 是左边，\"center\" 时 x 是中线，\"right\" 时 x 是右边。不用自己拿 text_width 去减，减错一次就偏一格。",
          "s.text_box(s, x, y, 宽, 字号, 颜色) 按宽度自动折行，汉字按满宽断、半角按 0.55 倍估，返回实际行数。手机竖屏、小窗口、对话框里的长句都靠它。",
          "s.rect_line 画描边矩形，线往里长，不占额外空间；s.triangle 三个点一个填充三角形，做箭头、血条尖角、指标牌都够。",
          "text_width 现在走真实字形测量（GDI 量的），不是「字数 × 字号」的估算，中英混排也不会差一截。"
        ],
        "codes": [
          {
            "code": "import cogame2 as s\n\ns.begin(480, 320)\ns.clear(color\"101820\")\ns.rect_line(20, 20, 200, 90, 3, color\"3aa0ff\")\ns.text(\"左对齐\", 32, 40, 16, color\"ffffff\")\ns.text(\"居中\", 240, 70, 16, color\"ffd166\", \"center\")\ns.text(\"右对齐\", 300, 100, 16, color\"ffffff\", \"right\")\nn = s.text_box(\"这一句足够长，窄框里必须折成好几行，不然就溢出到画面外面去了。\", 20, 140, 180, 14, color\"c8d3e0\")\ns.triangle(380, 150, 420, 150, 400, 190, color\"ff6b6b\")\ns.end()",
            "lang": "copper"
          }
        ],
        "tips": [
          {
            "kind": "note",
            "text": "text_box 的折行是估算宽度，遇到特别挤的等宽字体，行尾可能会多一个字；要绝对精确就自己按 text_width 断。"
          }
        ]
      }
    ]
  },
  {
    "id": "g2-sprite",
    "title": "精灵与批处理",
    "icon": "🖼",
    "summary": "一个 sprite 调用 = 一个四边形；5000 个精灵 = 一次 draw",
    "sections": [
      {
        "id": "g2-sprite-basic",
        "title": "s.sprite(纹理, x, y, w, h)",
        "paras": [
          "纹理用 cogl.texture(path\"res/hero.png\") 加载（COGAME2 和 COGL 共用同一套纹理句柄）。s.sprite 不给宽高就用图片原始尺寸。示例里用 texture_solid 生成一块纯色纹理，省掉外部图片；换成 texture(path\"…\") 就是真图。",
          "s.sprite_tint 多一个颜色参数，用来做受伤闪红、幽灵半透明、选中高亮。s.sprite_rot 多一个角度，绕自身中心旋转，单位是度。",
          "所有精灵按纹理自动分组：同一张图的所有 sprite 会攒进同一个网格，end 时一次画完。所以精灵数量对 draw 数几乎没影响。"
        ],
        "codes": [
          {
            "code": "import cogame2 as s\nimport cogl as g\n\nhero = g.texture_solid(color\"f2c14e\")\ns.begin(800, 450)\ns.clear(color\"0b0f14\")\ns.sprite(hero, 100, 100, 64, 64)\ns.sprite_rot(hero, 300, 100, 64, 64, 30)\ns.sprite_tint(hero, 500, 100, 64, 64, color\"ff666680\")\ns.end()",
            "lang": "copper"
          }
        ]
      },
      {
        "id": "g2-sprite-batch",
        "title": "几千个精灵为什么还快",
        "lead": "批处理：纹理相同就合并，一帧最后只出几次 draw。",
        "paras": [
          "2000 个矩形在一帧里，s.stats() 会告诉你只有 1~2 次 draw。因为顶点都塞进了同一张动态网格，索引每帧重建，但 draw 只有一条。",
          "代价是每帧要重写顶点（2000 个矩形 = 8000 个顶点，几十微秒），换来的是命令数从 2000 降到 1。这笔账在软光栅上非常划算。",
          "纹理切换是批处理的分界线：图集（atlas）能把几十种精灵塞进一张图，就只为省这个切换。"
        ],
        "codes": [
          {
            "code": "for i in range(3000) {\n    s.rect((i % 60) * 13, (i / 60) * 9, 11, 7, color\"1f6f8b\")\n}\nst = s.stats()\nprint(str(st[\"draws\"]) + \" draws\")",
            "lang": "copper",
            "snippet": true
          }
        ]
      },
      {
        "id": "g2-sprite-atlas",
        "title": "图集：一张图切很多帧",
        "paras": [
          "COGAME2 的 sprite 只能整张图铺一个四边形。要切图集，用 COGL 的 mesh + uv 自己录：一个四边形四个角，uv 取 [列/列数, 行/行数] 到 [(列+1)/列数, (行+1)/行数]。",
          "更省事的做法是把每帧切成单独的小图，sprite 直接用——小图多几张纹理，但代码干净。图集的好处是切换少，坏处是切帧要自己算 uv。",
          "做序列帧动画就是每 0.1 秒换一个帧号，画的时候用对应的 uv 或纹理。",
          "角色要朝左朝右，别做两套图：s.sprite_flip(纹理, x, y, w, h) 把 uv 对调就是镜像，第六个参数传 false 只翻上下。"
        ],
        "codes": [
          {
            "code": "m = g.mesh()\ng.uv(m, 0.25, 0)\ng.pos(m, 0, 0, 0)\na = g.emit(m)\ng.uv(m, 0.5, 0)\ng.pos(m, 64, 0, 0)\nb = g.emit(m)\ng.uv(m, 0.5, 1)\ng.pos(m, 64, 64, 0)\nc = g.emit(m)\ng.uv(m, 0.25, 1)\ng.pos(m, 0, 64, 0)\nd = g.emit(m)\ng.tri(m, a, b, c)\ng.tri(m, a, c, d)",
            "lang": "copper",
            "snippet": true
          }
        ]
      }
    ]
  },
  {
    "id": "g2-input",
    "title": "输入、碰撞、音效",
    "icon": "⌨",
    "summary": "键鼠三种读法、四种碰撞判定、WAV 直接播",
    "sections": [
      {
        "id": "g2-input-keys",
        "title": "按住 / 刚按下 / 鼠标",
        "lead": "down 是状态，pressed 是这一帧的边沿——两者别混。",
        "paras": [
          "s.down(\"a\") 一直按住都是 true，适合移动；s.pressed(\"space\") 只在按下的那一帧 true，适合跳跃、开火。键名用小写，方向键写 \"left\" \"right\" \"up\" \"down\"。",
          "s.mouse() 返回 [x, y]，s.mouse_down() 是左键按住，s.click() 是这一帧刚点下。",
          "窗口失去焦点时按键状态会清零，不会出现「切出去回来角色一直在走」。"
        ],
        "codes": [
          {
            "code": "if s.down(\"a\") {\n    px = px - 200 * dt\n}\nif s.down(\"d\") {\n    px = px + 200 * dt\n}\nif s.pressed(\"space\") {\n    vy = -420\n}",
            "lang": "copper",
            "snippet": true
          }
        ]
      },
      {
        "id": "g2-input-collide",
        "title": "四种碰撞，够用一辈子",
        "paras": [
          "s.aabb(x1,y1,w1,h1, x2,y2,w2,h2)：两个轴对齐矩形是否相交。平台、墙、子弹全用它。",
          "s.circle_hit(x1,y1,r1, x2,y2,r2)：两个圆是否相交，算距离平方，不用开根号，快。",
          "s.point_in(px,py, rx,ry,rw,rh)：点在不在矩形里，UI 点击判定用。",
          "要更准就自己写：AABB 只判定粗筛，精确到像素再用遮罩。不要一上来就做像素级碰撞。"
        ],
        "codes": [
          {
            "code": "if s.aabb(px - 16, py - 16, 32, 32, bx, by, 64, 64) {\n    on_ground = true\n}",
            "lang": "copper",
            "snippet": true
          }
        ]
      },
      {
        "id": "g2-input-sound",
        "title": "音效：一行一个",
        "paras": [
          "s.sound(path\"res/jump.wav\") 异步播一次，不挡流程；再调一次会打断上一次（同一个声道）。s.music 循环播背景乐，s.stop_sound() 停。",
          "只认 WAV。MP3/OGG 要先转（ffmpeg 一行命令），因为解码器没塞进运行时——为了一个格式背几十 KB 依赖不划算。",
          "音效触发点放在「事件发生的那一行」，不要放在渲染分支里，否则掉帧时会被重复触发。"
        ],
        "codes": [
          {
            "code": "if s.pressed(\"space\") {\n    s.sound(path\"res/jump.wav\")\n}",
            "lang": "copper",
            "snippet": true
          }
        ],
        "tips": [
          {
            "kind": "note",
            "text": "同时响很多音效（爆炸、连击）需要混音，现在的实现是单声道，后加的音会顶掉前一个。真要做多声道就等 audio 模块升级。"
          }
        ]
      },
      {
        "id": "g2-input-particle",
        "title": "粒子：一行发射，一行更新",
        "paras": [
          "sys = s.particles() 建一个系统；s.p_emit(sys, x, y, 数量, 速度, 寿命, 颜色, 大小) 在 (x,y) 炸开一团；s.p_update(sys, dt, 重力) 每帧推进并画出来。",
          "粒子是纯数据（位置、速度、剩余寿命），存成列表，不用建对象。几百个粒子对帧率没有影响。",
          "淡出是按剩余寿命算 alpha，所以不用自己写透明度曲线。"
        ],
        "codes": [
          {
            "code": "dust = s.particles()\nif s.pressed(\"space\") {\n    s.p_emit(dust, px, py + 16, 24, 120, 0.6, color\"c9d6e3\")\n}\nalive = s.p_update(dust, dt, 600)",
            "lang": "copper",
            "snippet": true
          }
        ]
      }
    ]
  },
  {
    "id": "g2-ui",
    "title": "即时 UI",
    "icon": "🪟",
    "summary": "血条、按钮、HUD、暂停层，全部是矩形加文字",
    "sections": [
      {
        "id": "g2-ui-hud",
        "title": "HUD 用屏幕坐标，不用相机",
        "paras": [
          "HUD 要固定在屏幕上：画完世界之后，调 s.camera(0, 0, 1)（或者重新 s.begin 但不带相机）再画。",
          "血条就是两层矩形：底槽 + 按比例填充。比例 = 当前血 / 最大血，宽度乘上去就行。",
          "所有 HUD 数字先 str() 再拼，别直接传数字给 s.text。"
        ],
        "codes": [
          {
            "code": "s.rect(20, 20, 204, 18, color\"00000088\")\ns.rect(22, 22, 200 * hp / max_hp, 14, color\"e04f5f\")\ns.text(str(hp) + \" / \" + str(max_hp), 24, 44, 14, color\"ffffff\")",
            "lang": "copper",
            "snippet": true
          }
        ]
      },
      {
        "id": "g2-ui-button",
        "title": "按钮：三行判定",
        "paras": [
          "按钮 = 一个矩形 + 文字 + 鼠标判定。悬停换色、点下触发，就是两个 if。",
          "判定用 s.point_in(mx, my, bx, by, bw, bh)，鼠标坐标从 s.mouse() 拿。",
          "要支持键盘就维护一个 selected 索引，上下键改它，回车触发——比做焦点系统简单得多。"
        ],
        "codes": [
          {
            "code": "mp = s.mouse()\nhover = s.point_in(mp[0], mp[1], 300, 300, 200, 48)\nc = color\"2b3a4a\"\nif hover {\n    c = color\"3d5a76\"\n}\ns.rect(300, 300, 200, 48, c)\ns.text(\"开始游戏\", 356, 312, 20, color\"ffffff\")\nif hover and s.click() {\n    state = \"playing\"\n}",
            "lang": "copper",
            "snippet": true
          }
        ]
      },
      {
        "id": "g2-ui-pause",
        "title": "暂停层：一层半透明就够",
        "paras": [
          "暂停就是在世界画完之后，盖一整屏半透明黑，再画菜单。不需要额外的图层系统。",
          "半透明黑是 color\"000000aa\"（alpha 在前）。COGAME2 的管道开了混合，直接叠上去就对。",
          "暂停时记得把 dt 归零，否则恢复的瞬间会跳一大步。"
        ],
        "codes": [
          {
            "code": "if paused {\n    s.rect(0, 0, 800, 450, color\"000000aa\")\n    s.text(\"已暂停\", 350, 200, 32, color\"ffffff\")\n    s.text(\"按 Esc 继续\", 340, 250, 16, color\"9fb3c8\")\n}",
            "lang": "copper",
            "snippet": true
          }
        ]
      }
    ]
  },
  {
    "id": "g3-camera",
    "title": "COGAME3：把它转起来",
    "icon": "🎥",
    "summary": "相机三种写法、透视与正交、光照、阴影、雾、体素与模型，一帧的坐标要对",
    "sections": [
      {
        "id": "g3-camera-orbit",
        "title": "三分钟转起来",
        "lead": "d3.orbit 绕着一个点转，写完就能看到东西。",
        "paras": [
          "import cogame3 as d3。d3.begin(960, 540) 定画布，d3.orbit(0, 0, 0, 12, yaw, 25) 把相机放在离原点 12 个单位、俯角 25 度的位置，绕着看原点。yaw 每帧加一点就是自转展示。",
          "COGAME3 的世界是右手系、Y 朝上，单位是「1 米」。地面在 y=0，物体往上长。",
          "d3.draw(网格, x, y, z) 把网格摆到那个位置。位置之后还能跟旋转和缩放，位置参数是必填的，别只写两个。"
        ],
        "codes": [
          {
            "code": "import cogame3 as d3\nimport cogl as g\n\ncube = d3.cube(1)\nyaw = 0\nwhile d3.running() {\n    yaw = yaw + 1\nd3.begin(960, 540)\n    d3.clear(color\"8fb8d8\")\n    d3.orbit(0, 0.5, 0, 8, yaw, 22)\n    d3.draw(cube, 0, 0.5, 0)\n    d3.end()\n}",
            "lang": "copper"
          }
        ],
        "tips": [
          {
            "kind": "note",
            "text": "orbit 的 pitch 会被夹在 -89~89 度，防止相机翻到正上/正下导致画面打转。"
          }
        ]
      },
      {
        "id": "g3-camera-look",
        "title": "d3.camera：眼睛、目标、视角",
        "paras": [
          "d3.camera(ex, ey, ez, ax, ay, az, fov, near, far)：相机在眼睛，看目标点。后三个可省，默认 60 度、0.1、1000。",
          "第一人称就是每帧 camera(px, py+1.6, pz, px+sin(yaw), py+1.6, pz+cos(yaw))。角色高度 1.6 米是个人眼高。",
          "near 别小于 0.05，深度精度会崩；far 按视野给，室外 500 够了，别默认 100000。"
        ],
        "codes": [
          {
            "code": "d3.camera(px, py + 1.6, pz, px + math.sin(yaw), py + 1.6, pz + math.cos(yaw), 70, 0.1, 400)",
            "lang": "copper",
            "snippet": true
          }
        ]
      },
      {
        "id": "g3-camera-proj",
        "title": "投影：想画界面就换正交",
        "paras": [
          "d3 默认透视。要在 3D 上面盖一层 2D HUD，直接用 COGAME2 画，它有自己的正交投影，互不干扰。",
          "d3.fov(deg) 只改视角，不动相机位置。做狙击镜、加速冲刺的视觉拉伸就调它。",
          "d3.look(...) 和 d3.camera 等价但只给眼睛和方向，用在相机跟随方向向量的场合。"
        ],
        "codes": [
          {
            "code": "import cogame3 as d3\n\nd3.fov(35)",
            "lang": "copper"
          }
        ]
      }
    ]
  },
  {
    "id": "g3-mesh",
    "title": "现成形状",
    "icon": "🔺",
    "summary": "方块、平面、球、柱、手搓网格、调试图网格",
    "sections": [
      {
        "id": "g3-mesh-prims",
        "title": "五个原语覆盖大部分场景",
        "lead": "cube 带六面独立法线，sphere 是 UV 球，cylinder 有盖子。",
        "paras": [
          "d3.cube(尺寸) 每个面独立法线和 UV，不会被光照糊成一片。d3.plane(宽, 深, 分段) 做地面，分段给 1 就是两块三角形。",
          "d3.sphere(半径, 经段, 纬段) 默认 24×16，够用且不贵；做几百个球再把段数降下来。",
          "d3.cylinder(半径, 高, 段数) 带上下盖，做柱子、树干、管道。d3.grid(格数) 是调试图网格，检查相机朝向用。"
        ],
        "codes": [
          {
            "code": "import cogame3 as d3\n\nground = d3.plane(40, 40, 1)\nball = d3.sphere(1, 24, 16)\npillar = d3.cylinder(0.3, 3, 16)\nbox = d3.cube(1)",
            "lang": "copper"
          }
        ]
      },
      {
        "id": "g3-mesh-build",
        "title": "手搓网格：一个三角形开始",
        "paras": [
          "d3.mesh() 拿空网格，然后和 COGL 一样用状态机：d3.pos / d3.uv / d3.rgba / d3.normal / d3.emit / d3.tri。d3 把这些直接转给 COGL，句柄通用。",
          "自己造的网格必须给法线，否则 lit 管道下是全黑。平面法线是 (0,1,0)，竖直面是 (±1,0,0) 或 (0,0,±1)。",
          "顶点色在 3D 里同样有效，做低多边形风格时用它代替贴图。"
        ],
        "codes": [
          {
            "code": "import cogame3 as d3\n\nm = d3.mesh()\nd3.normal(m, 0, 1, 0)\nd3.rgba(m, 1, 1, 1, 1)\nd3.uv(m, 0, 0)\nd3.pos(m, -1, 0, -1)\na = d3.emit(m)\nd3.uv(m, 1, 0)\nd3.pos(m, 1, 0, -1)\nb = d3.emit(m)\nd3.uv(m, 1, 1)\nd3.pos(m, 1, 0, 1)\nc = d3.emit(m)\nd3.tri(m, a, b, c)",
            "lang": "copper"
          }
        ]
      },
      {
        "id": "g3-mesh-voxel",
        "title": "体素：只生成看得见的面",
        "lead": "给一串 (x,y,z,1)，返回一张剔掉内部面的网格。",
        "paras": [
          "d3.voxels(列表) 收一个扁平数组：每四个数是一个方块（x、y、z、1）。它会查邻居，只给露在外面的面生成四边形，一个 16³ 的实心区块只剩 6×16×16 = 1536 个面。",
          "一个区块一张网格，改一个方块就重建那一块。别整张地图重建，那是几百毫秒的卡顿。",
          "方块之间的面剔除是体素游戏性能的全部秘密；不做这一步，4096 个方块就是 4096×12 个三角形。"
        ],
        "codes": [
          {
            "code": "import cogame3 as d3\n\ncells = []\nfor x in range(16) {\n    for z in range(16) {\n        cells.push(x)\n        cells.push(0)\n        cells.push(z)\n        cells.push(1)\n    }\n}\nchunk = d3.voxels(cells)\nd3.draw(chunk, 0, 0, 0)",
            "lang": "copper"
          }
        ]
      },
      {
        "id": "g3-mesh-text",
        "title": "三维文字：永远正对相机",
        "lead": "d3.text 画一块贴了字的板，板会自动转向相机，不用自己算角度。",
        "paras": [
          "d3.text(\"伤害 128\", x, y, z) 在世界坐标里放一行字，第五个参数是世界单位的高度（默认 16），第六个是颜色。",
          "它拿视图矩阵的旋转部分转置做朝向，所以相机怎么转，字都正面朝你；同一段文字同一字号只栅格化一次，飘伤害数字一直刷也不掉帧。",
          "文字走的是无光照贴图管道：灯光再暗也不会把字压成灰色。要它跟着场景变暗，就自己用 d3.mesh 贴同一张字纹理、走带光照的管道。",
          "贴图染色这次也修了：draw_tint 的 tint 以前对带贴图的网格不生效，现在乘进采样结果，3D 文字、染色模型都能按颜色画。"
        ],
        "codes": [
          {
            "code": "import cogame3 as d3\n\nd3.open(320, 240, \"text3\")\nd3.begin(320, 240)\nd3.camera(0, 0, 8, 0, 0, 0)\nd3.clear(color\"000000\")\nd3.text(\"伤害 128\", 0, 0, 0, 2, color\"ff4040\")\nd3.end()",
            "lang": "copper"
          }
        ],
        "tips": [
          {
            "kind": "note",
            "text": "文字板按字号比例定宽高，一行太长会被截断——长句拆成几行分别 d3.text。"
          }
        ]
      }
    ]
  },
  {
    "id": "g3-light",
    "title": "光照、阴影、雾",
    "icon": "💡",
    "summary": "一盏平行光够用；阴影是往地面压一次",
    "sections": [
      {
        "id": "g3-light-dir",
        "title": "d3.light：方向 + 环境光",
        "paras": [
          "d3.light(dx, dy, dz, ambient)：前三个是光从哪个方向照过来（会被归一化），第四个是环境光强度，默认 0.35。",
          "环境光决定背光面有多黑。0 就是纯黑，0.5 偏卡通。写实一点给 0.2~0.3，卡通给 0.5。",
          "现在是一盏平行光（太阳）。没有点光源和聚光灯——需要的话在 COGL 层自己算，或者等后续版本。"
        ],
        "codes": [
          {
            "code": "import cogame3 as d3\n\nd3.light(-0.4, -1, -0.3, 0.35)",
            "lang": "copper"
          }
        ]
      },
      {
        "id": "g3-light-shadow",
        "title": "阴影：把网格压到 y=0",
        "lead": "d3.shadow(true) 之后，每个物体都会在地面上多画一层半透明黑。",
        "paras": [
          "实现是平面投影：按光的方向把顶点压到 y=0 的平面上，用半透明黑、关深度写再画一遍。便宜、只适用于平地，但效果足够。",
          "顺序很关键：阴影要先画地面、再画物体。d3 在 queue 里统一处理，你只管开开关。",
          "物体离地越高影子越大，因为投影距离变长——这符合真实直觉，不用调参。"
        ],
        "codes": [
          {
            "code": "d3.shadow(true)\nd3.draw(ground, 0, 0, 0)\nd3.draw(ball, 0, 1.2, 0)",
            "lang": "copper",
            "snippet": true
          }
        ],
        "tips": [
          {
            "kind": "warn",
            "text": "半透明阴影和半透明物体叠在一起会脏。给阴影单独调低 alpha（现在是 0x60），别和玻璃放一起。"
          }
        ]
      },
      {
        "id": "g3-light-pipe",
        "title": "管道：什么时候关光照",
        "paras": [
          "d3.draw 默认走光照管线；d3.draw_tex 自动换成「贴图 + 光照」；d3.draw_tint 是纯色乘一个色调，仍然受光照影响。",
          "要完全不受光的平涂（天空、星星、UI 里的面片），拿一个自定义管道：d3.pipe(\"flat\")，然后用 COGL 的 g.draw 画。",
          "g.draw 需要一个完整矩阵，把 d3.cam() 乘上模型矩阵就是它。d3.cam() 返回当前「投影 × 视图」，每帧算好一次，重复用不花时间。"
        ],
        "codes": [
          {
            "code": "import cogl as g\nimport cogame3 as d3\n\nsky = d3.pipe(\"flat\")\nstars = d3.plane(400, 400, 1)\ng.draw(sky, stars, g.mul(d3.cam(), g.trans(0, 60, 0)), 0)",
            "lang": "copper"
          }
        ],
        "tips": [
          {
            "kind": "note",
            "text": "d3.cam() 返回当前 投影×视图 的矩阵句柄，给需要自己 g.draw 的场合用。"
          }
        ]
      },
      {
        "id": "g3-light-fog",
        "title": "雾：远处混进天空色",
        "lead": "d3.fog(近, 远) 之后，越远的东西越接近清屏色。",
        "paras": [
          "雾色不用单独设，它就是你 clear 的颜色。换天空就换雾，天然一致，不会出现「天是蓝的、雾是灰的」这种断层。",
          "近处不动，到 far 完全变成天空色，中间线性过渡。山谷、街道尽头、大场景的远景都靠它压住「远处的硬边」。",
          "只在透视下有实际意义：正交投影每个像素深度一样，雾是均匀的。关掉用 g.fog_off()。"
        ],
        "codes": [
          {
            "code": "import cogame3 as d3\n\nd3.clear(color\"8fb8d8\")\nd3.fog(20, 90)",
            "lang": "copper"
          }
        ]
      }
    ]
  },
  {
    "id": "g3-world",
    "title": "世界：区块、实例、烘焙",
    "icon": "🌍",
    "summary": "静态合并、动态分开、几千个物体怎么摆",
    "sections": [
      {
        "id": "g3-world-bake",
        "title": "bake：几千棵树压成一次 draw",
        "lead": "同一张网格、不同位置，烘成一张大网格，只画一次。",
        "paras": [
          "d3.bake(源网格, 变换列表)：列表每 10 个数是一组（x y z rx ry rz sx sy sz 缩放？——实际是 x y z rx ry rz 0 0 0 scale）。给几百个位置，返回合并后的网格。",
          "树、石头、路灯这类不会动的东西全都可以烘。烘完的网格没有逐实例信息，所以要单独动的东西不能烘。",
          "烘焙是一次性成本：加载场景时做一次，之后每帧只画一条 draw。"
        ],
        "codes": [
          {
            "code": "tree = d3.obj(path\"res/tree.obj\")\nspots = []\nfor i in range(200) {\n    spots.push(i * 3.0 - 300)\n    spots.push(0)\n    spots.push((i % 20) * 3.0 - 30)\n    spots.push(0)\n    spots.push(i * 37)\n    spots.push(0)\n    spots.push(0)\n    spots.push(0)\n    spots.push(0)\n    spots.push(1)\n}\nforest = d3.bake(tree, spots)\nd3.draw(forest, 0, 0, 0)",
            "lang": "copper",
            "snippet": true
          }
        ],
        "tips": [
          {
            "kind": "warn",
            "text": "bake 的变换是每 10 个数一组，少给一个数整组会错位——列表长度一定是 10 的倍数。"
          }
        ]
      },
      {
        "id": "g3-world-chunk",
        "title": "区块：地图切成 16×16",
        "paras": [
          "大地图切成 16×16 的区块，每个区块一张网格，只重建玩家改动过的那块。视野外的区块还可以整块不画。",
          "区块尺寸是权衡：太小 → draw 多、重建便宜；太大 → 重建卡顿。16 是经验值，32 也能用，别上 128。",
          "区块边界的面剔除要跨块查邻居，否则墙面上会出现一条缝。做法是把区块坐标取模后查全局方块表。"
        ],
        "codes": [
          {
            "code": "if dirty {\n    chunk_mesh[cx][cz] = d3.voxels(cells)\n    dirty = false\n}",
            "lang": "copper",
            "snippet": true
          }
        ]
      },
      {
        "id": "g3-world-load",
        "title": "模型：OBJ 和 glTF",
        "paras": [
          "d3.obj(path\"模型.obj\") 读顶点/UV/法线/面，顶点去重。忽略材质和光滑组——贴图要自己绑。",
          "d3.gltf(path\"模型.gltf\") 支持 .gltf + 外部 .bin、也支持内嵌 base64 的 data URI。取第一个 mesh 的第一个 primitive。",
          "两者都返回网格句柄，之后当普通网格画。要贴图就 draw_tex，UV 已经在模型里了。",
          "d3.gltf 现在按场景图走：每个节点上的平移、旋转（四元数）、缩放都算进顶点，一个 mesh 里的多个 primitive 也全合并。Blender 导出的模型不会再躺倒或者只出现一个材质块。"
        ],
        "codes": [
          {
            "code": "ship = d3.gltf(path\"res/ship.gltf\")\nhull = g.texture(path\"res/hull.png\")\nd3.draw_tex(ship, hull, 0, 0, 0, 1)",
            "lang": "copper",
            "snippet": true
          }
        ],
        "tips": [
          {
            "kind": "note",
            "text": "glTF 只取第一个 primitive 是当前实现的边界。多材质模型要么拆成多个 glTF，要么直接用 COGL 自己解析。"
          }
        ]
      },
      {
        "id": "g3-world-cull",
        "title": "看都不看的块，就别提交",
        "lead": "整块出了画面，连顶点变换都可以不做——这一层是自动的，不用写。",
        "paras": [
          "顶点数超过 512 的网格，第一次 draw 时会算一次包围球并记住；之后每帧只判断这个球在不在画面里，不在就直接跳过，不产生 draw，也不做变换。",
          "体素区块、加载进来的模型、烘焙好的实例组都吃这个红利：地图切成 16×16 的块以后，身后和远处的块直接不提交，draw 数常驻在几十。",
          "判断留了 5% 余量，宁可多画一块也不会凭空少一块。用 d3.mesh 加 d3.pos 逐点改的网格，改一次就作废重算，不会拿旧球判断。"
        ],
        "codes": [
          {
            "code": "import cogame3 as d3\n\nd3.open(320, 240, \"cull\")\nd3.begin(320, 240)\nd3.camera(0, 2, 6, 0, 0, 0)\nd3.clear(color\"203040\")\nnear = d3.sphere(1, 40)\nfar = d3.sphere(1, 40)\nd3.draw(near, 0, 0, 0, 0, 0, 0, 1)\nd3.draw(far, 9999, 0, 0, 0, 0, 0, 1)\nd3.end()\nprint(\"draws\", d3.stats()[\"draws\"])",
            "lang": "copper"
          }
        ],
        "tips": [
          {
            "kind": "note",
            "text": "推导出的 draws 是 1：远处那个球根本没进命令缓冲。"
          }
        ]
      },
      {
        "id": "g3-world-perf",
        "title": "3D 的预算花在哪",
        "paras": [
          "3D 的像素成本比 2D 高得多：一个近处的大三角形可能盖满半屏。所以「少画被挡住的东西」比「少画几个物体」重要得多。",
          "d3.stats() 的 tris 是裁剪后的三角形数。室外场景几千到几万都正常；超过十万就要开始合并或做视锥剔除。",
          "视锥剔除现在由 COGL 在顶点阶段做（整片在屏幕外就丢），但顶点还是要变换。真正省的是「整块不提交」——远处区块直接不 draw。"
        ],
        "codes": [
          {
            "code": "import cogame3 as d3\n\nst = d3.stats()\nprint(str(st[\"draws\"]) + \" draws / \" + str(st[\"tris\"]) + \" tris / \" + str(st[\"ms\"]) + \" ms\")",
            "lang": "copper"
          }
        ]
      }
    ]
  }
] as Chapter[];
