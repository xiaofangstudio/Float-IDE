//! Copper 图形底座（Windows）：窗口 + 32 位 DIB 双缓冲 + GDI 绘制 + 帧序列编码。
//!
//! 这是 CMO（Copper Motion）和 COGAME 2D 共用的那一层：
//! * 一样东西只实现一次：开窗、画矩形/圆/线/文字、读键盘、逐帧出图；
//! * CMO 在上面加时间轴和场景图层，导出 MP4 走 ffmpeg 管道；
//! * COGAME 在上面加帧循环和输入，窗口实时跑。
//!
//! 为什么是 GDI 而不是 WebView / wgpu：
//! * 系统自带，不额外带运行时，AOT 出的 exe 拷到别的机器直接能跑；
//! * 32 位 DIB 的像素就在内存里，导出视频时不需要截屏，逐帧拿到的就是画好的那一张。

#![cfg(windows)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::io::Write;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleDC, CreateDIBSection, CreateFontW, CreatePen,
    CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, Ellipse, EndPaint, FillRect, GetDC,
    GetStockObject, LineTo, MoveToEx, ReleaseDC, RoundRect, SelectObject, SetBkMode, SetTextColor,
    UpdateWindow, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, FW_BOLD, FW_NORMAL,
    HBRUSH, HDC, HFONT, HGDIOBJ, NULL_BRUSH, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_DOWN, VK_LEFT, VK_RIGHT, VK_SPACE, VK_UP};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRect, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    LoadCursorW, PeekMessageW, PostQuitMessage, RegisterClassW, ShowWindow,
    TranslateMessage, CW_USEDEFAULT, IDC_ARROW, MSG, PM_REMOVE, SW_SHOW, WM_CLOSE,
    WM_DESTROY, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_QUIT,
    WNDCLASSW, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};

/* 光标相关的几个调用 windows_sys 里路径分散，这里自己声明，跟窗口句柄一起走 */
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct PtRaw {
    x: i32,
    y: i32,
}

#[link(name = "user32")]
extern "system" {
    fn ShowCursor(b_show: i32) -> i32;
    fn SetCursorPos(x: i32, y: i32) -> i32;
    fn GetCursorPos(p: *mut PtRaw) -> i32;
    fn ScreenToClient(h: isize, p: *mut PtRaw) -> i32;
    fn ClientToScreen(h: isize, p: *mut PtRaw) -> i32;
    fn ClipCursor(r: *const [i32; 4]) -> i32;
    fn GetClientRect(h: isize, r: *mut [i32; 4]) -> i32;
}

const DT_CENTER: u32 = 0x0000_0001;
const WM_RBUTTONDOWN: u32 = 0x0204;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_MOUSEWHEEL: u32 = 0x020A;
const WM_KILLFOCUS: u32 = 0x0008;
const DT_SINGLELINE: u32 = 0x0000_0020;
const DT_CALCRECT: u32 = 0x0000_0400;

/// 一段 #rrggbb / #rgb / rgb() 文本 → COLORREF。
/// 注意：GDI 的 COLORREF 是 0x00BBGGRR（低字节是红），所以这里把 R/B 换过来，
/// 否则 #4f7cff 画出来会是橙的。
pub fn parse_color(s: &str) -> u32 {
    let t = s.trim();
    if let Some(inner) = t.strip_prefix("rgb(").or_else(|| t.strip_prefix("rgba(")) {
        let inner = inner.trim_end_matches(')');
        let parts: Vec<u32> = inner
            .split(',')
            .filter_map(|p| p.trim().parse::<f64>().ok().map(|v| v.round().clamp(0.0, 255.0) as u32))
            .collect();
        if parts.len() >= 3 {
            return (parts[2] << 16) | (parts[1] << 8) | parts[0];
        }
        return 0x00FF_FFFF;
    }
    let hex = t.strip_prefix('#').or_else(|| t.strip_prefix("0x")).unwrap_or(t);
    let v = u32::from_str_radix(hex, 16).unwrap_or(0xFFFFFF);
    let (r, g, b) = match hex.len() {
        3 => {
            let r = ((v >> 8) & 0xF) * 17;
            let g = ((v >> 4) & 0xF) * 17;
            let b = (v & 0xF) * 17;
            (r, g, b)
        }
        _ => ((v >> 16) & 0xFF, (v >> 8) & 0xFF, v & 0xFF),
    };
    (b << 16) | (g << 8) | r
}

