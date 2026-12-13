//! COGAME3：3D 游戏层。跟 COGAME2 一路货：`d3.cube` 造一块、`d3.draw` 画一个，
//! 相机、光照、阴影都是现成的；要自己抠细节了再落到 COGL。
//!
//! 相机是"先设一次，之后一直用"：`d3.camera(...)` 或 `d3.orbit(...)`。
//! 体素用它：`d3.voxels(list)` 一次把整片方块合并成一张网格（相邻面直接不生成），
//! 这就是 Minecraft 那种游戏的 chunk 做法，几万方块也就一个 draw。

use crate::cogl::{self, Cmd, Kind, Mat, Op, Pipe, Tex, Vert};
use crate::value::Value;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

pub type R<T> = Result<T, String>;

pub const FUNCS: [&str; 39] = [
    "open", "close", "running", "begin", "end", "clear", "size",
    "camera", "orbit", "look", "fov", "cam",
    "cube", "plane", "sphere", "cylinder", "obj", "gltf", "mesh", "voxels", "bake",
    "pos", "uv", "rgba", "normal", "emit", "tri", "quad", "text",
    "draw", "draw_tint", "draw_tex",
    "light", "fog", "shadow",
    "pipe", "stats", "snapshot", "grid",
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

fn s_of(args: &[Value], i: usize) -> String {
    match args.get(i) {
        Some(Value::Str(s)) => s.to_string(),
        Some(o) => o.to_display(),
        None => String::new(),
    }
}

struct State3 {
    proj: Mat,
    view: Mat,
    /// 相机位置（视锥剔除要用）
    eye: [f32; 3],
    pipe: u32,
    pipe_lit: u32,
    w: i32,
    h: i32,
    shadow: bool,
    shadow_pipe: u32,
    shadow_alpha: u32,
    fog: [f32; 2],
    /// 3D 文字/贴牌用的无光照贴图管道（文字不该被灯光压暗）
    pipe_tex: u32,
}

impl State3 {
    fn new() -> State3 {
        State3 {
            proj: cogl::ident(),
            view: cogl::ident(),
            eye: [0.0, 0.0, 0.0],
            pipe: 0,
            pipe_lit: 0,
            w: 0,
            h: 0,
            shadow: false,
            shadow_pipe: 0,
            shadow_alpha: 0x60000000,
            fog: [0.0, 0.0],
            pipe_tex: 0,
        }
    }

    fn mvp(&self) -> Mat {
        cogl::mul(&self.proj, &self.view)
    }
}

thread_local! {
    static D: RefCell<State3> = RefCell::new(State3::new());
}

fn with_d<R2>(f: impl FnOnce(&mut State3) -> R2) -> R2 {
    D.with(|d| f(&mut d.borrow_mut()))
}

fn ensure_pipes(s: &mut State3) {
    if s.pipe == 0 {
        s.pipe = cogl::with_gpu(|g| {
            g.pipes.push(Pipe {
                kind: Kind::TexturedLit,
                cull: true,
                depth_test: true,
                depth_write: true,
                blend: false,
                blend_mode: 0,
                bilinear: true,
                tint: 0xFFFFFFFF,
            });
            g.pipes.len() as u32
        });
        s.pipe_lit = cogl::with_gpu(|g| {
            g.pipes.push(Pipe {
                kind: Kind::Lit,
                cull: true,
                depth_test: true,
                depth_write: true,
                blend: false,
                blend_mode: 0,
                bilinear: true,
                tint: 0xFFFFFFFF,
            });
            g.pipes.len() as u32
        });
    }
    if s.pipe_lit == 0 {
        s.pipe_lit = cogl::with_gpu(|g| {
            g.pipes.push(Pipe {
                kind: Kind::Lit,
                cull: true,
                depth_test: true,
                depth_write: true,
                blend: false,
                blend_mode: 0,
                bilinear: true,
                tint: 0xFFFFFFFF,
            });
            g.pipes.len() as u32
        });
    }
    if s.pipe_tex == 0 {
        s.pipe_tex = cogl::with_gpu(|g| {
            g.pipes.push(Pipe {
                kind: Kind::Textured,
                cull: false,
                depth_test: true,
                depth_write: true,
                blend: true,
                blend_mode: 0,
                bilinear: true,
                tint: 0xFFFFFFFF,
            });
            g.pipes.len() as u32
        });
    }
}

fn new_mesh() -> u32 {
    cogl::with_gpu(|g| {
        g.meshes.push(cogl::Mesh {
            verts: Vec::new(),
            idx: Vec::new(),
            cur: Vert { r: 1.0, g: 1.0, b: 1.0, a: 1.0, ..Default::default() },
        });
        g.meshes.len() as u32
    })
}

fn push_v(mesh: u32, v: Vert) -> u32 {
    cogl::with_gpu(|g| {
        if let Some(m) = g.meshes.get_mut(mesh as usize - 1) {
            m.verts.push(v);
            m.verts.len() as u32 - 1
        } else {
            0
        }
    })
}

fn push_i(mesh: u32, i: u32) {
    cogl::with_gpu(|g| {
        if let Some(m) = g.meshes.get_mut(mesh as usize - 1) {
            m.idx.push(i);
        }
    })
}

fn vtx(x: f32, y: f32, z: f32, u: f32, v: f32, nx: f32, ny: f32, nz: f32) -> Vert {
    Vert { x, y, z, u, v, r: 1.0, g: 1.0, b: 1.0, a: 1.0, nx, ny, nz }
}

/// 一个轴对齐盒子（中心在原点）。6 面独立顶点，法线和 UV 各归各的。
fn box_mesh(sx: f32, sy: f32, sz: f32) -> u32 {
    let m = new_mesh();
    let (x, y, z) = (sx * 0.5, sy * 0.5, sz * 0.5);
    let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
        ([0.0, 0.0, 1.0], [[-1.0, -1.0, 1.0], [1.0, -1.0, 1.0], [1.0, 1.0, 1.0], [-1.0, 1.0, 1.0]]),
        ([0.0, 0.0, -1.0], [[1.0, -1.0, -1.0], [-1.0, -1.0, -1.0], [-1.0, 1.0, -1.0], [1.0, 1.0, -1.0]]),
        ([1.0, 0.0, 0.0], [[1.0, -1.0, 1.0], [1.0, -1.0, -1.0], [1.0, 1.0, -1.0], [1.0, 1.0, 1.0]]),
        ([-1.0, 0.0, 0.0], [[-1.0, -1.0, -1.0], [-1.0, -1.0, 1.0], [-1.0, 1.0, 1.0], [-1.0, 1.0, -1.0]]),
        ([0.0, 1.0, 0.0], [[-1.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, -1.0], [-1.0, 1.0, -1.0]]),
        ([0.0, -1.0, 0.0], [[-1.0, -1.0, -1.0], [1.0, -1.0, -1.0], [1.0, -1.0, 1.0], [-1.0, -1.0, 1.0]]),
    ];
    let uv = [[0.0f32, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
    for (n, quad) in faces.iter() {
        let base = cogl::with_gpu(|g| g.meshes[m as usize - 1].verts.len() as u32);
        for (i, p) in quad.iter().enumerate() {
            push_v(m, vtx(p[0] * x, p[1] * y, p[2] * z, uv[i][0], uv[i][1], n[0], n[1], n[2]));
        }
        for k in [0u32, 1, 2, 0, 2, 3] {
            push_i(m, base + k);
        }
    }
    m
}

fn plane_mesh(size: f32, seg: i32) -> u32 {
    let m = new_mesh();
    let seg = seg.max(1);
    let step = size / seg as f32;
    let half = size * 0.5;
    for j in 0..seg {
        for i in 0..seg {
            let x0 = -half + i as f32 * step;
            let z0 = -half + j as f32 * step;
            let base = cogl::with_gpu(|g| g.meshes[m as usize - 1].verts.len() as u32);
            push_v(m, vtx(x0, 0.0, z0, i as f32 / seg as f32, j as f32 / seg as f32, 0.0, 1.0, 0.0));
            push_v(m, vtx(x0 + step, 0.0, z0, (i + 1) as f32 / seg as f32, j as f32 / seg as f32, 0.0, 1.0, 0.0));
            push_v(m, vtx(x0 + step, 0.0, z0 + step, (i + 1) as f32 / seg as f32, (j + 1) as f32 / seg as f32, 0.0, 1.0, 0.0));
            push_v(m, vtx(x0, 0.0, z0 + step, i as f32 / seg as f32, (j + 1) as f32 / seg as f32, 0.0, 1.0, 0.0));
            for k in [0u32, 2, 1, 0, 3, 2] {
                push_i(m, base + k);
            }
        }
    }
    m
}

fn sphere_mesh(r: f32, seg: i32) -> u32 {
    let m = new_mesh();
    let seg = seg.clamp(6, 128);
    let rings = seg / 2;
    for j in 0..=rings {
        let v = j as f32 / rings as f32;
        let phi = v * std::f32::consts::PI;
        for i in 0..=seg {
            let u = i as f32 / seg as f32;
            let theta = u * std::f32::consts::TAU;
            let nx = phi.sin() * theta.cos();
            let ny = phi.cos();
            let nz = phi.sin() * theta.sin();
            push_v(m, vtx(nx * r, ny * r, nz * r, u, 1.0 - v, nx, ny, nz));
        }
    }
    for j in 0..rings {
        for i in 0..seg {
            let a = (j * (seg + 1) + i) as u32;
            let b = a + seg as u32 + 1;
            for k in [a, b, a + 1, a + 1, b, b + 1] {
                push_i(m, k);
            }
        }
    }
    m
}

fn cylinder_mesh(r: f32, h: f32, seg: i32) -> u32 {
    let m = new_mesh();
    let seg = seg.clamp(4, 128);
    let half = h * 0.5;
    // 侧面
    for i in 0..=seg {
        let t = i as f32 / seg as f32;
        let th = t * std::f32::consts::TAU;
        let (nx, nz) = (th.cos(), th.sin());
        push_v(m, vtx(nx * r, -half, nz * r, t, 1.0, nx, 0.0, nz));
        push_v(m, vtx(nx * r, half, nz * r, t, 0.0, nx, 0.0, nz));
    }
    for i in 0..seg {
        let a = (i * 2) as u32;
        for k in [a, a + 1, a + 2, a + 2, a + 1, a + 3] {
            push_i(m, k);
        }
    }
    // 上下盖
    for cap in [1.0f32, -1.0] {
        let base = cogl::with_gpu(|g| g.meshes[m as usize - 1].verts.len() as u32);
        push_v(m, vtx(0.0, cap * half, 0.0, 0.5, 0.5, 0.0, cap, 0.0));
        for i in 0..=seg {
            let th = i as f32 / seg as f32 * std::f32::consts::TAU;
            push_v(m, vtx(th.cos() * r, cap * half, th.sin() * r, 0.5 + th.cos() * 0.5, 0.5 + th.sin() * 0.5, 0.0, cap, 0.0));
        }
        for i in 0..seg as u32 {
            if cap > 0.0 {
                push_i(m, base);
                push_i(m, base + 1 + i);
                push_i(m, base + 2 + i);
            } else {
                push_i(m, base);
                push_i(m, base + 2 + i);
                push_i(m, base + 1 + i);
            }
        }
    }
    m
}

/// 体素：list 里每 4 个数 (x, y, z, 1)。相邻面不生成。
/// 一个 chunk 一个 draw，这是体素游戏能跑起来的关键。
fn voxels(list: &[Value]) -> R<u32> {
    if list.len() % 4 != 0 {
        return Err(format!("voxels 每 4 个数是一个方块（x y z 1），你给了 {}", list.len()));
    }
    let mut cells: HashSet<(i32, i32, i32)> = HashSet::new();
    for c in list.chunks(4) {
        let x = num(&c[0], "x")? as i32;
        let y = num(&c[1], "y")? as i32;
        let z = num(&c[2], "z")? as i32;
        let on = c.get(3).map(|v| v.truthy()).unwrap_or(true);
        if on {
            cells.insert((x, y, z));
        }
    }
    let m = new_mesh();
    let dirs: [([i32; 3], [[f32; 3]; 4]); 6] = [
        ([0, 0, 1], [[0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0], [0.0, 1.0, 1.0]]),
        ([0, 0, -1], [[1.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0]]),
        ([1, 0, 0], [[1.0, 0.0, 1.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 1.0]]),
        ([-1, 0, 0], [[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 1.0], [0.0, 1.0, 0.0]]),
        ([0, 1, 0], [[0.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]]),
        ([0, -1, 0], [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]]),
    ];
    let uv = [[0.0f32, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
    for &(x, y, z) in cells.iter() {
        for (n, quad) in dirs.iter() {
            if cells.contains(&(x + n[0], y + n[1], z + n[2])) {
                continue;
            }
            let base = cogl::with_gpu(|g| g.meshes[m as usize - 1].verts.len() as u32);
            for (i, p) in quad.iter().enumerate() {
                push_v(
                    m,
                    vtx(
                        x as f32 + p[0],
                        y as f32 + p[1],
                        z as f32 + p[2],
                        uv[i][0],
                        uv[i][1],
                        n[0] as f32,
                        n[1] as f32,
                        n[2] as f32,
                    ),
                );
            }
            for k in [0u32, 1, 2, 0, 2, 3] {
                push_i(m, base + k);
            }
        }
    }
    Ok(m)
}

/// OBJ：只要 v / vt / f。够加载大头模型了。
fn load_obj(path: &str) -> R<u32> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("读不了模型「{}」：{}", path, e))?;
    let mut pos: Vec<[f32; 3]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let m = new_mesh();
    let mut map: std::collections::HashMap<(i64, i64, i64), u32> = std::collections::HashMap::new();
    for line in text.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let mut it = l.split_whitespace();
        match it.next() {
            Some("v") => {
                let x = it.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                let y = it.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                let z = it.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                pos.push([x, y, z]);
            }
            Some("vt") => {
                let u = it.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                let v = it.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                uvs.push([u, v]);
            }
            Some("vn") => {
                let x = it.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                let y = it.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                let z = it.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                normals.push([x, y, z]);
            }
            Some("f") => {
                let mut poly: Vec<u32> = Vec::new();
                for tok in it {
                    let parts: Vec<&str> = tok.split('/').collect();
                    let p = parts[0].parse::<i64>().unwrap_or(1);
                    let t = parts.get(1).and_then(|s| s.parse::<i64>().ok()).filter(|n| *n != 0);
                    let n = parts.get(2).and_then(|s| s.parse::<i64>().ok()).filter(|x| *x != 0);
                    let key = (p, t.unwrap_or(0), n.unwrap_or(0));
                    let idx = match map.get(&key) {
                        Some(i) => *i,
                        None => {
                            let pi = if p > 0 { p - 1 } else { pos.len() as i64 + p } as usize;
                            let pv = pos.get(pi).copied().unwrap_or([0.0, 0.0, 0.0]);
                            let uv = t
                                .and_then(|ti| {
                                    let k = if ti > 0 { ti - 1 } else { uvs.len() as i64 + ti } as usize;
                                    uvs.get(k).copied()
                                })
                                .unwrap_or([0.0, 0.0]);
                            let nv = n
                                .and_then(|ni| {
                                    let k = if ni > 0 { ni - 1 } else { normals.len() as i64 + ni } as usize;
                                    normals.get(k).copied()
                                })
                                .unwrap_or([0.0, 0.0, 0.0]);
                            let i = push_v(m, vtx(pv[0], pv[1], pv[2], uv[0], uv[1], nv[0], nv[1], nv[2]));
                            map.insert(key, i);
                            i
                        }
                    };
                    poly.push(idx);
                }
                for k in 1..poly.len().saturating_sub(1) {
                    push_i(m, poly[0]);
                    push_i(m, poly[k]);
                    push_i(m, poly[k + 1]);
                }
            }
            _ => {}
        }
    }
    if pos.is_empty() {
        return Err(format!("「{}」里没有顶点，不像是 OBJ", path));
    }
    Ok(m)
}

