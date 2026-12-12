//! 图片解码：位图交给 ffmpeg（png / jpg / webp / gif / bmp 都能解），
//! 矢量图（svg）走这里自带的迷你光栅器——不额外依赖任何 crate。
//!
//! 解码结果是 BGRA、top-down，跟 Canvas 的像素顺序一致，贴图时不用转。

#![cfg(windows)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// 一张解好的图（BGRA，top-down）
#[derive(Clone)]
pub struct Img {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u8>,
}

impl Img {
    pub fn px_at(&self, x: i32, y: i32) -> [u8; 4] {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return [0, 0, 0, 0];
        }
        let i = ((y * self.w + x) * 4) as usize;
        [self.px[i], self.px[i + 1], self.px[i + 2], self.px[i + 3]]
    }
}

thread_local! {
    /// 缓存：同一个文件、mtime 没变就直接复用（片子里同一张图会被画几百帧）
    static CACHE: RefCell<HashMap<String, Img>> = RefCell::new(HashMap::new());
}

fn stamp(p: &Path) -> u64 {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// 读一张图（带缓存）。相对路径按当前脚本目录解析。
pub fn load(path: &str) -> Result<Img, String> {
    if path.trim().is_empty() {
        return Err("图片路径是空的".into());
    }
    let p = crate::host::resolve_path(path);
    if !p.exists() {
        return Err(format!("找不到图片：{}", p.to_string_lossy()));
    }
    let key = format!("{}|{}", p.to_string_lossy(), stamp(&p));
    if let Some(hit) = CACHE.with(|c| c.borrow().get(&key).cloned()) {
        return Ok(hit);
    }
    let img = load_uncached(&p)?;
    CACHE.with(|c| {
        let mut m = c.borrow_mut();
        // 简单上限：缓存 64 张，多了就整体清空（片子里不会真有几百张图）
        if m.len() > 64 {
            m.clear();
        }
        m.insert(key, img.clone());
    });
    Ok(img)
}

/// 只问尺寸（给 cmo.image_size / 布局用）
pub fn size_of(path: &str) -> Result<(i32, i32), String> {
    let img = load(path)?;
    Ok((img.w, img.h))
}

fn load_uncached(p: &Path) -> Result<Img, String> {
    let ext = p
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if ext == "svg" {
        let text = std::fs::read_to_string(p).map_err(|e| format!("读 SVG 失败：{e}"))?;
        return svg::render(&text);
    }
    decode_with_ffmpeg(p)
}

/* ───────────────────── ffmpeg 解位图 ───────────────────── */

fn sibling(tool: &str) -> Option<PathBuf> {
    let ff = crate::gfx::ffmpeg_path()?;
    let p = ff.with_file_name(tool);
    if p.exists() {
        return Some(p);
    }
    None
}

fn probe_size(p: &Path) -> Option<(i32, i32)> {
    // 有 ffprobe 就用它，没有就从 ffmpeg 的 stderr 里抠 "1920x1080"
    if let Some(probe) = sibling("ffprobe.exe") {
        let out = Command::new(probe)
            .args([
                "-v",
                "error",
                "-select_streams",
                "v:0",
                "-show_entries",
                "stream=width,height",
                "-of",
                "csv=p=0",
            ])
            .arg(p)
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&out.stdout);
        let line = text.lines().next()?.trim();
        let mut it = line.split(',');
        let w = it.next()?.trim().parse::<i32>().ok()?;
        let h = it.next()?.trim().parse::<i32>().ok()?;
        if w > 0 && h > 0 {
            return Some((w, h));
        }
    }
    let ff = crate::gfx::ffmpeg_path()?;
    let out = Command::new(ff).arg("-i").arg(p).output().ok()?;
    let text = String::from_utf8_lossy(&out.stderr).to_string();
    for line in text.lines() {
        if !line.contains("Video:") {
            continue;
        }
        for tok in line.split(|c: char| c == ',' || c == ' ') {
            let t = tok.trim();
            if let Some((a, b)) = t.split_once('x') {
                if let (Ok(w), Ok(h)) = (a.parse::<i32>(), b.parse::<i32>()) {
                    if w >= 8 && h >= 8 && w < 20000 && h < 20000 {
                        return Some((w, h));
                    }
                }
            }
        }
    }
    None
}

fn decode_with_ffmpeg(p: &Path) -> Result<Img, String> {
    let ff = crate::gfx::ffmpeg_path().ok_or_else(|| {
        "找不到 ffmpeg.exe：图片解码要用它（放进 Copper 环境的 bin 目录，或设置 COPPER_FFMPEG）"
            .to_string()
    })?;
    let (w, h) = probe_size(p).ok_or_else(|| {
        format!(
            "认不出这张图的尺寸：{}（支持 png / jpg / webp / gif / bmp / svg）",
            p.to_string_lossy()
        )
    })?;
    let out = Command::new(&ff)
        .args(["-v", "error", "-i"])
        .arg(p)
        .args(["-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "bgra", "-"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("调用 ffmpeg 解码图片失败：{e}"))?;
    let want = (w as usize) * (h as usize) * 4;
    if out.stdout.len() < want {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "解码 {} 失败（{} 字节，应为 {}）：{}",
            p.to_string_lossy(),
            out.stdout.len(),
            want,
            err.trim()
        ));
    }
    // ffmpeg 对不带透明通道的格式会把 alpha 全给 0，那就统一刷成 255；
    // 带透明通道的（png/webp/apng）保留原值，贴图时才透得出底色
    let mut px = out.stdout[..want].to_vec();
    if !px.chunks(4).any(|p| p.get(3).copied().unwrap_or(0) != 0) {
        for i in (3..px.len()).step_by(4) {
            px[i] = 255;
        }
    }
    Ok(Img { w, h, px })
}

