//! COGAME2：2D 游戏层。建在 COGL 上，但**不逼你想着三角形**。
//!
//! 核心是一句 `sprite`：精灵/矩形/圆/线/文字塞进同一批网格，按纹理分组，
//! 一帧最后只出几次 draw。5000 个精灵也就是一两次提交。
//!
//! 坐标：单位像素，原点左上，+Y 向下（写 2D 最省心的那种）。

use crate::cogl::{self, Kind, Mat, Pipe, Tex, Vert};
use crate::value::Value;
use std::cell::RefCell;
use std::collections::HashMap;

pub type R<T> = Result<T, String>;

pub const FUNCS: [&str; 44] = [
    "open", "close", "running", "begin", "end", "clear", "size",
    "sprite", "sprite_tint", "sprite_rot", "sprite_flip", "sprite_frame",
    "rect", "rect_line", "line",
    "circle", "ring", "triangle", "text", "text_box", "text_width",
    "camera", "stats", "snapshot",
    "key", "down", "pressed", "mouse", "mouse_down", "click",
    "mouse_lock", "mouse_move", "mright", "rclick", "wheel",
    "aabb", "circle_hit", "point_in",
    "sound", "music", "stop_sound",
    "particles", "p_emit", "p_update",
];

fn num(v: &Value, what: &str) -> R<f64> {
    match v {
        Value::Int(i) => Ok(*i as f64),
        Value::Float(f) => Ok(*f),
        Value::Bool(b) => Ok(if *b { 1.0 } else { 0.0 }),
        o => Err(format!("{} 要数字，得到 {}", what, o.to_display())),
    }
}

fn a(args: &[Value], i: usize, what: &str) -> R<f32> {
    match args.get(i) {
        Some(v) => Ok(num(v, what)? as f32),
        None => Ok(0.0),
    }
}

fn text_of(v: Option<&Value>) -> String {
    match v {
        Some(Value::Str(s)) => s.to_string(),
        Some(o) => o.to_display(),
        None => String::new(),
    }
}

fn pix(color: u32) -> u32 {
    color
}

/// 单个字符的估算宽度：汉字按满宽，半角按 0.55 倍。
/// 折行用这个估算，真画的时候再用 GDI 量出来的精确宽度。
fn char_w(ch: char, size: i32) -> f32 {
    if (ch as u32) < 128 { size as f32 * 0.55 } else { size as f32 }
}

/// 精确文字宽度（像素）
fn text_px(s: &str, size: i32) -> i32 {
    if let Ok(mut c) = crate::gfx::Canvas::offscreen(8, 8) {
        let w = c.measure(s, size, false);
        if w > 0 {
            return w;
        }
    }
    s.chars().map(|ch| char_w(ch, size)).sum::<f32>().ceil() as i32
}

/// 按宽度折行：硬换行保留，超出宽的自动断（中文按字断，够用）
fn wrap_lines(s: &str, w: f32, size: i32) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for para in s.split('\n') {
        let mut cur = String::new();
        let mut acc = 0.0f32;
        for ch in para.chars() {
            let cw = char_w(ch, size);
            if acc + cw > w && !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
                acc = 0.0;
            }
            cur.push(ch);
            acc += cw;
        }
        out.push(cur);
    }
    out
}

struct Batch {
    mesh: u32,
    tex: u32,
    /// 已经写进去的顶点总数（索引基准用它，不是四边形个数——
    /// 同一批里既有四边形也有三角形，混着算会把索引打歪）
    n_vert: u32,
}

struct State2 {
    pipe: u32,
    /// 正交投影 × 相机
    mvp: Mat,
    w: i32,
    h: i32,
    batches: Vec<Batch>,
    by_tex: HashMap<u32, usize>,
    order: Vec<usize>,
    white: u32,
    open: bool,
    texts: HashMap<(String, i32), u32>,
    parts: Vec<Vec<Part>>,
}

#[derive(Clone, Copy)]
struct Part {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
    max_life: f32,
    size: f32,
    color: u32,
}

impl State2 {
    fn new() -> State2 {
        State2 {
            pipe: 0,
            mvp: cogl::ident(),
            w: 0,
            h: 0,
            batches: Vec::new(),
            by_tex: HashMap::new(),
            order: Vec::new(),
            white: 0,
            open: false,
            texts: HashMap::new(),
            parts: Vec::new(),
        }
    }
}

thread_local! {
    static S: RefCell<State2> = RefCell::new(State2::new());
}

fn with_s<R2>(f: impl FnOnce(&mut State2) -> R2) -> R2 {
    S.with(|s| f(&mut s.borrow_mut()))
}