/* ── glTF 的节点变换 ── */

fn num_at(v: &Value, i: usize) -> f32 {
    match v {
        Value::List(l) => l.borrow().get(i).and_then(|x| x.as_num()).unwrap_or(0.0) as f32,
        _ => 0.0,
    }
}

/// 四元数 (x, y, z, w) → 列主序旋转矩阵
fn quat_mat(q: [f32; 4]) -> cogl::Mat {
    let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
    let (x2, y2, z2) = (x + x, y + y, z + z);
    let (xx, xy, xz) = (x * x2, x * y2, x * z2);
    let (yy, yz, zz) = (y * y2, y * z2, z * z2);
    let (wx, wy, wz) = (w * x2, w * y2, w * z2);
    let mut m = cogl::ident();
    m[0] = 1.0 - (yy + zz);
    m[1] = xy + wz;
    m[2] = xz - wy;
    m[4] = xy - wz;
    m[5] = 1.0 - (xx + zz);
    m[6] = yz + wx;
    m[8] = xz + wy;
    m[9] = yz - wx;
    m[10] = 1.0 - (xx + yy);
    m
}

fn node_matrix(n: &Value) -> cogl::Mat {
    if let Some(Value::List(l)) = crate::cogl::dict_get(n, "matrix") {
        let b = l.borrow();
        if b.len() == 16 {
            let mut m = cogl::ident();
            for i in 0..16 {
                m[i] = b[i].as_num().unwrap_or(0.0) as f32;
            }
            return m;
        }
    }
    let t = match crate::cogl::dict_get(n, "translation") {
        Some(v) => [num_at(&v, 0), num_at(&v, 1), num_at(&v, 2)],
        None => [0.0, 0.0, 0.0],
    };
    let s = match crate::cogl::dict_get(n, "scale") {
        Some(v) => [num_at(&v, 0), num_at(&v, 1), num_at(&v, 2)],
        None => [1.0, 1.0, 1.0],
    };
    let r = match crate::cogl::dict_get(n, "rotation") {
        Some(v) => [num_at(&v, 0), num_at(&v, 1), num_at(&v, 2), num_at(&v, 3)],
        None => [0.0, 0.0, 0.0, 1.0],
    };
    let trs = cogl::mul(&cogl::trans(t[0], t[1], t[2]), &quat_mat(r));
    cogl::mul(&trs, &cogl::scale(s[0], s[1], s[2]))
}