/* ═════════════════ 迷你 SVG 光栅器 ═════════════════
 * 目标：图标、插画、logo 这类常见 SVG 能直接进片子。
 * 支持：width/height/viewBox、g、rect、circle、ellipse、line、polyline、polygon、path、
 *      transform（translate/scale/rotate/matrix/skew）、fill/stroke/stroke-width、
 *      opacity/fill-opacity/stroke-opacity、线性/径向渐变（取平均色）、style="fill:…"。
 * 不支持：滤镜、蒙版、clipPath、文字、图案、外部引用（遇到就跳过，不报错）。
 * 抗锯齿用 2× 超采样再降采样（图标尺寸，代价可接受）。
 */

mod svg {
    use super::Img;

    type M = [f64; 6]; // a b c d e f
    const ID: M = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

    fn mul(a: M, b: M) -> M {
        [
            a[0] * b[0] + a[2] * b[1],
            a[1] * b[0] + a[3] * b[1],
            a[0] * b[2] + a[2] * b[3],
            a[1] * b[2] + a[3] * b[3],
            a[0] * b[4] + a[2] * b[5] + a[4],
            a[1] * b[4] + a[3] * b[5] + a[5],
        ]
    }

    fn ap(m: M, x: f64, y: f64) -> (f64, f64) {
        (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
    }

    #[derive(Clone, Debug)]
    struct Node {
        tag: String,
        attrs: Vec<(String, String)>,
        kids: Vec<Node>,
    }

    impl Node {
        fn a(&self, k: &str) -> Option<&str> {
            self.attrs
                .iter()
                .find(|(n, _)| n == k)
                .map(|(_, v)| v.as_str())
        }
        fn num(&self, k: &str) -> Option<f64> {
            self.a(k).and_then(parse_len)
        }
        /// style="fill:#f00;stroke:none" 也要认
        fn style(&self, k: &str) -> Option<String> {
            let st = self.a("style")?;
            for part in st.split(';') {
                let (n, v) = part.split_once(':')?;
                if n.trim() == k {
                    return Some(v.trim().to_string());
                }
            }
            None
        }
        fn prop(&self, k: &str) -> Option<String> {
            self.a(k)
                .map(|s| s.to_string())
                .or_else(|| self.style(k))
        }
    }

    fn parse_len(s: &str) -> Option<f64> {
        let t = s.trim();
        let cut = t
            .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+' || c == 'e' || c == 'E'))
            .unwrap_or(t.len());
        t[..cut].parse::<f64>().ok()
    }

    fn parse_nums(s: &str) -> Vec<f64> {
        let mut out = Vec::new();
        let b: Vec<char> = s.chars().collect();
        let mut i = 0usize;
        while i < b.len() {
            while i < b.len() && (b[i].is_whitespace() || b[i] == ',') {
                i += 1;
            }
            if i >= b.len() {
                break;
            }
            let st = i;
            if b[i] == '-' || b[i] == '+' {
                i += 1;
            }
            while i < b.len() && (b[i].is_ascii_digit() || b[i] == '.') {
                i += 1;
            }
            if i < b.len() && (b[i] == 'e' || b[i] == 'E') {
                i += 1;
                if i < b.len() && (b[i] == '-' || b[i] == '+') {
                    i += 1;
                }
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
            }
            let tok: String = b[st..i].iter().collect();
            if let Ok(v) = tok.parse::<f64>() {
                out.push(v);
            }
        }
        out
    }

    /* ── 极简 XML 解析：够读 SVG，不做命名空间/DTD ── */
    fn parse_xml(src: &str) -> Vec<Node> {
        let mut root: Vec<Node> = Vec::new();
        let mut stack: Vec<Node> = Vec::new();
        let b: Vec<char> = src.chars().collect();
        let mut i = 0usize;
        while i < b.len() {
            if b[i] != '<' {
                i += 1;
                continue;
            }
            // 注释 / 声明 / CDATA
            if src[i..].starts_with("<!--") {
                if let Some(e) = src[i..].find("-->") {
                    i += e + 3;
                    continue;
                }
                break;
            }
            if src[i..].starts_with("<?") || src[i..].starts_with("<!") {
                if let Some(e) = src[i..].find('>') {
                    i += e + 1;
                    continue;
                }
                break;
            }
            let close = src[i..].find('>').map(|e| i + e);
            let Some(end) = close else { break };
            let inner: String = b[i + 1..end].iter().collect();
            i = end + 1;
            let self_close = inner.ends_with('/');
            let body = inner.trim_end_matches('/').trim().to_string();
            if body.starts_with('/') {
                if let Some(n) = stack.pop() {
                    if let Some(p) = stack.last_mut() {
                        p.kids.push(n);
                    } else {
                        root.push(n);
                    }
                }
                continue;
            }
            // 标签名
            let name_end = body
                .find(|c: char| c.is_whitespace())
                .unwrap_or(body.len());
            let tag = body[..name_end].to_string();
            let mut attrs = Vec::new();
            let rest = &body[name_end..];
            let rb: Vec<char> = rest.chars().collect();
            let mut j = 0usize;
            while j < rb.len() {
                while j < rb.len() && (rb[j].is_whitespace() || rb[j] == '/') {
                    j += 1;
                }
                let st = j;
                while j < rb.len() && rb[j] != '=' && !rb[j].is_whitespace() {
                    j += 1;
                }
                if st >= rb.len() {
                    break;
                }
                let k: String = rb[st..j].iter().collect();
                while j < rb.len() && rb[j] != '=' && rb[j] != '"' && rb[j] != '\'' {
                    j += 1;
                }
                if j >= rb.len() {
                    break;
                }
                if rb[j] == '=' {
                    j += 1;
                    while j < rb.len() && rb[j].is_whitespace() {
                        j += 1;
                    }
                    if j < rb.len() && (rb[j] == '"' || rb[j] == '\'') {
                        let q = rb[j];
                        j += 1;
                        let vs = j;
                        while j < rb.len() && rb[j] != q {
                            j += 1;
                        }
                        let v: String = rb[vs..j].iter().collect();
                        j += 1;
                        attrs.push((k, v));
                    }
                }
            }
            let node = Node { tag, attrs, kids: Vec::new() };
            if self_close {
                if let Some(p) = stack.last_mut() {
                    p.kids.push(node);
                } else {
                    root.push(node);
                }
            } else if node.tag == "svg" && stack.is_empty() {
                // svg 根自己留着，子节点往它里面塞
                stack.push(node);
            } else {
                stack.push(node);
            }
        }
        while let Some(n) = stack.pop() {
            if let Some(p) = stack.last_mut() {
                p.kids.push(n);
            } else {
                root.push(n);
            }
        }
        root
    }

    /* ── 颜色 ── */
    fn color_of(s: &str) -> Option<(u8, u8, u8, u8)> {
        let t = s.trim().to_lowercase();
        if t.is_empty() || t == "none" || t == "transparent" {
            return None;
        }
        if let Some(h) = t.strip_prefix('#') {
            let hx: Vec<char> = h.chars().collect();
            let d = |c: char| c.to_digit(16).unwrap_or(0) as u8;
            return match hx.len() {
                3 => Some((d(hx[0]) * 17, d(hx[1]) * 17, d(hx[2]) * 17, 255)),
                4 => Some((d(hx[0]) * 17, d(hx[1]) * 17, d(hx[2]) * 17, d(hx[3]) * 17)),
                6 => Some((d(hx[0]) * 16 + d(hx[1]), d(hx[2]) * 16 + d(hx[3]), d(hx[4]) * 16 + d(hx[5]), 255)),
                8 => Some((
                    d(hx[0]) * 16 + d(hx[1]),
                    d(hx[2]) * 16 + d(hx[3]),
                    d(hx[4]) * 16 + d(hx[5]),
                    d(hx[6]) * 16 + d(hx[7]),
                )),
                _ => None,
            };
        }
        if let Some(rest) = t.strip_prefix("rgb") {
            let inner = rest
                .trim_start_matches('a')
                .trim_start_matches('(')
                .trim_end_matches(')')
                .to_string();
            let n = parse_nums(&inner);
            if n.len() >= 3 {
                let a = if n.len() >= 4 { (n[3] * 255.0) as u8 } else { 255 };
                return Some((n[0] as u8, n[1] as u8, n[2] as u8, a));
            }
            return None;
        }
        let named = match t.as_str() {
            "black" => (0, 0, 0),
            "white" => (255, 255, 255),
            "red" => (255, 0, 0),
            "green" => (0, 128, 0),
            "blue" => (0, 0, 255),
            "yellow" => (255, 255, 0),
            "orange" => (255, 165, 0),
            "gray" | "grey" => (128, 128, 128),
            "silver" => (192, 192, 192),
            "purple" => (128, 0, 128),
            "pink" => (255, 192, 203),
            _ => return None,
        };
        Some((named.0, named.1, named.2, 255))
    }

    /* ── 绘图上下文 ── */
    struct Ctx {
        w: i32,
        h: i32,
        ss: i32, // 超采样倍数
        unit: f64, // viewBox 单位 → 输出像素（算线宽用）
        px: Vec<u8>,
        grads: Vec<(String, (u8, u8, u8, u8))>,
    }

    #[derive(Clone)]
    struct Style {
        fill: Option<(u8, u8, u8, u8)>,
        stroke: Option<(u8, u8, u8, u8)>,
        sw: f64,
        op: f64,
    }

    impl Ctx {
        fn blend(&mut self, x: i32, y: i32, c: (u8, u8, u8, u8), a: f64) {
            if x < 0 || y < 0 || x >= self.w || y >= self.h || a <= 0.0 {
                return;
            }
            let i = ((y * self.w + x) * 4) as usize;
            let src = [c.2, c.1, c.0]; // BGR
            let sa = (a * (c.3 as f64 / 255.0)).clamp(0.0, 1.0);
            for k in 0..3 {
                let d = self.px[i + k] as f64;
                self.px[i + k] = (d * (1.0 - sa) + src[k] as f64 * sa).round() as u8;
            }
            let da = self.px[i + 3] as f64 / 255.0;
            let oa = sa + da * (1.0 - sa);
            self.px[i + 3] = (oa * 255.0).round() as u8;
        }

        /// 扫描线填充一堆多边形（nonzero 环绕规则）
        fn fill_polys(&mut self, polys: &[Vec<(f64, f64)>], color: (u8, u8, u8, u8), alpha: f64) {
            if polys.is_empty() {
                return;
            }
            let (mut ymin, mut ymax) = (f64::MAX, f64::MIN);
            for p in polys {
                for &(_, y) in p {
                    ymin = ymin.min(y);
                    ymax = ymax.max(y);
                }
            }
            let y0 = (ymin.floor() as i32).max(0);
            let y1 = (ymax.ceil() as i32).min(self.h - 1);
            let mut xs: Vec<(f64, i32)> = Vec::new();
            for y in y0..=y1 {
                let sy = y as f64 + 0.5;
                xs.clear();
                for p in polys {
                    let n = p.len();
                    if n < 3 {
                        continue;
                    }
                    for k in 0..n {
                        let (x1, y1p) = p[k];
                        let (x2, y2p) = p[(k + 1) % n];
                        if (y1p <= sy && y2p > sy) || (y2p <= sy && y1p > sy) {
                            let t = (sy - y1p) / (y2p - y1p);
                            let x = x1 + (x2 - x1) * t;
                            let dir = if y2p > y1p { 1 } else { -1 };
                            xs.push((x, dir));
                        }
                    }
                }
                if xs.len() < 2 {
                    continue;
                }
                xs.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
                let mut wind = 0;
                let mut span_start = 0.0f64;
                for (x, dir) in xs.iter() {
                    let was = wind;
                    wind += *dir;
                    if was == 0 && wind != 0 {
                        span_start = *x;
                    } else if was != 0 && wind == 0 {
                        let a = span_start.max(0.0);
                        let b = x.min(self.w as f64);
                        let mut xi = a.floor() as i32;
                        while (xi as f64) < b {
                            let cov = ((b.min(xi as f64 + 1.0) - (xi as f64).max(a)).max(0.0)).min(1.0);
                            if cov > 0.0 {
                                self.blend(xi, y, color, alpha * cov);
                            }
                            xi += 1;
                        }
                    }
                }
            }
        }
    }

    /* ── path 解析：命令 → 多段折线 ── */
    fn flatten_path(d: &str, m: M, ss: f64) -> Vec<Vec<(f64, f64)>> {
        let b: Vec<char> = d.chars().collect();
        let mut i = 0usize;
        let nums_at = |i: &mut usize| -> Option<f64> {
            while *i < b.len() && (b[*i].is_whitespace() || b[*i] == ',') {
                *i += 1;
            }
            let st = *i;
            if *i < b.len() && (b[*i] == '-' || b[*i] == '+') {
                *i += 1;
            }
            while *i < b.len() && (b[*i].is_ascii_digit() || b[*i] == '.') {
                *i += 1;
            }
            if *i < b.len() && (b[*i] == 'e' || b[*i] == 'E') {
                *i += 1;
                if *i < b.len() && (b[*i] == '-' || b[*i] == '+') {
                    *i += 1;
                }
                while *i < b.len() && b[*i].is_ascii_digit() {
                    *i += 1;
                }
            }
            let t: String = b[st..*i].iter().collect();
            t.parse::<f64>().ok()
        };

        let mut out: Vec<Vec<(f64, f64)>> = Vec::new();
        let mut cur: Vec<(f64, f64)> = Vec::new();
        let mut cx = 0.0;
        let mut cy = 0.0;
        let (mut sx, mut sy) = (0.0, 0.0);
        let mut last_ctrl: Option<(f64, f64)> = None;
        let mut cmd = 'M';


        macro_rules! cubic_to {
            ($x1:expr, $y1:expr, $x2:expr, $y2:expr, $x3:expr, $y3:expr) => {{
                // 起点和三个控制点都是用户坐标，先在用户空间插值，最后统一变换一次
                let p0 = (cx, cy);
                let steps = 16;
                for k in 1..=steps {
                    let t = k as f64 / steps as f64;
                    let mt = 1.0 - t;
                    let x = mt * mt * mt * p0.0
                        + 3.0 * mt * mt * t * $x1
                        + 3.0 * mt * t * t * $x2
                        + t * t * t * $x3;
                    let y = mt * mt * mt * p0.1
                        + 3.0 * mt * mt * t * $y1
                        + 3.0 * mt * t * t * $y2
                        + t * t * t * $y3;
                    let (px, py) = ap(m, x, y);
                    cur.push((px * ss, py * ss));
                }
            }};
        }

        while i < b.len() {
            while i < b.len() && (b[i].is_whitespace() || b[i] == ',') {
                i += 1;
            }
            if i >= b.len() {
                break;
            }
            let ch = b[i];
            if ch.is_ascii_alphabetic() {
                cmd = ch;
                i += 1;
            }
            let rel = cmd.is_ascii_lowercase();
            let (ox, oy) = if rel { (cx, cy) } else { (0.0, 0.0) };
            match cmd.to_ascii_uppercase() {
                'M' => {
                    let Some(x) = nums_at(&mut i) else { break };
                    let Some(y) = nums_at(&mut i) else { break };
                    if !cur.is_empty() {
                        out.push(std::mem::take(&mut cur));
                    }
                    cx = ox + x;
                    cy = oy + y;
                    sx = cx;
                    sy = cy;
                    let (px, py) = ap(m, cx, cy);
                    cur.push((px * ss, py * ss));
                    // 后续坐标按 L 处理
                    cmd = if rel { 'l' } else { 'L' };
                    last_ctrl = None;
                }
                'L' => {
                    let Some(x) = nums_at(&mut i) else { break };
                    let Some(y) = nums_at(&mut i) else { break };
                    cx = ox + x;
                    cy = oy + y;
                    let (px, py) = ap(m, cx, cy);
                    cur.push((px * ss, py * ss));
                    last_ctrl = None;
                }
                'H' => {
                    let Some(x) = nums_at(&mut i) else { break };
                    cx = ox + x;
                    let (px, py) = ap(m, cx, cy);
                    cur.push((px * ss, py * ss));
                    last_ctrl = None;
                }
                'V' => {
                    let Some(y) = nums_at(&mut i) else { break };
                    cy = oy + y;
                    let (px, py) = ap(m, cx, cy);
                    cur.push((px * ss, py * ss));
                    last_ctrl = None;
                }
                'C' => {
                    let Some(x1) = nums_at(&mut i) else { break };
                    let Some(y1) = nums_at(&mut i) else { break };
                    let Some(x2) = nums_at(&mut i) else { break };
                    let Some(y2) = nums_at(&mut i) else { break };
                    let Some(x3) = nums_at(&mut i) else { break };
                    let Some(y3) = nums_at(&mut i) else { break };
                    cubic_to!(ox + x1, oy + y1, ox + x2, oy + y2, ox + x3, oy + y3);
                    last_ctrl = Some((ox + x2, oy + y2));
                    cx = ox + x3;
                    cy = oy + y3;
                }
                'S' => {
                    let Some(x2) = nums_at(&mut i) else { break };
                    let Some(y2) = nums_at(&mut i) else { break };
                    let Some(x3) = nums_at(&mut i) else { break };
                    let Some(y3) = nums_at(&mut i) else { break };
                    let (r1x, r1y) = match last_ctrl {
                        Some((lx, ly)) => (2.0 * cx - lx, 2.0 * cy - ly),
                        None => (cx, cy),
                    };
                    cubic_to!(r1x, r1y, ox + x2, oy + y2, ox + x3, oy + y3);
                    last_ctrl = Some((ox + x2, oy + y2));
                    cx = ox + x3;
                    cy = oy + y3;
                }
                'Q' => {
                    let Some(x1) = nums_at(&mut i) else { break };
                    let Some(y1) = nums_at(&mut i) else { break };
                    let Some(x2) = nums_at(&mut i) else { break };
                    let Some(y2) = nums_at(&mut i) else { break };
                    let (qx, qy) = (ox + x1, oy + y1);
                    let (ex, ey) = (ox + x2, oy + y2);
                    let (p0x, p0y) = (cx, cy);
                    let steps = 16;
                    for k in 1..=steps {
                        let t = k as f64 / steps as f64;
                        let mt = 1.0 - t;
                        let x = mt * mt * p0x + 2.0 * mt * t * qx + t * t * ex;
                        let y = mt * mt * p0y + 2.0 * mt * t * qy + t * t * ey;
                        let (px, py) = ap(m, x, y);
                        cur.push((px * ss, py * ss));
                    }
                    last_ctrl = Some((ox + x1, oy + y1));
                    cx = ox + x2;
                    cy = oy + y2;
                }
                'T' => {
                    let Some(x2) = nums_at(&mut i) else { break };
                    let Some(y2) = nums_at(&mut i) else { break };
                    let (qx, qy) = match last_ctrl {
                        Some((lx, ly)) => (2.0 * cx - lx, 2.0 * cy - ly),
                        None => (cx, cy),
                    };
                    let (qqx, qqy) = (qx, qy);
                    let (ex, ey) = (ox + x2, oy + y2);
                    let (p0x, p0y) = (cx, cy);
                    let steps = 16;
                    for k in 1..=steps {
                        let t = k as f64 / steps as f64;
                        let mt = 1.0 - t;
                        let x = mt * mt * p0x + 2.0 * mt * t * qqx + t * t * ex;
                        let y = mt * mt * p0y + 2.0 * mt * t * qqy + t * t * ey;
                        let (px, py) = ap(m, x, y);
                        cur.push((px * ss, py * ss));
                    }
                    last_ctrl = Some((qx, qy));
                    cx = ox + x2;
                    cy = oy + y2;
                }
                'A' => {
                    // 椭圆弧：采样近似（图标里的圆角基本都是弧）
                    let Some(rx) = nums_at(&mut i) else { break };
                    let Some(ry) = nums_at(&mut i) else { break };
                    let Some(rot) = nums_at(&mut i) else { break };
                    let Some(large) = nums_at(&mut i) else { break };
                    let Some(sweep) = nums_at(&mut i) else { break };
                    let Some(x) = nums_at(&mut i) else { break };
                    let Some(y) = nums_at(&mut i) else { break };
                    let x2 = ox + x;
                    let y2 = oy + y;
                    arc_points(&mut cur, (cx, cy), (rx.abs(), ry.abs()), rot, large != 0.0, sweep != 0.0, (x2, y2), m, ss);
                    cx = x2;
                    cy = y2;
                    last_ctrl = None;
                }
                'Z' => {
                    if !cur.is_empty() {
                        let first = cur[0];
                        cur.push(first);
                        out.push(std::mem::take(&mut cur));
                    }
                    cx = sx;
                    cy = sy;
                    last_ctrl = None;
                    // Z 之后如果还有坐标，从起点继续
                    let (px, py) = ap(m, cx, cy);
                    cur.push((px * ss, py * ss));
                }
                _ => {
                    // 不认识的命令：跳过它后面的数字，别死循环
                    let _ = nums_at(&mut i);
                }
            }
        }
        if cur.len() > 1 {
            out.push(cur);
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn arc_points(
        cur: &mut Vec<(f64, f64)>,
        p0: (f64, f64),
        r: (f64, f64),
        rot_deg: f64,
        large: bool,
        sweep: bool,
        p1: (f64, f64),
        m: M,
        ss: f64,
    ) {
        let (rx, ry) = (r.0.max(1e-6), r.1.max(1e-6));
        let phi = rot_deg.to_radians();
        let (sin_p, cos_p) = phi.sin_cos();
        let dx = (p0.0 - p1.0) / 2.0;
        let dy = (p0.1 - p1.1) / 2.0;
        let x1 = cos_p * dx + sin_p * dy;
        let y1 = -sin_p * dx + cos_p * dy;
        let lam = (x1 * x1) / (rx * rx) + (y1 * y1) / (ry * ry);
        let (rx, ry) = if lam > 1.0 {
            (rx * lam.sqrt(), ry * lam.sqrt())
        } else {
            (rx, ry)
        };
        let sign = if large != sweep { 1.0 } else { -1.0 };
        let num = (rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1).max(0.0);
        let den = rx * rx * y1 * y1 + ry * ry * x1 * x1;
        let coef = if den <= 1e-12 { 0.0 } else { sign * (num / den).sqrt() };
        let cxp = coef * (rx * y1 / ry);
        let cyp = coef * (-ry * x1 / rx);
        let cx = cos_p * cxp - sin_p * cyp + (p0.0 + p1.0) / 2.0;
        let cy = sin_p * cxp + cos_p * cyp + (p0.1 + p1.1) / 2.0;
        let ang = |ux: f64, uy: f64, vx: f64, vy: f64| -> f64 {
            let dot = ux * vx + uy * vy;
            let len = (ux * ux + uy * uy).sqrt() * (vx * vx + vy * vy).sqrt();
            let mut a = if len <= 1e-12 { 0.0 } else { (dot / len).clamp(-1.0, 1.0).acos() };
            if ux * vy - uy * vx < 0.0 {
                a = -a;
            }
            a
        };
        let ux = (x1 - cxp) / rx;
        let uy = (y1 - cyp) / ry;
        let vx = (-x1 - cxp) / rx;
        let vy = (-y1 - cyp) / ry;
        let theta1 = ang(1.0, 0.0, ux, uy);
        let mut dtheta = ang(ux, uy, vx, vy);
        if !sweep && dtheta > 0.0 {
            dtheta -= std::f64::consts::TAU;
        } else if sweep && dtheta < 0.0 {
            dtheta += std::f64::consts::TAU;
        }
        let steps = ((dtheta.abs() / 0.15).ceil() as i32).clamp(6, 96);
        for k in 1..=steps {
            let t = theta1 + dtheta * (k as f64 / steps as f64);
            let (st, ct) = t.sin_cos();
            let x = cx + rx * ct * cos_p - ry * st * sin_p;
            let y = cy + rx * ct * sin_p + ry * st * cos_p;
            let (px, py) = ap(m, x, y);
            cur.push((px * ss, py * ss));
        }
    }

    fn transform_of(s: &str) -> M {
        let mut m = ID;
        let mut i = 0usize;
        let b: Vec<char> = s.chars().collect();
        while i < b.len() {
            while i < b.len() && (b[i].is_whitespace() || b[i] == ',') {
                i += 1;
            }
            let st = i;
            while i < b.len() && (b[i].is_ascii_alphabetic()) {
                i += 1;
            }
            if st == i {
                break;
            }
            let name: String = b[st..i].iter().collect();
            while i < b.len() && b[i] != '(' {
                i += 1;
            }
            if i >= b.len() {
                break;
            }
            let vs = i + 1;
            while i < b.len() && b[i] != ')' {
                i += 1;
            }
            let args: String = b[vs..i.min(b.len())].iter().collect();
            i += 1;
            let n = parse_nums(&args);
            let t = match name.as_str() {
                "translate" => {
                    let tx = n.first().copied().unwrap_or(0.0);
                    let ty = n.get(1).copied().unwrap_or(0.0);
                    [1.0, 0.0, 0.0, 1.0, tx, ty]
                }
                "scale" => {
                    let sx = n.first().copied().unwrap_or(1.0);
                    let sy = n.get(1).copied().unwrap_or(sx);
                    [sx, 0.0, 0.0, sy, 0.0, 0.0]
                }
                "rotate" => {
                    let a = n.first().copied().unwrap_or(0.0).to_radians();
                    let (sn, cs) = a.sin_cos();
                    let r = [cs, sn, -sn, cs, 0.0, 0.0];
                    if n.len() >= 3 {
                        let cx = n[1];
                        let cy = n[2];
                        mul(mul([1.0, 0.0, 0.0, 1.0, cx, cy], r), [1.0, 0.0, 0.0, 1.0, -cx, -cy])
                    } else {
                        r
                    }
                }
                "matrix" => {
                    let g = |k: usize, d: f64| n.get(k).copied().unwrap_or(d);
                    [g(0, 1.0), g(1, 0.0), g(2, 0.0), g(3, 1.0), g(4, 0.0), g(5, 0.0)]
                }
                "skewX" => {
                    let a = n.first().copied().unwrap_or(0.0).to_radians().tan();
                    [1.0, 0.0, a, 1.0, 0.0, 0.0]
                }
                "skewY" => {
                    let a = n.first().copied().unwrap_or(0.0).to_radians().tan();
                    [1.0, a, 0.0, 1.0, 0.0, 0.0]
                }
                _ => ID,
            };
            m = mul(m, t);
        }
        m
    }

    fn poly_points(s: &str) -> Vec<(f64, f64)> {
        let n = parse_nums(s);
        let mut out = Vec::new();
        let mut i = 0;
        while i + 1 < n.len() {
            out.push((n[i], n[i + 1]));
            i += 2;
        }
        out
    }

    fn circle_poly(cx: f64, cy: f64, rx: f64, ry: f64) -> Vec<(f64, f64)> {
        let steps = 48;
        let mut out = Vec::with_capacity(steps);
        for k in 0..steps {
            let t = std::f64::consts::TAU * k as f64 / steps as f64;
            out.push((cx + rx * t.cos(), cy + ry * t.sin()));
        }
        out
    }

    fn stroke_polys(polys: &[Vec<(f64, f64)>], w: f64) -> Vec<Vec<(f64, f64)>> {
        let hw = (w / 2.0).max(0.35);
        let mut out = Vec::new();
        for p in polys {
            for k in 0..p.len().saturating_sub(1) {
                let (x1, y1) = p[k];
                let (x2, y2) = p[k + 1];
                let dx = x2 - x1;
                let dy = y2 - y1;
                let len = (dx * dx + dy * dy).sqrt();
                if len < 1e-9 {
                    continue;
                }
                let (nx, ny) = (-dy / len * hw, dx / len * hw);
                out.push(vec![
                    (x1 + nx, y1 + ny),
                    (x2 + nx, y2 + ny),
                    (x2 - nx, y2 - ny),
                    (x1 - nx, y1 - ny),
                ]);
                // 拐点补一个圆，线宽接缝才不缺口
                out.push(circle_poly(x2, y2, hw, hw));
            }
        }
        out
    }

    fn style_of(n: &Node, parent: &Style, grads: &[(String, (u8, u8, u8, u8))]) -> Style {
        let mut s = parent.clone();
        let resolve = |v: &str| -> Option<(u8, u8, u8, u8)> {
            if let Some(id) = v.trim().strip_prefix("url(#") {
                let id = id.trim_end_matches(')');
                return grads
                    .iter()
                    .find(|(gid, _)| gid == id)
                    .map(|(_, c)| *c);
            }
            color_of(v)
        };
        if let Some(v) = n.prop("fill") {
            s.fill = resolve(&v);
        } else if n.tag == "svg" {
            // 没写就用默认黑
        }
        if let Some(v) = n.prop("stroke") {
            s.stroke = resolve(&v);
        }
        if let Some(v) = n.prop("stroke-width") {
            if let Some(x) = parse_len(&v) {
                s.sw = x.max(0.0);
            }
        }
        if let Some(v) = n.prop("opacity") {
            if let Some(x) = parse_len(&v) {
                s.op *= x.clamp(0.0, 1.0);
            }
        }
        if let Some(v) = n.prop("fill-opacity") {
            if let Some(x) = parse_len(&v) {
                if let Some((r, g, b, a)) = s.fill {
                    s.fill = Some((r, g, b, ((a as f64) * x.clamp(0.0, 1.0)) as u8));
                }
            }
        }
        s
    }

    fn walk(ctx: &mut Ctx, n: &Node, m: M, parent: &Style) {
        let mut m = m;
        if let Some(t) = n.a("transform") {
            m = mul(m, transform_of(t));
        }
        let st = style_of(n, parent, &ctx.grads);
        let ss = ctx.ss as f64;
        // 线宽是以 viewBox 单位写的，换算成设备像素要乘「输出缩放 × 超采样」
        let unit = (ctx.unit * ss).max(0.0001);
        match n.tag.as_str() {
            "g" | "svg" | "a" | "symbol" => {
                for k in &n.kids {
                    walk(ctx, k, m, &st);
                }
            }
            "rect" => {
                let x = n.num("x").unwrap_or(0.0);
                let y = n.num("y").unwrap_or(0.0);
                let w = n.num("width").unwrap_or(0.0);
                let h = n.num("height").unwrap_or(0.0);
                if w <= 0.0 || h <= 0.0 {
                    return;
                }
                let r = n
                    .num("rx")
                    .filter(|v| *v > 0.0)
                    .or_else(|| n.num("ry"))
                    .unwrap_or(0.0)
                    .min(w / 2.0)
                    .min(h / 2.0);
                let mut poly: Vec<(f64, f64)> = Vec::new();
                let pt = |x: f64, y: f64| {
                    let (px, py) = ap(m, x, y);
                    (px * ss, py * ss)
                };
                if r <= 0.01 {
                    poly.push(pt(x, y));
                    poly.push(pt(x + w, y));
                    poly.push(pt(x + w, y + h));
                    poly.push(pt(x, y + h));
                } else {
                    // 四角各画 90° 圆弧：左上从 180° 走到 270°，顺时针一圈
                    let corners = [
                        (180.0, x + r, y + r),
                        (270.0, x + w - r, y + r),
                        (0.0, x + w - r, y + h - r),
                        (90.0, x + r, y + h - r),
                    ];
                    for (a0, ccx, ccy) in corners {
                        for k in 0..=6 {
                            let t = (a0 + 90.0 * k as f64 / 6.0).to_radians();
                            let px = ccx + r * t.cos();
                            let py = ccy + r * t.sin();
                            poly.push(pt(px, py));
                        }
                    }
                }
                ctx.fill_polys(&[poly.clone()], st.fill.unwrap_or((0, 0, 0, 255)), st.op);
                if let Some(sc) = st.stroke {
                    if st.sw > 0.0 {
                        let pts: Vec<Vec<(f64, f64)>> = vec![poly.clone()];
                        let sp = stroke_polys(&pts, st.sw * unit);
                        ctx.fill_polys(&sp, sc, st.op);
                    }
                }
            }
            "circle" => {
                let cx = n.num("cx").unwrap_or(0.0);
                let cy = n.num("cy").unwrap_or(0.0);
                let r = n.num("r").unwrap_or(0.0);
                if r > 0.0 {
                    let poly = circle_poly(cx, cy, r, r)
                        .into_iter()
                        .map(|(x, y)| {
                            let (px, py) = ap(m, x, y);
                            (px * ss, py * ss)
                        })
                        .collect::<Vec<_>>();
                    ctx.fill_polys(&[poly.clone()], st.fill.unwrap_or((0, 0, 0, 255)), st.op);
                    if let Some(sc) = st.stroke {
                        if st.sw > 0.0 {
                            let sp = stroke_polys(&[poly], st.sw * unit);
                            ctx.fill_polys(&sp, sc, st.op);
                        }
                    }
                }
            }
            "ellipse" => {
                let cx = n.num("cx").unwrap_or(0.0);
                let cy = n.num("cy").unwrap_or(0.0);
                let rx = n.num("rx").unwrap_or(0.0);
                let ry = n.num("ry").unwrap_or(0.0);
                if rx > 0.0 && ry > 0.0 {
                    let poly = circle_poly(cx, cy, rx, ry)
                        .into_iter()
                        .map(|(x, y)| {
                            let (px, py) = ap(m, x, y);
                            (px * ss, py * ss)
                        })
                        .collect::<Vec<_>>();
                    ctx.fill_polys(&[poly.clone()], st.fill.unwrap_or((0, 0, 0, 255)), st.op);
                    if let Some(sc) = st.stroke {
                        if st.sw > 0.0 {
                            let sp = stroke_polys(&[poly], st.sw * unit);
                            ctx.fill_polys(&sp, sc, st.op);
                        }
                    }
                }
            }
            "line" => {
                let x1 = n.num("x1").unwrap_or(0.0);
                let y1 = n.num("y1").unwrap_or(0.0);
                let x2 = n.num("x2").unwrap_or(0.0);
                let y2 = n.num("y2").unwrap_or(0.0);
                let (p1x, p1y) = ap(m, x1, y1);
                let (p2x, p2y) = ap(m, x2, y2);
                let seg = vec![vec![(p1x * ss, p1y * ss), (p2x * ss, p2y * ss)]];
                let sc = st.stroke.or(st.fill).unwrap_or((0, 0, 0, 255));
                let w = if st.sw > 0.0 { st.sw } else { 1.0 };
                let sp = stroke_polys(&seg, w * ss);
                ctx.fill_polys(&sp, sc, st.op);
            }
            "polyline" | "polygon" => {
                let Some(v) = n.a("points") else { return };
                let mut poly: Vec<(f64, f64)> = poly_points(v)
                    .into_iter()
                    .map(|(x, y)| {
                        let (px, py) = ap(m, x, y);
                        (px * ss, py * ss)
                    })
                    .collect();
                if n.tag == "polygon" && poly.len() > 2 {
                    poly.push(poly[0]);
                }
                if n.tag == "polygon" {
                    ctx.fill_polys(&[poly.clone()], st.fill.unwrap_or((0, 0, 0, 255)), st.op);
                }
                if let Some(sc) = st.stroke {
                    if st.sw > 0.0 {
                        let sp = stroke_polys(&[poly], st.sw * unit);
                        ctx.fill_polys(&sp, sc, st.op);
                    }
                }
            }
            "path" => {
                let Some(d) = n.a("d") else { return };
                let polys = flatten_path(d, m, ss);
                if polys.is_empty() {
                    return;
                }
                if let Some(fc) = st.fill {
                    ctx.fill_polys(&polys, fc, st.op);
                }
                if let Some(sc) = st.stroke {
                    if st.sw > 0.0 {
                        let sp = stroke_polys(&polys, st.sw * unit);
                        ctx.fill_polys(&sp, sc, st.op);
                    }
                }
            }
            _ => {}
        }
    }

    fn collect_grads(n: &Node, out: &mut Vec<(String, (u8, u8, u8, u8))>) {
        if n.tag == "linearGradient" || n.tag == "radialGradient" {
            if let Some(id) = n.a("id") {
                let mut stops: Vec<(u8, u8, u8, u8)> = Vec::new();
                for k in &n.kids {
                    if k.tag != "stop" {
                        continue;
                    }
                    let c = k
                        .prop("stop-color")
                        .and_then(|v| color_of(&v))
                        .unwrap_or((0, 0, 0, 255));
                    let a = k
                        .prop("stop-opacity")
                        .and_then(|v| parse_len(&v))
                        .unwrap_or(1.0);
                    stops.push((c.0, c.1, c.2, ((c.3 as f64) * a.clamp(0.0, 1.0)) as u8));
                }
                if !stops.is_empty() {
                    let n2 = stops.len() as u32;
                    let avg = (
                        (stops.iter().map(|c| c.0 as u32).sum::<u32>() / n2) as u8,
                        (stops.iter().map(|c| c.1 as u32).sum::<u32>() / n2) as u8,
                        (stops.iter().map(|c| c.2 as u32).sum::<u32>() / n2) as u8,
                        255,
                    );
                    out.push((id.to_string(), avg));
                }
            }
        }
        for k in &n.kids {
            collect_grads(k, out);
        }
    }

    pub fn render(src: &str) -> Result<Img, String> {
        let roots = parse_xml(src);
        let svg = roots
            .iter()
            .find(|n| n.tag == "svg")
            .ok_or_else(|| "不是合法的 SVG：找不到 <svg> 根节点".to_string())?;
        let vb = svg.a("viewBox").map(|s| parse_nums(s)).unwrap_or_default();
        let mut base_w = svg.num("width").unwrap_or(0.0);
        let mut base_h = svg.num("height").unwrap_or(0.0);
        if base_w <= 0.0 || base_h <= 0.0 {
            if vb.len() == 4 {
                base_w = vb[2];
                base_h = vb[3];
            } else {
                base_w = 512.0;
                base_h = 512.0;
            }
        }
        let (mut vb_x, mut vb_y) = (0.0, 0.0);
        let (mut vb_w, mut vb_h) = (base_w, base_h);
        if vb.len() == 4 && vb[2] > 0.0 && vb[3] > 0.0 {
            vb_x = vb[0];
            vb_y = vb[1];
            vb_w = vb[2];
            vb_h = vb[3];
        }
        // 输出尺寸：按自然尺寸，最长边压到 2048 以内
        let scale_cap = 2048.0 / base_w.max(base_h);
        let out_scale = scale_cap.min(1.0).max(0.02);
        let out_w = (base_w * out_scale).round().max(1.0) as i32;
        let out_h = (base_h * out_scale).round().max(1.0) as i32;
        let ss = if out_w.max(out_h) <= 900 { 2 } else { 1 };
        let w = out_w * ss;
        let h = out_h * ss;

        let mut grads = Vec::new();
        collect_grads(svg, &mut grads);

        let unit0 = (out_w as f64 / vb_w + out_h as f64 / vb_h) / 2.0;
        let mut ctx = Ctx { w, h, ss, unit: unit0, px: vec![0; (w * h * 4) as usize], grads };

        // viewBox → 设备像素：缩放 + 平移
        let sx = out_w as f64 / vb_w;
        let sy = out_h as f64 / vb_h;
        let base: M = [sx, 0.0, 0.0, sy, -vb_x * sx, -vb_y * sy];
        let root_style = Style { fill: Some((0, 0, 0, 255)), stroke: None, sw: 0.0, op: 1.0 };
        for k in &svg.kids {
            walk(&mut ctx, k, base, &root_style);
        }
        // SVG 画出来没覆盖到的地方 alpha=0，那是真透明，要保留（合成时透出背景）。
        // 只有整张图一个不透明像素都没有（说明格式本身不带 alpha）时才全刷成不透明，
        // 免得贴上去"消失"。
        if !ctx.px.chunks(4).any(|p| p.get(3).copied().unwrap_or(0) != 0) {
            for i in (3..ctx.px.len()).step_by(4) {
                ctx.px[i] = 255;
            }
        }
        // 降采样（盒式平均，颜色按 alpha 预乘处理，边缘不发灰）
        if ss == 1 {
            return Ok(Img { w, h, px: ctx.px });
        }
        let mut out = vec![0u8; (out_w * out_h * 4) as usize];
        let n = (ss * ss) as u32;
        for y in 0..out_h {
            for x in 0..out_w {
                let (mut b, mut g, mut r, mut a) = (0u32, 0u32, 0u32, 0u32);
                for dy in 0..ss {
                    for dx in 0..ss {
                        let sx2 = x * ss + dx;
                        let sy2 = y * ss + dy;
                        let i = ((sy2 * w + sx2) * 4) as usize;
                        b += ctx.px[i] as u32;
                        g += ctx.px[i + 1] as u32;
                        r += ctx.px[i + 2] as u32;
                        a += ctx.px[i + 3] as u32;
                    }
                }
                let o = ((y * out_w + x) * 4) as usize;
                out[o] = (b / n) as u8;
                out[o + 1] = (g / n) as u8;
                out[o + 2] = (r / n) as u8;
                out[o + 3] = (a / n) as u8;
            }
        }
        Ok(Img { w: out_w, h: out_h, px: out })
    }
}
