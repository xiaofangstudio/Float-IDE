//! COGL：Copper 的显式图形 API。
//!
//! 定位跟 Vulkan/OpenGL 一样——你自己建资源、自己录命令、自己提交；
//! 区别是**不用背 80 个结构体**：资源是句柄（一个整数），命令是 `draw`，
//! 同步默认自动，需要细粒度时才显式说。
//!
//! 后端是**多线程 tile 光栅**：先把所有三角形变换/裁剪/装箱到 32 行一条的
//! 屏幕带里，再让每条线程扫自己那条带，各写各的像素和深度，全程无锁。
//! `g.caps()` 会如实报告后端名字。
//!
//! 约定：+Y 朝下、深度 0..1、颜色 0xAARRGGBB。

use crate::value::Value;
use std::cell::RefCell;
use std::sync::atomic::{AtomicU32, Ordering};

pub type R<T> = Result<T, String>;

/// 解析器要认的函数名表（`g.draw` 收敛成内建名用的就是这张表）
pub const FUNCS: [&str; 51] = [
    "open", "close", "running", "pump", "size", "frames", "threads", "caps", "offline", "pace", "argv",
    "pipe", "pipe_set",
    "mesh", "mesh_clear", "chunk_mesh", "pos", "uv", "rgba", "normal", "emit", "tri", "quad", "cube", "mesh_data",
    "texture", "texture_bytes", "texture_solid", "texture_size", "texture_free",
    "ident", "mat", "persp", "ortho", "look", "trans", "scale", "rot", "mul", "mat_get",
    "begin", "clear", "clear_depth", "draw", "end", "stats", "light", "snapshot", "save", "fog", "fog_off",
];

pub const BAND: i32 = 32;

/* ───────────────────────── 类型 ───────────────────────── */

#[derive(Clone, Copy, Default)]
pub struct Vert {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub u: f32,
    pub v: f32,
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
    pub nx: f32,
    pub ny: f32,
    pub nz: f32,
}

#[derive(Default)]
pub struct Mesh {
    pub verts: Vec<Vert>,
    pub idx: Vec<u32>,
    /// 录制时的"当前状态"，跟 GL 的 glColor/glTexCoord 一个意思
    pub cur: Vert,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Flat,
    Textured,
    Lit,
    TexturedLit,
}

pub struct Pipe {
    pub kind: Kind,
    pub cull: bool,
    pub depth_test: bool,
    pub depth_write: bool,
    pub blend: bool,
    /// 0 = over（普通透明）、1 = add（加色，做发光）、2 = mul（正片叠底，做阴影/染色）
    pub blend_mode: u8,
    pub bilinear: bool,
    pub tint: u32,
}

pub struct Tex {
    pub w: u32,
    pub h: u32,
    /// 非预乘 0xAARRGGBB
    pub px: Vec<u32>,
}

#[derive(Clone, Copy)]
pub struct Cmd {
    pub pipe: u32,
    pub mesh: u32,
    pub tex: u32,
    pub mvp: Mat,
    pub tint: u32,
    pub light: [f32; 3],
    pub ambient: f32,
    /// near, far, 开关（1 开 0 关）
    pub fog: [f32; 3],
}

#[derive(Clone, Copy)]
pub enum Op {
    Clear(u32),
    /// 只清深度，颜色留着：画手里的东西要单独一层，不能穿墙
    ClearDepth,
    Draw(Cmd),
}

#[derive(Default)]
pub struct Buf {
    pub ops: Vec<Op>,
}

#[derive(Default, Clone, Copy)]
pub struct Stats {
    pub draws: u32,
    pub tris: u32,
    pub verts: u32,
    pub clipped: u32,
    pub ms: f32,
}

/* ───────────────────────── 矩阵（列主序） ───────────────────────── */

pub type Mat = [f32; 16];

pub fn ident() -> Mat {
    let mut m = [0.0f32; 16];
    m[0] = 1.0;
    m[5] = 1.0;
    m[10] = 1.0;
    m[15] = 1.0;
    m
}

pub fn mul(a: &Mat, b: &Mat) -> Mat {
    let mut o = [0.0f32; 16];
    for c in 0..4 {
        for r in 0..4 {
            let mut s = 0.0;
            for k in 0..4 {
                s += a[k * 4 + r] * b[c * 4 + k];
            }
            o[c * 4 + r] = s;
        }
    }
    o
}

pub fn persp(fovy_deg: f32, aspect: f32, near: f32, far: f32) -> Mat {
    let f = 1.0 / (fovy_deg.to_radians() * 0.5).tan();
    let mut m = [0.0f32; 16];
    m[0] = f / aspect.max(1e-6);
    m[5] = f;
    m[10] = (far + near) / (near - far);
    m[11] = -1.0;
    m[14] = 2.0 * far * near / (near - far);
    m
}

pub fn ortho(l: f32, r: f32, b: f32, t: f32, n: f32, f: f32) -> Mat {
    let mut m = [0.0f32; 16];
    m[0] = 2.0 / (r - l);
    m[5] = 2.0 / (t - b);
    m[10] = -2.0 / (f - n);
    m[12] = -(r + l) / (r - l);
    m[13] = -(t + b) / (t - b);
    m[14] = -(f + n) / (f - n);
    m[15] = 1.0;
    m
}

pub fn look(eye: [f32; 3], at: [f32; 3], up: [f32; 3]) -> Mat {
    let f = norm3([at[0] - eye[0], at[1] - eye[1], at[2] - eye[2]]);
    let s = norm3(cross3(f, up));
    let u = cross3(s, f);
    let mut m = ident();
    m[0] = s[0];
    m[4] = s[1];
    m[8] = s[2];
    m[1] = u[0];
    m[5] = u[1];
    m[9] = u[2];
    m[2] = -f[0];
    m[6] = -f[1];
    m[10] = -f[2];
    m[12] = -dot3(s, eye);
    m[13] = -dot3(u, eye);
    m[14] = dot3(f, eye);
    m
}

pub fn trans(x: f32, y: f32, z: f32) -> Mat {
    let mut m = ident();
    m[12] = x;
    m[13] = y;
    m[14] = z;
    m
}

pub fn scale(x: f32, y: f32, z: f32) -> Mat {
    let mut m = ident();
    m[0] = x;
    m[5] = y;
    m[10] = z;
    m
}

pub fn rot(axis: [f32; 3], deg: f32) -> Mat {
    let a = norm3(axis);
    let (s, c) = deg.to_radians().sin_cos();
    let t = 1.0 - c;
    let (x, y, z) = (a[0], a[1], a[2]);
    let mut m = ident();
    m[0] = t * x * x + c;
    m[1] = t * x * y + s * z;
    m[2] = t * x * z - s * y;
    m[4] = t * x * y - s * z;
    m[5] = t * y * y + c;
    m[6] = t * y * z + s * x;
    m[8] = t * x * z + s * y;
    m[9] = t * y * z - s * x;
    m[10] = t * z * z + c;
    m
}

fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn norm3(v: [f32; 3]) -> [f32; 3] {
    let l = dot3(v, v).sqrt().max(1e-9);
    [v[0] / l, v[1] / l, v[2] / l]
}

/* ───────────────────────── 设备 ───────────────────────── */

pub struct Gpu {
    pub w: i32,
    pub h: i32,
    pub color: Vec<u32>,
    pub depth: Vec<f32>,
    pub meshes: Vec<Mesh>,
    pub pipes: Vec<Pipe>,
    pub texs: Vec<Tex>,
    pub mats: Vec<Mat>,
    pub bufs: Vec<Buf>,
    pub cur: usize,
    pub running: bool,
    pub opened: bool,
    pub stats: Stats,
    pub light: [f32; 3],
    pub ambient: f32,
    pub fog: [f32; 2],
    pub fog_on: bool,
    pub fog_rgb: [f32; 3],
    pub threads: usize,
    pub frames: u32,
    pub mats_frame: usize,
    pub verts_out: Vec<ClipV>,
    pub tris: Vec<Tri>,
    pub stats_lock: AtomicU32,
}

/// 已经过顶点着色、还在 clip 空间的顶点
#[derive(Clone, Copy, Default)]
struct ClipV {
    x: f32,
    y: f32,
    z: f32,
    w: f32,
    u: f32,
    v: f32,
    r: f32,
    g: f32,
    b: f32,
    a: f32,
}