fn xf_point(m: &cogl::Mat, p: [f32; 3]) -> [f32; 3] {
    [
        m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12],
        m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13],
        m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14],
    ]
}

fn xf_dir(m: &cogl::Mat, p: [f32; 3]) -> [f32; 3] {
    let x = m[0] * p[0] + m[4] * p[1] + m[8] * p[2];
    let y = m[1] * p[0] + m[5] * p[1] + m[9] * p[2];
    let z = m[2] * p[0] + m[6] * p[1] + m[10] * p[2];
    let len = (x * x + y * y + z * z).sqrt();
    if len < 1e-9 { [0.0, 0.0, 0.0] } else { [x / len, y / len, z / len] }
}

/// glTF 2.0：走 JSON + buffer（外部 .bin 或 data URI），只取 POSITION / TEXCOORD_0 / indices。
/// 蒙皮、动画以后再说——先把模型摆进场景。
fn load_gltf(path: &str) -> R<u32> {
    let raw = std::fs::read_to_string(path).map_err(|e| format!("读不了「{}」：{}", path, e))?;
    let doc = crate::stdlib::parse_json(&raw)?;
    let dir = std::path::Path::new(path).parent().map(|p| p.to_path_buf()).unwrap_or_default();
    // buffers
    let mut bufs: Vec<Vec<u8>> = Vec::new();
    if let Some(Value::List(list)) = crate::cogl::dict_get(&doc, "buffers") {
        for b in list.borrow().iter() {
            let uri = crate::cogl::dict_text(b, "uri").unwrap_or_default();
            if let Some(data) = uri.strip_prefix("data:") {
                let b64 = data.split("base64,").nth(1).unwrap_or("");
                bufs.push(b64_decode(b64).ok_or("glTF 内嵌 buffer 不是合法 base64")?);
            } else if uri.is_empty() {
                bufs.push(Vec::new());
            } else {
                let p = dir.join(&uri);
                bufs.push(std::fs::read(&p).map_err(|e| format!("读不了 glTF 的 buffer「{}」：{}", uri, e))?);
            }
        }
    }
    let view = |i: usize| -> R<(Vec<u8>, usize)> {
        let acc = match crate::cogl::dict_get(&doc, "accessors") {
            Some(Value::List(l)) => l.borrow().get(i).cloned(),
            _ => None,
        };
        let acc = acc.ok_or_else(|| format!("glTF 没有第 {} 个 accessor", i))?;
        let bv = crate::cogl::dict_int(&acc, "bufferView").unwrap_or(0) as usize;
        let count = crate::cogl::dict_int(&acc, "count").unwrap_or(0) as usize;
        let ctype = crate::cogl::dict_text(&acc, "componentType").unwrap_or("5126".into());
        let bvs = match crate::cogl::dict_get(&doc, "bufferViews") {
            Some(Value::List(l)) => l.borrow().get(bv).cloned(),
            _ => None,
        };
        let bvs = bvs.ok_or("glTF 的 bufferView 对不上")?;
        let bi = crate::cogl::dict_int(&bvs, "buffer").unwrap_or(0) as usize;
        let off = crate::cogl::dict_int(&bvs, "byteOffset").unwrap_or(0) as usize;
        let stride = crate::cogl::dict_int(&bvs, "byteStride").unwrap_or(0) as usize;
        let comp = match ctype.as_str() {
            "5126" => 4,
            "5125" | "5123" => if ctype == "5123" { 2 } else { 4 },
            "5121" => 1,
            _ => 4,
        };
        let data = bufs.get(bi).ok_or("glTF buffer 下标越界")?;
        let mut out = Vec::with_capacity(count * comp);
        for k in 0..count {
            let p = off + k * if stride > 0 { stride } else { comp * 3 };
            let end = (p + comp * 3).min(data.len());
            if p >= data.len() {
                break;
            }
            out.extend_from_slice(&data[p..end]);
        }
        Ok((out, comp))
    };
    /* 把「哪些 mesh 摆在哪」摊开：有 nodes 就按场景图递归走（节点上的
     * 平移/旋转/缩放都算进去），没有 nodes 就按原坐标全摆一遍。 */
    let meshes: Vec<Value> = match crate::cogl::dict_get(&doc, "meshes") {
        Some(Value::List(l)) => l.borrow().clone(),
        _ => return Err("glTF 里没有 meshes".into()),
    };
    if meshes.is_empty() {
        return Err("glTF 里没有 mesh".into());
    }
    let nodes: Vec<Value> = match crate::cogl::dict_get(&doc, "nodes") {
        Some(Value::List(l)) => l.borrow().clone(),
        _ => Vec::new(),
    };
    let mut places: Vec<(usize, cogl::Mat)> = Vec::new();
    if !nodes.is_empty() {
        let roots: Vec<usize> = crate::cogl::dict_get(&doc, "scenes")
            .and_then(|s| match s {
                Value::List(l) => l.borrow().get(0).cloned(),
                _ => None,
            })
            .and_then(|s| crate::cogl::dict_get(&s, "nodes"))
            .and_then(|l| match l {
                Value::List(v) => Some(
                    v.borrow()
                        .iter()
                        .filter_map(|x| x.as_int())
                        .map(|x| x.max(0) as usize)
                        .collect::<Vec<usize>>(),
                ),
                _ => None,
            })
            .unwrap_or_else(|| (0..nodes.len()).collect());
        let mut stack: Vec<(usize, cogl::Mat)> = roots.into_iter().map(|r| (r, cogl::ident())).collect();
        let mut steps = 0;
        while let Some((ni, parent)) = stack.pop() {
            steps += 1;
            if steps > 200_000 {
                break;
            }
            let node = match nodes.get(ni) {
                Some(n) => n,
                None => continue,
            };
            let world = cogl::mul(&parent, &node_matrix(node));
            if let Some(mi) = crate::cogl::dict_int(node, "mesh") {
                if (mi as usize) < meshes.len() {
                    places.push((mi.max(0) as usize, world));
                }
            }
            if let Some(Value::List(ch)) = crate::cogl::dict_get(node, "children") {
                for c in ch.borrow().iter() {
                    if let Some(ci) = c.as_int() {
                        stack.push((ci.max(0) as usize, world));
                    }
                }
            }
        }
    }
    if places.is_empty() {
        for i in 0..meshes.len() {
            places.push((i, cogl::ident()));
        }
    }

    let m = new_mesh();
    for (mi, world) in &places {
        let mesh = match meshes.get(*mi) {
            Some(x) => x,
            None => continue,
        };
        let prims: Vec<Value> = match crate::cogl::dict_get(mesh, "primitives") {
            Some(Value::List(l)) => l.borrow().clone(),
            _ => continue,
        };
        /* 一个 mesh 可以有多个 primitive（不同材质各一段），全部合进一张网格 */
        for prim in &prims {
            let attrs = match crate::cogl::dict_get(prim, "attributes") {
                Some(a) => a,
                None => continue,
            };
            let pi = match crate::cogl::dict_int(&attrs, "POSITION") {
                Some(x) => x as usize,
                None => continue,
            };
            let (pdata, _) = view(pi)?;
            let nv = pdata.len() / 12;
            if nv == 0 {
                continue;
            }
            let uv_idx = crate::cogl::dict_int(&attrs, "TEXCOORD_0").map(|i| i as usize);
            let (udata, _) = match uv_idx {
                Some(i) => view(i)?,
                None => (Vec::new(), 4),
            };
            let ni = crate::cogl::dict_int(&attrs, "NORMAL").map(|i| i as usize);
            let (ndata, _) = match ni {
                Some(i) => view(i)?,
                None => (Vec::new(), 4),
            };
            let base = cogl::with_gpu(|g| g.meshes[m as usize - 1].verts.len() as u32);
            for k in 0..nv {
                let p = &pdata[k * 12..k * 12 + 12];
                let x = f32::from_le_bytes([p[0], p[1], p[2], p[3]]);
                let y = f32::from_le_bytes([p[4], p[5], p[6], p[7]]);
                let z = f32::from_le_bytes([p[8], p[9], p[10], p[11]]);
                let (u, v) = if udata.len() >= k * 8 + 8 {
                    (
                        f32::from_le_bytes([udata[k * 8], udata[k * 8 + 1], udata[k * 8 + 2], udata[k * 8 + 3]]),
                        f32::from_le_bytes([udata[k * 8 + 4], udata[k * 8 + 5], udata[k * 8 + 6], udata[k * 8 + 7]]),
                    )
                } else {
                    (0.0, 0.0)
                };
                let (nx, ny, nz) = if ndata.len() >= k * 12 + 12 {
                    (
                        f32::from_le_bytes([ndata[k * 12], ndata[k * 12 + 1], ndata[k * 12 + 2], ndata[k * 12 + 3]]),
                        f32::from_le_bytes([ndata[k * 12 + 4], ndata[k * 12 + 5], ndata[k * 12 + 6], ndata[k * 12 + 7]]),
                        f32::from_le_bytes([ndata[k * 12 + 8], ndata[k * 12 + 9], ndata[k * 12 + 10], ndata[k * 12 + 11]]),
                    )
                } else {
                    (0.0, 0.0, 0.0)
                };
                let wp = xf_point(world, [x, y, z]);
                let wn = xf_dir(world, [nx, ny, nz]);
                push_v(m, vtx(wp[0], wp[1], wp[2], u, v, wn[0], wn[1], wn[2]));
            }
            if let Some(ia) = crate::cogl::dict_int(prim, "indices") {
                let (idata, comp) = view(ia as usize)?;
                let n = idata.len() / comp;
                for k in 0..n {
                    let idx = match comp {
                        2 => u16::from_le_bytes([idata[k * 2], idata[k * 2 + 1]]) as u32,
                        1 => idata[k] as u32,
                        _ => u32::from_le_bytes([idata[k * 4], idata[k * 4 + 1], idata[k * 4 + 2], idata[k * 4 + 3]]),
                    };
                    push_i(m, base + idx);
                }
            } else {
                for k in 0..nv as u32 {
                    push_i(m, base + k);
                }
            }
        }
    }
    Ok(m)
}

