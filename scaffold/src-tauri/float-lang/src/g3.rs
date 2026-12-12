//! g3 · Copper 的软件 3D 渲染层（Windows）
//!
//! 只依赖 gfx 的那块 32 位 DIB：矩阵变换 + 近平面判定 + 三角形光栅 + z-buffer，
//! 全部在 CPU 上算，画到的像素和导出视频/截图是同一块内存 —— 所以 3D 场景
//! 既能实时开窗跑游戏，也能一帧不差地导成 MP4。
//!
//! 约定：
//! * 右手坐标系，+x 向右、+y 向上、+z 朝屏幕外；相机默认看向 -z。
//! * 三角形按逆时针为正面（可关掉背面剔除，画地面/双面片时用）。
//! * 颜色照旧写 `#rrggbb`；光照是「方向光 + 环境光」的兰伯特，够做低多边形。

#![cfg(windows)]

use std::cell::RefCell;

use crate::gfx::{mix, parse_color, Canvas};

pub type V3 = [f64; 3];
/// 行主序 4×4，右乘列向量
pub type M4 = [[f64; 4]; 4];

pub fn ident() -> M4 {
    let mut m = [[0.0; 4]; 4];
    for i in 0..4 {
        m[i][i] = 1.0;
    }
    m
}

pub fn mul(a: &M4, b: &M4) -> M4 {
    let mut r = [[0.0; 4]; 4];
    for i in 0..4 {
        for j in 0..4 {
            let mut s = 0.0;
            for k in 0..4 {
                s += a[i][k] * b[k][j];
            }
            r[i][j] = s;
        }
    }
    r
}

