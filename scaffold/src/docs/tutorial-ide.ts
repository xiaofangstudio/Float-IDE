/* 由 scripts/gen-tutorial-ide.mjs 从 copper_env/docs/tutorial-ide.json 生成，勿手改。 */

import type { Chapter } from './tutorial';

export const IDE_CHAPTERS: Chapter[] = [
  {
    "id": "ide-shell",
    "title": "桌面端界面",
    "icon": "🪟",
    "summary": "六个区域、六个菜单、状态栏每一格在说什么",
    "sections": [
      {
        "id": "ide-shell-layout",
        "title": "窗口分成六块",
        "lead": "上面一条菜单，中间左右分栏，下面一条状态栏。没有藏起来的功能。",
        "paras": [
          "从上到下：标题栏（最小化/最大化/关闭、窗口拖动）、菜单栏（文件 编辑 视图 运行 工具 帮助）、工具栏（新建、打开、保存、运行、调试、导出、MCP 等图标）、主体、状态栏。",
          "主体是左右两栏：左边侧边栏（资源管理器 / 源代码管理 / 大纲 / 变量），右边编辑区；编辑区下面是底部面板（控制台 / 终端），拖动分隔条可以改宽高，双击分隔条恢复默认。",
          "所有带「页面」的东西都开成编辑区里的标签页：文件、图片预览、Markdown 预览、学习中心、插件管理、MCP 服务器、设置、快捷键、关于。它们不弹浮窗，不会挡住代码。"
        ],
        "tips": [
          {
            "kind": "tip",
            "text": "Ctrl+` 收起或展开底部面板；Alt+1 / Alt+2 / Alt+3 切侧边栏三个页。"
          }
        ]
      },
      {
        "id": "ide-shell-menus",
        "title": "六个菜单各管什么",
        "paras": [
          "文件：打开文件、保存全部、导出工程包、关闭当前文件、关闭工程回欢迎页。新建工程在欢迎页（Ctrl+N）。",
          "编辑：撤销、重做、查找、替换、跳到行、注释、命令面板。",
          "视图：资源管理器、源代码管理、大纲、变量、打开终端、外观与背景、放大缩小字号。",
          "运行：运行（F5）、调试（F6）、编成原生 exe、查看/铺设/指定 Copper 环境、断点与单步、停止。",
          "工具：在文件中查找、快速打开、跳转到定义、重命名符号、插件管理、MCP 服务器；装了插件后，插件声明的菜单项也挂在这里。",
          "帮助：学习中心（Ctrl+Shift+H）、快捷键一览（F1）、偏好设置（Ctrl+Alt+S）、关于。"
        ]
      },
      {
        "id": "ide-shell-status",
        "title": "状态栏十格",
        "lead": "每一格都能点或都有含义，出问题时先看这里。",
        "paras": [
          "左边两颗灯：运行状态（就绪 / 运行中 / 已暂停 / 已结束）和执行方式（解释执行 = 字节码 VM，调试执行 = F6，编译执行 = AOT exe）。",
          "中间：错误数（点开问题列表，点错误直接跳到出错行）、警告数、索引文件数（点开全工程搜索）、插件命令数、MCP 端口（点开面板）。",
          "右边：当前入口文件名、行与列、UTF-8、LF、Copper、IDE 当前内存占用。"
        ],
        "tips": [
          {
            "kind": "note",
            "text": "MCP 显示「未启动」不代表坏了：没打开工程、或端口被占时会这样，点一下就能看日志和原因。"
          }
        ]
      },
      {
        "id": "ide-shell-panels",
        "title": "侧边栏与底部面板",
        "paras": [
          "资源管理器：工程文件树，懒加载展开，图标按扩展名分色；图片点开是预览页，右键能复制路径或直接复制成 cmo.image 调用。",
          "源代码管理：Git 面板，仓库状态、暂存、提交、分支、远程、历史。",
          "大纲：当前文件的函数、类、变量；变量：调试暂停时的实时值。两者都点一下跳到定义处。",
          "底部面板两个页：控制台（程序输出、report、错误、运行日志）和终端（真 shell，工作目录是工程根）。"
        ]
      }
    ]
  },
  {
    "id": "ide-project",
    "title": "工程与文件",
    "icon": "📁",
    "summary": "project.json、五个模板、文件树操作、工程包导入导出",
    "sections": [
      {
        "id": "ide-project-create",
        "title": "新建工程与 project.json",
        "lead": "一个工程 = 一个文件夹 + 一份 project.json + 至少一个 .co 入口文件。",
        "paras": [
          "欢迎页点「新建工程」（或 Ctrl+N）：填名称、选存放位置、选模板。五个模板：空白工程（一张白纸）、入门示例（变量/条件/循环/列表）、进阶示例（函数/集合/字典/计时）、类与对象（字段/方法/继承/super）、指针示例（alloc/free 手动内存做翻牌游戏）。",
          "project.json 只有四个关键字段：name（显示名）、entry（入口文件，一般是 main.co）、version、kind（固定 float）。改 entry 就能换入口，不用改别的。",
          "工程内的 .co 用 import \"别的文件.co\" 互相引用；包一层同目录就写相对路径，子目录写 子目录/文件.co。"
        ],
        "codes": [
          {
            "code": "{\n  \"name\": \"我的游戏\",\n  \"entry\": \"main.co\",\n  \"version\": \"0.2.0\",\n  \"kind\": \"float\"\n}",
            "lang": "json"
          }
        ],
        "tips": [
          {
            "kind": "warn",
            "text": "entry 写了不存在的文件，F5 会提示找不到入口。改名后记得同步 project.json。"
          }
        ]
      },
      {
        "id": "ide-project-tree",
        "title": "文件树操作",
        "paras": [
          "资源管理器头部三个按钮：刷新、新建文件、新建文件夹。也可以右键目录 →「新建文件」/「新建文件夹」，新文件建在那一层里。",
          "新建时不写后缀会自动补 .co，并预填一行 print，省得每次从空文件开始。",
          "右键菜单：打开、复制路径（相对）、复制绝对路径、复制为 cmo.image(…)（图片专用）、新建文件、新建文件夹、重命名、删除。删除是直接删盘、不进回收站，目录会连内容一起删，确认框里写得很清楚。"
        ],
        "tips": [
          {
            "kind": "note",
            "text": "磁盘上文件被外部改动时，树会收到 fs:changed 自己刷新；正在编辑的同名文件不会被强行覆盖。"
          }
        ]
      },
      {
        "id": "ide-project-open",
        "title": "打开单个文件与最近工程",
        "paras": [
          "Ctrl+O 打开文件对话框认 .co、.cw、.md、.json、.txt、.in。打开一个 .co 会把它所在的文件夹一起当成工程打开，树里能直接看到同级文件；没有 project.json 时入口就用这个文件。",
          "欢迎页右侧「最近工程」保存最近打开过的工程路径，点一条直接进；工程列表在左边，支持删除记录（不删盘上文件）。",
          "系统里双击 .co 或 .cw 也会交给 Float IDE 打开（安装时注册了文件关联）。"
        ]
      },
      {
        "id": "ide-project-pack",
        "title": "工程包：整包搬走",
        "paras": [
          "Ctrl+Shift+E（文件 → 导出工程包）把整个工程压成一个 .cw 包，默认文件名是「工程名.cw」，选保存位置即可。",
          "欢迎页「导入工程包」选这个 .cw，解到一个新目录并直接打开；换电脑、发给别人、备份都用这一条，不依赖 Git。",
          "教程和插件示例里的「在编辑器中打开」不会污染源码树：示例落在工程根的 .float/samples/ 下，不进索引、不算工程文件。"
        ],
        "tips": [
          {
            "kind": "tip",
            "text": "导出前先 Ctrl+S。工程包里是磁盘上的内容，未保存的缓冲区不会被一起打包。"
          }
        ]
      }
    ]
  },
  {
    "id": "ide-editor",
    "title": "编辑器",
    "icon": "✎",
    "summary": "补全三件套、查找替换、大纲、跳定义、多标签",
    "sections": [
      {
        "id": "ide-editor-complete",
        "title": "补全：三档可调",
        "lead": "Ctrl+Space 主动唤出；打字时按设置自动弹。",
        "paras": [
          "补全列表里 ↑ / ↓ 逐项选，Page Up / Page Down 整页翻，Enter 选中；列表右边可以带一段说明（函数签名、参数、返回值）。",
          "设置 → 界面里有三个开关：智能补全（按上下文排序、只给可能对的）、行内续写（灰色幽灵文本，Tab 接受）、补全详情面板（右侧说明栏）。三个都关就是最朴素的补全，老机器上更省。",
          "补全内容来自三处：语言关键字与内置函数、标准库命名空间（敲 os. 列函数）、插件贡献的 snippets 和 keywords。三处共用一份列表，不存在插件补全不生效。"
        ]
      },
      {
        "id": "ide-editor-nav",
        "title": "查找、替换、跳行与符号",
        "paras": [
          "Ctrl+F 查找、Ctrl+H 替换、Ctrl+G 跳到指定行，都在当前文件内；跨文件用 Ctrl+Shift+F（工具 → 在文件中查找）。",
          "Ctrl+/ 注释或取消注释当前行，多选时按选区处理；撤销重做 Ctrl+Z / Ctrl+Y。",
          "F12 跳转到定义：光标放在函数名、类名、变量名上按，直接跳到声明处；F2 重命名符号，工程范围内一起改，改完检查一下 import 有没有被波及。"
        ],
        "tips": [
          {
            "kind": "note",
            "text": "F12 / F2 依赖索引。刚打开的大工程会先扫一遍，状态栏「索引 N 个文件」在涨就是在干活，扫完再跳更准。"
          }
        ]
      },
      {
        "id": "ide-editor-view",
        "title": "大纲、变量、折叠、字号",
        "paras": [
          "Alt+3 打开大纲：当前文件的函数、类、变量按顺序列出，点一条跳过去。变量页只在调试暂停时有内容，显示当前栈帧里每个名字的值。",
          "行号左侧的三角折叠块体（函数、if、for、while、类都能折），折叠状态跟着标签页走，切走再切回来还在。",
          "Ctrl+= / Ctrl+- 放大缩小字号，Ctrl+0 恢复默认；自动换行、缩进宽度（2/4/8 空格）在设置 → 编辑器。"
        ]
      },
      {
        "id": "ide-editor-tabs",
        "title": "多标签与保存",
        "paras": [
          "打开的文件都是标签，标签上有未保存圆点；中键或 Ctrl+W 关闭，关有改动的标签会先问。",
          "Ctrl+S 保存全部改动（不是只存当前文件）；设置里打开「自动保存」后，停止输入一小会儿就落盘。",
          "打开图片是预览标签（缩放、适应窗口），打开 .md 是渲染后的预览标签，两者都不占文本编辑器。"
        ]
      }
    ]
  },
  {
    "id": "ide-run",
    "title": "运行与调试",
    "icon": "▶",
    "summary": "F5 / F6 两条引擎、断点单步、控制台与 ask 输入",
    "sections": [
      {
        "id": "ide-run-engines",
        "title": "F5 与 F6 是两条引擎",
        "lead": "同一份代码，两种跑法，结果一致。",
        "paras": [
          "F5：源码交给 Rust 内核（词法 → AST → 字节码 → VM）执行，快，日常用这条。设置 → 文件与运行里可以把 F5 默认改成「编译运行」，走 AOT 生成的原生 exe。",
          "F6：内置解释器逐句执行，慢一点，但能在任意行停下——断点、单步、看变量只有这条支持。",
          "状态栏中间的执行方式标签会实时显示当前是哪条：解释执行 / 调试执行 / 编译执行。跑完显示「完成（N 步）」或错误行号。"
        ],
        "tips": [
          {
            "kind": "note",
            "text": "import 会在运行前就地摊平，未保存的缓冲区也一起带上，所以改完不存直接 F5 也是新代码。"
          }
        ]
      },
      {
        "id": "ide-run-break",
        "title": "断点与单步",
        "paras": [
          "F9 在光标行切换断点（行号左边出现红点），F6 启动调试，跑到断点停下，状态栏变「已暂停（断点/单步）」。",
          "F8 继续到下一个断点；F10 单步跳过（不进函数）；F11 单步进入（进函数体）；Shift+F11 单步跳出（跑完当前函数回到调用处）；Shift+F5 停止。",
          "暂停时打开「变量」页（视图 → 变量）看当前值；大纲页同时可用于快速定位。断点只在 F6 下生效，F5 不会停。"
        ],
        "tips": [
          {
            "kind": "warn",
            "text": "程序在等 ask 输入时状态显示「等待回答」，这不算暂停，F10 之类的单步按钮是灰的；先在控制台把答案打进去。"
          }
        ]
      },
      {
        "id": "ide-run-console",
        "title": "控制台",
        "paras": [
          "print 的输出、report 的进度行、运行日志、插件输出、错误都在控制台。report 是给「给人和 AI 都看」的进度：一行一条，不进 stdout 干扰结果。",
          "出错时错误行带文件与行号，点一下直接跳到编辑器对应位置；编译错误也一样。",
          "命令面板里「清空控制台」清屏；Shift+F5 停止运行；关工程会顺带停掉正在跑的东西。"
        ]
      },
      {
        "id": "ide-run-input",
        "title": "ask 与 ans",
        "paras": [
          "ask \"你叫什么？\" 会在控制台下方开一个输入行，敲完回车，答案进变量 ans，接着用 ans 就行；不需要先声明。",
          "同一句里可以连续问多个问题，答案逐条覆盖 ans，想留住就马上赋给别的变量。",
          "MCP 的 run / test 可以预置 answers，按顺序喂给这些 ask；喂完还继续问的，会直接拿到空串，不会把调用卡死。"
        ],
        "codes": [
          {
            "code": "ask \"名字？\"\nstr name = ans\nask \"年龄？\"\nprint(join(name, \" 今年 \", ans, \" 岁\"))",
            "out": "名字？小方\n年龄？21\n小方 今年 21 岁",
            "ask": true
          }
        ]
      }
    ]
  },
  {
    "id": "ide-find",
    "title": "查找、快速打开与命令面板",
    "icon": "🔍",
    "summary": "三个入口解决「找不到」：Ctrl+Shift+F、Ctrl+P、Ctrl+Shift+P",
    "sections": [
      {
        "id": "ide-find-search",
        "title": "全工程搜索",
        "paras": [
          "Ctrl+Shift+F 或 工具 → 在文件中查找：按关键词扫整个工程（.co / .cw / .md / .json / .txt），结果按文件分组，每条带行号与该行原文。",
          "点结果直接跳到对应文件的那一行；搜之前状态栏的「索引 N 个文件」就是这次会扫的范围。",
          "只找文件名不找内容，用 Ctrl+P 更快。"
        ]
      },
      {
        "id": "ide-find-quick",
        "title": "快速打开（Ctrl+P）",
        "paras": [
          "Ctrl+P 弹输入框，边打边筛工程内文件路径；↑↓ 选，Enter 打开。",
          "文件名记不全就搜路径里任意一段，比如输 game 能筛出 src/game/main.co；打开过的文件会排在前面。"
        ]
      },
      {
        "id": "ide-find-palette",
        "title": "命令面板（Ctrl+Shift+P）",
        "lead": "所有命令一个入口，插件命令也在这里。",
        "paras": [
          "内置命令：运行脚本、调试运行、停止、继续/单步跳过/单步进入/单步跳出、保存全部、打开资源管理器/源代码管理、显示控制台、打开终端、在资源管理器里显示工程目录、导出工程包。",
          "Copper 相关：查看环境、从安装包铺设环境、手动指定环境目录、恢复自动查找、编成原生 exe。",
          "其他：清空控制台、关闭工程回欢迎页、学习中心、插件管理、MCP 服务器。插件声明 contributes.commands 后，命令以「插件.<id>」形式出现在同一列表里，用标题搜即可。"
        ],
        "tips": [
          {
            "kind": "tip",
            "text": "记不住命令名就搜动作词：输「终端」「导出」「单步」都能命中；面板里每条都带快捷键提示。"
          }
        ]
      }
    ]
  },
  {
    "id": "ide-git",
    "title": "源代码管理",
    "icon": "⎇",
    "summary": "不离开 IDE 完成初始化、暂存、提交、推送、分支、看历史",
    "sections": [
      {
        "id": "ide-git-init",
        "title": "初始化仓库",
        "lead": "用本机 Git，IDE 只做前台；没装 Git 面板会直接说。",
        "paras": [
          "Alt+2 或 视图 → 源代码管理打开面板。当前目录不是 Git 仓库时，面板只有一个「初始化仓库」按钮，点了就在工程根 git init。",
          "已经是仓库就显示分支名、改动列表、提交框、历史。面板头三个按钮：刷新状态、推送、拉取。",
          "工程目录里已有的 .gitignore 照常生效，.float/ 这类工作目录建议忽略。"
        ]
      },
      {
        "id": "ide-git-commit",
        "title": "暂存与提交",
        "paras": [
          "改动区分「已暂存」和「更改」两段：每条右边的按钮可暂存、取消暂存、放弃更改（放弃是真丢改动，确认框会说清）。",
          "提交说明输入框支持 Ctrl+Enter 直接提交全部；三个按钮：「提交已暂存」只提交暂存区，「全部提交」把工作区一起提交，「提交并推送」提交完立刻 push。",
          "工作区干净时列表显示「工作区干净」，没有可提交内容。"
        ],
        "tips": [
          {
            "kind": "warn",
            "text": "「放弃更改」不可撤销，也不进回收站。改坏了想回退，优先用提交历史里的版本，不要随手点放弃。"
          }
        ]
      },
      {
        "id": "ide-git-branch",
        "title": "分支与远程",
        "paras": [
          "分支区列出本地分支，当前分支高亮；每条可「切」到该分支或删除，底部「+ 新建分支」输入名字即建即切。",
          "远程区没有配置时给一个「+ 添加远程 origin」，填 URL 即可；之后推送/拉取走面板头两个按钮。",
          "首次推送需要先在远端建好空仓库（或面板里配好 origin 后直接推），凭据用系统 Git 的（SSH key 或 credential manager）。"
        ]
      },
      {
        "id": "ide-git-history",
        "title": "历史与改动详情",
        "paras": [
          "历史区按时间倒序列出提交（短哈希 + 说明），点一条打开「提交详情」，列出这次改了哪些文件、每个文件多少增删。",
          "看某个文件改了什么，在详情里点文件名；要回到那个版本的内容，用终端 git checkout <hash> -- 文件 更稳。",
          "推送、拉取、提交的结果都有一行反馈（成功/失败原因），失败不会静默。"
        ]
      }
    ]
  },
  {
    "id": "ide-term",
    "title": "终端",
    "icon": "❯",
    "summary": "真 shell、多标签、工作目录就是工程根",
    "sections": [
      {
        "id": "ide-term-open",
        "title": "打开与多开",
        "paras": [
          "Ctrl+` 展开底部面板，点「终端」页；或 视图 → 打开终端。头部「+」新建一个终端标签，每个标签是独立进程，互不干扰。",
          "Ctrl+` 再按一次收到底部，进程不退出；关掉标签或关工程时才真正结束进程。",
          "启动目录是当前工程根，敲 co、git、python 都不用先 cd。"
        ]
      },
      {
        "id": "ide-term-shell",
        "title": "用的是什么 shell",
        "paras": [
          "Windows 上优先 PowerShell（ANSI 颜色、UTF-8 都正常），找不到才退回 cmd；走 ConPTY，是真终端，不是模拟输出。",
          "颜色、光标、清屏、Ctrl+C 中断、上下键历史都是终端自己的行为，IDE 不拦截。",
          "回滚缓冲放到 100 万行：打印几千万字符也不会把开头顶掉，往上滚能翻到第一行。"
        ],
        "tips": [
          {
            "kind": "note",
            "text": "进程自己退出时终端会写一行「[进程已退出]」，标签还在，可以按「+」重开一个。"
          }
        ]
      }
    ]
  },
  {
    "id": "ide-aot",
    "title": "Copper 环境与原生编译",
    "icon": "⚙",
    "summary": "环境与 IDE 分开装、co 命令、编成 exe、缓存与平台",
    "sections": [
      {
        "id": "ide-aot-env",
        "title": "环境是单独一份",
        "paras": [
          "Float IDE 本身不含编译器。Copper 环境是另一个包：里面有 colang 编译器、自举编译器、运行器、co 命令和文档（教程也由它提供）。",
          "IDE 启动时按顺序找环境：用户配置的目录 → COPPER_HOME → 常见安装位置（%APPDATA%\\Float\\copper 等）。设置 → Copper 环境会显示「已找到 · colang 1.9.2.exe」、环境目录、来源、平台、文档有无。",
          "找不到时三条路：设置里「安装 Copper 环境（选 zip）」自动铺设；「查找 Copper…」手动选 colang 可执行文件并绑定；「恢复自动查找」解除绑定。"
        ],
        "tips": [
          {
            "kind": "note",
            "text": "解释器文件名必须符合 colang <大>.<中>.<小>[.exe]。同目录多份时取版本号最大的，其次比修改时间。"
          }
        ]
      },
      {
        "id": "ide-aot-cli",
        "title": "co 命令",
        "paras": [
          "装好环境后新开一个终端：co --version 看版本；co 不带参数进交互模式（REPL，带语法高亮、历史、多行重绘）；co help 打开完整手册，按 1-9 选章节。",
          "copper 是完整子命令入口：build（编译）、check（检查）、ast（打印语法树）等；copper-run 是运行器。",
          "不想要颜色时设 NO_COLOR=1。co 不生效通常是只解压了 zip 没跑安装脚本，bin 目录没进 PATH。"
        ]
      },
      {
        "id": "ide-aot-build",
        "title": "编成原生 exe",
        "paras": [
          "打开一个 .co，运行 → 编成原生 exe（Copper 环境）。IDE 把文件交给环境里的编译器，控制台打印耗时和产物完整路径。",
          "只接受 .co：.cw 老文件先另存为 .co 再编。编译失败会把日志末尾 30 行打到控制台，错误带行列。",
          "生成的 exe 是独立程序，不依赖 IDE、不依赖环境，拷到别的同平台机器双击就能跑；字符串、容器、类、异常、ask 都支持。"
        ],
        "tips": [
          {
            "kind": "tip",
            "text": "F5 也能走编译运行：设置 → 文件与运行 → F5 默认运行选「编译运行」，之后每次 F5 都是 AOT 结果，首次 10~20 秒，之后按源码内容哈希命中缓存，秒开。"
          }
        ]
      },
      {
        "id": "ide-aot-platform",
        "title": "平台与产物",
        "paras": [
          "环境包里 windows-x64 有 colang、colang-self、copper-run；linux-x64 是同一套的 Linux 版；macos-arm64 目录预留，当前包没有 mac 二进制。",
          "在哪个平台编，就得到哪个平台的原生程序，不交叉编译。Windows 编出 .exe，Linux 编出无后缀可执行文件。",
          "AOT 与 VM 的行为由同一套语义测试守着：整数溢出、除零、递归深度、字符串编码在两边一致，切换引擎不用改代码。"
        ]
      }
    ]
  },
  {
    "id": "ide-plugins",
    "title": "插件",
    "icon": "🧩",
    "summary": "一个文件夹 + plugin.json 就能扩展命令、片段、菜单",
    "sections": [
      {
        "id": "ide-plugins-install",
        "title": "装一个插件",
        "lead": "不用编译、不用重启，丢进插件目录就生效。",
        "paras": [
          "工具 → 插件管理… 打开面板；面板里能打开插件目录（一般是 %APPDATA%\\com.fangstudio.floatide\\plugins\\），也能启停、卸载、看每个插件的报错。",
          "插件就是一个文件夹：plugin.json 必须有，main.js 和 icon.svg 可选。整个文件夹放进插件目录，面板里立刻出现，开关即时生效。",
          "最小插件只有清单：id、name、version、publisher、description，加一条 contributes.commands。"
        ],
        "codes": [
          {
            "code": "{\n  \"id\": \"me.hello\",\n  \"name\": \"打个招呼\",\n  \"version\": \"1.0.0\",\n  \"contributes\": {\n    \"commands\": [\n      { \"id\": \"me.hello.say\", \"title\": \"打个招呼\", \"run\": \"print(\\\"你好！\\\")\" }\n    ]\n  }\n}",
            "lang": "json"
          }
        ],
        "tips": [
          {
            "kind": "tip",
            "text": "放好之后 Ctrl+Shift+P 搜「打个招呼」就能执行；命令里的 run 是一段 Copper，由语言内核真跑一遍，输出进控制台。"
          }
        ]
      },
      {
        "id": "ide-plugins-contribute",
        "title": "能贡献什么",
        "paras": [
          "commands：每条命令三选一——run 跑一段 Copper；insert 往编辑器插入文本（支持 ${file} ${path} ${project} ${date} ${time} 占位符）；handler 调 main.js 里 commands 导出的同名函数。",
          "snippets：prefix + body + description，和内置片段进同一份补全列表，输入 prefix 回车展开，Tab 在 ${1} ${2} 之间跳。",
          "menus 加进「工具」菜单，keywords 并进补全，statusBar 在状态栏显示一行字。engines.float 写最低版本（如 >=0.8.0），不满足只警告不拦。"
        ]
      },
      {
        "id": "ide-plugins-script",
        "title": "需要逻辑时写 main.js",
        "paras": [
          "main.js 里只能通过注入的 float 对象干活：拿不到 DOM、拿不到 Node、import 不了任何东西——这是沙箱边界，不是限制没做完。",
          "常用 API：float.files.read/write/list、float.editor.getText/getSelection/setText/insert、float.language.run、float.console.print/error、float.ui.notify、float.plugin.storage.get/set、float.commands.register/execute。",
          "权限写在清单 permissions 里（files:read、files:write、editor:read、editor:write、language:run、console:write、ui:notify）。没声明就调用，会被拒绝并在控制台写一行，插件本身不崩，别的插件也不受影响。"
        ],
        "codes": [
          {
            "code": "module.exports = {\n  activate(float) {\n    float.commands.register('me.count.run', async () => {\n      const files = await float.files.list('');\n      const n = files.filter((f) => f.endsWith('.co')).length;\n      float.console.print('工程里共 ' + n + ' 个 .co');\n    });\n  }\n}",
            "lang": "js"
          }
        ]
      },
      {
        "id": "ide-plugins-eco",
        "title": "离线分发与调试",
        "paras": [
          "插件目录下放一份 registry.json 就是离线索引：每条给 id、name、version、publisher、description、tags、localPath。面板里「插件仓库」列出它们，点安装就从 localPath 复制进来——不需要服务器、账号、联网，共享盘就能组内分发。",
          "内置三个示例（起步片段包、代码统计、待办扫描）在插件目录里，照着改最快。",
          "插件出错只会显示在自己的卡片上并写一行控制台；改完 plugin.json 或 main.js，面板里关掉再打开开关（或重载）即可。控制台搜 [插件] 前缀能看到它干了什么。"
        ]
      }
    ]
  },
  {
    "id": "ide-mcp",
    "title": "MCP 服务器",
    "icon": "🔌",
    "summary": "让外部 AI 直接读写工程、跑脚本、拿诊断",
    "sections": [
      {
        "id": "ide-mcp-start",
        "title": "启动",
        "paras": [
          "工具 → MCP 服务器…，或点工具栏服务器图标，或点状态栏「MCP 未启动」。默认端口 17871，只监听 127.0.0.1，局域网其他机器连不上。",
          "打开工程后服务会自动就绪（不用手动点启动），状态栏变成 MCP :17871；面板上有请求日志、复制配置、停止按钮。",
          "无界面模式：floatide.exe --mcp 17871 --project D:\\proj，不打开窗口也能跑同一个服务，适合命令行里的 AI；也可用环境变量 COPPER_MCP_PROJECT 指定工程。无界面模式只提供 Rust 侧工具。"
        ]
      },
      {
        "id": "ide-mcp-client",
        "title": "接到客户端",
        "paras": [
          "面板里有一份现成配置，点「复制配置」，贴到 Claude Desktop / Cursor 或任何支持 Streamable HTTP 的 MCP 客户端，重启客户端即可。",
          "服务地址是 http://127.0.0.1:17871/mcp，POST 直接返回 application/json；GET /health 返回 {\"ok\":true}，可用来探活。",
          "协议版本 2025-06-18，已实现 initialize、tools/list、tools/call、resources/list、resources/read、prompts/list、ping。"
        ],
        "codes": [
          {
            "code": "{\n  \"mcpServers\": {\n    \"float-ide\": {\n      \"type\": \"http\",\n      \"url\": \"http://127.0.0.1:17871/mcp\"\n    }\n  }\n}",
            "lang": "json"
          }
        ]
      },
      {
        "id": "ide-mcp-tools",
        "title": "工具与两条运行路径",
        "paras": [
          "文件与检索：project_info、list_files、read_file、write_file（原子写：先临时文件再改名）、search（返回文件/行号/该行）。",
          "运行与检查：run（mode 选 vm 或 aot，inputs 喂 ask，timeoutMs 控超时，AOT 报编译耗时与是否命中缓存）、stop、test（自动找 tests/**/*.co、test_*.co、*_test.co）、check（单文件或全工程诊断）、run_script。",
          "界面桥接：get_diagnostics（先摊平 import 再检查，诊断标「（在 X 里）」）、get_outline（函数/类/变量）。环境与文档：env_info、docs_list、docs_get、docs_search。"
        ],
        "tips": [
          {
            "kind": "warn",
            "text": "run_script 只传 code = 用 TS 兼容引擎跑一段孤立代码；传 path = 和 F5 完全一致（Rust 内核、摊平 import、带未存盘缓冲区、行号映射回原文件）。改多文件工程用 path。"
          }
        ]
      },
      {
        "id": "ide-mcp-ai",
        "title": "AI 在工程里干活的样子",
        "paras": [
          "外部 AI 通过 MCP 改文件时，IDE 会演给你看：一只鼠标飞到文件上点一下、目标行闪绿/闪红，右下角实况滚动「改了哪个文件、+几行 −几行」，收工后在控制台留一行总结。这只是演示层，不碰文件，出错也不影响真实写入。",
          "教程也挂成了 resources：copper://docs/tutorial（目录）、copper://docs/about、copper://docs/env、以及每一章。AI 可以先 docs_list 看章节，再 docs_get 学语法，再 run/check 验证。",
          "MCP 客户端拿到的是当前工程的读写权限。只绑本机、所有 path 禁 ..、写文件只在工程根内、每次请求都有日志、随时可停——给不受信任的客户端连之前先想清楚。"
        ]
      }
    ]
  },
  {
    "id": "ide-settings",
    "title": "设置、外观与快捷键",
    "icon": "🎛",
    "summary": "六个设置分区、背景图三参数、全部快捷键",
    "sections": [
      {
        "id": "ide-settings-prefs",
        "title": "偏好设置六个分区",
        "paras": [
          "Ctrl+Alt+S 或 帮助 → 偏好设置：外观（主题与背景）、编辑器（字体与缩进）、界面（密度与动效）、文件与运行（保存与引擎）、Copper 环境（解释器与文档）、关于（版本与语言）。左边点分区直接滚到对应位置，右上角搜索框找一项项。",
          "设置即时生效、自动记住，不需要保存按钮；底部「恢复默认」把所有项一次性还原。",
          "数值项都是可拖拽数字框：按住左右拖连续改，单击进去直接输。上下限写在框里，不会拖出范围。"
        ]
      },
      {
        "id": "ide-settings-appearance",
        "title": "主题与背景",
        "paras": [
          "主题三选一：浅色、深色、跟随系统。切换立刻重绘，编辑器和面板一起变，不会留半块旧颜色。",
          "背景图：外观 → 自定义背景… 选一张本地图；三个参数——磨砂程度（0~24px 模糊）、图片浓度（10%~100% 不透明度）、压暗（0%~90% 加黑遮罩）。压暗高一点代码更清楚。",
          "图片路径失效时对话框会提示重选；「移除」清掉背景回到纯色，「恢复默认」把三个参数一起还原。"
        ],
        "tips": [
          {
            "kind": "tip",
            "text": "深色主题 + 低浓度背景最容易糊。先用深色、浓度 30% 左右、磨砂 12px、压暗 40% 试，再按屏幕调。"
          }
        ]
      },
      {
        "id": "ide-settings-editor",
        "title": "编辑器与界面开关",
        "paras": [
          "编辑器：字号 10~28px、缩进 2/4/8 空格、自动换行开关。",
          "界面：紧凑模式（行高、内边距收窄，一屏多几行）、界面动画、补全详情面板、智能补全、行内续写。老机器或远程桌面建议关动画。",
          "文件与运行：自动保存；F5 默认运行选解释运行或编译运行。"
        ]
      },
      {
        "id": "ide-settings-keys",
        "title": "快捷键全表",
        "paras": [
          "F1 打开完整快捷键页（也是 帮助 → 快捷键一览），下面是同一份内容。",
          "文件：Ctrl+N 新建工程、Ctrl+O 打开、Ctrl+S 保存全部、Ctrl+Shift+E 导出工程包、Ctrl+W 关闭当前文件或工程。",
          "编辑：Ctrl+Z / Ctrl+Y 撤销重做、Ctrl+C / X / V 复制剪切粘贴、Ctrl+A 全选、Ctrl+F / Ctrl+H 查找替换、Ctrl+G 跳行、Ctrl+/ 注释、Ctrl+Space 补全。",
          "导航：Ctrl+Shift+P 命令面板、Ctrl+P 快速打开、Ctrl+Shift+F 全工程查找、F12 跳定义、F2 重命名符号、Alt+1 / Alt+2 / Alt+3 侧栏三页。",
          "运行：F5 运行、F6 调试、F8 继续、F10 单步跳过、F11 单步进入、Shift+F11 单步跳出、Shift+F5 停止、F9 切换断点。",
          "其他：Ctrl+` 控制台/终端、Ctrl+= / Ctrl+- / Ctrl+0 字号、Ctrl+Shift+H 学习中心、Ctrl+Alt+S 设置、F1 快捷键页。"
        ]
      }
    ]
  }
] as Chapter[];