fn b64_decode(s: &str) -> Option<Vec<u8>> {
    fn v(c: u8) -> Option<u8> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        })
    }
    let bytes: Vec<u8> = s.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=').collect();
    let mut out = Vec::with_capacity(bytes.len() * 3 / 4);
    for chunk in bytes.chunks(4) {
        let mut acc = 0u32;
        for (i, c) in chunk.iter().enumerate() {
            acc |= (v(*c)? as u32) << (18 - 6 * i);
        }
        let n = chunk.len();
        out.push((acc >> 16) as u8);
        if n > 2 {
            out.push((acc >> 8) as u8);
        }
        if n > 3 {
            out.push(acc as u8);
        }
    }
    Some(out)
}

fn model(x: f32, y: f32, z: f32, rx: f32, ry: f32, rz: f32, s: f32) -> Mat {
    let mut m = cogl::trans(x, y, z);
    if ry != 0.0 {
        m = cogl::mul(&m, &cogl::rot([0.0, 1.0, 0.0], ry));
    }
    if rx != 0.0 {
        m = cogl::mul(&m, &cogl::rot([1.0, 0.0, 0.0], rx));
    }
    if rz != 0.0 {
        m = cogl::mul(&m, &cogl::rot([0.0, 0.0, 1.0], rz));
    }
    if s != 1.0 {
        m = cogl::mul(&m, &cogl::scale(s, s, s));
    }
    m
}