fn apply(m: &M4, v: V3) -> [f64; 4] {
    let mut o = [0.0; 4];
    for i in 0..4 {
        o[i] = m[i][0] * v[0] + m[i][1] * v[1] + m[i][2] * v[2] + m[i][3];
    }
    o
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn norm(a: V3) -> V3 {
    let l = dot(a, a).sqrt();
    if l < 1e-9 {
        [0.0, 0.0, 0.0]
    } else {
        [a[0] / l, a[1] / l, a[2] / l]
    }
}

pub fn perspective(fov_deg: f64, aspect: f64, near: f64, far: f64) -> M4 {
    let f = 1.0 / (fov_deg.clamp(1.0, 179.0).to_radians() / 2.0).tan();
    let mut m = [[0.0; 4]; 4];
    m[0][0] = f / aspect.max(0.0001);
    m[1][1] = f;
    m[2][2] = (far + near) / (near - far);
    m[2][3] = 2.0 * far * near / (near - far);
    m[3][2] = -1.0;
    m
}

pub fn look_at(eye: V3, target: V3, up: V3) -> M4 {
    let f = norm(sub(target, eye));
    let s = norm(cross(f, up));
    let u = cross(s, f);
    let mut m = ident();
    m[0] = [s[0], s[1], s[2], -dot(s, eye)];
    m[1] = [u[0], u[1], u[2], -dot(u, eye)];
    m[2] = [-f[0], -f[1], -f[2], dot(f, eye)];
    m[3] = [0.0, 0.0, 0.0, 1.0];
    m
}

pub fn translate(x: f64, y: f64, z: f64) -> M4 {
    let mut m = ident();
    m[0][3] = x;
    m[1][3] = y;
    m[2][3] = z;
    m
}

pub fn scale3(x: f64, y: f64, z: f64) -> M4 {
    let mut m = ident();
    m[0][0] = x;
    m[1][1] = y;
    m[2][2] = z;
    m
}

pub fn rot_x(deg: f64) -> M4 {
    let (s, c) = deg.to_radians().sin_cos();
    let mut m = ident();
    m[1][1] = c;
    m[1][2] = -s;
    m[2][1] = s;
    m[2][2] = c;
    m
}

pub fn rot_y(deg: f64) -> M4 {
    let (s, c) = deg.to_radians().sin_cos();
    let mut m = ident();
    m[0][0] = c;
    m[0][2] = s;
    m[2][0] = -s;
    m[2][2] = c;
    m
}

pub fn rot_z(deg: f64) -> M4 {
    let (s, c) = deg.to_radians().sin_cos();
    let mut m = ident();
    m[0][0] = c;
    m[0][1] = -s;
    m[1][0] = s;
    m[1][1] = c;
    m
}

/* ═════════════════════════ 相机与状态 ═════════════════════════ */

struct Cam {
    fov: f64,
    near: f64,
    far: f64,
    eye: V3,
    target: V3,
    up: V3,
}

struct State {
    cam: Cam,
    model: M4,
    stack: Vec<M4>,
    light: V3,
    ambient: f64,
    cull: bool,
    pixel: bool,
    /// 深度缓冲（存 1/w，越大越近）
    z: Vec<f64>,
    zw: i32,
    zh: i32,
    /// 当前是否在 3D 模式（没设相机的程序不受影响）
    on: bool,
    /// 距离雾：(雾色, 起始距离, 全雾距离)；None = 不开
    fog: Option<(u32, f64, f64)>,
}

impl Default for State {
    fn default() -> State {
        State {
            cam: Cam {
                fov: 60.0,
                near: 0.1,
                far: 4000.0,
                eye: [0.0, 2.0, 8.0],
                target: [0.0, 0.0, 0.0],
                up: [0.0, 1.0, 0.0],
            },
            model: ident(),
            stack: Vec::new(),
            light: norm([-0.4, -1.0, -0.6]),
            ambient: 0.32,
            cull: true,
            pixel: true,
            z: Vec::new(),
            zw: 0,
            zh: 0,
            on: false,
            fog: None,
        }
    }
}

thread_local! {
    static S: RefCell<State> = RefCell::new(State::default());
}

fn with<T>(f: impl FnOnce(&mut State) -> T) -> T {
    S.with(|s| f(&mut s.borrow_mut()))
}

pub fn begin(fov: f64, near: f64, far: f64) {
    with(|s| {
        s.cam.fov = fov.clamp(5.0, 170.0);
        s.cam.near = near.max(0.001);
        s.cam.far = far.max(near + 0.1);
        s.on = true;
    });
}

pub fn on() -> bool {
    with(|s| s.on)
}

/// 距离雾：远处物体淡入雾色（大场景必备，也顺手把远处的深度抖动藏掉）
pub fn fog(color: u32, near: f64, far: f64) {
    with(|s| {
        if far <= near {
            s.fog = None;
        } else {
            s.fog = Some((color, near.max(0.0), far));
        }
    });
}

pub fn fog_off() {
    with(|s| s.fog = None);
}

pub fn look(ex: f64, ey: f64, ez: f64, tx: f64, ty: f64, tz: f64) {
    with(|s| {
        s.cam.eye = [ex, ey, ez];
        s.cam.target = [tx, ty, tz];
        s.on = true;
    });
}

pub fn up(x: f64, y: f64, z: f64) {
    with(|s| s.cam.up = norm([x, y, z]));
}

pub fn light(x: f64, y: f64, z: f64) {
    with(|s| s.light = norm([x, y, z]));
}

pub fn ambient(a: f64) {
    with(|s| s.ambient = a.clamp(0.0, 1.0));
}

pub fn cull(b: bool) {
    with(|s| s.cull = b);
}

pub fn pixel_mode(b: bool) {
    with(|s| s.pixel = b);
}

pub fn push() {
    with(|s| s.stack.push(s.model));
}

pub fn pop() {
    with(|s| {
        if let Some(m) = s.stack.pop() {
            s.model = m;
        }
    });
}

pub fn reset() {
    with(|s| {
        s.model = ident();
        s.stack.clear();
    });
}

pub fn translate_by(x: f64, y: f64, z: f64) {
    with(|s| s.model = mul(&s.model, &translate(x, y, z)));
}

pub fn rotate_by(axis: &str, deg: f64) {
    let r = match axis {
        "x" | "X" | "俯仰" | "pitch" => rot_x(deg),
        "z" | "Z" | "滚转" | "roll" => rot_z(deg),
        _ => rot_y(deg),
    };
    with(|s| s.model = mul(&s.model, &r));
}

pub fn scale_by(x: f64, y: f64, z: f64) {
    with(|s| s.model = mul(&s.model, &scale3(x, y, z)));
}

/// 新的一帧：清深度（颜色由 cogame.clear 负责）
pub fn clear_depth(w: i32, h: i32) {
    with(|s| {
        if s.zw != w || s.zh != h || s.z.len() != (w * h) as usize {
            s.zw = w;
            s.zh = h;
            s.z = vec![0.0; (w * h).max(1) as usize];
        } else {
            for v in s.z.iter_mut() {
                *v = 0.0;
            }
        }
    });
}

/* ═════════════════════════ 投影与光栅 ═════════════════════════ */

/// 世界坐标 → 屏幕坐标 + 深度（1/w，越大越近）
pub fn project(x: f64, y: f64, z: f64) -> Option<(f64, f64, f64)> {
    with(|s| {
        let (w, h) = (s.zw.max(1) as f64, s.zh.max(1) as f64);
        let view = look_at(s.cam.eye, s.cam.target, s.cam.up);
        let proj = perspective(s.cam.fov, w / h, s.cam.near, s.cam.far);
        let world = apply(&s.model, [x, y, z]);
        let v = apply(&view, [world[0], world[1], world[2]]);
        let c = apply(&proj, [v[0], v[1], v[2]]);
        if c[3] <= s.cam.near * 0.5 {
            return None;
        }
        let sx = (c[0] / c[3] * 0.5 + 0.5) * w;
        let sy = (1.0 - (c[1] / c[3] * 0.5 + 0.5)) * h;
        Some((sx, sy, 1.0 / c[3]))
    })
}

fn shade(color: u32, k: f64) -> u32 {
    let k = k.clamp(0.0, 1.6);
    let ch = |shift: u32| -> u32 {
        ((((color >> shift) & 0xFF) as f64) * k).round().clamp(0.0, 255.0) as u32
    };
    (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

/// 画一个世界空间三角形（带 z-buffer 与兰伯特光照）
pub fn tri(c: &mut Canvas, p: [V3; 3], color: u32) {
    tri_n(c, p, None, color);
}

/// 平滑着色的三角形：`norms` 给三个顶点的世界法线，逐像素插值（球、曲面用）。
/// `norms = None` 时用面法线，跟原来一样是硬边。
pub fn tri_n(c: &mut Canvas, p: [V3; 3], norms: Option<[V3; 3]>, color: u32) {
    let (w, h) = (c.w, c.h);
    with(|s| {
        if s.zw != w || s.zh != h || s.z.len() != (w * h) as usize {
            s.zw = w;
            s.zh = h;
            s.z = vec![0.0; (w * h).max(1) as usize];
        }
        let view = look_at(s.cam.eye, s.cam.target, s.cam.up);
        let proj = perspective(s.cam.fov, w as f64 / h as f64, s.cam.near, s.cam.far);
        let mut sp = [(0.0f64, 0.0f64, 0.0f64); 3];
        let mut world = [[0.0f64; 3]; 3];
        for i in 0..3 {
            let wv = apply(&s.model, p[i]);
            world[i] = [wv[0], wv[1], wv[2]];
            let v = apply(&view, world[i]);
            let cp = apply(&proj, [v[0], v[1], v[2]]);
            if cp[3] <= s.cam.near * 0.5 {
                return; // 有一个点在相机后面：整片丢掉（不做近平面裁剪，低多边形够用）
            }
            let sx = (cp[0] / cp[3] * 0.5 + 0.5) * w as f64;
            let sy = (1.0 - (cp[1] / cp[3] * 0.5 + 0.5)) * h as f64;
            sp[i] = (sx, sy, 1.0 / cp[3]);
        }
        // 面向判断（法线用世界坐标算，缩放不均匀时也稳）
        let n = norm(cross(sub(world[1], world[0]), sub(world[2], world[0])));
        let to_eye = norm(sub(s.cam.eye, world[0]));
        let facing = dot(n, to_eye);
        if s.cull && facing <= 0.0 {
            return;
        }
        let flip = facing < 0.0;
        let nf = if flip { [-n[0], -n[1], -n[2]] } else { n };
        // 顶点的平滑法线；背面朝向时同样翻一下
        let vn = norms.map(|ns| {
            ns.map(|v| {
                let v = norm(v);
                if flip {
                    [-v[0], -v[1], -v[2]]
                } else {
                    v
                }
            })
        });
        let l = norm([-s.light[0], -s.light[1], -s.light[2]]);
        let base = |nv: V3| -> f64 {
            let lam = dot(nv, l).max(0.0);
            s.ambient + (1.0 - s.ambient) * lam
        };

        // 屏幕包围盒
        let minx = sp[0].0.min(sp[1].0).min(sp[2].0).floor().max(0.0) as i32;
        let maxx = sp[0].0.max(sp[1].0).max(sp[2].0).ceil().min(w as f64 - 1.0) as i32;
        let miny = sp[0].1.min(sp[1].1).min(sp[2].1).floor().max(0.0) as i32;
        let maxy = sp[0].1.max(sp[1].1).max(sp[2].1).ceil().min(h as f64 - 1.0) as i32;
        if minx > maxx || miny > maxy {
            return;
        }
        let (x0, y0) = (sp[0].0, sp[0].1);
        let (x1, y1) = (sp[1].0, sp[1].1);
        let (x2, y2) = (sp[2].0, sp[2].1);
        let area = (x1 - x0) * (y2 - y0) - (x2 - x0) * (y1 - y0);
        if area.abs() < 1e-9 {
            return;
        }
        let inv = 1.0 / area;
        // 没有平滑法线就整片算一次，省掉每像素的点乘
        let flat = if vn.is_none() { Some(shade(color, base(nf))) } else { None };
        let eye = s.cam.eye;
        for py in miny..=maxy {
            let fy = py as f64 + 0.5;
            for px in minx..=maxx {
                let fx = px as f64 + 0.5;
                let w0 = ((x1 - fx) * (y2 - fy) - (x2 - fx) * (y1 - fy)) * inv;
                let w1 = ((x2 - fx) * (y0 - fy) - (x0 - fx) * (y2 - fy)) * inv;
                let w2 = 1.0 - w0 - w1;
                if w0 < -1e-6 || w1 < -1e-6 || w2 < -1e-6 {
                    continue;
                }
                let iw = w0 * sp[0].2 + w1 * sp[1].2 + w2 * sp[2].2;
                let zi = (py * w + px) as usize;
                if iw <= s.z[zi] {
                    continue;
                }
                s.z[zi] = iw;
                let mut col = match (flat, vn) {
                    (Some(c0), _) => c0,
                    (None, Some(ns)) => {
                        let nn = norm([
                            ns[0][0] * w0 + ns[1][0] * w1 + ns[2][0] * w2,
                            ns[0][1] * w0 + ns[1][1] * w1 + ns[2][1] * w2,
                            ns[0][2] * w0 + ns[1][2] * w1 + ns[2][2] * w2,
                        ]);
                        // 一点高光，圆的东西才像圆的
                        let vd = norm(sub(eye, [
                            world[0][0] * w0 + world[1][0] * w1 + world[2][0] * w2,
                            world[0][1] * w0 + world[1][1] * w1 + world[2][1] * w2,
                            world[0][2] * w0 + world[1][2] * w1 + world[2][2] * w2,
                        ]));
                        let hv = norm([l[0] + vd[0], l[1] + vd[1], l[2] + vd[2]]);
                        let spec = dot(nn, hv).max(0.0).powf(24.0) * 0.55;
                        shade(color, base(nn) + spec)
                    }
                    _ => shade(color, base(nf)),
                };
                if let Some((fc, near, far)) = s.fog {
                    let dist = 1.0 / iw.max(1e-6);
                    let f = ((dist - near) / (far - near)).clamp(0.0, 1.0);
                    if f > 0.0 {
                        col = lerp_col(col, fc, f);
                    }
                }
                c.put(px, py, col);
            }
        }
    });
}

/// 线性混色（a*(1-t) + b*t）
fn lerp_col(a: u32, b: u32, t: f64) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |shift: u32| -> u32 {
        let x = ((a >> shift) & 0xFF) as f64;
        let y = ((b >> shift) & 0xFF) as f64;
        ((x * (1.0 - t) + y * t).round()).clamp(0.0, 255.0) as u32
    };
    (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

/* ═════════════════════════ 图元 ═════════════════════════ */

/// 长方体（以 (x,y,z) 为中心）
pub fn cuboid(c: &mut Canvas, x: f64, y: f64, z: f64, w: f64, h: f64, d: f64, color: u32) {
    let (hw, hh, hd) = (w / 2.0, h / 2.0, d / 2.0);
    let v = |sx: f64, sy: f64, sz: f64| -> V3 { [x + sx * hw, y + sy * hh, z + sz * hd] };
    let p = [
        v(-1.0, -1.0, -1.0),
        v(1.0, -1.0, -1.0),
        v(1.0, 1.0, -1.0),
        v(-1.0, 1.0, -1.0),
        v(-1.0, -1.0, 1.0),
        v(1.0, -1.0, 1.0),
        v(1.0, 1.0, 1.0),
        v(-1.0, 1.0, 1.0),
    ];
    // 六个面，各两个三角形（逆时针朝外）
    let faces = [
        (0, 3, 2, 1), // 后
        (4, 5, 6, 7), // 前
        (0, 4, 7, 3), // 左
        (1, 2, 6, 5), // 右
        (3, 7, 6, 2), // 上
        (0, 1, 5, 4), // 下
    ];
    for f in faces {
        tri(c, [p[f.0], p[f.1], p[f.2]], color);
        tri(c, [p[f.0], p[f.2], p[f.3]], color);
    }
}

/// 立方体（边长）
pub fn cube(c: &mut Canvas, x: f64, y: f64, z: f64, size: f64, color: u32) {
    cuboid(c, x, y, z, size, size, size, color);
}

/// 水平面（y 高度、size 为边长、以原点为中心）
pub fn plane(c: &mut Canvas, y: f64, size: f64, color: u32) {
    let s = size / 2.0;
    let a = [-s, y, -s];
    let b = [s, y, -s];
    let d = [s, y, s];
    let e = [-s, y, s];
    tri(c, [a, b, d], color);
    tri(c, [a, d, e], color);
    // 反面再画一遍：从下方看地面也不该是空的（两片三角形，代价可以忽略）
    tri(c, [a, d, b], color);
    tri(c, [a, e, d], color);
}

/// 地面网格线（3D 线段）
pub fn grid(c: &mut Canvas, y: f64, size: f64, step: f64, color: u32) {
    let s = size / 2.0;
    let step = step.max(0.1);
    // 抬高一点点：网格线跟地面共面会打深度架（远处变成一片麻点）
    let y = y + 0.01;
    let mut t = -s;
    while t <= s + 1e-9 {
        line3(c, t, y, -s, t, y, s, color, 1.0);
        line3(c, -s, y, t, s, y, t, color, 1.0);
        t += step;
    }
}

pub fn sphere(c: &mut Canvas, x: f64, y: f64, z: f64, r: f64, color: u32, seg: i32) {
    let seg = seg.clamp(4, 48);
    let rings = seg / 2;
    let pt = |i: i32, j: i32| -> V3 {
        let theta = std::f64::consts::PI * i as f64 / rings as f64; // 0..pi
        let phi = std::f64::consts::TAU * j as f64 / seg as f64;
        [
            x + r * theta.sin() * phi.cos(),
            y + r * theta.cos(),
            z + r * theta.sin() * phi.sin(),
        ]
    };
    // 球面法线就是"点减球心"，逐顶点给出去，插值之后就是光滑球而不是一瓣一瓣
    let nrm = |p: V3| -> V3 { norm([p[0] - x, p[1] - y, p[2] - z]) };
    for i in 0..rings {
        for j in 0..seg {
            let a = pt(i, j);
            let b = pt(i + 1, j);
            let c2 = pt(i + 1, j + 1);
            let d = pt(i, j + 1);
            // 极点处三角形退化，法线仍然合法
            tri_n(c, [a, b, c2], Some([nrm(a), nrm(b), nrm(c2)]), color);
            tri_n(c, [a, c2, d], Some([nrm(a), nrm(c2), nrm(d)]), color);
        }
    }
}

/// 任意三角形（世界坐标，9 个数）
pub fn tri9(c: &mut Canvas, p: [f64; 9], color: u32) {
    tri(c, [[p[0], p[1], p[2]], [p[3], p[4], p[5]], [p[6], p[7], p[8]]], color);
}

/// 3D 线段：投影两端点，按深度决定先画（不做逐像素遮挡，够用且快）
pub fn line3(c: &mut Canvas, x1: f64, y1: f64, z1: f64, x2: f64, y2: f64, z2: f64, color: u32, width: f64) {
    let a = project(x1, y1, z1);
    let b = project(x2, y2, z2);
    if let (Some(a), Some(b)) = (a, b) {
        c.line(a.0 as i32, a.1 as i32, b.0 as i32, b.1 as i32, color, (width.round() as i32).max(1));
    }
}

/// 3D 文字：投到屏幕再画（不做透视缩放）
pub fn text3(c: &mut Canvas, s: &str, x: f64, y: f64, z: f64, size: i32, color: u32, bold: bool) {
    if let Some((sx, sy, _)) = project(x, y, z) {
        c.text(s, sx as i32, sy as i32, size, color, bold);
    }
}

/// 给「背景色 + 颜色」做一层柔和渐变（天空、灯光氛围都靠它）
pub fn vgrad(c: &mut Canvas, top: u32, bottom: u32) {
    let h = c.h.max(1);
    for y in 0..h {
        let t = y as f64 / h as f64;
        c.line(0, y, c.w, y, mix(top, bottom, t), 1);
    }
}

pub fn color_of(s: &str) -> u32 {
    parse_color(s)
}

