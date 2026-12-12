//! CMO · Copper Motion：把一段 Copper 程序写成一条片子。
//!
//! 两种写法，一套渲染：
//!
//! **声明式（对标 React 的那一套）**
//! ```
//! import cmo
//! cmo.scene(4)
//! cmo.bg("#0b0e14")
//!
//! fn 标题(props)          /* 组件就是函数：props 进，元素树出 */
//!     return cmo.el("text", {"text": props["text"], "size": 92, "bold": true, "align": "center"})
//!
//! fn 片头(props)
//!     return cmo.el("col", {"gap": 18, "children": [
//!         标题({"text": "Copper Motion"}),
//!         cmo.el("text", {"text": "写的是代码，出的是成片", "size": 40, "color": "#9fb3c8"}),
//!     ]})
//!
//! cmo.mount(片头({}))
//! cmo.export("demo.mp4")
//! ```
//!
//! **直给（早期写法，保留）**
//! ```
//! cmo.title("Copper Motion")
//! cmo.bullet("一条一条往下走")
//! ```
//!
//! 渲染是纯函数：同一秒的画面每次都一样，预览和导出逐帧一致。
//! 视频走 ffmpeg 的 rawvideo 管道，一帧不多存盘；`cmo.music()` 在成片后再混音。

use std::cell::RefCell;

use crate::g3;
use crate::gfx;
use crate::value::Value;

type R<T> = Result<T, String>;

#[derive(Clone)]
enum Kind {
    Text { s: String, x: i32, y: i32, size: i32, color: u32, bold: bool, center: bool, shadow: bool },
    Typed { s: String, x: i32, y: i32, size: i32, color: u32, bold: bool, center: bool, cps: f64 },
    Rect { x: i32, y: i32, w: i32, h: i32, r: i32, color: u32 },
    Line { x1: i32, y1: i32, x2: i32, y2: i32, color: u32, width: i32 },
    Circle { cx: i32, cy: i32, r: i32, color: u32 },
    Ring { cx: i32, cy: i32, r: i32, width: i32, color: u32 },
    Glow { cx: i32, cy: i32, r: i32, color: u32 },
    /// 3D 方块：世界坐标 + 每秒自转角
    Cube3 { x: f64, y: f64, z: f64, size: f64, color: u32, spin: f64 },
    /// 图片：png/jpg/webp/gif/bmp/svg 都行，fit 决定怎么放进 w×h 的框
    Pic { path: String, x: i32, y: i32, w: i32, h: i32, fit: u8, alpha: f64 },
}

#[derive(Clone)]
struct Layer {
    kind: Kind,
    t0: f64,
    dur: f64,
    rise: i32,
    /// 延迟到第几层才画（3D 用：整组 3D 只清一次深度缓冲）
    group: u8,
}

struct Scene {
    seconds: f64,
    w: i32,
    h: i32,
    fps: i32,
    bg: u32,
    layers: Vec<Layer>,
    cursor_y: i32,
    music: Option<String>,
    /// 3D 舞台：相机（eye / target / fov）。没设就没有舞台。
    stage: Option<([f64; 3], [f64; 3], f64)>,
}

thread_local! {
    static SCENE: RefCell<Option<Scene>> = const { RefCell::new(None) };
}

fn f_at(args: &[Value], i: usize, d: f64) -> f64 {
    args.get(i).and_then(|v| v.as_num()).unwrap_or(d)
}

fn i_at(args: &[Value], i: usize, d: i32) -> i32 {
    args.get(i).and_then(|v| v.as_num()).map(|x| x as i32).unwrap_or(d)
}

fn s_at(args: &[Value], i: usize, d: &str) -> String {
    args.get(i).map(|v| v.to_display()).unwrap_or_else(|| d.to_string())
}

fn color_at(args: &[Value], i: usize, d: &str) -> u32 {
    let txt = args.get(i).map(|v| v.to_display()).unwrap_or_else(|| d.to_string());
    gfx::parse_color(&txt)
}

fn ensure() -> R<()> {
    SCENE.with(|s| {
        if s.borrow().is_none() {
            return Err("还没开场景：先写 cmo.scene(秒数)".to_string());
        }
        Ok(())
    })
}

fn with_scene<T>(f: impl FnOnce(&mut Scene) -> R<T>) -> R<T> {
    SCENE.with(|s| match s.borrow_mut().as_mut() {
        Some(sc) => f(sc),
        None => Err("还没开场景：先写 cmo.scene(秒数)".to_string()),
    })
}

fn push(kind: Kind, t0: f64, rise: i32) {
    let _ = with_scene(|sc| {
        sc.layers.push(Layer { kind, t0: t0.max(0.0), dur: 0.55, rise, group: 0 });
        Ok(())
    });
}

/* ═════════════════════ 元素树（声明式） ═════════════════════ */

fn p_get(v: &Value, k: &str) -> Option<Value> {
    if let Value::Dict(d) = v {
        d.borrow().get(k)
    } else {
        None
    }
}

fn p_num(v: &Value, k: &str, d: f64) -> f64 {
    p_get(v, k).and_then(|x| x.as_num()).unwrap_or(d)
}

fn p_int(v: &Value, k: &str, d: i32) -> i32 {
    p_get(v, k).and_then(|x| x.as_num()).map(|x| x as i32).unwrap_or(d)
}

fn p_str(v: &Value, k: &str, d: &str) -> String {
    p_get(v, k).map(|x| x.to_display()).unwrap_or_else(|| d.to_string())
}

fn p_color(v: &Value, k: &str, d: &str) -> u32 {
    let s = p_str(v, k, d);
    gfx::parse_color(&s)
}

fn p_bool(v: &Value, k: &str, d: bool) -> bool {
    p_get(v, k).map(|x| x.truthy()).unwrap_or(d)
}