/// 取（或新建）这个纹理的批。批 = 一个动态网格，每帧重建。
fn batch_for(tex: u32) -> usize {
    with_s(|s| {
        if let Some(&i) = s.by_tex.get(&tex) {
            return i;
        }
        let mesh = cogl::with_gpu(|g| {
            g.meshes.push(cogl::Mesh {
                verts: Vec::new(),
                idx: Vec::new(),
                cur: Vert { r: 1.0, g: 1.0, b: 1.0, a: 1.0, ..Default::default() },
            });
            g.meshes.len() as u32
        });
        let i = s.batches.len();
        s.batches.push(Batch { mesh, tex, n_vert: 0 });
        s.by_tex.insert(tex, i);
        i
    })
}

/// 往批里塞一个四边形（四个角 + uv + 顶点色）
fn push_quad(tex: u32, p: [(f32, f32, f32, f32); 4], color: u32) {
    let i = batch_for(tex);
    let (mesh, base) = with_s(|s| {
        let b = &mut s.batches[i];
        let base = b.n_vert;
        b.n_vert += 4;
        (b.mesh, base)
    });
    let cr = ((color >> 16) & 0xff) as f32 / 255.0;
    let cg = ((color >> 8) & 0xff) as f32 / 255.0;
    let cb = (color & 0xff) as f32 / 255.0;
    let ca = ((color >> 24) & 0xff) as f32 / 255.0;
    cogl::with_gpu(|g| {
        if let Some(m) = g.meshes.get_mut(mesh as usize - 1) {
            for (x, y, u, v) in p {
                m.verts.push(Vert {
                    x,
                    y,
                    z: 0.0,
                    u,
                    v,
                    r: cr,
                    g: cg,
                    b: cb,
                    a: ca,
                    nx: 0.0,
                    ny: 0.0,
                    nz: 1.0,
                });
            }
            m.idx.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    });
}

fn quad_axis(x: f32, y: f32, w: f32, h: f32) -> [(f32, f32, f32, f32); 4] {
    [(x, y, 0.0, 0.0), (x + w, y, 1.0, 0.0), (x + w, y + h, 1.0, 1.0), (x, y + h, 0.0, 1.0)]
}

/// 绕中心旋转的四边形。2D 里这点角度不值得让调用方自己拼矩阵。
fn quad_rot(x: f32, y: f32, w: f32, h: f32, deg: f32) -> [(f32, f32, f32, f32); 4] {
    let (s, c) = deg.to_radians().sin_cos();
    let cx = x + w * 0.5;
    let cy = y + h * 0.5;
    let pts = [(-w * 0.5, -h * 0.5, 0.0, 0.0), (w * 0.5, -h * 0.5, 1.0, 0.0), (w * 0.5, h * 0.5, 1.0, 1.0), (-w * 0.5, h * 0.5, 0.0, 1.0)];
    let mut out = [(0.0f32, 0.0f32, 0.0f32, 0.0f32); 4];
    for (i, (px, py, u, v)) in pts.iter().enumerate() {
        out[i] = (cx + px * c - py * s, cy + px * s + py * c, *u, *v);
    }
    out
}

fn tri_fan(points: &[(f32, f32)], color: u32) {
    // 用一个三角形网格画多边形：批里塞的是"两点 UV 相同的四边形"之外的形状，
    // 这里退化成三角形，直接追加到白纹理批
    let tex = with_s(|s| s.white);
    for k in 1..points.len().saturating_sub(1) {
        let i = with_s(|s| {
            let idx = *s.by_tex.get(&tex).unwrap();
            let b = &mut s.batches[idx];
            let base = b.n_vert;
            b.n_vert += 3;
            (b.mesh, base)
        });
        let base = i.1;
        let cr = ((color >> 16) & 0xff) as f32 / 255.0;
        let cg = ((color >> 8) & 0xff) as f32 / 255.0;
        let cb = (color & 0xff) as f32 / 255.0;
        let ca = ((color >> 24) & 0xff) as f32 / 255.0;
        let tri = [points[0], points[k], points[k + 1]];
        cogl::with_gpu(|g| {
            if let Some(m) = g.meshes.get_mut(i.0 as usize - 1) {
                for (x, y) in tri {
                    m.verts.push(Vert {
                        x,
                        y,
                        z: 0.0,
                        u: 0.5,
                        v: 0.5,
                        r: cr,
                        g: cg,
                        b: cb,
                        a: ca,
                        nx: 0.0,
                        ny: 0.0,
                        nz: 1.0,
                    });
                }
                m.idx.extend([base, base + 1, base + 2]);
            }
        });
    }
}

/// 文字 → 纹理（白字带 alpha，靠 tint 上色）。同字同号只栅格化一次。
pub(crate) fn text_tex(s: &str, size: i32) -> u32 {
    if let Some(t) = with_s(|st| st.texts.get(&(s.to_string(), size)).copied()) {
        return t;
    }
    let w = text_px(s, size) + 8;
    let h = size + 8;
    let tex = render_text(s, w, h, size);
    with_s(|st| {
        st.texts.insert((s.to_string(), size), tex);
    });
    tex
}

fn render_text(s: &str, w: i32, h: i32, size: i32) -> u32 {
    // 离屏画一次：黑底白字，亮度当 alpha，颜色统一白，交给 tint 上色
    let mut tex = 0;
    if let Ok(c) = crate::gfx::Canvas::offscreen(w, h) {
        let mut c = c;
        c.fill(0x000000);
        c.text(s, 3, 1, size, 0xFFFFFF, false);
        let px = c.pixels();
        let mut outp = Vec::with_capacity((w * h) as usize);
        for i in 0..(w * h) as usize {
            let lum = px[i * 4 + 1];
            outp.push(((lum as u32) << 24) | 0x00FFFFFF);
        }
        tex = cogl::with_gpu(|g| {
            g.texs.push(Tex { w: w as u32, h: h as u32, px: outp });
            g.texs.len() as u32
        });
    }
    tex
}

/// 管道和白纹理：open 不调也能用（离屏/测试都是直接 begin）
fn ensure(s: &mut State2) {
    if s.pipe == 0 {
        s.pipe = cogl::with_gpu(|g| {
            g.pipes.push(Pipe {
                kind: Kind::Textured,
                cull: false,
                depth_test: false,
                depth_write: false,
                blend: true,
                blend_mode: 0,
                bilinear: true,
                tint: 0xFFFFFFFF,
            });
            g.pipes.len() as u32
        });
    }
    if s.white == 0 {
        s.white = cogl::with_gpu(|g| {
            g.texs.push(Tex { w: 1, h: 1, px: vec![0xFFFFFFFF] });
            g.texs.len() as u32
        });
    }
}

/* ───────────────────────── API ───────────────────────── */

pub fn call(f: &str, args: &[Value]) -> R<Value> {
    match f {
        "open" => {
            let w = a(args, 0, "宽")? as i32;
            let h = a(args, 1, "高")? as i32;
            let title = args.get(2).map(|v| text_of(Some(v))).unwrap_or_else(|| "COGAME2".into());
            cogl::call("open", &[Value::Int(w as i64), Value::Int(h as i64), Value::str(&title)])?;
            with_s(|s| {
                s.w = w;
                s.h = h;
                s.open = true;
                if s.pipe == 0 {
                    // 2D 批：贴图 + 顶点色，关深度、开混合，老老实实画家算法
                    let h2 = cogl::with_gpu(|g| {
                        g.pipes.push(Pipe {
                            kind: Kind::Textured,
                            cull: false,
                            depth_test: false,
                            depth_write: false,
                            blend: true,
                            blend_mode: 0,
                            bilinear: true,
                            tint: 0xFFFFFFFF,
                        });
                        g.pipes.len() as u32
                    });
                    s.pipe = h2;
                }
                if s.white == 0 {
                    s.white = cogl::with_gpu(|g| {
                        g.texs.push(Tex { w: 1, h: 1, px: vec![0xFFFFFFFF] });
                        g.texs.len() as u32
                    });
                }
            });
            Ok(Value::Null)
        }
        "close" => {
            cogl::call("close", &[])?;
            with_s(|s| s.open = false);
            Ok(Value::Null)
        }
        "running" => cogl::call("running", &[]),
        "size" => cogl::call("size", &[]),
        "camera" => {
            let cx = a(args, 0, "x")?;
            let cy = a(args, 1, "y")?;
            let zoom = if args.len() > 2 { a(args, 2, "zoom")?.max(0.01) } else { 1.0 };
            let (w, h) = with_s(|s| (s.w, s.h));
            // 世界里 (cx, cy) 落在屏幕中心
            let proj = cogl::ortho(
                cx - w as f32 * 0.5 / zoom,
                cx + w as f32 * 0.5 / zoom,
                cy + h as f32 * 0.5 / zoom,
                cy - h as f32 * 0.5 / zoom,
                -1.0,
                1.0,
            );
            with_s(|s| s.mvp = proj);
            Ok(Value::Null)
        }
        "begin" => {
            // s.begin(w, h) = 定画布 + 全屏；s.begin() = 沿用上次尺寸/相机
            if args.len() >= 2 {
                let w = a(args, 0, "w")? as i32;
                let h = a(args, 1, "h")? as i32;
                if w > 0 && h > 0 {
                    with_s(|s| {
                        s.w = w;
                        s.h = h;
                    });
                    let need = cogl::with_gpu(|g| g.w != w || g.h != h);
                    if need {
                        cogl::with_gpu(|g| {
                            g.resize(w, h);
                            g.opened = true;
                            g.running = true;
                        });
                    }
                }
            }
            with_s(|s| {
                let (w, h) = (s.w, s.h);
                s.mvp = cogl::ortho(0.0, w as f32, h as f32, 0.0, -1.0, 1.0);
                s.order.clear();
                ensure(s);
                for b in &mut s.batches {
                    b.n_vert = 0;
                }
            });
            // 网格每帧重建：顶点数直接清掉，索引也重来
            let meshes: Vec<u32> = with_s(|s| s.batches.iter().map(|b| b.mesh).collect());
            cogl::with_gpu(|g| {
                for m in meshes {
                    if let Some(mm) = g.meshes.get_mut(m as usize - 1) {
                        mm.verts.clear();
                        mm.idx.clear();
                    }
                }
            });
            cogl::call("begin", &[])?;
            Ok(Value::Null)
        }
        "clear" => {
            let c = args.first().map(cogl::color_arg).unwrap_or(0xFF000000);
            cogl::call("clear", &[Value::Int(c as i64)])?;
            Ok(Value::Null)
        }
        "sprite" => {
            let tex = match args.first() {
                Some(Value::Int(n)) => *n as u32,
                _ => return Err("sprite 第一个参数要纹理句柄".into()),
            };
            let (x, y) = (a(args, 1, "x")?, a(args, 2, "y")?);
            let (w, h) = if args.len() > 4 {
                (a(args, 3, "w")?, a(args, 4, "h")?)
            } else {
                let (tw, th) = cogl::with_gpu(|g| {
                    g.texs.get(tex as usize - 1).map(|t| (t.w as f32, t.h as f32)).unwrap_or((16.0, 16.0))
                });
                (tw, th)
            };
            push_quad(tex, quad_axis(x, y, w, h), 0xFFFFFFFF);
            Ok(Value::Null)
        }
        "sprite_tint" => {
            let tex = match args.first() {
                Some(Value::Int(n)) => *n as u32,
                _ => return Err("sprite_tint 第一个参数要纹理句柄".into()),
            };
            let (x, y) = (a(args, 1, "x")?, a(args, 2, "y")?);
            let (w, h) = (a(args, 3, "w")?, a(args, 4, "h")?);
            let c = args.get(5).map(cogl::color_arg).unwrap_or(0xFFFFFFFF);
            push_quad(tex, quad_axis(x, y, w, h), c);
            Ok(Value::Null)
        }
        "sprite_frame" => {
            /* sprite_frame(tex, x, y, w, h, i[, fw, fh])
             * 图集切帧：i 从 0 开始、从左到右、从上到下；fw/fh 是单帧在贴图上的
             * 像素尺寸，省略时按绘制尺寸 w/h 算，列数由「贴图宽 / fw」自动推。 */
            let tex = match args.first() {
                Some(Value::Int(n)) => *n as u32,
                _ => return Err("sprite_frame 第一个参数要纹理句柄".into()),
            };
            let (x, y, w, h) = (a(args, 1, "x")?, a(args, 2, "y")?, a(args, 3, "w")?, a(args, 4, "h")?);
            let i = a(args, 5, "frame")?.max(0.0) as i32;
            let fw = if args.len() > 6 { a(args, 6, "fw")?.max(1.0) } else { w.max(1.0) };
            let fh = if args.len() > 7 { a(args, 7, "fh")?.max(1.0) } else { h.max(1.0) };
            let (tw, th) = cogl::with_gpu(|g| {
                g.texs.get(tex as usize - 1).map(|t| (t.w as f32, t.h as f32)).unwrap_or((0.0, 0.0))
            });
            if tw <= 0.0 || th <= 0.0 {
                return Ok(Value::Null);
            }
            let cols = ((tw / fw).floor() as i32).max(1);
            let cx = (i % cols) as f32;
            let cy = (i / cols) as f32;
            let (u0, v0) = (cx * fw / tw, cy * fh / th);
            let (u1, v1) = (((cx + 1.0) * fw) / tw, ((cy + 1.0) * fh) / th);
            push_quad(
                tex,
                [(x, y, u0, v0), (x + w, y, u1, v0), (x + w, y + h, u1, v1), (x, y + h, u0, v1)],
                0xFFFFFFFF,
            );
            Ok(Value::Null)
        }
        "sprite_flip" => {
            /* sprite_flip(tex, x, y, w, h[, flip_x, flip_y])
             * 翻转不改几何，只把 uv 对调——角色朝左朝右、镜像 UI 都用它 */
            let tex = match args.first() {
                Some(Value::Int(n)) => *n as u32,
                _ => return Err("sprite_flip 第一个参数要纹理句柄".into()),
            };
            let (x, y, w, h) = (a(args, 1, "x")?, a(args, 2, "y")?, a(args, 3, "w")?, a(args, 4, "h")?);
            let fx = args.get(5).map(|v| v.truthy()).unwrap_or(true);
            let fy = args.get(6).map(|v| v.truthy()).unwrap_or(false);
            let (u0, u1) = if fx { (1.0, 0.0) } else { (0.0, 1.0) };
            let (v0, v1) = if fy { (1.0, 0.0) } else { (0.0, 1.0) };
            push_quad(
                tex,
                [(x, y, u0, v0), (x + w, y, u1, v0), (x + w, y + h, u1, v1), (x, y + h, u0, v1)],
                0xFFFFFFFF,
            );
            Ok(Value::Null)
        }
        "sprite_rot" => {
            let tex = match args.first() {
                Some(Value::Int(n)) => *n as u32,
                _ => return Err("sprite_rot 第一个参数要纹理句柄".into()),
            };
            let (x, y) = (a(args, 1, "x")?, a(args, 2, "y")?);
            let (w, h) = (a(args, 3, "w")?, a(args, 4, "h")?);
            let deg = if args.len() > 5 { a(args, 5, "deg")? } else { 0.0 };
            push_quad(tex, quad_rot(x, y, w, h, deg), 0xFFFFFFFF);
            Ok(Value::Null)
        }
        "rect" => {
            let (x, y) = (a(args, 0, "x")?, a(args, 1, "y")?);
            let (w, h) = (a(args, 2, "w")?, a(args, 3, "h")?);
            let c = args.get(4).map(cogl::color_arg).unwrap_or(0xFFFFFFFF);
            let white = with_s(|s| s.white);
            push_quad(white, quad_axis(x, y, w, h), c);
            Ok(Value::Null)
        }
        "rect_line" => {
            /* rect_line(x, y, w, h[, thick, color]) —— 描边矩形，线往里长 */
            let (x, y, w, h) = (a(args, 0, "x")?, a(args, 1, "y")?, a(args, 2, "w")?, a(args, 3, "h")?);
            let t = if args.len() > 4 { a(args, 4, "thick")?.max(0.5) } else { 1.0 };
            let c = args.get(5).map(cogl::color_arg).unwrap_or(0xFFFFFFFF);
            let white = with_s(|s| s.white);
            push_quad(white, quad_axis(x, y, w, t), c);
            push_quad(white, quad_axis(x, y + h - t, w, t), c);
            push_quad(white, quad_axis(x, y + t, t, (h - 2.0 * t).max(0.0)), c);
            push_quad(white, quad_axis(x + w - t, y + t, t, (h - 2.0 * t).max(0.0)), c);
            Ok(Value::Null)
        }
        "triangle" => {
            /* triangle(x1, y1, x2, y2, x3, y3, color) */
            let p = [
                (a(args, 0, "x1")?, a(args, 1, "y1")?),
                (a(args, 2, "x2")?, a(args, 3, "y2")?),
                (a(args, 4, "x3")?, a(args, 5, "y3")?),
            ];
            let c = args.get(6).map(cogl::color_arg).unwrap_or(0xFFFFFFFF);
            tri_fan(&p, c);
            Ok(Value::Null)
        }
        "line" => {
            let (x1, y1) = (a(args, 0, "x1")?, a(args, 1, "y1")?);
            let (x2, y2) = (a(args, 2, "x2")?, a(args, 3, "y2")?);
            let c = args.get(4).map(cogl::color_arg).unwrap_or(0xFFFFFFFF);
            let t = if args.len() > 5 { a(args, 5, "thick")?.max(0.5) } else { 1.0 };
            let dx = x2 - x1;
            let dy = y2 - y1;
            let len = (dx * dx + dy * dy).sqrt().max(1e-6);
            let nx = -dy / len * t * 0.5;
            let ny = dx / len * t * 0.5;
            let white = with_s(|s| s.white);
            let pts = [(x1 + nx, y1 + ny), (x2 + nx, y2 + ny), (x2 - nx, y2 - ny), (x1 - nx, y1 - ny)];
            push_quad(white, [(pts[0].0, pts[0].1, 0.0, 0.0), (pts[1].0, pts[1].1, 1.0, 0.0), (pts[2].0, pts[2].1, 1.0, 1.0), (pts[3].0, pts[3].1, 0.0, 1.0)], c);
            Ok(Value::Null)
        }
        "circle" => {
            let (x, y, r) = (a(args, 0, "x")?, a(args, 1, "y")?, a(args, 2, "r")?);
            let c = args.get(3).map(cogl::color_arg).unwrap_or(0xFFFFFFFF);
            let seg = if args.len() > 4 { a(args, 4, "seg")? as i32 } else { 24 };
            let pts: Vec<(f32, f32)> = (0..seg)
                .map(|i| {
                    let t = i as f32 / seg as f32 * std::f32::consts::TAU;
                    (x + t.cos() * r, y + t.sin() * r)
                })
                .collect();
            tri_fan(&pts, c);
            Ok(Value::Null)
        }
        "ring" => {
            let (x, y, r) = (a(args, 0, "x")?, a(args, 1, "y")?, a(args, 2, "r")?);
            let t = if args.len() > 3 { a(args, 3, "thick")?.max(0.5) } else { 1.0 };
            let c = args.get(4).map(cogl::color_arg).unwrap_or(0xFFFFFFFF);
            let seg = if args.len() > 5 { a(args, 5, "seg")? as i32 } else { 32 };
            for i in 0..seg {
                let t0 = i as f32 / seg as f32 * std::f32::consts::TAU;
                let t1 = (i + 1) as f32 / seg as f32 * std::f32::consts::TAU;
                let p0 = (x + t0.cos() * r, y + t0.sin() * r);
                let p1 = (x + t1.cos() * r, y + t1.sin() * r);
                let white = with_s(|s| s.white);
                let dx = p1.0 - p0.0;
                let dy = p1.1 - p0.1;
                let len = (dx * dx + dy * dy).sqrt().max(1e-6);
                let nx = -dy / len * t * 0.5;
                let ny = dx / len * t * 0.5;
                push_quad(
                    white,
                    [
                        (p0.0 + nx, p0.1 + ny, 0.0, 0.0),
                        (p1.0 + nx, p1.1 + ny, 1.0, 0.0),
                        (p1.0 - nx, p1.1 - ny, 1.0, 1.0),
                        (p0.0 - nx, p0.1 - ny, 0.0, 1.0),
                    ],
                    c,
                );
            }
            Ok(Value::Null)
        }
        "text" => {
            /* text(s, x, y, size, color[, align])
             * align：省略/"left" 左对齐（x 是左边）、"center" 居中（x 是中线）、"right" 右对齐 */
            let s = text_of(args.first());
            let (mut x, y) = (a(args, 1, "x")?, a(args, 2, "y")?);
            let size = if args.len() > 3 { a(args, 3, "size")?.max(6.0) as i32 } else { 16 };
            let c = args.get(4).map(cogl::color_arg).unwrap_or(0xFFFFFFFF);
            let align = match args.get(5) {
                Some(Value::Str(s)) => s.to_string(),
                _ => String::new(),
            };
            let tex = text_tex(&s, size);
            if tex == 0 {
                return Ok(Value::Null);
            }
            let (tw, th) = cogl::with_gpu(|g| {
                g.texs.get(tex as usize - 1).map(|t| (t.w as f32, t.h as f32)).unwrap_or((0.0, 0.0))
            });
            match align.as_str() {
                "center" | "c" | "mid" => x -= tw * 0.5,
                "right" | "r" => x -= tw,
                _ => {}
            }
            push_quad(tex, quad_axis(x, y, tw, th), c);
            Ok(Value::Null)
        }
        "text_box" => {
            /* text_box(s, x, y, w, size, color[, line_h])
             * 按宽度自动折行；y 是第一行顶端。返回行数。 */
            let s = text_of(args.first());
            let (x, mut y) = (a(args, 1, "x")?, a(args, 2, "y")?);
            let w = a(args, 3, "w")?;
            let size = if args.len() > 4 { a(args, 4, "size")?.max(6.0) as i32 } else { 16 };
            let c = args.get(5).map(cogl::color_arg).unwrap_or(0xFFFFFFFF);
            let line_h = if args.len() > 6 { a(args, 6, "line_h")? } else { size as f32 * 1.45 };
            let lines = wrap_lines(&s, w, size);
            for line in &lines {
                if !line.is_empty() {
                    let tex = text_tex(line, size);
                    if tex != 0 {
                        let (tw, th) = cogl::with_gpu(|g| {
                            g.texs.get(tex as usize - 1).map(|t| (t.w as f32, t.h as f32)).unwrap_or((0.0, 0.0))
                        });
                        push_quad(tex, quad_axis(x, y, tw, th), c);
                    }
                }
                y += line_h;
            }
            Ok(Value::Int(lines.len() as i64))
        }
        "text_width" => {
            let s = text_of(args.first());
            let size = if args.len() > 1 { a(args, 1, "size")?.max(6.0) as i32 } else { 16 };
            Ok(Value::Int((s.chars().count() as i32 * size) as i64))
        }
        "end" => {
            // 把每个纹理批提交成一次 draw
            let (pipe, mvp, order) = with_s(|s| (s.pipe, s.mvp, s.batches.iter().enumerate().map(|(i, b)| (i, b.mesh, b.tex, b.n_vert)).collect::<Vec<_>>()));
            for (_, mesh, tex, n) in order {
                if n == 0 {
                    continue;
                }
                // 直接往 COGL 命令缓冲里塞，跳过 cogl.draw 的参数解析
                cogl::with_gpu(|g| {
                    let cur = g.cur;
                    g.bufs[cur].ops.push(cogl::Op::Draw(cogl::Cmd {
                        pipe,
                        mesh,
                        tex,
                        mvp,
                        tint: 0xFFFFFFFF,
                        light: [0.0, 0.0, 1.0],
                        ambient: 1.0,
                        fog: [0.0, 0.0, 0.0],
                    }));
                });
            }
            cogl::call("end", &[])?;
            Ok(Value::Null)
        }
        "stats" => cogl::call("stats", &[]),
        "snapshot" => cogl::call("snapshot", args),
        "key" => {
            let k = text_of(args.first());
            Ok(Value::Bool(crate::gfx::key_down(crate::gfx::vk_of(&k).unwrap_or(0))))
        }
        "down" => {
            let k = text_of(args.first());
            Ok(Value::Bool(crate::gfx::key_down(crate::gfx::vk_of(&k).unwrap_or(0))))
        }
        "pressed" => {
            let k = text_of(args.first());
            Ok(Value::Bool(crate::gfx::key_pressed(crate::gfx::vk_of(&k).unwrap_or(0))))
        }
        "mouse" => {
            let (x, y) = crate::gfx::mouse_pos();
            Ok(Value::list(vec![Value::Int(x as i64), Value::Int(y as i64)]))
        }
        "mouse_down" => Ok(Value::Bool(crate::gfx::mouse_down())),
        "click" => Ok(Value::Bool(crate::gfx::mouse_click())),
        "mouse_lock" => {
            crate::gfx::mouse_lock(args.first().map(|v| match v {
                Value::Bool(b) => *b,
                _ => false,
            }).unwrap_or(true));
            Ok(Value::Null)
        }
        "mouse_move" => {
            let (dx, dy) = crate::gfx::mouse_move();
            Ok(Value::list(vec![Value::Int(dx as i64), Value::Int(dy as i64)]))
        }
        "mright" => Ok(Value::Bool(crate::gfx::mouse_right())),
        "rclick" => Ok(Value::Bool(crate::gfx::mouse_right_click())),
        "wheel" => Ok(Value::Float(crate::gfx::mouse_wheel())),
        "aabb" => {
            let (x1, y1, w1, h1) = (a(args, 0, "x1")?, a(args, 1, "y1")?, a(args, 2, "w1")?, a(args, 3, "h1")?);
            let (x2, y2, w2, h2) = (a(args, 4, "x2")?, a(args, 5, "y2")?, a(args, 6, "w2")?, a(args, 7, "h2")?);
            Ok(Value::Bool(x1 < x2 + w2 && x2 < x1 + w1 && y1 < y2 + h2 && y2 < y1 + h1))
        }
        "circle_hit" => {
            let (x1, y1, r1) = (a(args, 0, "x1")?, a(args, 1, "y1")?, a(args, 2, "r1")?);
            let (x2, y2, r2) = (a(args, 3, "x2")?, a(args, 4, "y2")?, a(args, 5, "r2")?);
            let dx = x1 - x2;
            let dy = y1 - y2;
            Ok(Value::Bool(dx * dx + dy * dy <= (r1 + r2) * (r1 + r2)))
        }
        "point_in" => {
            let (px, py) = (a(args, 0, "x")?, a(args, 1, "y")?);
            let (x, y, w, h) = (a(args, 2, "rx")?, a(args, 3, "ry")?, a(args, 4, "rw")?, a(args, 5, "rh")?);
            Ok(Value::Bool(px >= x && px <= x + w && py >= y && py <= y + h))
        }
        "sound" => {
            let p = text_of(args.first());
            play_sound(&p, false)?;
            Ok(Value::Null)
        }
        "music" => {
            let p = text_of(args.first());
            play_sound(&p, true)?;
            Ok(Value::Null)
        }
        "stop_sound" => {
            play_sound("", false)?;
            Ok(Value::Null)
        }
        "particles" => {
            let i = with_s(|s| {
                s.parts.push(Vec::new());
                s.parts.len() as i64
            });
            Ok(Value::Int(i))
        }
        "p_emit" => {
            let h = match args.first() {
                Some(Value::Int(n)) => *n as usize,
                _ => return Err("p_emit 第一个参数要粒子系统句柄".into()),
            };
            let (x, y) = (a(args, 1, "x")?, a(args, 2, "y")?);
            let n = if args.len() > 3 { a(args, 3, "count")?.max(1.0) as i32 } else { 8 };
            let speed = if args.len() > 4 { a(args, 4, "speed")? } else { 80.0 };
            let life = if args.len() > 5 { a(args, 5, "life")? } else { 0.8 };
            let c = args.get(6).map(cogl::color_arg).unwrap_or(0xFFFFFFFF);
            let mut seed = (x * 131.0 + y * 17.0) as u32 | 1;
            with_s(|s| {
                if let Some(list) = s.parts.get_mut(h - 1) {
                    for _ in 0..n {
                        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                        let ang = (seed >> 8) as f32 / 16777216.0 * std::f32::consts::TAU;
                        let sp = speed * (0.35 + ((seed >> 3) & 0xff) as f32 / 255.0);
                        list.push(Part {
                            x,
                            y,
                            vx: ang.cos() * sp,
                            vy: ang.sin() * sp,
                            life,
                            max_life: life,
                            size: if args.len() > 7 { a(args, 7, "size").unwrap_or(3.0) } else { 3.0 },
                            color: c,
                        });
                    }
                }
            });
            Ok(Value::Null)
        }
        "p_update" => {
            let h = match args.first() {
                Some(Value::Int(n)) => *n as usize,
                _ => return Err("p_update 第一个参数要粒子系统句柄".into()),
            };
            let dt = a(args, 1, "dt")?;
            let grav = if args.len() > 2 { a(args, 2, "gravity")? } else { 0.0 };
            let mut alive = 0;
            let mut draw: Vec<Part> = Vec::new();
            with_s(|s| {
                if let Some(list) = s.parts.get_mut(h - 1) {
                    list.retain_mut(|p| {
                        p.life -= dt;
                        if p.life <= 0.0 {
                            return false;
                        }
                        p.vy += grav * dt;
                        p.x += p.vx * dt;
                        p.y += p.vy * dt;
                        alive += 1;
                        draw.push(*p);
                        true
                    });
                }
            });
            let white = with_s(|s| s.white);
            for p in draw {
                let k = (p.life / p.max_life).clamp(0.0, 1.0);
                let al = ((p.color >> 24) & 0xff) as f32 / 255.0;
                let c = (((al * k * 255.0) as u32) << 24) | (p.color & 0x00ffffff);
                let sz = p.size * (0.4 + 0.6 * k);
                push_quad(white, quad_axis(p.x - sz * 0.5, p.y - sz * 0.5, sz, sz), c);
            }
            Ok(Value::Int(alive as i64))
        }
        other => Err(format!("cogame2 没有「{}」", other)),
    }
}

#[cfg(windows)]
fn play_sound(path: &str, looping: bool) -> R<()> {
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FILENAME, SND_LOOP, SND_PURGE};
    let flags = if path.is_empty() {
        SND_PURGE
    } else if looping {
        SND_ASYNC | SND_FILENAME | SND_LOOP
    } else {
        SND_ASYNC | SND_FILENAME
    };
    let wide: Vec<u16> = if path.is_empty() {
        vec![0]
    } else {
        path.encode_utf16().chain(std::iter::once(0)).collect()
    };
    let ptr = if path.is_empty() { std::ptr::null() } else { wide.as_ptr() };
    unsafe {
        PlaySoundW(ptr, std::ptr::null_mut(), flags);
    }
    Ok(())
}

#[cfg(not(windows))]
fn play_sound(_path: &str, _looping: bool) -> R<()> {
    Ok(())
}