/// 屏幕空间三角形（已裁到视锥内，xy 是像素坐标，z 是 ndc 深度）
#[derive(Clone, Copy)]
struct Tri {
    x: [f32; 3],
    y: [f32; 3],
    z: [f32; 3],
    iw: [f32; 3],
    u: [f32; 3],
    v: [f32; 3],
    cr: [f32; 3],
    cg: [f32; 3],
    cb: [f32; 3],
    ca: [f32; 3],
    pipe: u32,
    tex: u32,
    tint: u32,
    /// near, far, 开关
    fog: [f32; 3],
}

impl Gpu {
    fn new() -> Gpu {
        Gpu {
            w: 0,
            h: 0,
            color: Vec::new(),
            depth: Vec::new(),
            meshes: Vec::new(),
            pipes: Vec::new(),
            texs: Vec::new(),
            mats: Vec::new(),
            bufs: vec![Buf::default()],
            cur: 0,
            running: false,
            opened: false,
            stats: Stats::default(),
            light: norm3([0.4, 0.8, 0.35]),
            ambient: 0.35,
            fog: [30.0, 120.0],
            fog_on: false,
            fog_rgb: [0.5, 0.6, 0.7],
            threads: std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4),
            frames: 0,
            mats_frame: 0,
            verts_out: Vec::new(),
            tris: Vec::new(),
            stats_lock: AtomicU32::new(0),
        }
    }

    pub fn resize(&mut self, w: i32, h: i32) {
        self.w = w;
        self.h = h;
        self.color = vec![0xFF000000; (w * h) as usize];
        self.depth = vec![f32::INFINITY; (w * h) as usize];
    }
}

thread_local! {
    static G: RefCell<Gpu> = RefCell::new(Gpu::new());
    static PACE: std::cell::Cell<Option<std::time::Instant>> = const { std::cell::Cell::new(None) };
}

pub fn with_gpu<R2>(f: impl FnOnce(&mut Gpu) -> R2) -> R2 {
    G.with(|g| f(&mut g.borrow_mut()))
}

/* ───────────────────────── 顶点阶段 ───────────────────────── */

fn shade_of(v: &Vert, light: [f32; 3], ambient: f32) -> f32 {
    let n = norm3([v.nx, v.ny, v.nz]);
    let d = dot3(n, light).max(0.0);
    (ambient + (1.0 - ambient) * d).clamp(0.0, 1.0)
}

/// 近/远平面裁剪（clip 空间，平面 z+w>0 与 w-z>0），返回多边形顶点
fn clip_near_far(poly: &[ClipV], out: &mut Vec<ClipV>) -> usize {
    out.clear();
    let planes: [(f32, f32); 2] = [(1.0, 1.0), (-1.0, 1.0)]; // 近 z+w>0，远 w-z>0
    let mut src: Vec<ClipV> = poly.to_vec();
    for (a, b) in planes {
        let n = src.len();
        if n == 0 {
            return 0;
        }
        let mut dst: Vec<ClipV> = Vec::with_capacity(n + 2);
        for i in 0..n {
            let p = src[i];
            let q = src[(i + 1) % n];
            let dp = a * p.z + b * p.w;
            let dq = a * q.z + b * q.w;
            if dp >= 0.0 {
                dst.push(p);
            }
            if (dp >= 0.0) != (dq >= 0.0) {
                let t = dp / (dp - dq);
                dst.push(lerp_cv(&p, &q, t));
            }
        }
        src = dst;
    }
    out.extend_from_slice(&src);
    out.len()
}