/// fit 属性统一解析：0/1/2 或 "stretch"/"fill"、"contain"/"inside"、"cover"/"crop"
fn p_fit(v: &Value) -> u8 {
    match p_get(v, "fit") {
        Some(x) if x.as_num().is_some() => (x.as_num().unwrap() as i64).clamp(0, 2) as u8,
        Some(x) => {
            let s = x.to_display().to_lowercase();
            if s.contains("contain") || s.contains("inside") || s.contains("meet") {
                1
            } else if s.contains("cover") || s.contains("crop") || s.contains("fill") {
                2
            } else if s.contains("stretch") {
                0
            } else {
                0
            }
        }
        None => 0,
    }
}

/// props 里取 children；没有就空
fn kids(v: &Value) -> Vec<Value> {
    match p_get(v, "children") {
        Some(Value::List(l)) => l.borrow().clone(),
        Some(Value::Null) | None => Vec::new(),
        Some(other) => vec![other],
    }
}

fn kind_of(v: &Value) -> String {
    if let Value::List(_) = v {
        return "col".to_string();
    }
    p_str(v, "kind", "text")
}

fn is_center(v: &Value) -> bool {
    matches!(p_str(v, "align", "left").as_str(), "center" | "中" | "居中")
}

fn is_right(v: &Value) -> bool {
    matches!(p_str(v, "align", "left").as_str(), "right" | "右")
}

/// 量一个节点占多大（文本用 GDI 量字宽，跟真画出来的一致）
fn measure(c: &mut gfx::Canvas, node: &Value) -> (i32, i32) {
    let gap = p_int(node, "gap", 12).max(0);
    let pad = p_int(node, "pad", 0).max(0);
    match kind_of(node).as_str() {
        "text" | "note" | "bullet" | "title" | "subtitle" | "typed" | "typewriter" => {
            let s = label_of(node);
            let size = p_int(node, "size", 32).max(8);
            let bold = p_bool(node, "bold", matches!(kind_of(node).as_str(), "title")) || is_center(node);
            let tw = c.measure(&s, size, bold);
            (tw, (size as f64 * 1.42).round() as i32)
        }
        "rect" => (p_int(node, "w", 120).max(1), p_int(node, "h", 80).max(1)),
        "circle" | "glow" | "dot" => {
            let r = p_int(node, "r", 40).max(1);
            (r * 2, r * 2)
        }
        "ring" => {
            let r = p_int(node, "r", 40).max(1);
            (r * 2, r * 2)
        }
        "line" | "divider" => (
            p_int(node, "w", p_int(node, "x2", 600) - p_int(node, "x", 0)).max(1),
            p_int(node, "width", 2).max(1),
        ),
        "chart" => (p_int(node, "w", 800).max(20), p_int(node, "h", 300).max(20)),
        "image" | "img" | "pic" => {
            let path = p_str(node, "src", &p_str(node, "path", ""));
            let (nw, nh) = if path.is_empty() {
                (320, 200)
            } else {
                crate::img::size_of(&path).unwrap_or((320, 200))
            };
            (
                p_int(node, "w", nw).max(1),
                p_int(node, "h", nh).max(1),
            )
        }
        "space" | "gap" => (0, p_int(node, "h", 20).max(0)),
        "cube3" | "cube" => (0, 0),
        "card" => {
            let cs = kids(node);
            let mut w = p_int(node, "w", 0);
            let mut h = p_int(node, "h", 0);
            if !cs.is_empty() {
                let mut bw = 0;
                let mut bh = 0;
                for (i, k) in cs.iter().enumerate() {
                    let (kw, kh) = measure(c, k);
                    bw = bw.max(kw);
                    bh += kh;
                    if i + 1 < cs.len() {
                        bh += gap;
                    }
                }
                if w == 0 {
                    w = bw + pad * 2;
                }
                if h == 0 {
                    h = bh + pad * 2;
                }
            }
            (w.max(20), h.max(20))
        }
        "row" => {
            let mut w = 0;
            let mut h = 0;
            for (i, k) in kids(node).iter().enumerate() {
                let (kw, kh) = measure(c, k);
                w += kw;
                if i > 0 {
                    w += gap;
                }
                h = h.max(kh);
            }
            (w + pad * 2, h + pad * 2)
        }
        "abs" | "free" => {
            let mut w = 0;
            let mut h = 0;
            for k in kids(node) {
                let (kw, kh) = measure(c, &k);
                w = w.max(p_int(&k, "x", 0) + kw);
                h = h.max(p_int(&k, "y", 0) + kh);
            }
            (w + pad * 2, h + pad * 2)
        }
        _ => {
            // col / stack / center / 未知容器：竖着排
            let cs = kids(node);
            let mut w = 0;
            let mut h = 0;
            for (i, k) in cs.iter().enumerate() {
                let (kw, kh) = measure(c, k);
                w = w.max(kw);
                h += kh;
                if i + 1 < cs.len() {
                    h += gap;
                }
            }
            (w + pad * 2, h + pad * 2)
        }
    }
}

fn label_of(v: &Value) -> String {
    let k = kind_of(v);
    let mut s = p_str(v, "text", "");
    if s.is_empty() {
        s = p_str(v, "内容", "");
    }
    if matches!(k.as_str(), "bullet") {
        s = format!("· {}", s);
    }
    s
}