/// 平面投影阴影的矩阵：把点沿光方向压到 y=0。
/// 不用 shadow map——体素/方块游戏的影子本来就该是硬的。
fn shadow_mat() -> Mat {
    let l = cogl::with_gpu(|g| g.light);
    let ly = if l[1].abs() < 0.05 { 0.05 * l[1].signum() } else { l[1] };
    let mut m = cogl::ident();
    // 列主序：m[col*4+row]。y' 必须整行为 0（漏掉 m[1] 会让 y' 变成 x，整片拉飞）
    m[1] = 0.0;
    m[4] = -l[0] / ly;
    m[5] = 0.0;
    m[6] = -l[2] / ly;
    m[9] = 0.0;
    m
}

fn shadow_pipe() -> u32 {
    with_d(|d| {
        if d.shadow_pipe == 0 {
            d.shadow_pipe = cogl::with_gpu(|g| {
                g.pipes.push(Pipe {
                    kind: Kind::Flat,
                    cull: false,
                    depth_test: true,
                    depth_write: false,
                    blend: true,
                    blend_mode: 0,
                    bilinear: false,
                    tint: 0x60000000,
                });
                g.pipes.len() as u32
            });
        }
        d.shadow_pipe
    })
}

/// 站在地上的东西才投影：整张网格都在 y≤0 的（地面、平面）不投，
/// 否则它自己的影子会糊自己一身，还顺带在三角形缝上留一条深线。
fn above_ground(mesh: u32, mdl: &Mat) -> bool {
    cogl::with_gpu(|g| {
        let m = match g.meshes.get(mesh as usize - 1) {
            Some(m) => m,
            None => return false,
        };
        m.verts
            .iter()
            .any(|v| mdl[1] * v.x + mdl[5] * v.y + mdl[9] * v.z + mdl[13] > 0.02)
    })
}

/* ── 整块剔除：大网格（体素区块、加载的模型）算一次包围球，之后每帧只判断
 *    「球在不在画面里」，不在就直接不提交，省掉几万个顶点的变换。 ── */

thread_local! {
    /// mesh → (cx, cy, cz, r)，局部空间；只对顶点够多的网格建，小网格不值得
    static BOUNDS: RefCell<HashMap<u32, (f32, f32, f32, f32)>> = RefCell::new(HashMap::new());
}

const CULL_MIN_VERTS: usize = 512;

fn bounds_of(mesh: u32) -> Option<(f32, f32, f32, f32)> {
    if let Some(b) = BOUNDS.with(|b| b.borrow().get(&mesh).copied()) {
        return Some(b);
    }
    let raw = cogl::with_gpu(|g| {
        let m = g.meshes.get(mesh.wrapping_sub(1) as usize)?;
        if m.verts.len() < CULL_MIN_VERTS {
            return None;
        }
        let mut mn = [f32::MAX; 3];
        let mut mx = [f32::MIN; 3];
        for v in &m.verts {
            let p = [v.x, v.y, v.z];
            for i in 0..3 {
                if p[i] < mn[i] {
                    mn[i] = p[i];
                }
                if p[i] > mx[i] {
                    mx[i] = p[i];
                }
            }
        }
        Some((mn, mx))
    });
    let (mn, mx) = raw?;
    let c = [(mn[0] + mx[0]) * 0.5, (mn[1] + mx[1]) * 0.5, (mn[2] + mx[2]) * 0.5];
    let mut r2 = 0.0f32;
    for i in 0..3 {
        let d = (mx[i] - mn[i]) * 0.5;
        r2 += d * d;
    }
    let b = (c[0], c[1], c[2], r2.sqrt().max(0.001));
    BOUNDS.with(|bb| bb.borrow_mut().insert(mesh, b));
    Some(b)
}

/// 世界空间球是否整个在画面外
fn outside_view(mvp: &Mat, mesh: u32, mdl: &Mat) -> bool {
    let (cx, cy, cz, r) = match bounds_of(mesh) {
        Some(b) => b,
        None => return false,
    };
    let c = xf_point(mdl, [cx, cy, cz]);
    // 模型缩放取三列里最长的那个
    let sx = (mdl[0] * mdl[0] + mdl[1] * mdl[1] + mdl[2] * mdl[2]).sqrt();
    let sy = (mdl[4] * mdl[4] + mdl[5] * mdl[5] + mdl[6] * mdl[6]).sqrt();
    let sz = (mdl[8] * mdl[8] + mdl[9] * mdl[9] + mdl[10] * mdl[10]).sqrt();
    let rw = r * sx.max(sy).max(sz);

    let proj = |p: [f32; 3]| -> Option<[f32; 2]> {
        let x = mvp[0] * p[0] + mvp[4] * p[1] + mvp[8] * p[2] + mvp[12];
        let y = mvp[1] * p[0] + mvp[5] * p[1] + mvp[9] * p[2] + mvp[13];
        let w = mvp[3] * p[0] + mvp[7] * p[1] + mvp[11] * p[2] + mvp[15];
        if w <= 1e-6 {
            return None;
        }
        Some([x / w, y / w])
    };
    let pc = match proj(c) {
        Some(p) => p,
        None => return false, // 球心在相机后面：不剔，交给近平面裁
    };
    // 用球的左右两个极点估个屏幕半径，够用了
    let mut rx = 0.0f32;
    let mut ry = 0.0f32;
    for axis in 0..3 {
        let mut a = c;
        a[axis] += rw;
        if let Some(pa) = proj(a) {
            rx = rx.max((pa[0] - pc[0]).abs());
            ry = ry.max((pa[1] - pc[1]).abs());
        }
    }
    let m = 1.05; // 余量：宁可多画一块，也不能凭空少一块
    pc[0].abs() - rx > m || pc[1].abs() - ry > m
}

