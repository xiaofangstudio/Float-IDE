# 关于 Copper

Float IDE 里的这一页由 **Copper 环境**提供（`docs/about-copper.md`），
环境更新时这里会跟着换，IDE 不再自带一份会过期的说明。

## 语言

Copper，中文是「铜」——导电又导热，是流动性最好的金属之一，也是这门语言想要的样子：
**流动**，一次编写，处处能跑（工程、插件、发布出去的应用，同一套源码）；
也流动在纸面上——简单到随便给谁看，都能一眼读懂、随时上手改。
它的原名是 CW Script，从 1.6.0 起正式改名 Copper，旧 .cw 文件全部兼容。
吉祥物是廿七，一只三脚橘猫——所以第 27 行报错时会说「喵～第 27 行瘸了…」。

## 解释器叫什么

**Copper 的解释器不叫 copper，叫 `colang`。**
环境里的编译器统一按版本命名：

```
colang 1.9.2.exe
colang 2.0.0.exe
```

- 格式固定为 `colang <大>.<中>.<小>.exe`，小版本占满三位（1.9.002 也会被认成 1.9.2）。
- 目录里有多份时，**优先用版本号最新的那一份**；版本号相同再比文件修改时间。
- 找不到带版本号的文件时，才退回老的 `copper.exe`（历史环境的兼容名）。

## 环境里有什么

| 路径 | 作用 |
| --- | --- |
| `bin/colang <版本>.exe` | AOT 编译器：把 .co 编成原生 exe |
| `bin/<平台>/colang <版本>.exe` | 多平台布局（windows-x64 / linux-x64） |
| `bin/colang-self <版本>.exe` | 自举版编译器 |
| `bin/copper-run.exe` | COVM 解释器（`co 脚本.co` 走它） |
| `bin/ffmpeg/` | 自带的 ffmpeg + ffprobe，CMO 出片不用另装 |
| `lib/colang_rt.rs` | 运行时前奏，发射 Rust 代码时拼在最前面 |
| `share/float-lang/` | AOT 编译时引用的语言内核源码 |
| `docs/` | 教程与这份说明（IDE 直接读这里） |
| `copper.json` | 环境清单（版本、平台） |

## 内置的图形与游戏库

从 1.9.8 起，语言内核自带两个 Windows 图形库，`import` 就能用，不用装任何东西：

- **CMO（Copper Motion）**：`import cmo`。两种写法共用一套渲染：
  声明式（对标 React）用 `cmo.el(类型, props)` 造元素、`cmo.mount(树)` 挂载，
  组件就是一个「收 props、返回元素树」的普通函数，容器有 `col / row / card / center / abs`；
  直给式是 `cmo.title / bullet / rect …` 一行一个元素的时间轴。
  另有 `cmo.chart` 柱状图、`cmo.typewriter` 打字机、`cmo.glow` 光晕、`cmo.cube3 + cmo.stage`
  软件 3D 舞台、`cmo.music` 成片后混音轨、`cmo.beat(拍, bpm)` 节拍换算。
  `cmo.export("x.mp4")` 渲染成 H.264，`cmo.preview()` 开窗实时预览；
  渲染走 GDI 32 位 DIB，编码走 ffmpeg rawvideo 管道，一帧不多存盘。
- **COGAME（2D + 3D）**：`import cogame`。开原生窗口、逐帧自己画
  （`cogame.flip()` 提交 + 限速 60fps），读键盘（方向键 / WASD / 中文别名）与鼠标；
  2D 有半透明块、光点、渐变背景；3D 是内置的软件光栅（`camera / look / push / translate /
  rotate / cube / box / sphere / plane / grid / tri3 / text3`），带 z-buffer 与兰伯特光照，
  不依赖 WebView、GPU 和显卡驱动，机房老机器也能跑。

这两个库在解释执行和编译执行（AOT）里是同一份实现：命名空间在解析期收敛成 `库.函数`，
AOT 直接生成 `call_builtin("cmo.mount", …)`，所以行为一致。