/// 两个颜色按 t 混合（t=0 取 a，t=1 取 b）
pub fn mix(a: u32, b: u32, t: f64) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |shift: u32| -> u32 {
        let x = ((a >> shift) & 0xFF) as f64;
        let y = ((b >> shift) & 0xFF) as f64;
        ((x + (y - x) * t).round() as u32) & 0xFF
    };
    (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

/* ═════════════════════════ 画布 ═════════════════════════ */

/// 一块 32 位 BGRA 画布（top-down，和视频帧顺序一致，导出不用翻转）
pub struct Canvas {
    pub w: i32,
    pub h: i32,
    dc: HDC,
    bmp: HGDIOBJ,
    old: HGDIOBJ,
    bits: *mut u8,
    fonts: HashMap<(i32, bool), HFONT>,
}

impl Canvas {
    pub fn offscreen(w: i32, h: i32) -> Result<Canvas, String> {
        if w <= 0 || h <= 0 {
            return Err("画布尺寸必须是正数".into());
        }
        unsafe {
            let screen = GetDC(std::ptr::null_mut());
            let dc = CreateCompatibleDC(screen);
            ReleaseDC(std::ptr::null_mut(), screen);
            if dc.is_null() {
                return Err("创建绘图上下文失败".into());
            }
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bi.bmiHeader.biWidth = w;
            bi.bmiHeader.biHeight = -h; // 负数 = top-down
            bi.bmiHeader.biPlanes = 1;
            bi.bmiHeader.biBitCount = 32;
            bi.bmiHeader.biCompression = BI_RGB as u32;
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            if bmp.is_null() || bits.is_null() {
                DeleteDC(dc);
                return Err("创建位图画布失败".into());
            }
            let old = SelectObject(dc, bmp);
            Ok(Canvas { w, h, dc, bmp, old, bits: bits as *mut u8, fonts: HashMap::new() })
        }
    }

    /// 像素（BGRA），长度 = w*h*4
    pub fn pixels(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.bits, (self.w * self.h * 4) as usize) }
    }

    pub fn fill(&mut self, color: u32) {
        unsafe {
            let brush: HBRUSH = CreateSolidBrush(color);
            let r = RECT { left: 0, top: 0, right: self.w, bottom: self.h };
            FillRect(self.dc, &r, brush);
            DeleteObject(brush);
        }
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        unsafe {
            let brush: HBRUSH = CreateSolidBrush(color);
            let r = RECT { left: x, top: y, right: x + w, bottom: y + h };
            FillRect(self.dc, &r, brush);
            DeleteObject(brush);
        }
    }

    pub fn round_rect(&mut self, x: i32, y: i32, w: i32, h: i32, radius: i32, color: u32) {
        unsafe {
            let brush: HBRUSH = CreateSolidBrush(color);
            let pen = CreatePen(PS_SOLID, 0, color);
            let ob = SelectObject(self.dc, brush);
            let op = SelectObject(self.dc, pen);
            RoundRect(self.dc, x, y, x + w, y + h, radius * 2, radius * 2);
            SelectObject(self.dc, ob);
            SelectObject(self.dc, op);
            DeleteObject(brush);
            DeleteObject(pen);
        }
    }

    pub fn line(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, color: u32, width: i32) {
        unsafe {
            let pen = CreatePen(PS_SOLID, width.max(1), color);
            let op = SelectObject(self.dc, pen);
            MoveToEx(self.dc, x1, y1, std::ptr::null_mut());
            LineTo(self.dc, x2, y2);
            SelectObject(self.dc, op);
            DeleteObject(pen);
        }
    }

    pub fn circle(&mut self, cx: i32, cy: i32, r: i32, color: u32) {
        unsafe {
            let brush: HBRUSH = CreateSolidBrush(color);
            let pen = CreatePen(PS_SOLID, 0, color);
            let ob = SelectObject(self.dc, brush);
            let op = SelectObject(self.dc, pen);
            Ellipse(self.dc, cx - r, cy - r, cx + r, cy + r);
            SelectObject(self.dc, ob);
            SelectObject(self.dc, op);
            DeleteObject(brush);
            DeleteObject(pen);
        }
    }

    /// 圆环（只描边）
    pub fn ring(&mut self, cx: i32, cy: i32, r: i32, width: i32, color: u32) {
        unsafe {
            let pen = CreatePen(PS_SOLID, width.max(1), color);
            let op = SelectObject(self.dc, pen);
            let null_brush = GetStockObject(NULL_BRUSH);
            let ob = SelectObject(self.dc, null_brush);
            Ellipse(self.dc, cx - r, cy - r, cx + r, cy + r);
            SelectObject(self.dc, op);
            SelectObject(self.dc, ob);
            DeleteObject(pen);
        }
    }

    fn font(&mut self, size: i32, bold: bool) -> HFONT {
        if let Some(f) = self.fonts.get(&(size, bold)) {
            return *f;
        }
        let f = unsafe {
            CreateFontW(
                -size,
                0,
                0,
                0,
                if bold { FW_BOLD as i32 } else { FW_NORMAL as i32 },
                0,
                0,
                0,
                134, // GB2312_CHARSET：中文不乱码
                0,
                0,
                5, // CLEARTYPE_QUALITY
                0,
                wide("Microsoft YaHei").as_ptr(),
            )
        };
        self.fonts.insert((size, bold), f);
        f
    }

    /// 左对齐文字
    pub fn text(&mut self, s: &str, x: i32, y: i32, size: i32, color: u32, bold: bool) {
        let wtext = wide(s);
        unsafe {
            let font = self.font(size, bold);
            let of = SelectObject(self.dc, font);
            SetBkMode(self.dc, TRANSPARENT as i32);
            SetTextColor(self.dc, color);
            let mut r = RECT { left: x, top: y, right: self.w, bottom: self.h };
            DrawTextW(self.dc, wtext.as_ptr(), -1, &mut r, DT_SINGLELINE);
            SelectObject(self.dc, of);
        }
    }

    /// 水平居中文字（cx 是中心）
    pub fn text_center(&mut self, s: &str, cx: i32, y: i32, size: i32, color: u32, bold: bool) {
        let tw = self.measure(s, size, bold);
        self.text(s, cx - tw / 2, y, size, color, bold);
    }

    /// 量文字宽度
    pub fn measure(&mut self, s: &str, size: i32, bold: bool) -> i32 {
        let wtext = wide(s);
        unsafe {
            let font = self.font(size, bold);
            let of = SelectObject(self.dc, font);
            let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            DrawTextW(self.dc, wtext.as_ptr(), -1, &mut r, DT_CALCRECT | DT_SINGLELINE);
            SelectObject(self.dc, of);
            r.right - r.left
        }
    }

    /* ── 像素级读写：3D 软件光栅、alpha 混合、发光都靠这一层 ── */

    pub fn pixels_mut(&mut self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.bits, (self.w * self.h * 4) as usize) }
    }

    /// 写一个像素（不透明）。color 是 COLORREF（低字节红），内存里是 BGRA。
    #[inline]
    pub fn put(&mut self, x: i32, y: i32, color: u32) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        let i = ((y * self.w + x) * 4) as usize;
        let p = self.pixels_mut();
        p[i] = (color >> 16) as u8; // B
        p[i + 1] = (color >> 8) as u8; // G
        p[i + 2] = color as u8; // R
        p[i + 3] = 255;
    }

    #[inline]
    pub fn get_px(&self, x: i32, y: i32) -> u32 {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return 0;
        }
        let i = ((y * self.w + x) * 4) as usize;
        let p = self.pixels();
        (p[i] as u32) | ((p[i + 1] as u32) << 8) | ((p[i + 2] as u32) << 16)
    }

    /// 按 a 混合一个像素（a=0 不变，a=1 覆盖）
    #[inline]
    pub fn blend(&mut self, x: i32, y: i32, color: u32, a: f64) {
        if a >= 0.999 {
            self.put(x, y, color);
            return;
        }
        if a <= 0.001 || x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        let i = ((y * self.w + x) * 4) as usize;
        let p = self.pixels_mut();
        let k = a.clamp(0.0, 1.0);
        let add = |old: u8, new: u8| -> u8 { (old as f64 + (new as f64 - old as f64) * k).round() as u8 };
        p[i] = add(p[i], (color >> 16) as u8);
        p[i + 1] = add(p[i + 1], (color >> 8) as u8);
        p[i + 2] = add(p[i + 2], color as u8);
        p[i + 3] = 255;
    }

    /// 半透明填充矩形：给卡片阴影、发光底色、玻璃面板用
    pub fn rect_blend(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32, a: f64) {
        let x1 = x.max(0);
        let y1 = y.max(0);
        let x2 = (x + w).min(self.w);
        let y2 = (y + h).min(self.h);
        for yy in y1..y2 {
            for xx in x1..x2 {
                self.blend(xx, yy, color, a);
            }
        }
    }

    /// 半透明圆：发光、粒子、软阴影
    pub fn circle_blend(&mut self, cx: i32, cy: i32, r: i32, color: u32, a: f64) {
        let r = r.max(1);
        let x1 = (cx - r).max(0);
        let x2 = (cx + r).min(self.w - 1);
        let y1 = (cy - r).max(0);
        let y2 = (cy + r).min(self.h - 1);
        let r2 = (r * r) as f64;
        for yy in y1..=y2 {
            for xx in x1..=x2 {
                let dx = (xx - cx) as f64;
                let dy = (yy - cy) as f64;
                if dx * dx + dy * dy <= r2 {
                    self.blend(xx, yy, color, a);
                }
            }
        }
    }

    /// 把整块画布的 alpha 字节置 255。
    /// GDI 画出来的像素 alpha 是 0，开窗用 BitBlt 不看 alpha 所以看不出来，
    /// 但存 BMP / 交给 ffmpeg 时会被当成透明 —— 所以每帧交出去之前刷一次。
    /// 贴图：把一张解码好的图缩放到 (x,y,w,h) 并混合上去（双线性采样）
    pub fn image(&mut self, img: &crate::img::Img, x: i32, y: i32, w: i32, h: i32, alpha: f64) {
        let (iw, ih) = (img.w as f64, img.h as f64);
        self.image_rect(img, 0.0, 0.0, iw, ih, x, y, w, h, alpha);
    }

    /// 贴图（带源矩形裁剪）：只取源图 [sx,sy,sw,sh] 一块铺到目标矩形。
    /// cover 裁切、九宫格切图、贴图平铺都靠它。
    #[allow(clippy::too_many_arguments)]
    pub fn image_rect(
        &mut self,
        img: &crate::img::Img,
        sx: f64,
        sy: f64,
        sw: f64,
        sh: f64,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        alpha: f64,
    ) {
        if w <= 0 || h <= 0 || img.w <= 0 || img.h <= 0 || sw <= 0.0 || sh <= 0.0 {
            return;
        }
        let a0 = alpha.clamp(0.0, 1.0);
        if a0 <= 0.0 {
            return;
        }
        let (iw, ih) = (sw, sh);
        let (sx, sy) = (sx.round() as i32, sy.round() as i32);
        for dy in 0..h {
            let ty = (dy as f64 + 0.5) / h as f64 * ih - 0.5;
            let y0 = ty.floor();
            let fy = ty - y0;
            let ya = (sy + y0 as i32).clamp(0, img.h - 1);
            let yb = (sy + y0 as i32 + 1).clamp(0, img.h - 1);
            let py = y + dy;
            if py < 0 || py >= self.h {
                continue;
            }
            for dx in 0..w {
                let px = x + dx;
                if px < 0 || px >= self.w {
                    continue;
                }
                let tx = (dx as f64 + 0.5) / w as f64 * iw - 0.5;
                let x0 = tx.floor();
                let fx = tx - x0;
                let xa = (sx + x0 as i32).clamp(0, img.w - 1);
                let xb = (sx + x0 as i32 + 1).clamp(0, img.w - 1);
                let p00 = img.px_at(xa, ya);
                let p10 = img.px_at(xb, ya);
                let p01 = img.px_at(xa, yb);
                let p11 = img.px_at(xb, yb);
                let mut out = [0f64; 4];
                for k in 0..4 {
                    let top = p00[k] as f64 * (1.0 - fx) + p10[k] as f64 * fx;
                    let bot = p01[k] as f64 * (1.0 - fx) + p11[k] as f64 * fx;
                    out[k] = top * (1.0 - fy) + bot * fy;
                }
                let sa = (out[3] / 255.0) * a0;
                if sa <= 0.001 {
                    continue;
                }
                unsafe {
                    let i = ((py * self.w + px) * 4) as usize;
                    let p = self.bits.add(i);
                    for k in 0..3 {
                        let d = *p.add(k) as f64;
                        *p.add(k) = (d * (1.0 - sa) + out[k] * sa).round().clamp(0.0, 255.0) as u8;
                    }
                    let d = *p.add(3) as f64 / 255.0;
                    *p.add(3) = (((sa + d * (1.0 - sa)) * 255.0).round() as u32).min(255) as u8;
                }
            }
        }
    }

    pub fn mark_opaque(&mut self) {
        let p = self.pixels_mut();
        let mut i = 3;
        while i < p.len() {
            p[i] = 255;
            i += 4;
        }
    }

    /// 径向光晕：中心最亮、边缘淡出（比叠同心圆干净，没有硬边）
    pub fn radial_glow(&mut self, cx: i32, cy: i32, r: i32, color: u32, strength: f64) {
        let r = r.max(1);
        let x1 = (cx - r).max(0);
        let x2 = (cx + r).min(self.w - 1);
        let y1 = (cy - r).max(0);
        let y2 = (cy + r).min(self.h - 1);
        let rf = r as f64;
        for yy in y1..=y2 {
            for xx in x1..=x2 {
                let dx = (xx - cx) as f64;
                let dy = (yy - cy) as f64;
                let d = (dx * dx + dy * dy).sqrt() / rf;
                if d >= 1.0 {
                    continue;
                }
                let k = (1.0 - d).powf(2.2) * strength;
                self.blend(xx, yy, color, k);
            }
        }
    }

    pub fn blit_to(&self, dst: HDC) {
        unsafe {
            BitBlt(dst, 0, 0, self.w, self.h, self.dc, 0, 0, SRCCOPY);
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            if !self.old.is_null() {
                SelectObject(self.dc, self.old);
            }
            if !self.bmp.is_null() {
                DeleteObject(self.bmp);
            }
            for (_, f) in self.fonts.drain() {
                DeleteObject(f);
            }
            if !self.dc.is_null() {
                DeleteDC(self.dc);
            }
        }
    }
}