fn lerp_cv(a: &ClipV, b: &ClipV, t: f32) -> ClipV {
    ClipV {
        x: a.x + (b.x - a.x) * t,
        y: a.y + (b.y - a.y) * t,
        z: a.z + (b.z - a.z) * t,
        w: a.w + (b.w - a.w) * t,
        u: a.u + (b.u - a.u) * t,
        v: a.v + (b.v - a.v) * t,
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

fn to_screen(v: &ClipV, w: i32, h: i32) -> ([f32; 3], f32) {
    let iw = 1.0 / v.w;
    let x = (v.x * iw * 0.5 + 0.5) * w as f32;
    let y = (v.y * iw * 0.5 + 0.5) * h as f32;
    let z = (v.z * iw * 0.5 + 0.5).clamp(0.0, 1.0);
    ([x, y, z], iw)
}

/* ───────────────────────── 光栅 ───────────────────────── */

fn sample(t: &Tex, u: f32, v: f32, bilinear: bool) -> u32 {
    let fx = u * (t.w as f32) - 0.5;
    let fy = v * (t.h as f32) - 0.5;
    let xi = |x: f32| x.clamp(0.0, (t.w - 1) as f32) as u32;
    let yi = |y: f32| y.clamp(0.0, (t.h - 1) as f32) as u32;
    if !bilinear {
        return t.px[(yi(fy) * t.w + xi(fx)) as usize];
    }
    let x0 = fx.floor();
    let y0 = fy.floor();
    let tx = fx - x0;
    let ty = fy - y0;
    let p00 = t.px[(yi(y0) * t.w + xi(x0)) as usize];
    let p10 = t.px[(yi(y0) * t.w + xi(x0 + 1.0)) as usize];
    let p01 = t.px[(yi(y0 + 1.0) * t.w + xi(x0)) as usize];
    let p11 = t.px[(yi(y0 + 1.0) * t.w + xi(x0 + 1.0)) as usize];
    let mix = |a: u32, b: u32, k: f32| -> u32 {
        let ch = |s: u32| -> f32 {
            (((a >> s) & 0xff) as f32) * (1.0 - k) + (((b >> s) & 0xff) as f32) * k
        };
        let r = ch(24).round().clamp(0.0, 255.0) as u32;
        let g = ch(16).round().clamp(0.0, 255.0) as u32;
        let b2 = ch(8).round().clamp(0.0, 255.0) as u32;
        let al = ch(0).round().clamp(0.0, 255.0) as u32;
        (r << 24) | (g << 16) | (b2 << 8) | al
    };
    let a = mix(p00, p10, tx);
    let b = mix(p01, p11, tx);
    mix(a, b, ty)
}

#[inline]
fn blend_px(dst: u32, src: u32) -> u32 {
    let sa = ((src >> 24) & 0xff) as f32 / 255.0;
    if sa >= 0.999 {
        return src;
    }
    let ia = 1.0 - sa;
    let ch = |s: u32| -> u32 {
        ((((src >> s) & 0xff) as f32) * sa + (((dst >> s) & 0xff) as f32) * ia)
            .round()
            .clamp(0.0, 255.0) as u32
    };
    (ch(24) << 24) | (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

#[inline]
fn add_px(dst: u32, src: u32) -> u32 {
    let sa = ((src >> 24) & 0xff) as u32;
    if sa == 0 {
        return dst;
    }
    let ch = |s: u32| -> u32 {
        let d = (dst >> s) & 0xff;
        let v = (src >> s) & 0xff;
        (d + v * sa / 255).min(255)
    };
    (0xff << 24) | (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

#[inline]
fn mul_px(dst: u32, src: u32) -> u32 {
    let sa = ((src >> 24) & 0xff) as u32;
    if sa == 0 {
        return dst;
    }
    let ch = |s: u32| -> u32 {
        let d = (dst >> s) & 0xff;
        let v = (src >> s) & 0xff;
        // 按 src 的 alpha 往「正片叠底」结果上靠，alpha 0 时完全保留底色
        let m = d * v / 255;
        (d * (255 - sa) + m * sa) / 255
    };
    (0xff << 24) | (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

#[inline]
fn mul_rgb(c: u32, r: f32, g: f32, b: f32) -> u32 {
    let a = (c >> 24) & 0xff;
    let cr = (((c >> 16) & 0xff) as f32 * r).clamp(0.0, 255.0) as u32;
    let cg = (((c >> 8) & 0xff) as f32 * g).clamp(0.0, 255.0) as u32;
    let cb = ((c & 0xff) as f32 * b).clamp(0.0, 255.0) as u32;
    (a << 24) | (cr << 16) | (cg << 8) | cb
}

#[inline]
fn mix_fog(c: u32, f: [f32; 3], k: f32) -> u32 {
    let a = (c >> 24) & 0xff;
    let r = ((c >> 16) & 0xff) as f32;
    let g = ((c >> 8) & 0xff) as f32;
    let b = (c & 0xff) as f32;
    let r2 = (r + (f[0] * 255.0 - r) * k).clamp(0.0, 255.0) as u32;
    let g2 = (g + (f[1] * 255.0 - g) * k).clamp(0.0, 255.0) as u32;
    let b2 = (b + (f[2] * 255.0 - b) * k).clamp(0.0, 255.0) as u32;
    (a << 24) | (r2 << 16) | (g2 << 8) | b2
}

#[allow(clippy::too_many_arguments)]
fn raster_tri(
    cbuf: &mut [u32],
    zbuf: &mut [f32],
    band_y0: i32,
    sw: i32,
    sh: i32,
    t: &Tri,
    p: &Pipe,
    tex: Option<&Tex>,
    fogc: [f32; 3],
) -> u32 {
    let mut hit = 0u32;
    let (x0, y0, x1, y1, x2, y2) = (t.x[0], t.y[0], t.x[1], t.y[1], t.x[2], t.y[2]);
    let area = (x1 - x0) * (y2 - y0) - (x2 - x0) * (y1 - y0);
    if area.abs() < 1e-8 {
        return 0;
    }
    let minx = x0.min(x1).min(x2).floor().max(0.0) as i32;
    let maxx = x0.max(x1).max(x2).ceil().min(sw as f32 - 1.0) as i32;
    let miny = y0.min(y1).min(y2).floor().max(band_y0 as f32) as i32;
    let maxy = y0
        .max(y1)
        .max(y2)
        .ceil()
        .min((band_y0 + BAND - 1) as f32)
        .min(sh as f32 - 1.0) as i32;
    if minx > maxx || miny > maxy {
        return 0;
    }
    let inv = 1.0 / area;
    let tr = t.tint;
    let trr = ((tr >> 16) & 0xff) as f32 / 255.0;
    let trg = ((tr >> 8) & 0xff) as f32 / 255.0;
    let trb = (tr & 0xff) as f32 / 255.0;
    for y in miny..=maxy {
        let py = y as f32 + 0.5;
        let row = (y - band_y0) * sw;
        for x in minx..=maxx {
            let px = x as f32 + 0.5;
            let w0 = ((x1 - px) * (y2 - py) - (x2 - px) * (y1 - py)) * inv;
            let w1 = ((x2 - px) * (y0 - py) - (x0 - px) * (y2 - py)) * inv;
            let w2 = 1.0 - w0 - w1;
            if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                continue;
            }
            let z = w0 * t.z[0] + w1 * t.z[1] + w2 * t.z[2];
            let i = (row + x) as usize;
            if p.depth_test && z >= zbuf[i] {
                continue;
            }
            let mut src = tr;
            if let Some(tx) = tex {
                let iw = w0 * t.iw[0] + w1 * t.iw[1] + w2 * t.iw[2];
                let iw = if iw.abs() < 1e-12 { 1.0 } else { iw };
                let u = (w0 * t.u[0] + w1 * t.u[1] + w2 * t.u[2]) / iw;
                let v = (w0 * t.v[0] + w1 * t.v[1] + w2 * t.v[2]) / iw;
                src = sample(tx, u, v, p.bilinear);
                if src == 0 {
                    continue;
                }
                /* 贴图也要吃 tint：以前这里把 tr 覆盖掉了，draw_tint 对带贴图的
                 * 网格等于没染色（3D 文字、染色模型全靠它）。 */
                if tr != 0xFFFFFFFF {
                    src = mul_rgb(src, trr, trg, trb);
                    let ta = ((tr >> 24) & 0xff) as u32;
                    if ta != 255 {
                        let a = (((src >> 24) & 0xff) as u32) * ta / 255;
                        src = (a << 24) | (src & 0x00ffffff);
                    }
                }
            }
            let cr = w0 * t.cr[0] + w1 * t.cr[1] + w2 * t.cr[2];
            let cg = w0 * t.cg[0] + w1 * t.cg[1] + w2 * t.cg[2];
            let cb = w0 * t.cb[0] + w1 * t.cb[1] + w2 * t.cb[2];
            let ca = w0 * t.ca[0] + w1 * t.ca[1] + w2 * t.ca[2];
            src = mul_rgb(src, cr, cg, cb);
            // 顶点 alpha 乘进像素 alpha
            let sa = (((src >> 24) & 0xff) as f32) * ca.clamp(0.0, 1.0);
            src = ((sa as u32) << 24) | (src & 0x00ffffff);
            if src >> 24 == 0 {
                continue;
            }
            // 雾：按视深往天空色混，越远越浓
            if t.fog[2] > 0.5 {
                let iw = w0 * t.iw[0] + w1 * t.iw[1] + w2 * t.iw[2];
                let dist = if iw > 1e-9 { 1.0 / iw } else { 1e9 };
                let span = (t.fog[1] - t.fog[0]).max(1e-3);
                let k = ((dist - t.fog[0]) / span).clamp(0.0, 1.0);
                if k > 0.0 {
                    src = mix_fog(src, fogc, k);
                }
            }
            if p.depth_write {
                zbuf[i] = z;
            }
            cbuf[i] = if !p.blend {
                src
            } else {
                match p.blend_mode {
                    1 => add_px(cbuf[i], src),
                    2 => mul_px(cbuf[i], src),
                    _ => blend_px(cbuf[i], src),
                }
            };
            hit += 1;
        }
    }
    hit
}

/* ───────────────────────── 一帧 ───────────────────────── */

impl Gpu {
    /// 把当前命令缓冲跑成像素
    pub fn submit(&mut self) {
        let t0 = std::time::Instant::now();
        let ops = std::mem::take(&mut self.bufs[self.cur].ops);
        let (w, h) = (self.w, self.h);
        if w <= 0 || h <= 0 {
            return;
        }
        // 1) 清屏
        for op in &ops {
            match op {
                Op::Clear(c) => {
                    self.color.fill(*c);
                    self.depth.fill(f32::INFINITY);
                }
                Op::ClearDepth => {
                    self.depth.fill(f32::INFINITY);
                }
                _ => {}
            }
        }
        // 2) 顶点阶段 + 裁剪 + 屏幕映射，按顺序产出三角形
        self.tris.clear();
        let mut stats = Stats::default();
        let mut poly: Vec<ClipV> = Vec::with_capacity(8);
        let mut out: Vec<ClipV> = Vec::with_capacity(12);
        for op in &ops {
            let c = match op {
                Op::Draw(c) => c,
                Op::Clear(_) | Op::ClearDepth => continue,
            };
            let mesh = match self.meshes.get(c.mesh.wrapping_sub(1) as usize) {
                Some(m) => m,
                None => continue,
            };
            let pipe = match self.pipes.get(c.pipe.wrapping_sub(1) as usize) {
                Some(p) => p,
                None => continue,
            };
            stats.draws += 1;
            stats.verts += mesh.verts.len() as u32;
            self.verts_out.clear();
            for v in &mesh.verts {
                let p = apply4(&c.mvp, v.x, v.y, v.z);
                let sh = if matches!(pipe.kind, Kind::Lit | Kind::TexturedLit) {
                    shade_of(v, c.light, c.ambient)
                } else {
                    1.0
                };
                self.verts_out.push(ClipV {
                    x: p[0],
                    y: p[1],
                    z: p[2],
                    w: p[3],
                    u: v.u,
                    v: v.v,
                    r: v.r * sh,
                    g: v.g * sh,
                    b: v.b * sh,
                    a: v.a,
                });
            }
            let n_idx = if mesh.idx.is_empty() { mesh.verts.len() } else { mesh.idx.len() };
            let mut i = 0;
            let mut fan: [ClipV; 8] = [ClipV::default(); 8];
            let _ = &mut fan;
            while i + 2 < n_idx {
                let a = if mesh.idx.is_empty() { i } else { mesh.idx[i] as usize };
                let b = if mesh.idx.is_empty() { i + 1 } else { mesh.idx[i + 1] as usize };
                let cc = if mesh.idx.is_empty() { i + 2 } else { mesh.idx[i + 2] as usize };
                i += 3;
                if a >= self.verts_out.len() || b >= self.verts_out.len() || cc >= self.verts_out.len() {
                    continue;
                }
                poly.clear();
                poly.push(self.verts_out[a]);
                poly.push(self.verts_out[b]);
                poly.push(self.verts_out[cc]);
                // 近/远平面裁剪：整片全在相机后就是这里丢的，以前 g3 是直接 return
                let n = clip_near_far(&poly, &mut out);
                if n < 3 {
                    if n == 0 {
                        stats.clipped += 1;
                    }
                    continue;
                }
                for k in 1..n - 1 {
                    push_screen(
                        &mut self.tris,
                        &out[0],
                        &out[k],
                        &out[k + 1],
                        w,
                        h,
                        pipe,
                        c,
                    );
                }
            }
        }
        stats.tris = self.tris.len() as u32;
        // 3) 按屏幕带并行光栅
        let bands = ((h + BAND - 1) / BAND) as usize;
        let mut band_idx: Vec<Vec<u32>> = vec![Vec::new(); bands];
        for (ti, t) in self.tris.iter().enumerate() {
            let ymin = t.y[0].min(t.y[1]).min(t.y[2]);
            let ymax = t.y[0].max(t.y[1]).max(t.y[2]);
            let b0 = (ymin / BAND as f32).floor().max(0.0) as usize;
            let b1 = (ymax / BAND as f32).floor().min((bands - 1) as f32) as usize;
            if b1 >= bands {
                continue;
            }
            for b in b0..=b1 {
                band_idx[b].push(ti as u32);
            }
        }
        let counter = AtomicU32::new(0);
        {
            let color = &mut self.color;
            let depth = &mut self.depth;
            let tris = &self.tris;
            let pipes = &self.pipes;
            let texs = &self.texs;
            let fogc = self.fog_rgb;
            let row = (BAND * w) as usize;
            let cchunks: Vec<&mut [u32]> = color.chunks_mut(row).collect();
            let dchunks: Vec<&mut [f32]> = depth.chunks_mut(row).collect();
            let cnt = &counter;
            std::thread::scope(|s| {
                for (bi, (c, d)) in cchunks.into_iter().zip(dchunks).enumerate() {
                    let list = &band_idx[bi];
                    if list.is_empty() {
                        continue;
                    }
                    let y0 = (bi as i32) * BAND;
                    s.spawn(move || {
                        let mut px = 0u32;
                        for &ti in list {
                            let t = &tris[ti as usize];
                            let p = match pipes.get(t.pipe.wrapping_sub(1) as usize) {
                                Some(p) => p,
                                None => continue,
                            };
                            let tx = if t.tex == 0 { None } else { texs.get(t.tex as usize - 1) };
                            px += raster_tri(c, d, y0, w, h, t, p, tx, fogc);
                        }
                        cnt.fetch_add(px, Ordering::Relaxed);
                    });
                }
            });
        }
        stats.ms = t0.elapsed().as_secs_f32() * 1000.0;
        self.stats = stats;
        // 收回本帧新建的矩阵句柄（Cmd 里已经拷了 16 个 float，不受影响）
        if self.mats_frame < self.mats.len() {
            self.mats.truncate(self.mats_frame);
        }
    }

    /// 把像素推到窗口
    pub fn present(&mut self) {
        #[cfg(windows)]
        {
            let (w, h) = (self.w, self.h);
            let src = &self.color;
            let _ = crate::gfx::with_canvas(|c| {
                if c.w == w && c.h == h {
                    let dst = c.pixels_mut();
                    // Canvas 是 BGRA，这里是 ARGB
                    for i in 0..(w * h) as usize {
                        let p = src[i];
                        dst[i * 4] = (p & 0xff) as u8;
                        dst[i * 4 + 1] = ((p >> 8) & 0xff) as u8;
                        dst[i * 4 + 2] = ((p >> 16) & 0xff) as u8;
                        dst[i * 4 + 3] = ((p >> 24) & 0xff) as u8;
                    }
                }
            });
        }
    }
}

fn apply4(m: &Mat, x: f32, y: f32, z: f32) -> [f32; 4] {
    [
        m[0] * x + m[4] * y + m[8] * z + m[12],
        m[1] * x + m[5] * y + m[9] * z + m[13],
        m[2] * x + m[6] * y + m[10] * z + m[14],
        m[3] * x + m[7] * y + m[11] * z + m[15],
    ]
}

#[allow(clippy::too_many_arguments)]
fn push_screen(
    tris: &mut Vec<Tri>,
    a: &ClipV,
    b: &ClipV,
    c: &ClipV,
    w: i32,
    h: i32,
    pipe: &Pipe,
    cmd: &Cmd,
) {
    let mut s = [*a, *b, *c];
    let mut pts = [(0.0f32, 0.0f32, 0.0f32, 0.0f32); 3];
    for (i, v) in s.iter().enumerate() {
        if v.w.abs() < 1e-6 {
            return;
        }
        let iw = 1.0 / v.w;
        let x = (v.x * iw * 0.5 + 0.5) * w as f32;
        // 屏幕 Y 向下：ndc 的 +Y 是上，这里必须翻过来，否则整个画面上下颠倒
        let y = (0.5 - v.y * iw * 0.5) * h as f32;
        let z = (v.z * iw * 0.5 + 0.5).clamp(0.0, 1.0);
        pts[i] = (x, y, z, iw);
    }
    // 背面剔除：屏幕空间有向面积
    let area = (pts[1].0 - pts[0].0) * (pts[2].1 - pts[0].1)
        - (pts[2].0 - pts[0].0) * (pts[1].1 - pts[0].1);
    if pipe.cull && area >= 0.0 {
        return;
    }
    let mut t = Tri {
        x: [pts[0].0, pts[1].0, pts[2].0],
        y: [pts[0].1, pts[1].1, pts[2].1],
        z: [pts[0].2, pts[1].2, pts[2].2],
        iw: [pts[0].3, pts[1].3, pts[2].3],
        u: [0.0; 3],
        v: [0.0; 3],
        cr: [0.0; 3],
        cg: [0.0; 3],
        cb: [0.0; 3],
        ca: [0.0; 3],
        pipe: 0,
        tex: 0,
        tint: 0,
        fog: [0.0; 3],
    };
    for i in 0..3 {
        t.u[i] = s[i].u * pts[i].3;
        t.v[i] = s[i].v * pts[i].3;
        t.cr[i] = s[i].r;
        t.cg[i] = s[i].g;
        t.cb[i] = s[i].b;
        t.ca[i] = s[i].a;
    }
    t.pipe = cmd.pipe;
    t.tex = cmd.tex;
    t.tint = cmd.tint;
    t.fog = cmd.fog;
    // 屏幕外整体剔除
    if t.x[0].max(t.x[1]).max(t.x[2]) < 0.0
        || t.y[0].max(t.y[1]).max(t.y[2]) < 0.0
        || t.x[0].min(t.x[1]).min(t.x[2]) > w as f32
        || t.y[0].min(t.y[1]).min(t.y[2]) > h as f32
    {
        return;
    }
    tris.push(t);
}

/* ───────────────────────── 句柄与参数 ───────────────────────── */

fn num(v: &Value, what: &str) -> R<f64> {
    match v {
        Value::Int(i) => Ok(*i as f64),
        Value::Float(f) => Ok(*f),
        Value::Bool(b) => Ok(if *b { 1.0 } else { 0.0 }),
        o => Err(format!("{} 要数字，得到 {}", what, o.to_display())),
    }
}

fn text(v: &Value) -> String {
    match v {
        Value::Str(s) => s.to_string(),
        o => o.to_display(),
    }
}

/// 一块体素数据 → 一张网格。
/// 三条规则叠出立体感：只画露在外面的面、图集里按类型取格子、每个角落按邻接算一层 AO。
fn build_chunk_mesh(
    data: &[u8],
    sx: i32,
    sy: i32,
    sz: i32,
    cols: i32,
    rows: i32,
    tex_of: &std::collections::HashMap<u8, [u8; 6]>,
    pad: i32,
    reuse: u32,
) -> (u32, i32) {
    let at = |x: i32, y: i32, z: i32| -> u8 {
        if x < 0 || y < 0 || z < 0 || x >= sx || y >= sy || z >= sz {
            0
        } else {
            data[((y * sz + z) * sx + x) as usize]
        }
    };
    // 法线、四个角、两条切向轴、面朝向明暗。角按"从外面看逆时针"排。
    const F: [([i32; 3], [[i32; 3]; 4], [i32; 3], [i32; 3], f32); 6] = [
        ([0, 1, 0], [[0, 1, 0], [0, 1, 1], [1, 1, 1], [1, 1, 0]], [1, 0, 0], [0, 0, 1], 1.00),
        ([0, -1, 0], [[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]], [1, 0, 0], [0, 0, 1], 0.46),
        ([1, 0, 0], [[1, 0, 0], [1, 1, 0], [1, 1, 1], [1, 0, 1]], [0, 1, 0], [0, 0, 1], 0.79),
        ([-1, 0, 0], [[0, 0, 0], [0, 0, 1], [0, 1, 1], [0, 1, 0]], [0, 1, 0], [0, 0, 1], 0.79),
        ([0, 0, 1], [[0, 0, 1], [1, 0, 1], [1, 1, 1], [0, 1, 1]], [1, 0, 0], [0, 1, 0], 0.64),
        ([0, 0, -1], [[0, 0, 0], [0, 1, 0], [1, 1, 0], [1, 0, 0]], [1, 0, 0], [0, 1, 0], 0.64),
    ];
    let mut verts: Vec<Vert> = Vec::with_capacity(4096);
    let mut idx: Vec<u32> = Vec::with_capacity(6144);
    let mut faces = 0i32;
    for y in 0..sy {
        for z in pad..(sz - pad) {
            for x in pad..(sx - pad) {
                let t = at(x, y, z);
                if t == 0 {
                    continue;
                }
                let Some(guv) = tex_of.get(&t) else { continue };
                for f in 0..6 {
                    let (n, corners, t1, t2, shade) = F[f];
                    if at(x + n[0], y + n[1], z + n[2]) != 0 {
                        continue;
                    }
                    let base = verts.len() as u32;
                    let (gu, gv) = if f == 0 {
                        (guv[0], guv[1])
                    } else if f == 1 {
                        (guv[4], guv[5])
                    } else {
                        (guv[2], guv[3])
                    };
                    for i in 0..4 {
                        let cn = corners[i];
                        let s1 = (cn[0] * t1[0] + cn[1] * t1[1] + cn[2] * t1[2]) * 2 - 1;
                        let s2 = (cn[0] * t2[0] + cn[1] * t2[1] + cn[2] * t2[2]) * 2 - 1;
                        let ox = x + n[0];
                        let oy = y + n[1];
                        let oz = z + n[2];
                        let a1 = at(ox + t1[0] * s1, oy + t1[1] * s1, oz + t1[2] * s1) != 0;
                        let a2 = at(ox + t2[0] * s2, oy + t2[1] * s2, oz + t2[2] * s2) != 0;
                        let cc = at(
                            ox + t1[0] * s1 + t2[0] * s2,
                            oy + t1[1] * s1 + t2[1] * s2,
                            oz + t1[2] * s1 + t2[2] * s2,
                        ) != 0;
                        let occ = if a1 && a2 {
                            3
                        } else {
                            a1 as i32 + a2 as i32 + cc as i32
                        };
                        let ao = match occ {
                            0 => 1.0,
                            1 => 0.86,
                            2 => 0.70,
                            _ => 0.55,
                        };
                        let sh = shade * ao;
                        let uu = (gu as f32 + if i == 1 || i == 2 { 1.0 } else { 0.0 }) / cols as f32;
                        let vv = (gv as f32 + if i >= 2 { 1.0 } else { 0.0 }) / rows as f32;
                        verts.push(Vert {
                            x: (x - pad + cn[0]) as f32,
                            y: (y + cn[1]) as f32,
                            z: (z - pad + cn[2]) as f32,
                            u: uu,
                            v: vv,
                            r: sh,
                            g: sh,
                            b: sh,
                            a: 1.0,
                            nx: n[0] as f32,
                            ny: n[1] as f32,
                            nz: n[2] as f32,
                        });
                    }
                    idx.push(base);
                    idx.push(base + 1);
                    idx.push(base + 2);
                    idx.push(base);
                    idx.push(base + 2);
                    idx.push(base + 3);
                    faces += 1;
                }
            }
        }
    }
    let h = with_gpu(|g| {
        if reuse > 0 && (reuse as usize) <= g.meshes.len() {
            let m = &mut g.meshes[reuse as usize - 1];
            m.verts = verts;
            m.idx = idx;
            return reuse;
        }
        g.meshes.push(Mesh {
            verts,
            idx,
            cur: Vert { r: 1.0, g: 1.0, b: 1.0, a: 1.0, ..Default::default() },
        });
        g.meshes.len() as u32
    });
    (h, faces)
}

fn arg(args: &[Value], i: usize, what: &str) -> R<f64> {
    args.get(i).map(|v| num(v, what)).unwrap_or(Ok(0.0))
}

fn h_of(args: &[Value], i: usize) -> u32 {
    match args.get(i) {
        Some(Value::Int(n)) => (*n).max(0) as u32,
        _ => 0,
    }
}

/// 颜色参数：`color"1f6f8b"` 这种 6 位一律不透明；
/// 要半透明就写 8 位（`color"80ff0000"`）或直接给 0xAARRGGBB 整数。
pub fn color_arg(v: &Value) -> u32 {
    match v {
        Value::Int(n) => {
            let c = *n as u32;
            if c <= 0xFFFFFF {
                c | 0xFF00_0000
            } else {
                c
            }
        }
        Value::Str(s) => {
            let c = crate::gfx::parse_color(s);
            let digits = s.trim().trim_start_matches('#').len();
            if digits <= 6 {
                c | 0xFF00_0000
            } else {
                c
            }
        }
        _ => 0xFF000000,
    }
}

/// 从字典里取一个键（给 glTF 这类 JSON 结构用）
pub fn dict_get(v: &Value, k: &str) -> Option<Value> {
    match v {
        Value::Dict(d) => d.borrow().get(k),
        _ => None,
    }
}

pub fn dict_text(v: &Value, k: &str) -> Option<String> {
    match dict_get(v, k) {
        Some(Value::Str(s)) => Some(s.to_string()),
        Some(o) => Some(o.to_display()),
        None => None,
    }
}

pub fn dict_int(v: &Value, k: &str) -> Option<i64> {
    dict_get(v, k).and_then(|x| x.as_int())
}

fn dict_of(pairs: Vec<(&str, Value)>) -> Value {    let v = Value::dict();
    if let Value::Dict(d) = &v {
        let mut g = d.borrow_mut();
        for (k, x) in pairs {
            g.set_str(k, x);
        }
    }
    v
}

/* ───────────────────────── 对外 API ───────────────────────── */

pub fn call(f: &str, args: &[Value]) -> R<Value> {
    match f {
        "open" => {
            let w = arg(args, 0, "cogl.open 宽")? as i32;
            let h = arg(args, 1, "cogl.open 高")? as i32;
            let title = args.get(2).map(text).unwrap_or_else(|| "COGL".into());
            if w <= 0 || h <= 0 {
                return Err("窗口尺寸要是正数".into());
            }
            if !with_gpu(|g| g.opened) {
                crate::gfx::open_window(w, h, &title)?;
            }
            with_gpu(|g| {
                g.resize(w, h);
                g.opened = true;
                g.running = true;
                g.stats = Stats::default();
            });
            Ok(Value::Int(0))
        }
        "close" => {
            with_gpu(|g| {
                g.running = false;
                g.opened = false;
            });
            crate::gfx::close_window();
            Ok(Value::Null)
        }
        "offline" => {
            let w = arg(args, 0, "cogl.offline 宽")?.max(1.0) as i32;
            let h = arg(args, 1, "cogl.offline 高")?.max(1.0) as i32;
            with_gpu(|g| {
                g.resize(w, h);
                g.opened = true;
                g.running = true;
            });
            Ok(Value::Null)
        }
        "running" => Ok(Value::Bool(with_gpu(|g| g.running))),
        "pump" => {
            let alive = crate::gfx::pump();
            with_gpu(|g| g.running = alive);
            Ok(Value::Bool(alive))
        }
        "size" => with_gpu(|g| Ok(Value::list(vec![Value::Int(g.w as i64), Value::Int(g.h as i64)]))),
        "frames" => with_gpu(|g| Ok(Value::Int(g.frames as i64))),
        "threads" => {
            let n = arg(args, 0, "cogl.threads")?.max(1.0) as usize;
            with_gpu(|g| g.threads = n);
            Ok(Value::Null)
        }
        "caps" => {
            let n = with_gpu(|g| g.threads);
            Ok(dict_of(vec![
                ("backend", Value::str("soft-tile")),
                ("threads", Value::Int(n as i64)),
                ("max_texture", Value::Int(8192)),
                ("desc_set", Value::Bool(false)),
                ("timeline", Value::Bool(false)),
            ]))
        }
        /* ── 管道 ── */
        "pipe" => {
            let k = args.first().map(text).unwrap_or_else(|| "tex".into());
            let kind = match k.as_str() {
                "flat" | "color" => Kind::Flat,
                "tex" | "textured" => Kind::Textured,
                "lit" => Kind::Lit,
                "texlit" | "textured_lit" => Kind::TexturedLit,
                other => return Err(format!("没有这种管道「{}」（flat / tex / lit / texlit）", other)),
            };
            let h = with_gpu(|g| {
                g.pipes.push(Pipe {
                    kind,
                    cull: false,
                    depth_test: true,
                    depth_write: true,
                    blend: false,
                    blend_mode: 0,
                    bilinear: true,
                    tint: 0xFFFFFFFF,
                });
                g.pipes.len()
            });
            Ok(Value::Int(h as i64))
        }
        "pipe_set" => {
            let h = h_of(args, 0);
            let k = args.get(1).map(text).unwrap_or_default();
            let v = args.get(2).cloned().unwrap_or(Value::Null);
            with_gpu(|g| {
                let p = g.pipes.get_mut(h as usize - 1).ok_or("管道句柄不对")?;
                let on = v.truthy();
                match k.as_str() {
                    "cull" => p.cull = on,
                    "depth" | "depth_test" => p.depth_test = on,
                    "depth_write" => p.depth_write = on,
                    "blend" => {
                        /* "add" 发光 / "mul" 阴影 / "over" 普通透明 / false 关 */
                        match v {
                            Value::Str(s) => {
                                p.blend = true;
                                p.blend_mode = match s.as_str() {
                                    "add" | "glow" => 1,
                                    "mul" | "multiply" => 2,
                                    "over" | "alpha" => 0,
                                    "none" | "off" => { p.blend = false; 0 }
                                    other => {
                                        return Err(format!("混合模式只有 over / add / mul / none，没有「{}」", other))
                                    }
                                };
                            }
                            _ => {
                                p.blend = on;
                                p.blend_mode = 0;
                            }
                        }
                    }
                    "bilinear" => p.bilinear = on,
                    /* 像素风：nearest true = 关掉双线性 */
                    "nearest" => p.bilinear = !on,
                    "tint" => p.tint = color_arg(&v),
                    other => return Err(format!("管道没有参数「{}」", other)),
                }
                Ok::<(), String>(())
            })?;
            Ok(Value::Null)
        }
        /* ── 网格 ── */
        "mesh" => {
            let h = with_gpu(|g| {
                g.meshes.push(Mesh {
                    verts: Vec::new(),
                    idx: Vec::new(),
                    cur: Vert { r: 1.0, g: 1.0, b: 1.0, a: 1.0, ..Default::default() },
                });
                g.meshes.len()
            });
            Ok(Value::Int(h as i64))
        }
        "mesh_clear" => {
            let h = h_of(args, 0);
            with_gpu(|g| {
                if let Some(m) = g.meshes.get_mut(h as usize - 1) {
                    m.verts.clear();
                    m.idx.clear();
                }
            });
            Ok(Value::Null)
        }
        "pos" => {
            let (h, x, y, z) = (h_of(args, 0), arg(args, 1, "x")?, arg(args, 2, "y")?, arg(args, 3, "z")?);
            with_gpu(|g| {
                let m = g.meshes.get_mut(h as usize - 1).ok_or("网格句柄不对")?;
                m.cur.x = x as f32;
                m.cur.y = y as f32;
                m.cur.z = z as f32;
                Ok::<(), String>(())
            })?;
            Ok(Value::Null)
        }
        "uv" => {
            let (h, u, v) = (h_of(args, 0), arg(args, 1, "u")?, arg(args, 2, "v")?);
            with_gpu(|g| {
                let m = g.meshes.get_mut(h as usize - 1).ok_or("网格句柄不对")?;
                m.cur.u = u as f32;
                m.cur.v = v as f32;
                Ok::<(), String>(())
            })?;
            Ok(Value::Null)
        }
        "rgba" => {
            let h = h_of(args, 0);
            let r = arg(args, 1, "r")? as f32;
            let gg = arg(args, 2, "g")? as f32;
            let b = arg(args, 3, "b")? as f32;
            let a = if args.len() > 4 { arg(args, 4, "a")? as f32 } else { 1.0 };
            with_gpu(|g| {
                let m = g.meshes.get_mut(h as usize - 1).ok_or("网格句柄不对")?;
                m.cur.r = r;
                m.cur.g = gg;
                m.cur.b = b;
                m.cur.a = a;
                Ok::<(), String>(())
            })?;
            Ok(Value::Null)
        }
        "normal" => {
            let h = h_of(args, 0);
            let x = arg(args, 1, "nx")? as f32;
            let y = arg(args, 2, "ny")? as f32;
            let z = arg(args, 3, "nz")? as f32;
            with_gpu(|g| {
                let m = g.meshes.get_mut(h as usize - 1).ok_or("网格句柄不对")?;
                m.cur.nx = x;
                m.cur.ny = y;
                m.cur.nz = z;
                Ok::<(), String>(())
            })?;
            Ok(Value::Null)
        }
        "emit" => {
            let h = h_of(args, 0);
            let i = with_gpu(|g| -> R<i64> {
                let m = g.meshes.get_mut(h as usize - 1).ok_or("网格句柄不对")?;
                m.verts.push(m.cur);
                Ok(m.verts.len() as i64 - 1)
            })?;
            Ok(Value::Int(i))
        }
        "tri" => {
            let h = h_of(args, 0);
            let a = h_of(args, 1);
            let b = h_of(args, 2);
            let c = h_of(args, 3);
            with_gpu(|g| {
                let m = g.meshes.get_mut(h as usize - 1).ok_or("网格句柄不对")?;
                m.idx.push(a);
                m.idx.push(b);
                m.idx.push(c);
                Ok::<(), String>(())
            })?;
            Ok(Value::Null)
        }
        "quad" => {
            let h = h_of(args, 0);
            let x = arg(args, 1, "x")? as f32;
            let y = arg(args, 2, "y")? as f32;
            let w = arg(args, 3, "w")? as f32;
            let hh = arg(args, 4, "h")? as f32;
            let u0 = if args.len() > 5 { arg(args, 5, "u0")? as f32 } else { 0.0 };
            let v0 = if args.len() > 6 { arg(args, 6, "v0")? as f32 } else { 0.0 };
            let u1 = if args.len() > 7 { arg(args, 7, "u1")? as f32 } else { 1.0 };
            let v1 = if args.len() > 8 { arg(args, 8, "v1")? as f32 } else { 1.0 };
            with_gpu(|g| {
                let m = g.meshes.get_mut(h as usize - 1).ok_or("网格句柄不对")?;
                let base = m.verts.len() as u32;
                let cur = m.cur;
                for (dx, dy, u, v) in [
                    (0.0, 0.0, u0, v0),
                    (w, 0.0, u1, v0),
                    (w, hh, u1, v1),
                    (0.0, hh, u0, v1),
                ] {
                    let mut n = cur;
                    n.x = x + dx;
                    n.y = y + dy;
                    n.u = u;
                    n.v = v;
                    m.verts.push(n);
                }
                m.idx.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
                Ok::<(), String>(())
            })?;
            Ok(Value::Null)
        }
        "cube" => {
            let h = h_of(args, 0);
            let s = arg(args, 1, "half")? as f32;
            with_gpu(|g| {
                let m = g.meshes.get_mut(h as usize - 1).ok_or("网格句柄不对")?;
                let cur = m.cur;
                let base = m.verts.len() as u32;
                let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
                    ([0.0, 0.0, 1.0], [[-1.0, -1.0, 1.0], [1.0, -1.0, 1.0], [1.0, 1.0, 1.0], [-1.0, 1.0, 1.0]]),
                    ([0.0, 0.0, -1.0], [[1.0, -1.0, -1.0], [-1.0, -1.0, -1.0], [-1.0, 1.0, -1.0], [1.0, 1.0, -1.0]]),
                    ([1.0, 0.0, 0.0], [[1.0, -1.0, 1.0], [1.0, -1.0, -1.0], [1.0, 1.0, -1.0], [1.0, 1.0, 1.0]]),
                    ([-1.0, 0.0, 0.0], [[-1.0, -1.0, -1.0], [-1.0, -1.0, 1.0], [-1.0, 1.0, 1.0], [-1.0, 1.0, -1.0]]),
                    ([0.0, 1.0, 0.0], [[-1.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, -1.0], [-1.0, 1.0, -1.0]]),
                    ([0.0, -1.0, 0.0], [[-1.0, -1.0, -1.0], [1.0, -1.0, -1.0], [1.0, -1.0, 1.0], [-1.0, -1.0, 1.0]]),
                ];
                let uvs = [[0.0f32, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
                let mut b = base;
                for (n, quad) in faces.iter() {
                    for (i, p) in quad.iter().enumerate() {
                        let mut v = cur;
                        v.x = p[0] * s;
                        v.y = p[1] * s;
                        v.z = p[2] * s;
                        v.nx = n[0];
                        v.ny = n[1];
                        v.nz = n[2];
                        v.u = uvs[i][0];
                        v.v = uvs[i][1];
                        m.verts.push(v);
                    }
                    m.idx.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
                    b += 4;
                }
                Ok::<(), String>(())
            })?;
            Ok(Value::Null)
        }
        "mesh_data" => {
            let h = h_of(args, 0);
            let list = match args.get(1) {
                Some(Value::List(l)) => l.borrow().clone(),
                _ => return Err("mesh_data 第二个参数要一个扁平列表".into()),
            };
            if list.len() % 12 != 0 {
                return Err(format!("mesh_data 每 12 个数是一个顶点（x y z u v r g b a nx ny nz），你给了 {}", list.len()));
            }
            with_gpu(|g| {
                let m = g.meshes.get_mut(h as usize - 1).ok_or("网格句柄不对")?;
                for chunk in list.chunks(12) {
                    let mut f = [0.0f32; 12];
                    for (i, v) in chunk.iter().enumerate() {
                        f[i] = num(v, "mesh_data").unwrap_or(0.0) as f32;
                    }
                    m.verts.push(Vert {
                        x: f[0], y: f[1], z: f[2], u: f[3], v: f[4],
                        r: f[5], g: f[6], b: f[7], a: f[8],
                        nx: f[9], ny: f[10], nz: f[11],
                    });
                }
                Ok::<(), String>(())
            })?;
            Ok(Value::Null)
        }
        /* 一块体素数据 → 一张网格：邻接剔面 + 图集 UV + 面朝向明暗 + 角落 AO。
           参数：数据(bx) 宽 高 深 图集列 图集行 类型表[type,uTop,vTop,uSide,vSide,uBot,vBot]...
           返回 [网格句柄, 面数]。每次挖放只重建受影响的那块，不碰整个世界。 */
        "chunk_mesh" => {
            let data: Vec<u8> = match args.first() {
                Some(Value::Bytes(b)) => b.borrow().clone(),
                Some(Value::List(l)) => l
                    .borrow()
                    .iter()
                    .map(|v| num(v, "chunk_mesh").unwrap_or(0.0).clamp(0.0, 255.0) as u8)
                    .collect(),
                _ => return Err("chunk_mesh 第一个参数要一块字节缓冲".into()),
            };
            let sx = arg(args, 1, "chunk_mesh 宽")? as i32;
            let sy = arg(args, 2, "chunk_mesh 高")? as i32;
            let sz = arg(args, 3, "chunk_mesh 深")? as i32;
            let cols = arg(args, 4, "chunk_mesh 图集列")?.max(1.0) as i32;
            let rows = arg(args, 5, "chunk_mesh 图集行")?.max(1.0) as i32;
            if sx <= 0 || sy <= 0 || sz <= 0 {
                return Err("chunk_mesh 尺寸要是正数".into());
            }
            if data.len() < (sx * sy * sz) as usize {
                return Err(format!(
                    "chunk_mesh 数据不够：要 {} 字节，给了 {}",
                    sx * sy * sz,
                    data.len()
                ));
            }
            let mut tex_of: std::collections::HashMap<u8, [u8; 6]> = std::collections::HashMap::new();
            if let Some(Value::List(l)) = args.get(6) {
                let l = l.borrow();
                for c in l.chunks(7) {
                    if c.len() == 7 {
                        let t = num(&c[0], "chunk_mesh").unwrap_or(0.0).clamp(0.0, 255.0) as u8;
                        let mut uv = [0u8; 6];
                        for k in 0..6 {
                            uv[k] = num(&c[k + 1], "chunk_mesh").unwrap_or(0.0).clamp(0.0, 63.0) as u8;
                        }
                        tex_of.insert(t, uv);
                    }
                }
            }
            let pad = args.get(7).map(|v| num(v, "chunk_mesh").unwrap_or(0.0) as i32).unwrap_or(0);
            let reuse = args.get(8).and_then(|v| match v {
                Value::Int(n) => Some(*n as u32),
                _ => None,
            }).unwrap_or(0);
            let (h, faces) = build_chunk_mesh(&data, sx, sy, sz, cols, rows, &tex_of, pad, reuse);
            Ok(Value::list(vec![Value::Int(h as i64), Value::Int(faces as i64)]))
        }
        /* ── 纹理 ── */
        "texture" => {
            let p = args.first().map(text).unwrap_or_default();
            let im = crate::img::load(&p)?;
            let mut px = Vec::with_capacity((im.w * im.h) as usize);
            for i in 0..(im.w * im.h) as usize {
                let r = im.px[i * 4] as u32;
                let g = im.px[i * 4 + 1] as u32;
                let b = im.px[i * 4 + 2] as u32;
                let a = im.px[i * 4 + 3] as u32;
                px.push((a << 24) | (r << 16) | (g << 8) | b);
            }
            let h = with_gpu(|g| {
                g.texs.push(Tex { w: im.w as u32, h: im.h as u32, px });
                g.texs.len()
            });
            Ok(Value::Int(h as i64))
        }
        /* 程序生成的像素直接当纹理：每像素 4 字节 R G B A。
           没有素材文件也能有材质，图集、皮肤、云图都从这儿来。 */
        "texture_bytes" => {
            let w = arg(args, 0, "texture_bytes 宽")? as i32;
            let h = arg(args, 1, "texture_bytes 高")? as i32;
            if w <= 0 || h <= 0 {
                return Err("texture_bytes 尺寸要是正数".into());
            }
            let data: Vec<u8> = match args.get(2) {
                Some(Value::Bytes(b)) => b.borrow().clone(),
                Some(Value::List(l)) => l
                    .borrow()
                    .iter()
                    .map(|v| num(v, "texture_bytes").unwrap_or(0.0).clamp(0.0, 255.0) as u8)
                    .collect(),
                _ => return Err("texture_bytes 第三个参数要像素字节".into()),
            };
            if data.len() < (w * h * 4) as usize {
                return Err(format!(
                    "texture_bytes 像素不够：要 {} 字节，给了 {}",
                    w * h * 4,
                    data.len()
                ));
            }
            let mut px = Vec::with_capacity((w * h) as usize);
            for i in 0..(w * h) as usize {
                let r = data[i * 4] as u32;
                let gg = data[i * 4 + 1] as u32;
                let b = data[i * 4 + 2] as u32;
                let a = data[i * 4 + 3] as u32;
                px.push((a << 24) | (r << 16) | (gg << 8) | b);
            }
            let hh = with_gpu(|g| {
                g.texs.push(Tex { w: w as u32, h: h as u32, px });
                g.texs.len()
            });
            Ok(Value::Int(hh as i64))
        }
        "texture_solid" => {
            let c = args.first().map(color_arg).unwrap_or(0xFFFFFFFF);
            let h = with_gpu(|g| {
                g.texs.push(Tex { w: 1, h: 1, px: vec![c] });
                g.texs.len()
            });
            Ok(Value::Int(h as i64))
        }
        "texture_size" => {
            let h = h_of(args, 0);
            with_gpu(|g| {
                let t = g.texs.get(h as usize - 1).ok_or("纹理句柄不对")?;
                Ok(Value::list(vec![Value::Int(t.w as i64), Value::Int(t.h as i64)]))
            })
        }
        "texture_free" => {
            let h = h_of(args, 0);
            with_gpu(|g| {
                if h > 0 && (h as usize) <= g.texs.len() {
                    g.texs[h as usize - 1] = Tex { w: 1, h: 1, px: vec![0] };
                }
            });
            Ok(Value::Null)
        }
        /* ── 矩阵 ── */
        "ident" => Ok(Value::Int(mat_push(ident()))),
        "mat" => {
            let list = match args.first() {
                Some(Value::List(l)) => l.borrow().clone(),
                _ => return Err("g.mat 要 16 个数的列表".into()),
            };
            if list.len() != 16 {
                return Err("矩阵要 16 个数（列主序）".into());
            }
            let mut m = [0.0f32; 16];
            for (i, v) in list.iter().enumerate() {
                m[i] = num(v, "mat")? as f32;
            }
            Ok(Value::Int(mat_push(m)))
        }
        "persp" => {
            let fovy = arg(args, 0, "fovy")? as f32;
            let aspect = arg(args, 1, "aspect")? as f32;
            let near = arg(args, 2, "near")? as f32;
            let far = arg(args, 3, "far")? as f32;
            Ok(Value::Int(mat_push(persp(fovy, aspect, near, far))))
        }
        "ortho" => Ok(Value::Int(mat_push(ortho(
            arg(args, 0, "l")? as f32,
            arg(args, 1, "r")? as f32,
            arg(args, 2, "b")? as f32,
            arg(args, 3, "t")? as f32,
            arg(args, 4, "n")? as f32,
            arg(args, 5, "f")? as f32,
        )))),
        "look" => Ok(Value::Int(mat_push(look(
            [arg(args, 0, "ex")? as f32, arg(args, 1, "ey")? as f32, arg(args, 2, "ez")? as f32],
            [arg(args, 3, "ax")? as f32, arg(args, 4, "ay")? as f32, arg(args, 5, "az")? as f32],
            [
                args.get(6).map(|v| num(v, "ux")).transpose()?.unwrap_or(0.0) as f32,
                args.get(7).map(|v| num(v, "uy")).transpose()?.unwrap_or(1.0) as f32,
                args.get(8).map(|v| num(v, "uz")).transpose()?.unwrap_or(0.0) as f32,
            ],
        )))),
        "trans" => Ok(Value::Int(mat_push(trans(
            arg(args, 0, "x")? as f32,
            arg(args, 1, "y")? as f32,
            arg(args, 2, "z")? as f32,
        )))),
        "scale" => Ok(Value::Int(mat_push(scale(
            arg(args, 0, "x")? as f32,
            arg(args, 1, "y")? as f32,
            arg(args, 2, "z")? as f32,
        )))),
        "rot" => Ok(Value::Int(mat_push(rot(
            [arg(args, 0, "x")? as f32, arg(args, 1, "y")? as f32, arg(args, 2, "z")? as f32],
            arg(args, 3, "deg")? as f32,
        )))),
        "mul" => {
            let a = mat_of(h_of(args, 0))?;
            let b = mat_of(h_of(args, 1))?;
            Ok(Value::Int(mat_push(mul(&a, &b))))
        }
        "mat_get" => {
            let m = mat_of(h_of(args, 0))?;
            Ok(Value::list(m.iter().map(|f| Value::Float(*f as f64)).collect()))
        }
        /* ── 绘制 ── */
        "begin" => {
            with_gpu(|g| {
                g.bufs[g.cur].ops.clear();
                // 矩阵 arena：记下本帧的起点，submit 后再收回本帧新建的部分。
                // 帧外建的（相机常量）一直有效，帧内建的不会越攒越多。
                g.mats_frame = g.mats.len();
                Ok::<(), String>(())
            })?;
            Ok(Value::Null)
        }
        "clear" => {
            let c = args.first().map(color_arg).unwrap_or(0xFF000000);
            with_gpu(|g| {
                let cur = g.cur;
                // 雾默认跟着天空色走：清屏色就是远处的颜色
                g.fog_rgb = [
                    ((c >> 16) & 0xff) as f32 / 255.0,
                    ((c >> 8) & 0xff) as f32 / 255.0,
                    (c & 0xff) as f32 / 255.0,
                ];
                g.bufs[cur].ops.push(Op::Clear(c));
            });
            Ok(Value::Null)
        }
        "draw" => {
            let pipe = h_of(args, 0);
            let mesh = h_of(args, 1);
            let mvp = mat_of(h_of(args, 2))?;
            let tex = h_of(args, 3);
            with_gpu(|g| {
                let tint = g.pipes.get(pipe as usize - 1).map(|p| p.tint).unwrap_or(0xFFFFFFFF);
                let light = g.light;
                let ambient = g.ambient;
                let fog = [g.fog[0], g.fog[1], if g.fog_on { 1.0 } else { 0.0 }];
                let cur = g.cur;
                g.bufs[cur].ops.push(Op::Draw(Cmd { pipe, mesh, tex, mvp, tint, light, ambient, fog }));
                Ok::<(), String>(())
            })?;
            Ok(Value::Null)
        }
        "clear_depth" => {
            // 颜色不动，只把深度抹平，后面画的东西永远盖在上面
            with_gpu(|g| {
                let cur = g.cur;
                g.bufs[cur].ops.push(Op::ClearDepth);
            });
            Ok(Value::Null)
        }
        "argv" => Ok(Value::list(
            std::env::args().map(|a| Value::str(&a)).collect(),
        )),
        "pace" => {
            // 锁帧：自己空转会把一个核吃满，PC 上风扇直接起飞
            let fps = arg(args, 0, "cogl.pace")?.clamp(1.0, 1000.0);
            let target = std::time::Duration::from_secs_f64(1.0 / fps);
            PACE.with(|p| {
                if let Some(t) = p.get() {
                    let e = t.elapsed();
                    if e < target {
                        std::thread::sleep(target - e);
                    }
                }
                p.set(Some(std::time::Instant::now()));
            });
            Ok(Value::Null)
        }
        "fog" => {
            let near = arg(args, 0, "near")? as f32;
            let far = if args.len() > 1 { arg(args, 1, "far")? as f32 } else { near * 4.0 };
            with_gpu(|g| {
                g.fog = [near.max(0.0), far.max(near + 0.001)];
                g.fog_on = true;
            });
            Ok(Value::Null)
        }
        "fog_off" => {
            with_gpu(|g| g.fog_on = false);
            Ok(Value::Null)
        }
        "light" => {
            let d = [
                arg(args, 0, "x")? as f32,
                arg(args, 1, "y")? as f32,
                arg(args, 2, "z")? as f32,
            ];
            let amb = if args.len() > 3 { arg(args, 3, "ambient")? as f32 } else { 0.35 };
            with_gpu(|g| {
                g.light = norm3(d);
                g.ambient = amb.clamp(0.0, 1.0);
            });
            Ok(Value::Null)
        }
        "end" => {
            with_gpu(|g| {
                g.submit();
                g.present();
                g.frames += 1;
            });
            let alive = crate::gfx::pump();
            with_gpu(|g| g.running = alive);
            Ok(Value::Bool(alive))
        }
        "stats" => with_gpu(|g| {
            let s = g.stats;
            Ok(dict_of(vec![
                ("draws", Value::Int(s.draws as i64)),
                ("tris", Value::Int(s.tris as i64)),
                ("verts", Value::Int(s.verts as i64)),
                ("clipped", Value::Int(s.clipped as i64)),
                ("ms", Value::Float(s.ms as f64)),
                ("fps", Value::Float(if s.ms > 0.0 { 1000.0 / s.ms as f64 } else { 0.0 })),
            ]))
        }),
        "snapshot" => {
            let p = args.first().map(text).unwrap_or_else(|| "shot.bmp".into());
            with_gpu(|g| save_bmp(&p, g.w, g.h, &g.color))?;
            Ok(Value::Null)
        }
        "save" => {
            let p = args.first().map(text).unwrap_or_else(|| "shot.bmp".into());
            with_gpu(|g| save_bmp(&p, g.w, g.h, &g.color))?;
            Ok(Value::Null)
        }
        other => Err(format!("cogl 没有「{}」", other)),
    }
}

fn mat_push(m: Mat) -> i64 {
    with_gpu(|g| {
        g.mats.push(m);
        g.mats.len() as i64
    })
}

/// 32 位 BMP（top-down，BGRA）。离屏出图靠它，不依赖窗口。
pub fn save_bmp(path: &str, w: i32, h: i32, px: &[u32]) -> R<()> {
    if w <= 0 || h <= 0 {
        return Err("没有可存的画面".into());
    }
    let row = (w * 4) as usize;
    let size = row * h as usize;
    let mut out = Vec::with_capacity(54 + size);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&((54 + size) as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&w.to_le_bytes());
    out.extend_from_slice(&(-h).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(size as u32).to_le_bytes());
    out.extend_from_slice(&[0u8; 16]);
    for p in px.iter().take((w * h) as usize) {
        out.push((*p & 0xff) as u8);
        out.push(((*p >> 8) & 0xff) as u8);
        out.push(((*p >> 16) & 0xff) as u8);
        out.push(((*p >> 24) & 0xff) as u8);
    }
    std::fs::write(path, &out).map_err(|e| format!("写不了「{}」：{}", path, e))
}

fn mat_of(h: u32) -> R<Mat> {
    with_gpu(|g| {
        g.mats.get(h as usize - 1).copied().ok_or_else(|| "矩阵句柄不对".to_string())
    })
}