thread_local! {
    /// (文字, 字号) → (网格, 宽高比, 纹理)。文字反复变的时候别每帧重建。
    static TEXT3: RefCell<HashMap<(String, i32), (u32, f32, u32)>> = RefCell::new(HashMap::new());
}

/// 3D 文字固定按这个字号栅格化：字够大，缩放下去边缘才不糊
const TEXT3_PX: i32 = 48;

/// 文字 → 一张 1 单位高、按字形比例宽的四边形
fn text_mesh(s: &str, size: i32) -> Option<(u32, f32, u32)> {
    if let Some(v) = TEXT3.with(|t| t.borrow().get(&(s.to_string(), size)).copied()) {
        return Some(v);
    }
    let tex = crate::cogame2::text_tex(s, size);
    if tex == 0 {
        return None;
    }
    let (tw, th) = cogl::with_gpu(|g| {
        g.texs.get(tex as usize - 1).map(|t| (t.w as f32, t.h as f32)).unwrap_or((0.0, 0.0))
    });
    if tw <= 0.0 || th <= 0.0 {
        return None;
    }
    let w = tw / th;
    let (hw, hh) = (w * 0.5, 0.5);
    let m = new_mesh();
    push_v(m, vtx(-hw, hh, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0));
    push_v(m, vtx(hw, hh, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0));
    push_v(m, vtx(hw, -hh, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0));
    push_v(m, vtx(-hw, -hh, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0));
    for k in [0u32, 3, 2, 0, 2, 1] {
        push_i(m, k);
    }
    let v = (m, w, tex);
    TEXT3.with(|t| t.borrow_mut().insert((s.to_string(), size), v));
    Some(v)
}

/// 永远正对相机的模型矩阵：拿视图矩阵的旋转部分转置，再乘尺寸、挪到位
fn billboard(view: &Mat, x: f32, y: f32, z: f32, size: f32) -> Mat {
    let mut m = cogl::ident();
    m[0] = view[0] * size;
    m[1] = view[4] * size;
    m[2] = view[8] * size;
    m[4] = view[1] * size;
    m[5] = view[5] * size;
    m[6] = view[9] * size;
    m[8] = view[2] * size;
    m[9] = view[6] * size;
    m[10] = view[10] * size;
    m[12] = x;
    m[13] = y;
    m[14] = z;
    m
}

fn queue(mesh: u32, cam: Mat, mdl: Mat, tex: u32, tint: u32) {
    // 整块在画面外就不提交了（连阴影也一起省）
    if outside_view(&cogl::mul(&cam, &mdl), mesh, &mdl) {
        return;
    }
    // 没贴图走 Lit（省一次采样），有贴图走 TexturedLit
    let pipe = with_d(|d| if tex == 0 { d.pipe_lit } else { d.pipe });
    let mvp = cogl::mul(&cam, &mdl);
    let (light, amb) = cogl::with_gpu(|g| (g.light, g.ambient));
    let fog = cogl::with_gpu(|g| [g.fog[0], g.fog[1], if g.fog_on { 1.0 } else { 0.0 }]);
    cogl::with_gpu(|g| {
        let cur = g.cur;
        g.bufs[cur].ops.push(Op::Draw(Cmd {
            pipe,
            mesh,
            tex,
            mvp,
            tint,
            light,
            ambient: amb,
            fog,
        }));
    });
    // 阴影：世界空间先压到地面，再走相机
    if with_d(|d| d.shadow) && above_ground(mesh, &mdl) {
        let sp = shadow_pipe();
        let pm = shadow_mat();
        // 抬 2 厘米再压：阴影和地面完全共面的话会踩深度冲突，出来是满屏碎点
        let lift = cogl::trans(0.0, 0.02, 0.0);
        let smvp = cogl::mul(&cogl::mul(&cam, &cogl::mul(&lift, &pm)), &mdl);
        cogl::with_gpu(|g| {
            let cur = g.cur;
            g.bufs[cur].ops.push(Op::Draw(Cmd {
                pipe: sp,
                mesh,
                tex: 0,
                mvp: smvp,
                tint: 0x60000000,
                light,
                ambient: 1.0,
                fog: [0.0, 0.0, 0.0],
            }));
        });
    }
}

/* ───────────────────────── API ───────────────────────── */