/* ═════════════════════════ 窗口 ═════════════════════════ */

struct WinState {
    hwnd: HWND,
    canvas: Canvas,
    keys: HashMap<u32, bool>,
    pressed: Vec<u32>,
    closed: bool,
    mx: i32,
    my: i32,
    mdown: bool,
    mclick: bool,
    /// 右键（放方块）和滚轮
    rdown: bool,
    rclick: bool,
    wheel: f64,
    /// 光标锁定：FPS 转视角用，锁定后鼠标不动到边上也能一直转
    locked: bool,
    /// 锁定态下上次读到的光标位置，用来算增量
    lock_cx: i32,
    lock_cy: i32,
}

thread_local! {
    static WIN: RefCell<Option<WinState>> = RefCell::new(None);
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            WIN.with(|w| {
                if let Some(s) = w.borrow().as_ref() {
                    s.canvas.blit_to(hdc);
                }
            });
            EndPaint(hwnd, &ps);
            0
        }
        WM_KEYDOWN => {
            let k = wp as u32;
            WIN.with(|w| {
                if let Some(s) = w.borrow_mut().as_mut() {
                    if !s.keys.get(&k).copied().unwrap_or(false) {
                        s.pressed.push(k);
                    }
                    s.keys.insert(k, true);
                }
            });
            0
        }
        WM_CLOSE => {
            WIN.with(|w| {
                if let Some(s) = w.borrow_mut().as_mut() {
                    s.closed = true;
                }
            });
            0
        }
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONDOWN | WM_RBUTTONUP | WM_MOUSEWHEEL => {
            if msg == WM_MOUSEWHEEL {
                // 滚轮：高字是增量，一格 120
                let d = ((wp >> 16) & 0xFFFF) as i16 as i32;
                WIN.with(|w| {
                    if let Some(s) = w.borrow_mut().as_mut() {
                        s.wheel += d as f64 / 120.0;
                    }
                });
                return 0;
            }
            let x = (lp & 0xFFFF) as i16 as i32;
            let y = ((lp >> 16) & 0xFFFF) as i16 as i32;
            WIN.with(|w| {
                if let Some(s) = w.borrow_mut().as_mut() {
                    // 锁定的时候光标被我们每帧拽回中心，来的坐标不能当视角输入，只用增量通道
                    if !s.locked {
                        s.mx = x;
                        s.my = y;
                    }
                    if msg == WM_LBUTTONDOWN {
                        s.mdown = true;
                        s.mclick = true;
                    } else if msg == WM_LBUTTONUP {
                        s.mdown = false;
                    } else if msg == WM_RBUTTONDOWN {
                        s.rdown = true;
                        s.rclick = true;
                    } else if msg == WM_RBUTTONUP {
                        s.rdown = false;
                    }
                }
            });
            0
        }
        WM_KILLFOCUS => {
            // 切走窗口必须松开光标，否则鼠标被锁死在游戏里出不来
            mouse_lock(false);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// 开窗口（客户区正好 w×h）
pub fn open_window(w: i32, h: i32, title: &str) -> Result<(), String> {
    if WIN.with(|x| x.borrow().is_some()) {
        return Err("已经有一个 Copper 窗口在跑，先关闭再开新的".into());
    }
    unsafe {
        let hinst = GetModuleHandleW(std::ptr::null());
        let class_name = wide("CopperGfxWindow");
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(wndproc);
        wc.hInstance = hinst;
        wc.hCursor = LoadCursorW(std::ptr::null_mut(), IDC_ARROW);
        wc.lpszClassName = class_name.as_ptr();
        RegisterClassW(&wc);

        let style = WS_OVERLAPPEDWINDOW;
        let mut rc = RECT { left: 0, top: 0, right: w, bottom: h };
        AdjustWindowRect(&mut rc, style, 0);
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            wide(title).as_ptr(),
            style | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            rc.right - rc.left,
            rc.bottom - rc.top,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            return Err("创建窗口失败".into());
        }
        let mut canvas = Canvas::offscreen(w, h)?;
        canvas.fill(0x000000);
        WIN.with(|x| {
            *x.borrow_mut() = Some(WinState {
                hwnd,
                canvas,
                keys: HashMap::new(),
                pressed: Vec::new(),
                closed: false,
                mx: 0,
                my: 0,
                mdown: false,
                mclick: false,
                rdown: false,
                rclick: false,
                wheel: 0.0,
                locked: false,
                lock_cx: 0,
                lock_cy: 0,
            });
        });
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
        Ok(())
    }
}