/// 把一个节点摆到 (x,y)，宽 w 是它可用的横向空间
fn place(c: &mut gfx::Canvas, node: &Value, x: i32, y: i32, w: i32, t0_base: f64) {
    let gap = p_int(node, "gap", 12).max(0);
    let pad = p_int(node, "pad", 0).max(0);
    let t = t0_base + p_num(node, "t", 0.0);
    let dur = p_num(node, "dur", 0.0);
    let rise = p_int(node, "rise", 0);
    let k = kind_of(node);

    let mut emit = |sc: &mut Scene, kind: Kind, rise_auto: i32| {
        let r = if rise != 0 { rise } else { rise_auto };
        sc.layers.push(Layer { kind, t0: t.max(0.0), dur: if dur > 0.0 { dur } else { 0.55 }, rise: r, group: 0 });
    };

    match k.as_str() {
        "text" | "note" | "bullet" | "title" | "subtitle" | "typed" | "typewriter" => {
            let s = label_of(node);
            let size = p_int(node, "size", if k == "title" { 92 } else if k == "subtitle" { 40 } else { 32 }).max(8);
            let bold = p_bool(node, "bold", k == "title") ;
            let color = p_color(node, "color", if k == "subtitle" { "#9fb3c8" } else if k == "note" || k == "bullet" { "#c7d3df" } else { "#f5f7fa" });
            let shadow = p_bool(node, "shadow", false);
            let center = is_center(node) || matches!(k.as_str(), "title" | "subtitle");
            let tw = c.measure(&s, size, bold);
            let tx = if center {
                x + (w - tw) / 2
            } else if is_right(node) {
                x + w - tw
            } else {
                x + pad
            };
            let auto_rise = if k == "title" { 48 } else if k == "subtitle" { 40 } else { 24 };
            let typed = matches!(k.as_str(), "typed" | "typewriter");
            let cps = p_num(node, "cps", 28.0);
            // 居中的时候给的是「中心点」：render 里 text_center 就以它为轴
            let anchor = if center { x + w / 2 } else { tx };
            with_scene(|sc| {
                if typed {
                    emit(sc, Kind::Typed { s, x: anchor, y, size, color, bold, center, cps }, auto_rise);
                } else {
                    emit(sc, Kind::Text { s, x: anchor, y, size, color, bold, center, shadow }, auto_rise);
                }
                Ok(())
            })
            .ok();
        }
        "rect" | "panel" => {
            let rw = p_int(node, "w", w.max(1));
            let rh = p_int(node, "h", 80).max(1);
            let color = p_color(node, "color", "#4f7cff");
            let radius = p_int(node, "radius", p_int(node, "圆角", 0));
            let rx = x + p_int(node, "dx", 0);
            with_scene(|sc| {
                emit(sc, Kind::Rect { x: rx, y, w: rw, h: rh, r: radius.max(0), color }, 30);
                Ok(())
            })
            .ok();
        }
        "circle" | "dot" => {
            let r = p_int(node, "r", 40).max(1);
            let color = p_color(node, "color", "#4f7cff");
            let cx = x + w / 2;
            with_scene(|sc| {
                emit(sc, Kind::Circle { cx, cy: y + r, r, color }, 24);
                Ok(())
            })
            .ok();
        }
        "ring" => {
            let r = p_int(node, "r", 40).max(2);
            let width = p_int(node, "width", 8).max(1);
            let color = p_color(node, "color", "#4f7cff");
            let cx = x + w / 2;
            with_scene(|sc| {
                emit(sc, Kind::Ring { cx, cy: y + r, r, width, color }, 24);
                Ok(())
            })
            .ok();
        }
        "glow" => {
            let r = p_int(node, "r", 120).max(2);
            let color = p_color(node, "color", "#4f7cff");
            let cx = x + w / 2;
            with_scene(|sc| {
                emit(sc, Kind::Glow { cx, cy: y + r, r, color }, 0);
                Ok(())
            })
            .ok();
        }
        "line" | "divider" => {
            let color = p_color(node, "color", "#2a3646");
            let width = p_int(node, "width", 2).max(1);
            let x1 = x + pad;
            let x2 = p_int(node, "x2", x + w - pad);
            with_scene(|sc| {
                emit(sc, Kind::Line { x1, y1: y, x2, y2: y, color, width }, 20);
                Ok(())
            })
            .ok();
        }
        "image" | "img" | "pic" => {
            let path = p_str(node, "src", &p_str(node, "path", ""));
            let (nw, nh) = crate::img::size_of(&path).unwrap_or((320, 200));
            let iw = p_int(node, "w", nw).max(1);
            let ih = p_int(node, "h", nh).max(1);
            let ix = x + p_int(node, "dx", 0);
            let fit = p_fit(node);
            let alpha = p_num(node, "alpha", 1.0).clamp(0.0, 1.0);
            with_scene(|sc| {
                emit(sc, Kind::Pic { path, x: ix, y, w: iw, h: ih, fit, alpha }, 24);
                Ok(())
            })
            .ok();
        }
        "chart" => {
            let cw = p_int(node, "w", w.max(1)).max(20);
            let ch = p_int(node, "h", 300).max(20);
            let color = p_color(node, "color", "#4f7cff");
            let data: Vec<f64> = match p_get(node, "data") {
                Some(Value::List(l)) => l.borrow().iter().filter_map(|v| v.as_num()).collect(),
                _ => Vec::new(),
            };
            let n = data.len().max(1);
            let maxv = data.iter().cloned().fold(0.0f64, f64::max).max(1e-9);
            let bw = ((cw as f64 / n as f64) * 0.62).max(2.0) as i32;
            let step = cw as f64 / n as f64;
            with_scene(|sc| {
                for (i, v) in data.iter().enumerate() {
                    let bh = ((v / maxv) * (ch as f64 - 16.0)).max(2.0) as i32;
                    let bx = x + (i as f64 * step + (step - bw as f64) / 2.0) as i32;
                    let col = gfx::mix(color, sc.bg, 0.35 * (1.0 - i as f64 / n as f64));
                    sc.layers.push(Layer {
                        kind: Kind::Rect { x: bx, y: y + ch - bh, w: bw, h: bh, r: 4, color: col },
                        t0: t.max(0.0) + i as f64 * 0.06,
                        dur: 0.5,
                        rise: 18,
                        group: 0,
                    });
                }
                Ok(())
            })
            .ok();
        }
        "card" => {
            let (_, mh) = measure(c, node);
            let cw = p_int(node, "w", w);
            let ch = p_int(node, "h", mh);
            let radius = p_int(node, "radius", 18).max(0);
            let color = p_color(node, "color", "#131a26");
            with_scene(|sc| {
                emit(sc, Kind::Rect { x, y, w: cw, h: ch, r: radius, color }, 24);
                Ok(())
            })
            .ok();
            let mut cy = y + pad;
            for (i, kid) in kids(node).iter().enumerate() {
                let (_, kh) = measure(c, kid);
                place(c, kid, x + pad, cy, cw - pad * 2, t);
                cy += kh + if i + 1 < kids(node).len() { gap } else { 0 };
            }
        }
        "row" => {
            let mut cx = x + pad;
            let ks = kids(node);
            for (i, kid) in ks.iter().enumerate() {
                let (kw, kh) = measure(c, kid);
                let cy = y + pad + (p_int(node, "h", 0) - pad * 2 - kh).max(0) / 2;
                place(c, kid, cx, cy, kw, t);
                cx += kw + if i + 1 < ks.len() { gap } else { 0 };
            }
        }
        "abs" | "free" => {
            for kid in kids(node) {
                let kx = x + pad + p_int(&kid, "x", 0);
                let ky = y + pad + p_int(&kid, "y", 0);
                let (kw, kh) = measure(c, &kid);
                place(c, &kid, kx, ky, p_int(&kid, "w", kw), t);
                let _ = kh;
            }
        }
        "cube3" | "cube" => {
            let (cx, cy, cz) = (p_num(node, "x", 0.0), p_num(node, "y", 0.0), p_num(node, "z", 0.0));
            let size = p_num(node, "size", 1.0);
            let color = p_color(node, "color", "#4f7cff");
            let spin = p_num(node, "spin", 40.0);
            with_scene(|sc| {
                sc.layers.push(Layer {
                    kind: Kind::Cube3 { x: cx, y: cy, z: cz, size, color, spin },
                    t0: t.max(0.0),
                    dur: 0.6,
                    rise: 0,
                    group: 1,
                });
                Ok(())
            })
            .ok();
        }
        "space" | "gap" => {}
        _ => {
            // col / stack / center / 未知：竖着排
            let ks = kids(node);
            let mut cy = y + pad;
            let inner = (w - pad * 2).max(0);
            for (i, kid) in ks.iter().enumerate() {
                let (kw, kh) = measure(c, kid);
                let kx = if is_center(node) { x + pad + ((inner - kw).max(0)) / 2 } else { x + pad };
                place(c, kid, kx, cy, inner.max(kw), t);
                cy += kh + if i + 1 < ks.len() { gap } else { 0 };
            }
        }
    }
}