pub fn call(f: &str, args: &[Value]) -> R<Value> {
    match f {
        "open" => {
            let w = a(args, 0, "w")? as i32;
            let h = a(args, 1, "h")? as i32;
            let title = args.get(2).map(|v| s_of(args, 2)).unwrap_or_else(|| "COGAME3".into());
            cogl::call("open", &[Value::Int(w as i64), Value::Int(h as i64), Value::str(&title)])?;
            with_d(|d| {
                d.w = w;
                d.h = h;
                ensure_pipes(d);
                d.proj = cogl::persp(60.0, w as f32 / h.max(1) as f32, 0.1, 1000.0);
                d.view = cogl::look([0.0, 0.0, 6.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
            });
            Ok(Value::Null)
        }
        "close" => {
            cogl::call("close", &[])?;
            Ok(Value::Null)
        }
        "running" => cogl::call("running", &[]),
        "size" => cogl::call("size", &[]),
        "begin" => {
            if args.len() >= 2 {
                let w = a(args, 0, "w")? as i32;
                let h = a(args, 1, "h")? as i32;
                if w > 0 && h > 0 {
                    with_d(|d| {
                        d.w = w;
                        d.h = h;
                        d.proj = cogl::persp(60.0, w as f32 / h.max(1) as f32, 0.1, 1000.0);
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
            with_d(|d| ensure_pipes(d));
            cogl::call("begin", &[])?;
            Ok(Value::Null)
        }
        "end" => cogl::call("end", &[]),
        "clear" => cogl::call("clear", args),
        "stats" => cogl::call("stats", &[]),
        "snapshot" => cogl::call("snapshot", args),
        "camera" => {
            // camera(ex,ey,ez, ax,ay,az [, fov, near, far])
            let eye = [a(args, 0, "ex")?, a(args, 1, "ey")?, a(args, 2, "ez")?];
            let at = [a(args, 3, "ax")?, a(args, 4, "ay")?, a(args, 5, "az")?];
            let fov = if args.len() > 6 { a(args, 6, "fov")?.max(5.0) } else { 60.0 };
            let near = if args.len() > 7 { a(args, 7, "near")?.max(0.001) } else { 0.1 };
            let far = if args.len() > 8 { a(args, 8, "far")? } else { 1000.0 };
            with_d(|d| {
                let aspect = d.w as f32 / d.h.max(1) as f32;
                d.proj = cogl::persp(fov, aspect, near, far);
                d.view = cogl::look(eye, at, [0.0, 1.0, 0.0]);
            });
            Ok(Value::Null)
        }
        "orbit" => {
            // orbit(tx,ty,tz, dist, yaw, pitch [, fov])
            let t = [a(args, 0, "tx")?, a(args, 1, "ty")?, a(args, 2, "tz")?];
            let dist = a(args, 3, "dist")?.max(0.2);
            let yaw = a(args, 4, "yaw")?;
            let pitch = a(args, 5, "pitch")?.clamp(-89.0, 89.0);
            let fov = if args.len() > 6 { a(args, 6, "fov")?.max(5.0) } else { 60.0 };
            let (y, p) = (yaw.to_radians(), pitch.to_radians());
            let eye = [
                t[0] + dist * p.cos() * y.sin(),
                t[1] + dist * p.sin(),
                t[2] + dist * p.cos() * y.cos(),
            ];
            with_d(|d| {
                let aspect = d.w as f32 / d.h.max(1) as f32;
                d.proj = cogl::persp(fov, aspect, 0.1, 2000.0);
                d.view = cogl::look(eye, t, [0.0, 1.0, 0.0]);
                d.eye = eye;
            });
            Ok(Value::Null)
        }
        "look" => {
            let ex = a(args, 0, "ex")?;
            let ey = a(args, 1, "ey")?;
            let ez = a(args, 2, "ez")?;
            let ax = a(args, 3, "ax")?;
            let ay = a(args, 4, "ay")?;
            let az = a(args, 5, "az")?;
            with_d(|d| {
                d.view = cogl::look([ex, ey, ez], [ax, ay, az], [0.0, 1.0, 0.0]);
                d.eye = [ex, ey, ez];
                d.eye = [ex, ey, ez];
            });
            Ok(Value::Null)
        }
        "fov" => {
            let fov = a(args, 0, "fov")?.max(5.0);
            with_d(|d| {
                let aspect = d.w as f32 / d.h.max(1) as f32;
                d.proj = cogl::persp(fov, aspect, 0.1, 2000.0);
            });
            Ok(Value::Null)
        }
        "cube" => {
            let s = if args.is_empty() { 1.0 } else { a(args, 0, "size")? };
            Ok(Value::Int(box_mesh(s, s, s) as i64))
        }
        "plane" => {
            let s = if args.is_empty() { 10.0 } else { a(args, 0, "size")? };
            let seg = if args.len() > 1 { a(args, 1, "seg")? as i32 } else { 1 };
            Ok(Value::Int(plane_mesh(s, seg) as i64))
        }
        "sphere" => {
            let r = if args.is_empty() { 1.0 } else { a(args, 0, "r")? };
            let seg = if args.len() > 1 { a(args, 1, "seg")? as i32 } else { 24 };
            Ok(Value::Int(sphere_mesh(r, seg) as i64))
        }
        "cylinder" => {
            let r = a(args, 0, "r")?;
            let h = if args.len() > 1 { a(args, 1, "h")? } else { 1.0 };
            let seg = if args.len() > 2 { a(args, 2, "seg")? as i32 } else { 20 };
            Ok(Value::Int(cylinder_mesh(r, h, seg) as i64))
        }
        "obj" => {
            let p = s_of(args, 0);
            Ok(Value::Int(load_obj(&p)? as i64))
        }
        "gltf" => {
            let p = s_of(args, 0);
            Ok(Value::Int(load_gltf(&p)? as i64))
        }
        "mesh" => Ok(Value::Int(new_mesh() as i64)),
        // 录制顶点：直接转给 cogl，句柄通用，d3.mesh() 拿到的手就能用
        "pos" | "uv" | "rgba" | "normal" | "emit" | "tri" | "quad" | "mesh_data" => {
            // 顶点一改，包围球就得作废，不然剔除会拿旧球判断
            if let Some(h) = args.first().and_then(|v| v.as_int()) {
                BOUNDS.with(|b| b.borrow_mut().remove(&(h as u32)));
            }
            cogl::call(f, args)
        }
        "cam" => {
            let m = with_d(|d| d.mvp());
            let list: Vec<Value> = m.iter().map(|f| Value::Float(*f as f64)).collect();
            cogl::call("mat", &[Value::List(std::rc::Rc::new(std::cell::RefCell::new(list)))])
        }
        "voxels" => {
            let list = match args.first() {
                Some(Value::List(l)) => l.borrow().clone(),
                _ => return Err("voxels 要一个扁平列表（x y z 1 重复）".into()),
            };
            Ok(Value::Int(voxels(&list)? as i64))
        }
        "bake" => {
            // 把一张网格按一堆变换烘焙成一张大网格（静态实例就这么合并）
            let src = match args.first() {
                Some(Value::Int(n)) => *n as u32,
                _ => return Err("bake 第一个参数要网格句柄".into()),
            };
            let list = match args.get(1) {
                Some(Value::List(l)) => l.borrow().clone(),
                _ => return Err("bake 第二个参数要变换列表（每 10 个数）".into()),
            };
            let src_mesh = cogl::with_gpu(|g| {
                g.meshes
                    .get(src as usize - 1)
                    .map(|m| (m.verts.clone(), m.idx.clone()))
                    .ok_or("源网格不存在".to_string())
            })?;
            let m = new_mesh();
            for chunk in list.chunks(10) {
                let mut f = [0.0f32; 10];
                for (i, v) in chunk.iter().enumerate() {
                    f[i] = num(v, "bake")? as f32;
                }
                let s = if chunk.len() > 9 && f[9] != 0.0 { f[9] } else { 1.0 };
                let mat = model(f[0], f[1], f[2], f[3], f[4], f[5], s);
                let base = cogl::with_gpu(|g| g.meshes[m as usize - 1].verts.len() as u32);
                for v in &src_mesh.0 {
                    let p = [
                        mat[0] * v.x + mat[4] * v.y + mat[8] * v.z + mat[12],
                        mat[1] * v.x + mat[5] * v.y + mat[9] * v.z + mat[13],
                        mat[2] * v.x + mat[6] * v.y + mat[10] * v.z + mat[14],
                    ];
                    let n = [
                        mat[0] * v.nx + mat[4] * v.ny + mat[8] * v.nz,
                        mat[1] * v.nx + mat[5] * v.ny + mat[9] * v.nz,
                        mat[2] * v.nx + mat[6] * v.ny + mat[10] * v.nz,
                    ];
                    let mut nv = *v;
                    nv.x = p[0];
                    nv.y = p[1];
                    nv.z = p[2];
                    nv.nx = n[0];
                    nv.ny = n[1];
                    nv.nz = n[2];
                    push_v(m, nv);
                }
                for i in &src_mesh.1 {
                    push_i(m, base + *i);
                }
            }
            Ok(Value::Int(m as i64))
        }
        "draw" => {
            let mesh = match args.first() {
                Some(Value::Int(n)) => *n as u32,
                _ => return Err("draw 第一个参数要网格句柄".into()),
            };
            let x = a(args, 1, "x")?;
            let y = a(args, 2, "y")?;
            let z = a(args, 3, "z")?;
            let rx = if args.len() > 4 { a(args, 4, "rx")? } else { 0.0 };
            let ry = if args.len() > 5 { a(args, 5, "ry")? } else { 0.0 };
            let rz = if args.len() > 6 { a(args, 6, "rz")? } else { 0.0 };
            let s = if args.len() > 7 { a(args, 7, "scale")? } else { 1.0 };
            let tex = if args.len() > 8 { args[8].as_int().unwrap_or(0).max(0) as u32 } else { 0 };
            let cam = with_d(|d| d.mvp());
            let mdl = model(x, y, z, rx, ry, rz, s);
            queue(mesh, cam, mdl, tex, 0xFFFFFFFF);
            Ok(Value::Null)
        }
        "draw_tint" => {
            let mesh = match args.first() {
                Some(Value::Int(n)) => *n as u32,
                _ => return Err("draw_tint 第一个参数要网格句柄".into()),
            };
            let x = a(args, 1, "x")?;
            let y = a(args, 2, "y")?;
            let z = a(args, 3, "z")?;
            let s = if args.len() > 4 { a(args, 4, "scale")? } else { 1.0 };
            let c = args.get(5).map(cogl::color_arg).unwrap_or(0xFFFFFFFF);
            let tex = if args.len() > 6 { args[6].as_int().unwrap_or(0).max(0) as u32 } else { 0 };
            let cam = with_d(|d| d.mvp());
            let mdl = model(x, y, z, 0.0, 0.0, 0.0, s);
            queue(mesh, cam, mdl, tex, c);
            Ok(Value::Null)
        }
        "draw_tex" => {
            let mesh = match args.first() {
                Some(Value::Int(n)) => *n as u32,
                _ => return Err("draw_tex 第一个参数要网格句柄".into()),
            };
            let tex = match args.get(1) {
                Some(Value::Int(n)) => *n as u32,
                _ => return Err("draw_tex 第二个参数要纹理句柄".into()),
            };
            let x = a(args, 2, "x")?;
            let y = a(args, 3, "y")?;
            let z = a(args, 4, "z")?;
            let s = if args.len() > 5 { a(args, 5, "scale")? } else { 1.0 };
            let cam = with_d(|d| d.mvp());
            let mdl = model(x, y, z, 0.0, 0.0, 0.0, s);
            queue(mesh, cam, mdl, tex, 0xFFFFFFFF);
            Ok(Value::Null)
        }
        "text" => {
            /* d3.text(s, x, y, z[, size, color]) —— 永远正对相机的文字，
             * 用来飘伤害数字、给模型挂名牌。size 是世界单位高度。 */
            let s = match args.first() {
                Some(Value::Str(v)) => v.to_string(),
                Some(o) => o.to_display(),
                None => String::new(),
            };
            let (x, y, z) = (a(args, 1, "x")?, a(args, 2, "y")?, a(args, 3, "z")?);
            let size = if args.len() > 4 { a(args, 4, "size")?.max(1.0) } else { 16.0 };
            let c = args.get(5).map(cogl::color_arg).unwrap_or(0xFFFFFFFF);
            let (mesh, _, tex) = match text_mesh(&s, TEXT3_PX) {
                Some(v) => v,
                None => return Ok(Value::Null),
            };
            let (cam, view, pipe) = with_d(|d| {
                ensure_pipes(d);
                (d.mvp(), d.view, d.pipe_tex)
            });
            let mdl = billboard(&view, x, y, z, size);
            let fog = cogl::with_gpu(|g| [g.fog[0], g.fog[1], if g.fog_on { 1.0 } else { 0.0 }]);
            cogl::with_gpu(|g| {
                let cur = g.cur;
                g.bufs[cur].ops.push(Op::Draw(Cmd {
                    pipe,
                    mesh,
                    tex,
                    mvp: cogl::mul(&cam, &mdl),
                    tint: c,
                    light: [0.0, 0.0, 1.0],
                    ambient: 1.0,
                    fog,
                }));
            });
            Ok(Value::Null)
        }
        "light" => {
            let d = [a(args, 0, "x")?, a(args, 1, "y")?, a(args, 2, "z")?];
            let amb = if args.len() > 3 { a(args, 3, "ambient")? } else { 0.35 };
            cogl::call("light", &[
                Value::Float(d[0] as f64),
                Value::Float(d[1] as f64),
                Value::Float(d[2] as f64),
                Value::Float(amb as f64),
            ])?;
            Ok(Value::Null)
        }
        "fog" => {
            // 雾色跟着 clear 色走，这里只给距离区间
            let near = a(args, 0, "near")?;
            let far = if args.len() > 1 { a(args, 1, "far")? } else { near * 3.0 };
            with_d(|d| d.fog = [near, far]);
            cogl::call(
                "fog",
                &[Value::Float(near as f64), Value::Float(far as f64)],
            )?;
            Ok(Value::Null)
        }
        "shadow" => {
            // 平面投影阴影：把网格压到 y=0，用半透明黑再画一遍
            let on = args.first().map(|v| v.truthy()).unwrap_or(true);
            with_d(|d| d.shadow = on);
            Ok(Value::Null)
        }
        "pipe" => cogl::call("pipe", args),
        "grid" => {
            // 调试图网格：每格 1 单位，用两条极细的横竖四边形拼成，不依赖线框
            let n = if args.is_empty() { 10 } else { a(args, 0, "n")? as i32 }.max(1);
            let m = new_mesh();
            let half = n as f32 * 0.5;
            let e = 0.012;
            for i in 0..=n {
                let p = -half + i as f32;
                let base = cogl::with_gpu(|g| g.meshes[m as usize - 1].verts.len() as u32);
                // 沿 X 方向：z = p
                push_v(m, vtx(-half, 0.0, p - e, 0.0, 0.0, 0.0, 1.0, 0.0));
                push_v(m, vtx(half, 0.0, p - e, 1.0, 0.0, 0.0, 1.0, 0.0));
                push_v(m, vtx(half, 0.0, p + e, 1.0, 1.0, 0.0, 1.0, 0.0));
                push_v(m, vtx(-half, 0.0, p + e, 0.0, 1.0, 0.0, 1.0, 0.0));
                // 沿 Z 方向：x = p
                push_v(m, vtx(p - e, 0.0, -half, 0.0, 0.0, 0.0, 1.0, 0.0));
                push_v(m, vtx(p - e, 0.0, half, 1.0, 0.0, 0.0, 1.0, 0.0));
                push_v(m, vtx(p + e, 0.0, half, 1.0, 1.0, 0.0, 1.0, 0.0));
                push_v(m, vtx(p + e, 0.0, -half, 0.0, 1.0, 0.0, 1.0, 0.0));
                for k in [0u32, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7] {
                    push_i(m, base + k);
                }
            }
            Ok(Value::Int(m as i64))
        }
        other => Err(format!("cogame3 没有「{}」", other)),
    }
}