/// 处理一帧消息；返回 false 表示窗口已关（或本来就没开）
pub fn pump() -> bool {
    let mut msg: MSG = unsafe { std::mem::zeroed() };
    let mut quit = false;
    unsafe {
        while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
            if msg.message == WM_QUIT {
                quit = true;
                break;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    WIN.with(|w| {
        let s = w.borrow();
        match s.as_ref() {
            Some(st) => !st.closed && !quit,
            None => false,
        }
    })
}

/// 把画布贴到窗口
pub fn present() {
    WIN.with(|w| {
        if let Some(s) = w.borrow().as_ref() {
            let hdc = unsafe { GetDC(s.hwnd) };
            if !hdc.is_null() {
                s.canvas.blit_to(hdc);
                unsafe { ReleaseDC(s.hwnd, hdc) };
            }
        }
    });
}

/// 借用窗口画布做绘制
pub fn with_canvas<R>(f: impl FnOnce(&mut Canvas) -> R) -> Option<R> {
    WIN.with(|w| w.borrow_mut().as_mut().map(|s| f(&mut s.canvas)))
}

/// 画布尺寸（没开窗时给 (0,0)）
pub fn canvas_size() -> (i32, i32) {
    with_canvas(|c| (c.w, c.h)).unwrap_or((0, 0))
}

/// 鼠标位置（客户区坐标）
pub fn mouse_pos() -> (i32, i32) {
    WIN.with(|w| {
        w.borrow()
            .as_ref()
            .map(|s| (s.mx, s.my))
            .unwrap_or((0, 0))
    })
}

/// 左键是否按住
pub fn mouse_down() -> bool {
    WIN.with(|w| w.borrow().as_ref().map(|s| s.mdown).unwrap_or(false))
}

/// 这一帧是否刚按下左键（消费掉）
pub fn mouse_click() -> bool {
    WIN.with(|w| {
        if let Some(s) = w.borrow_mut().as_mut() {
            if s.mclick {
                s.mclick = false;
                return true;
            }
        }
        false
    })
}

/// 右键是否按住（放方块）
pub fn mouse_right() -> bool {
    WIN.with(|w| w.borrow().as_ref().map(|s| s.rdown).unwrap_or(false))
}

/// 这一帧是否刚按下右键（消费掉）
pub fn mouse_right_click() -> bool {
    WIN.with(|w| {
        if let Some(s) = w.borrow_mut().as_mut() {
            if s.rclick {
                s.rclick = false;
                return true;
            }
        }
        false
    })
}

/// 取这帧的滚轮格数（消费掉，正数向上）
pub fn mouse_wheel() -> f64 {
    WIN.with(|w| {
        if let Some(s) = w.borrow_mut().as_mut() {
            let v = s.wheel;
            s.wheel = 0.0;
            return v;
        }
        0.0
    })
}

/// 锁光标：FPS 转视角必须锁，不然鼠标撞到屏幕边就转不动了。
/// 锁上以后把光标钉在客户区中心，眼里看到的是它一直在中心，实际位移从增量里读。
pub fn mouse_lock(on: bool) {
    WIN.with(|w| {
        let mut b = w.borrow_mut();
        let Some(s) = b.as_mut() else { return };
        if s.locked == on {
            return;
        }
        s.locked = on;
        unsafe {
            if on {
                ShowCursor(0);
                let mut rc = [0i32; 4];
                GetClientRect(s.hwnd as isize, &mut rc);
                let mut c = PtRaw {
                    x: (rc[2] - rc[0]) / 2,
                    y: (rc[3] - rc[1]) / 2,
                };
                ClientToScreen(s.hwnd as isize, &mut c);
                SetCursorPos(c.x, c.y);
                s.lock_cx = c.x;
                s.lock_cy = c.y;
                // 夹住，省得切窗口前跑出去
                let mut s4 = [0i32; 4];
                GetClientRect(s.hwnd as isize, &mut s4);
                let mut a = PtRaw { x: s4[0], y: s4[1] };
                let mut z = PtRaw { x: s4[2], y: s4[3] };
                ClientToScreen(s.hwnd as isize, &mut a);
                ClientToScreen(s.hwnd as isize, &mut z);
                ClipCursor(&[a.x, a.y, z.x, z.y]);
            } else {
                ClipCursor(std::ptr::null());
                ShowCursor(1);
            }
        }
    });
}

/// 取这帧的鼠标位移（锁定态才有值，消费掉）。
/// 每帧调一次；不锁的时候返回 (0,0)，走 mouse_pos 的绝对坐标那套。
pub fn mouse_move() -> (i32, i32) {
    WIN.with(|w| {
        let mut b = w.borrow_mut();
        let Some(s) = b.as_mut() else { return (0, 0) };
        if !s.locked {
            return (0, 0);
        }
        unsafe {
            let mut p = PtRaw::default();
            if GetCursorPos(&mut p) == 0 {
                return (0, 0);
            }
            let dx = p.x - s.lock_cx;
            let dy = p.y - s.lock_cy;
            if dx != 0 || dy != 0 {
                SetCursorPos(s.lock_cx, s.lock_cy);
            }
            (dx, dy)
        }
    })
}

/// 按键是否按住
pub fn key_down(vk: u32) -> bool {
    unsafe { (GetKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

/// 这一帧是否刚按下（消费掉）
pub fn key_pressed(vk: u32) -> bool {
    WIN.with(|w| {
        if let Some(s) = w.borrow_mut().as_mut() {
            if let Some(i) = s.pressed.iter().position(|k| *k == vk) {
                s.pressed.remove(i);
                return true;
            }
        }
        false
    })
}

pub fn close_window() {    WIN.with(|w| {
        if let Some(s) = w.borrow_mut().take() {
            unsafe {
                DestroyWindow(s.hwnd);
            }
        }
    });
}

/* ═════════════════════════ 视频编码 ═════════════════════════ */

/// 找 ffmpeg：环境变量 → Copper 环境 → 程序旁边 → PATH
pub fn ffmpeg_path() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("COPPER_FFMPEG") {
        let pb = PathBuf::from(&p);
        if pb.exists() {
            return Some(pb);
        }
    }
    if let Ok(home) = std::env::var("COPPER_HOME") {
        for sub in ["bin/ffmpeg.exe", "bin/windows-x64/ffmpeg.exe", "ffmpeg/ffmpeg.exe"] {
            let p = PathBuf::from(&home).join(sub);
            if p.exists() {
                return Some(p);
            }
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for sub in ["ffmpeg.exe", "ffmpeg/ffmpeg.exe", "../ffmpeg/ffmpeg.exe"] {
                let p = dir.join(sub);
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }
    if let Ok(paths) = std::env::var("PATH") {
        for dir in paths.split(';') {
            let p = PathBuf::from(dir).join("ffmpeg.exe");
            if p.exists() {
                return Some(p);
            }
        }
    }
    None
}

/// 边画边编码：每帧 BGRA 直接喂给 ffmpeg 的 rawvideo 管道
pub struct Encoder {
    child: Child,
    pub w: i32,
    pub h: i32,
    codec: String,
}

impl Encoder {
    /// 挑一个这台机器上真的能用的 H.264 编码器。
    /// 自带 ffmpeg 不一定编了 libx264（Tempus 那份就只有 openh264 和 MediaFoundation），
    /// 所以按「质量优先」的顺序问一遍，问不到就退回 mpeg4。
    fn pick_codec(ff: &Path) -> String {
        let out = Command::new(ff)
            .args(["-hide_banner", "-encoders"])
            .output()
            .ok();
        if let Some(o) = out {
            let txt = String::from_utf8_lossy(&o.stdout);
            for c in ["libx264", "h264_mf", "libopenh264", "mpeg4"] {
                if txt.contains(c) {
                    return c.to_string();
                }
            }
        }
        "mpeg4".to_string()
    }

    pub fn new(out: &str, w: i32, h: i32, fps: i32) -> Result<Encoder, String> {
        let ff = ffmpeg_path().ok_or_else(|| {
            "找不到 ffmpeg.exe：把 ffmpeg 放进 Copper 环境的 bin 目录，或设置环境变量 COPPER_FFMPEG"
                .to_string()
        })?;
        let codec = Self::pick_codec(&ff);
        let size = format!("{}x{}", w, h);
        let rate = fps.to_string();
        let mut child = Command::new(ff)
            .args([
                "-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "bgra", "-s", &size,
                "-r", &rate, "-i", "-", "-an", "-c:v", &codec, "-pix_fmt", "yuv420p",
                "-movflags", "+faststart", out,
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("启动 ffmpeg 失败：{}", e))?;
        // ffmpeg 拒绝参数时会立刻退出，这时把它的原话拿出来，别只报「管道已结束」
        std::thread::sleep(std::time::Duration::from_millis(60));
        if let Ok(Some(st)) = child.try_wait() {
            let mut s = String::new();
            if let Some(mut er) = child.stderr.take() {
                use std::io::Read;
                let _ = er.read_to_string(&mut s);
            }
            return Err(format!(
                "ffmpeg 启动后立刻退出（{}，编码器 {}）：{}",
                st,
                codec,
                s.trim()
            ));
        }
        Ok(Encoder { child, w, h, codec })
    }

    pub fn frame(&mut self, bgra: &[u8]) -> Result<(), String> {
        let want = (self.w * self.h * 4) as usize;
        if bgra.len() < want {
            return Err(format!("帧数据不够：要 {} 字节，给了 {}", want, bgra.len()));
        }
        let stdin = self.child.stdin.as_mut().ok_or("ffmpeg 管道已关闭")?;
        match stdin.write_all(&bgra[..want]) {
            Ok(()) => Ok(()),
            Err(e) => {
                if let Ok(Some(st)) = self.child.try_wait() {
                    let mut s = String::new();
                    if let Some(mut er) = self.child.stderr.take() {
                        use std::io::Read;
                        let _ = er.read_to_string(&mut s);
                    }
                    return Err(format!(
                        "ffmpeg 提前退出（{}，编码器 {}）：{}",
                        st,
                        self.codec,
                        s.trim()
                    ));
                }
                Err(format!("写入帧失败：{}", e))
            }
        }
    }

    pub fn finish(mut self) -> Result<(), String> {
        drop(self.child.stdin.take());
        let out = self.child.wait_with_output().map_err(|e| format!("等待 ffmpeg 失败：{}", e))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(format!("ffmpeg 编码失败：{}", err.trim()));
        }
        Ok(())
    }
}

/* ═════════════════════════ 杂项 ═════════════════════════ */

/// 把画布存成 32 位 BMP（游戏截图、CI 对比都用得上，不依赖任何图片库）
pub fn save_bmp(path: &str, c: &Canvas) -> Result<(), String> {
    use std::io::Write;
    let w = c.w;
    let h = c.h;
    let stride = w * 4;
    let size = stride * h;
    let mut f = std::fs::File::create(path).map_err(|e| format!("写 {} 失败：{}", path, e))?;
    let mut head = Vec::with_capacity(54);
    head.extend_from_slice(b"BM");
    head.extend_from_slice(&(54u32 + size as u32).to_le_bytes());
    head.extend_from_slice(&0u16.to_le_bytes());
    head.extend_from_slice(&0u16.to_le_bytes());
    head.extend_from_slice(&54u32.to_le_bytes());
    head.extend_from_slice(&40u32.to_le_bytes());
    head.extend_from_slice(&w.to_le_bytes());
    head.extend_from_slice(&(-h).to_le_bytes()); // 负数 = top-down
    head.extend_from_slice(&1u16.to_le_bytes());
    head.extend_from_slice(&32u16.to_le_bytes());
    head.extend_from_slice(&0u32.to_le_bytes());
    head.extend_from_slice(&(size as u32).to_le_bytes());
    head.extend_from_slice(&2835i32.to_le_bytes());
    head.extend_from_slice(&2835i32.to_le_bytes());
    head.extend_from_slice(&0u32.to_le_bytes());
    head.extend_from_slice(&0u32.to_le_bytes());
    f.write_all(&head).map_err(|e| e.to_string())?;
    f.write_all(c.pixels()).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn sleep_ms(ms: u64) {
    std::thread::sleep(std::time::Duration::from_millis(ms));
}

pub fn vk_of(name: &str) -> Option<u32> {
    let n = name.trim().to_ascii_lowercase();
    Some(match n.as_str() {
        "left" | "左" | "a" => 0x41,
        "right" | "右" | "d" => 0x44,
        "up" | "上" | "w" => 0x57,
        "down" | "下" | "s" => 0x53,
        "space" | "空格" => VK_SPACE as u32,
        "enter" | "回车" => 0x0D,
        "esc" | "escape" => 0x1B,
        "shift" => 0x10,
        "ctrl" => 0x11,
        other => {
            if other.chars().count() == 1 {
                let c = other.chars().next().unwrap().to_ascii_uppercase();
                return Some(c as u32);
            }
            return None;
        }
    })
}

/// 方向语义取键（方向键和 WASD 都认）
pub fn dir_down(name: &str) -> bool {
    match name.trim().to_ascii_lowercase().as_str() {
        "left" | "左" => key_down(VK_LEFT as u32) || key_down(0x41),
        "right" | "右" => key_down(VK_RIGHT as u32) || key_down(0x44),
        "up" | "上" => key_down(VK_UP as u32) || key_down(0x57),
        "down" | "下" => key_down(VK_DOWN as u32) || key_down(0x53),
        other => vk_of(other).map(key_down).unwrap_or(false),
    }
}