/* ═════════════════════ 渲染 ═════════════════════ */

/// 把某一秒画到画布上（预览和导出共用，保证画面一致）
fn render_at(c: &mut gfx::Canvas, sc: &Scene, t: f64) {
    c.fill(sc.bg);
    let mut cleared3d = false;
    for l in &sc.layers {
        if t + 1e-9 < l.t0 {
            continue;
        }
        let p = if l.dur <= 0.0 { 1.0 } else { ((t - l.t0) / l.dur).clamp(0.0, 1.0) };
        let e = 1.0 - (1.0 - p).powi(3); // easeOutCubic
        let dy = ((1.0 - e) * l.rise as f64).round() as i32;
        match &l.kind {
            Kind::Text { s, x, y, size, color, bold, center, shadow } => {
                let col = gfx::mix(sc.bg, *color, e);
                let yy = y + dy;
                if *shadow {
                    let sh = gfx::mix(sc.bg, 0x000000, 0.55 * e);
                    if *center {
                        c.text_center(s, *x + 3, yy + 3, *size, sh, *bold);
                    } else {
                        c.text(s, *x + 3, yy + 3, *size, sh, *bold);
                    }
                }
                if *center {
                    c.text_center(s, *x, yy, *size, col, *bold);
                } else {
                    c.text(s, *x, yy, *size, col, *bold);
                }
            }
            Kind::Typed { s, x, y, size, color, bold, center, cps } => {
                let shown = ((t - l.t0).max(0.0) * *cps).floor() as usize;
                let chars: Vec<char> = s.chars().collect();
                let n = shown.min(chars.len());
                let part: String = chars[..n].iter().collect();
                let col = gfx::mix(sc.bg, *color, e.min(1.0));
                if *center {
                    c.text_center(&part, *x, y + dy, *size, col, *bold);
                } else {
                    c.text(&part, *x, y + dy, *size, col, *bold);
                }
            }
            Kind::Rect { x, y, w, h, r, color } => {
                let col = gfx::mix(sc.bg, *color, e);
                if *r > 0 {
                    c.round_rect(*x, y + dy, *w, *h, *r, col);
                } else {
                    c.rect(*x, y + dy, *w, *h, col);
                }
            }
            Kind::Line { x1, y1, x2, y2, color, width } => {
                let col = gfx::mix(sc.bg, *color, e);
                c.line(*x1, *y1 + dy, *x2, *y2 + dy, col, *width);
            }
            Kind::Circle { cx, cy, r, color } => {
                let col = gfx::mix(sc.bg, *color, e);
                c.circle(*cx, *cy + dy, *r, col);
            }
            Kind::Ring { cx, cy, r, width, color } => {
                let col = gfx::mix(sc.bg, *color, e);
                c.ring(*cx, *cy + dy, *r, *width, col);
            }
            Kind::Glow { cx, cy, r, color } => {
                // 径向衰减：中心亮、边缘干净地淡出（不再叠同心圆，没有硬边）
                c.radial_glow(*cx, *cy + dy, *r, *color, 0.55 * e);
            }
            Kind::Pic { path, x, y, w, h, fit, alpha } => {
                if let Ok(im) = crate::img::load(path) {
                    // w/h 给 0 就按原图尺寸
                    let ww = if *w > 0 { *w } else { im.w };
                    let hh = if *h > 0 { *h } else { im.h };
                    // fit: 0 拉伸 / 1 contain 等比装入 / 2 cover 等比填满裁切
                    let (mut dw, mut dh, mut ox, mut oy) = (ww, hh, 0, 0);
                    let (mut sx, mut sy, mut sw, mut sh) =
                        (0.0, 0.0, im.w as f64, im.h as f64);
                    if *fit != 0 {
                        let k = if *fit == 2 {
                            (ww as f64 / im.w as f64).max(hh as f64 / im.h as f64)
                        } else {
                            (ww as f64 / im.w as f64).min(hh as f64 / im.h as f64)
                        };
                        if *fit == 1 {
                            // contain：按比例缩到框内，居中留白
                            dw = (im.w as f64 * k).round() as i32;
                            dh = (im.h as f64 * k).round() as i32;
                            ox = ((ww - dw) / 2).max(0);
                            oy = ((hh - dh) / 2).max(0);
                        } else {
                            // cover：框固定，源图裁出中间一块
                            let vw = (ww as f64 / k).min(im.w as f64);
                            let vh = (hh as f64 / k).min(im.h as f64);
                            sx = (im.w as f64 - vw) / 2.0;
                            sy = (im.h as f64 - vh) / 2.0;
                            sw = vw;
                            sh = vh;
                        }
                    }
                    let a = *alpha * e;
                    if *fit == 2 {
                        c.image_rect(&im, sx, sy, sw, sh, *x, y + dy, ww, hh, a);
                    } else {
                        c.image_rect(&im, sx, sy, sw, sh, *x + ox, y + dy + oy, dw, dh, a);
                    }
                }
            }
            Kind::Cube3 { x, y, z, size, color, spin } => {
                let stage = sc.stage.unwrap_or(([0.0, 2.2, 9.0], [0.0, 0.0, 0.0], 52.0));
                if !cleared3d {
                    g3::begin(stage.2, 0.1, 4000.0);
                    g3::up(0.0, 1.0, 0.0);
                    g3::look(stage.0[0], stage.0[1], stage.0[2], stage.1[0], stage.1[1], stage.1[2]);
                    g3::clear_depth(c.w, c.h);
                    cleared3d = true;
                }
                let col = gfx::mix(sc.bg, *color, e);
                let ang = *spin * (t - l.t0).max(0.0);
                g3::reset();
                g3::translate_by(*x, *y, *z);
                g3::rotate_by("y", ang);
                g3::rotate_by("x", ang * 0.35);
                g3::cuboid(c, 0.0, 0.0, 0.0, *size, *size, *size, col);
            }
        }
    }
    // 交给 BMP / ffmpeg 之前统一刷不透明：GDI 画的像素 alpha 是 0
    c.mark_opaque();
}

/// 带框的图片：fit=1 contain / 2 cover，两个入口共用
fn image_box(_f: &str, args: &[Value], fit: u8) -> R<Value> {
    let path = s_at(args, 0, "");
    if path.is_empty() {
        return Err("cmo.image_fit / image_cover 需要图片路径".to_string());
    }
    let (x, y) = (i_at(args, 1, 0), i_at(args, 2, 0));
    let (nw, nh) = crate::img::size_of(&path)
        .map_err(|e| format!("读不到图片「{}」：{}", path, e))?;
    let w = {
        let v = f_at(args, 3, 0.0);
        if v > 0.0 { v as i32 } else { nw }
    };
    let h = {
        let v = f_at(args, 4, 0.0);
        if v > 0.0 { v as i32 } else { nh }
    };
    let alpha = f_at(args, 5, 1.0).clamp(0.0, 1.0);
    let t0 = f_at(args, 6, 0.0);
    push(Kind::Pic { path, x, y, w, h, fit, alpha }, t0, 24);
    Ok(Value::Null)
}

/// 成片后再混一条音轨（ffmpeg 两遍：视频已经编好，这里只搬音频）
fn mux_audio(video: &str, audio: &str) -> R<()> {
    let ff = gfx::ffmpeg_path().ok_or_else(|| {
        "找不到 ffmpeg.exe：把 ffmpeg 放进 Copper 环境的 bin 目录，或设置 COPPER_FFMPEG".to_string()
    })?;
    let tmp = format!("{}.mux.mp4", video);
    let out = std::process::Command::new(ff)
        .args(["-y", "-loglevel", "error", "-i", video, "-i", audio, "-c:v", "copy", "-c:a", "aac", "-shortest", &tmp])
        .output()
        .map_err(|e| format!("调用 ffmpeg 混音失败：{}", e))?;
    if !out.status.success() {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("混音失败：{}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    std::fs::rename(&tmp, video).map_err(|e| format!("替换成片失败：{}", e))?;
    Ok(())
}

/* ═════════════════════ 入口 ═════════════════════ */

/// 入口：`cmo.xxx` 都到这里
pub fn call(f: &str, args: &[Value]) -> R<Value> {
    match f {
        "scene" => {
            let seconds = f_at(args, 0, 5.0).max(0.1);
            let w = i_at(args, 1, 1280).max(16);
            let h = i_at(args, 2, 720).max(16);
            let fps = i_at(args, 3, 30).clamp(1, 120);
            SCENE.with(|s| {
                *s.borrow_mut() = Some(Scene {
                    seconds,
                    w,
                    h,
                    fps,
                    bg: 0x000000,
                    layers: Vec::new(),
                    cursor_y: (h as f64 * 0.36) as i32,
                    music: None,
                    stage: None,
                })
            });
            Ok(Value::Null)
        }
        "bg" => with_scene(|sc| {
            sc.bg = color_at(args, 0, "#0b0e14");
            Ok(Value::Null)
        }),
        "title" => with_scene(|sc| {
            let s = s_at(args, 0, "");
            let t0 = f_at(args, 1, 0.0);
            let size = i_at(args, 2, 92).max(8);
            let color = color_at(args, 3, "#f5f7fa");
            let cx = sc.w / 2;
            let y = sc.cursor_y;
            sc.cursor_y = y + size + 34;
            sc.layers.push(Layer {
                kind: Kind::Text { s, x: cx, y, size, color, bold: true, center: true, shadow: false },
                t0: t0.max(0.0),
                dur: 0.7,
                rise: 48,
                group: 0,
            });
            Ok(Value::Null)
        }),
        "subtitle" => with_scene(|sc| {
            let s = s_at(args, 0, "");
            let t0 = f_at(args, 1, 0.45);
            let size = i_at(args, 2, 40).max(8);
            let color = color_at(args, 3, "#9fb3c8");
            let cx = sc.w / 2;
            let y = sc.cursor_y;
            sc.cursor_y = y + size + 26;
            sc.layers.push(Layer {
                kind: Kind::Text { s, x: cx, y, size, color, bold: false, center: true, shadow: false },
                t0: t0.max(0.0),
                dur: 0.7,
                rise: 40,
                group: 0,
            });
            Ok(Value::Null)
        }),
        "note" | "bullet" => with_scene(|sc| {
            let s = if f == "bullet" { format!("· {}", s_at(args, 0, "")) } else { s_at(args, 0, "") };
            let t0 = f_at(args, 1, 0.8);
            let size = i_at(args, 2, 30).max(8);
            let color = color_at(args, 3, "#c7d3df");
            let x = i_at(args, 4, (sc.w as f64 * 0.16) as i32);
            let y = sc.cursor_y;
            sc.cursor_y = y + size + 18;
            sc.layers.push(Layer {
                kind: Kind::Text { s, x, y, size, color, bold: false, center: false, shadow: false },
                t0: t0.max(0.0),
                dur: 0.55,
                rise: 26,
                group: 0,
            });
            Ok(Value::Null)
        }),
        "text" => {
            let s = s_at(args, 0, "");
            let x = i_at(args, 1, 0);
            let y = i_at(args, 2, 0);
            let size = i_at(args, 3, 36).max(8);
            let color = color_at(args, 4, "#ffffff");
            let t0 = f_at(args, 5, 0.0);
            push(Kind::Text { s, x, y, size, color, bold: false, center: false, shadow: false }, t0, 24);
            Ok(Value::Null)
        }
        // 图片：cmo.image("logo.svg", x, y[, w, h, 透明度, 起始秒])
        "image" | "img" | "pic" => {
            let path = s_at(args, 0, "");
            if path.is_empty() {
                return Err("cmo.image 需要图片路径".to_string());
            }
            let x = i_at(args, 1, 0);
            let y = i_at(args, 2, 0);
            let (nw, nh) = crate::img::size_of(&path)
                .map_err(|e| format!("cmo.image 读不到图片「{}」：{}", path, e))?;
            // w/h 传 0 或省略：用原图尺寸
            let w = match args.get(3).and_then(|v| v.as_num()) {
                Some(v) if v > 0.0 => v as i32,
                _ => nw,
            };
            let h = match args.get(4).and_then(|v| v.as_num()) {
                Some(v) if v > 0.0 => v as i32,
                _ => nh,
            };
            let alpha = f_at(args, 5, 1.0).clamp(0.0, 1.0);
            let t0 = f_at(args, 6, 0.0);
            push(Kind::Pic { path, x, y, w, h, fit: 0, alpha }, t0, 24);
            Ok(Value::Null)
        }
        // 等比装进框（可能留白）：cmo.image_fit(path, x, y, w, h[, 透明度, 起始秒])
        "image_fit" | "img_fit" | "image_contain" => image_box(f, args, 1),
        // 等比填满框（多出来的裁掉）：cmo.image_cover(path, x, y, w, h[, 透明度, 起始秒])
        "image_cover" | "img_cover" => image_box(f, args, 2),
        // cmo.image_size(path) -> [宽, 高]，排版前先量一下素材
        "image_size" | "img_size" => {
            let path = s_at(args, 0, "");
            let (w, h) = crate::img::size_of(&path)
                .map_err(|e| format!("cmo.image_size 读不到图片「{}」：{}", path, e))?;
            Ok(Value::List(std::rc::Rc::new(std::cell::RefCell::new(vec![
                Value::Float(w as f64),
                Value::Float(h as f64),
            ]))))
        }
        // 图片宽高比，铺版时算占位高度很顺手
        "image_ratio" | "img_ratio" => {
            let path = s_at(args, 0, "");
            let (w, h) = crate::img::size_of(&path)
                .map_err(|e| format!("cmo.image_ratio 读不到图片「{}」：{}", path, e))?;
            Ok(Value::Float(w as f64 / h.max(1) as f64))
        }
        "rect" => {
            let (x, y, w, h) = (i_at(args, 0, 0), i_at(args, 1, 0), i_at(args, 2, 100), i_at(args, 3, 100));
            let color = color_at(args, 4, "#4f7cff");
            let t0 = f_at(args, 5, 0.0);
            let r = i_at(args, 6, 0);
            push(Kind::Rect { x, y, w: w.max(1), h: h.max(1), r: r.max(0), color }, t0, 30);
            Ok(Value::Null)
        }
        "line" => {
            let (x1, y1, x2, y2) = (i_at(args, 0, 0), i_at(args, 1, 0), i_at(args, 2, 100), i_at(args, 3, 0));
            let color = color_at(args, 4, "#2a3646");
            let width = i_at(args, 5, 2).max(1);
            let t0 = f_at(args, 6, 0.0);
            push(Kind::Line { x1, y1, x2, y2, color, width }, t0, 20);
            Ok(Value::Null)
        }
        "circle" | "dot" => {
            let (cx, cy, r) = (i_at(args, 0, 0), i_at(args, 1, 0), i_at(args, 2, 20).max(1));
            let color = color_at(args, 3, "#4f7cff");
            let t0 = f_at(args, 4, 0.0);
            push(Kind::Circle { cx, cy, r, color }, t0, 24);
            Ok(Value::Null)
        }
        "ring" => {
            let (cx, cy, r) = (i_at(args, 0, 0), i_at(args, 1, 0), i_at(args, 2, 40).max(2));
            let width = i_at(args, 3, 8).max(1);
            let color = color_at(args, 4, "#4f7cff");
            let t0 = f_at(args, 5, 0.0);
            push(Kind::Ring { cx, cy, r, width, color }, t0, 24);
            Ok(Value::Null)
        }
        "glow" => {
            let (cx, cy, r) = (i_at(args, 0, 0), i_at(args, 1, 0), i_at(args, 2, 120).max(2));
            let color = color_at(args, 3, "#4f7cff");
            let t0 = f_at(args, 4, 0.0);
            push(Kind::Glow { cx, cy, r, color }, t0, 0);
            Ok(Value::Null)
        }
        "typewriter" | "typed" => {
            let s = s_at(args, 0, "");
            let (x, y) = (i_at(args, 1, 0), i_at(args, 2, 0));
            let size = i_at(args, 3, 36).max(8);
            let color = color_at(args, 4, "#ffffff");
            let t0 = f_at(args, 5, 0.0);
            let cps = f_at(args, 6, 28.0);
            push(Kind::Typed { s, x, y, size, color, bold: false, center: false, cps }, t0, 10);
            Ok(Value::Null)
        }

        /* ── 声明式：元素 + 挂载 ── */
        "el" | "h" | "elem" => {
            let kind = s_at(args, 0, "text");
            if !matches!(
                kind.as_str(),
                "text" | "title" | "subtitle" | "note" | "bullet" | "typed" | "typewriter"
                    | "rect" | "panel" | "circle" | "dot" | "ring" | "glow" | "line" | "divider"
                    | "chart" | "space" | "gap" | "card" | "col" | "row" | "stack" | "center"
                    | "abs" | "free" | "cube3" | "cube"
            ) {
                return Err(format!(
                    "元素类型不认识：{}（可用 text/rect/circle/ring/line/card/col/row/center/abs/chart/cube3/space）",
                    kind
                ));
            }
            let d = Value::dict();
            if let Value::Dict(dd) = &d {
                let mut b = dd.borrow_mut();
                b.set_str("__el", Value::Bool(true));
                b.set_str("kind", Value::string(kind.clone()));
                if let Some(Value::Dict(props)) = args.get(1) {
                    for (k, v) in props.borrow().entries() {
                        b.set_str(k, v.clone());
                    }
                }
            }
            Ok(d)
        }
        /* 游标：title/subtitle/note/mount 会自己往下走，想换段落就手动挪一下 */
        "cursor" => with_scene(|sc| {
            sc.cursor_y = i_at(args, 0, sc.cursor_y).max(0);
            Ok(Value::Float(sc.cursor_y as f64))
        }),
        "cursor_y" => with_scene(|sc| Ok(Value::Float(sc.cursor_y as f64))),
        "mount" | "tree" | "draw" => {
            ensure()?;
            let node = args.get(0).cloned().unwrap_or(Value::Null);
            let (w, h, cursor) = with_scene(|sc| Ok((sc.w, sc.h, sc.cursor_y)))?;
            let mut cv = gfx::Canvas::offscreen(w, h)?;
            let (nw, nh) = measure(&mut cv, &node);
            let bw = p_int(&node, "w", nw).min(w);
            let bx = p_int(&node, "x", ((w - bw.max(nw).min(w)) / 2).max(0));
            let by = p_int(&node, "y", cursor);
            place(&mut cv, &node, bx, by, bw.max(nw).min(w), 0.0);
            with_scene(|sc| {
                sc.cursor_y = by + nh + 24;
                Ok(Value::Null)
            })
        }
        /* ── 3D 舞台：给 cube3 定相机 ── */
        "stage" | "camera" => {
            let eye = (
                [f_at(args, 0, 0.0), f_at(args, 1, 2.2), f_at(args, 2, 9.0)],
                [f_at(args, 3, 0.0), f_at(args, 4, 0.0), f_at(args, 5, 0.0)],
                f_at(args, 6, 52.0),
            );
            with_scene(|sc| {
                sc.stage = Some(eye);
                Ok(Value::Null)
            })
        }
        "cube3" | "cube" => {
            let (x, y, z) = (f_at(args, 0, 0.0), f_at(args, 1, 0.0), f_at(args, 2, 0.0));
            let size = f_at(args, 3, 1.0);
            let color = color_at(args, 4, "#4f7cff");
            let t0 = f_at(args, 5, 0.0);
            let spin = f_at(args, 6, 40.0);
            with_scene(|sc| {
                sc.layers.push(Layer {
                    kind: Kind::Cube3 { x, y, z, size, color, spin },
                    t0: t0.max(0.0),
                    dur: 0.6,
                    rise: 0,
                    group: 1,
                });
                Ok(Value::Null)
            })
        }

        /* ── 数据 → 图表（直给版） ── */
        "chart" => {
            let data: Vec<f64> = match args.get(0) {
                Some(Value::List(l)) => l.borrow().iter().filter_map(|v| v.as_num()).collect(),
                _ => Vec::new(),
            };
            let (x, y) = (i_at(args, 1, 200), i_at(args, 2, 380));
            let w = i_at(args, 3, 880).max(20);
            let h = i_at(args, 4, 300).max(20);
            let color = color_at(args, 5, "#4f7cff");
            let n = data.len().max(1);
            let maxv = data.iter().cloned().fold(0.0f64, f64::max).max(1e-9);
            let bw = ((w as f64 / n as f64) * 0.62).max(2.0) as i32;
            let step = w as f64 / n as f64;
            for (i, v) in data.iter().enumerate() {
                let bh = ((v / maxv) * (h as f64 - 16.0)).max(2.0) as i32;
                let bx = x + (i as f64 * step + (step - bw as f64) / 2.0) as i32;
                push(Kind::Rect { x: bx, y: y + h - bh, w: bw, h: bh, r: 4, color }, i as f64 * 0.06, 18);
            }
            Ok(Value::Null)
        }
        /* 节拍换算：第 N 拍是第几秒（120 BPM 时 1 拍 = 0.5 秒） */
        "beat" => {
            let beat = f_at(args, 0, 1.0);
            let bpm = f_at(args, 1, 120.0).max(1.0);
            Ok(Value::Float(beat * 60.0 / bpm))
        }
        "music" | "audio" => with_scene(|sc| {
            let p = s_at(args, 0, "");
            sc.music = Some(if p.trim().is_empty() {
                p
            } else {
                crate::host::resolve_path(&p).to_string_lossy().to_string()
            });
            Ok(Value::Null)
        }),
        "duration" => with_scene(|sc| Ok(Value::Float(sc.seconds))),
        "frames" => with_scene(|sc| Ok(Value::Int((sc.seconds * sc.fps as f64).round() as i64))),
        "render" | "export" => {
            ensure()?;
            // 相对路径锚到"脚本所在目录"：在 IDE 里 F5，片子和脚本放一起，不落到 IDE 的启动目录
            let path = crate::host::resolve_path(&s_at(args, 0, "out.mp4"))
                .to_string_lossy()
                .to_string();
            let (w, h, fps, frames, bg, layers, seconds, music, stage) = SCENE.with(|s| {
                let sc = s.borrow();
                let sc = sc.as_ref().unwrap();
                (
                    sc.w,
                    sc.h,
                    sc.fps,
                    (sc.seconds * sc.fps as f64).round() as i64,
                    sc.bg,
                    sc.layers.clone(),
                    sc.seconds,
                    sc.music.clone(),
                    sc.stage,
                )
            });
            let tmp_scene = Scene {
                seconds,
                w,
                h,
                fps,
                bg,
                layers,
                cursor_y: 0,
                music: None,
                stage,
            };
            let mut encoder = gfx::Encoder::new(&path, w, h, fps)?;
            let mut canvas = gfx::Canvas::offscreen(w, h)?;
            for i in 0..frames {
                let t = i as f64 / fps as f64;
                g3::reset();
                render_at(&mut canvas, &tmp_scene, t);
                encoder.frame(canvas.pixels())?;
            }
            encoder.finish()?;
            if let Some(m) = music {
                if !m.trim().is_empty() {
                    mux_audio(&path, &m)?;
                }
            }
            Ok(Value::string(format!("{} 帧 → {}", frames, path)))
        }
        "preview" | "play" => {
            ensure()?;
            let (w, h, fps, seconds, bg, layers, stage) = SCENE.with(|s| {
                let sc = s.borrow();
                let sc = sc.as_ref().unwrap();
                (sc.w, sc.h, sc.fps, sc.seconds, sc.bg, sc.layers.clone(), sc.stage)
            });
            let sc = Scene {
                seconds,
                w,
                h,
                fps,
                bg,
                layers,
                cursor_y: 0,
                music: None,
                stage,
            };
            gfx::open_window(w, h, "CMO 预览")?;
            let total = (seconds * fps as f64).round() as i64;
            let frame_ms = (1000 / fps.max(1)) as u64;
            let mut i = 0;
            while i < total {
                if !gfx::pump() {
                    break;
                }
                let t = i as f64 / fps as f64;
                g3::reset();
                gfx::with_canvas(|wc| render_at(wc, &sc, t));
                gfx::present();
                gfx::sleep_ms(frame_ms);
                i += 1;
            }
            gfx::close_window();
            Ok(Value::Null)
        }
        other => Err(format!("CMO 没有这个函数：cmo.{}", other)),
    }
}

/// 这个命名空间导出的函数名（给补全、文档、错误提示用）
pub const FUNCS: &[&str] = &[
    "scene", "bg", "title", "subtitle", "note", "bullet", "text", "rect", "line", "circle",
    "dot", "ring", "glow", "typewriter", "typed", "duration", "frames", "render", "export",
    "preview", "play",
    // 声明式
    "el", "h", "elem", "mount", "tree", "draw",
    // 3D 舞台
    "stage", "camera", "cube3", "cube",
    // 图表 / 音频 / 节拍
    "chart", "music", "audio", "beat",
    // 图片
    "image", "img", "pic", "image_fit", "img_fit", "image_contain", "image_cover", "img_cover",
    "image_size", "img_size", "image_ratio", "img_ratio",
    // 排版游标
    "cursor", "cursor_y",
];

