//! COGAME 2D：Copper 的 2D 游戏层。
//!
//! 一个最小循环长这样：
//! ```
//! import cogame
//! cogame.open(800, 600, "小方方块")
//! int x = 380
//! while cogame.running()
//!     if cogame.key("left")
//!         x = x - 5
//!     if cogame.key("right")
//!         x = x + 5
//!     cogame.clear("#101820")
//!     cogame.rect(x, 500, 40, 40, "#00d0f8")
//!     cogame.flip()
//! cogame.close()
//! ```
//!
//! 和 CMO 共用同一块画布：坐标原点左上，颜色写 #rrggbb。

use crate::g3;
use crate::gfx;
use crate::value::Value;

type R<T> = Result<T, String>;

fn i_at(args: &[Value], i: usize, d: i32) -> i32 {
    args.get(i).and_then(|v| v.as_num()).map(|x| x as i32).unwrap_or(d)
}

fn f_at(args: &[Value], i: usize, d: f64) -> f64 {
    args.get(i).and_then(|v| v.as_num()).unwrap_or(d)
}

fn s_at(args: &[Value], i: usize, d: &str) -> String {
    args.get(i).map(|v| v.to_display()).unwrap_or_else(|| d.to_string())
}

fn color_at(args: &[Value], i: usize, d: &str) -> u32 {
    let txt = args.get(i).map(|v| v.to_display()).unwrap_or_else(|| d.to_string());
    gfx::parse_color(&txt)
}

thread_local! {
    static LAST_FRAME: std::cell::Cell<std::time::Instant> = std::cell::Cell::new(std::time::Instant::now());
    static STARTED: std::cell::Cell<Option<std::time::Instant>> = const { std::cell::Cell::new(None) };
}

/// 入口：`cogame.xxx`
pub fn call(f: &str, args: &[Value]) -> R<Value> {
    match f {
        "open" | "window" => {
            let w = i_at(args, 0, 800).clamp(64, 7680);
            let h = i_at(args, 1, 600).clamp(64, 4320);
            let title = s_at(args, 2, "Copper Game");
            gfx::open_window(w, h, &title)?;
            LAST_FRAME.with(|t| t.set(std::time::Instant::now()));
            STARTED.with(|t| t.set(Some(std::time::Instant::now())));
            g3::clear_depth(w, h);
            Ok(Value::Null)
        }
        "running" => Ok(Value::Bool(gfx::pump())),
        "close" => {
            gfx::close_window();
            Ok(Value::Null)
        }
        "clear" => {
            let c = color_at(args, 0, "#000000");
            let (w, h) = gfx::canvas_size();
            g3::clear_depth(w, h);
            match gfx::with_canvas(|cv| cv.fill(c)) {
                Some(_) => Ok(Value::Null),
                None => Err("还没有窗口：先 cogame.open(宽, 高, \"标题\")".into()),
            }
        }
        "rect" => {
            let (x, y, w, h) = (i_at(args, 0, 0), i_at(args, 1, 0), i_at(args, 2, 10).max(1), i_at(args, 3, 10).max(1));
            let c = color_at(args, 4, "#ffffff");
            let r = i_at(args, 5, 0);
            match gfx::with_canvas(|cv| {
                if r > 0 {
                    cv.round_rect(x, y, w, h, r, c)
                } else {
                    cv.rect(x, y, w, h, c)
                }
            }) {
                Some(_) => Ok(Value::Null),
                None => Err("还没有窗口：先 cogame.open(宽, 高, \"标题\")".into()),
            }
        }
        "circle" | "dot" => {
            let (cx, cy, r) = (i_at(args, 0, 0), i_at(args, 1, 0), i_at(args, 2, 10).max(1));
            let c = color_at(args, 3, "#ffffff");
            match gfx::with_canvas(|cv| cv.circle(cx, cy, r, c)) {
                Some(_) => Ok(Value::Null),
                None => Err("还没有窗口：先 cogame.open(宽, 高, \"标题\")".into()),
            }
        }
        "ring" => {
            let (cx, cy, r) = (i_at(args, 0, 0), i_at(args, 1, 0), i_at(args, 2, 20).max(2));
            let width = i_at(args, 3, 3).max(1);
            let c = color_at(args, 4, "#ffffff");
            match gfx::with_canvas(|cv| cv.ring(cx, cy, r, width, c)) {
                Some(_) => Ok(Value::Null),
                None => Err("还没有窗口：先 cogame.open(宽, 高, \"标题\")".into()),
            }
        }
        "line" => {
            let (x1, y1, x2, y2) = (i_at(args, 0, 0), i_at(args, 1, 0), i_at(args, 2, 0), i_at(args, 3, 0));
            let c = color_at(args, 4, "#ffffff");
            let width = i_at(args, 5, 2).max(1);
            match gfx::with_canvas(|cv| cv.line(x1, y1, x2, y2, c, width)) {
                Some(_) => Ok(Value::Null),
                None => Err("还没有窗口：先 cogame.open(宽, 高, \"标题\")".into()),
            }
        }
        "text" => {
            let s = s_at(args, 0, "");
            let (x, y) = (i_at(args, 1, 0), i_at(args, 2, 0));
            let size = i_at(args, 3, 24).max(6);
            let c = color_at(args, 4, "#ffffff");
            let bold = args.get(5).map(|v| v.truthy()).unwrap_or(false);
            match gfx::with_canvas(|cv| cv.text(&s, x, y, size, c, bold)) {
                Some(_) => Ok(Value::Null),
                None => Err("还没有窗口：先 cogame.open(宽, 高, \"标题\")".into()),
            }
        }
        "flip" => {
            gfx::with_canvas(|cv| cv.mark_opaque());
            gfx::present();
            if !gfx::pump() {
                return Ok(Value::Bool(false));
            }
            // 60fps 上限，剩下的时间让出去
            LAST_FRAME.with(|t| {
                let dt = t.get().elapsed().as_millis() as u64;
                if dt < 16 {
                    gfx::sleep_ms(16 - dt);
                }
                t.set(std::time::Instant::now());
            });
            Ok(Value::Bool(true))
        }
        "key" | "down" => {
            let name = s_at(args, 0, "");
            Ok(Value::Bool(gfx::dir_down(&name)))
        }
        "hit" | "pressed" => {
            let name = s_at(args, 0, "");
            let hit = match gfx::vk_of(&name) {
                Some(vk) => gfx::key_pressed(vk),
                None => false,
            };
            Ok(Value::Bool(hit))
        }
        "close_all" => {
            gfx::close_window();
            Ok(Value::Null)
        }
        // 把当前画面存成 BMP：写教程截图、做 CI 对比都靠它
        "snapshot" => {
            let path = crate::host::resolve_path(&s_at(args, 0, "shot.bmp"))
                .to_string_lossy()
                .to_string();
            match gfx::with_canvas(|cv| {
                cv.mark_opaque();
                gfx::save_bmp(&path, cv)
            }) {
                Some(Ok(())) => Ok(Value::Null),
                Some(Err(e)) => Err(e),
                None => Err("还没有窗口：先 cogame.open(宽, 高, \"标题\")".into()),
            }
        }
        /* ─────────── 帧率 / 时间 / 鼠标 ─────────── */

        // 上一帧到这一帧的秒数（浮点）。写「每秒移动 200 像素」必须用它，
        // 不然后面一换机器帧率一变，速度就跟着变。
        "dt" | "delta" => LAST_FRAME.with(|t| {
            let now = std::time::Instant::now();
            let d = now.duration_since(t.get()).as_secs_f64();
            t.set(now);
            Ok(Value::Float(d.clamp(0.0, 0.25)))
        }),
        "time" => STARTED.with(|s| Ok(Value::Float(s.get().map(|x| x.elapsed().as_secs_f64()).unwrap_or(0.0)))),
        "fps" => LAST_FRAME.with(|t| {
            let d = t.get().elapsed().as_secs_f64().max(1e-6);
            Ok(Value::Float((1.0 / d).min(999.0)))
        }),
        "mx" | "mouse_x" => Ok(Value::Int(gfx::mouse_pos().0 as i64)),
        "my" | "mouse_y" => Ok(Value::Int(gfx::mouse_pos().1 as i64)),
        "mouse" | "mouse_down" => Ok(Value::Bool(gfx::mouse_down())),
        "click" | "mouse_click" => Ok(Value::Bool(gfx::mouse_click())),
        "width" => Ok(Value::Int(gfx::canvas_size().0 as i64)),
        "height" => Ok(Value::Int(gfx::canvas_size().1 as i64)),

        /* ─────────── 3D：相机 ─────────── */

        "camera" | "persp" => {
            let fov = f_at(args, 0, 60.0);
            let near = f_at(args, 1, 0.1);
            let far = f_at(args, 2, 2000.0);
            g3::begin(fov, near, far);
            let (w, h) = gfx::canvas_size();
            g3::clear_depth(w, h);
            Ok(Value::Null)
        }
        "look" | "lookat" => {
            g3::look(
                f_at(args, 0, 0.0),
                f_at(args, 1, 2.0),
                f_at(args, 2, 8.0),
                f_at(args, 3, 0.0),
                f_at(args, 4, 0.0),
                f_at(args, 5, 0.0),
            );
            Ok(Value::Null)
        }
        "up" => {
            g3::up(f_at(args, 0, 0.0), f_at(args, 1, 1.0), f_at(args, 2, 0.0));
            Ok(Value::Null)
        }
        "light" => {
            g3::light(f_at(args, 0, -0.4), f_at(args, 1, -1.0), f_at(args, 2, -0.6));
            Ok(Value::Null)
        }
        "ambient" => {
            g3::ambient(f_at(args, 0, 0.32));
            Ok(Value::Null)
        }
        "cull" => {
            g3::cull(args.get(0).map(|v| v.truthy()).unwrap_or(true));
            Ok(Value::Null)
        }
        "fog" => {
            // fog(色, 起始距离, 全雾距离)；不传就关掉
            if args.is_empty() {
                g3::fog_off();
            } else {
                let col = crate::g3::color_of(&s_at(args, 0, "#000000"));
                g3::fog(col, f_at(args, 1, 30.0), f_at(args, 2, 120.0));
            }
            Ok(Value::Null)
        }

        /* ─────────── 3D：模型变换 ─────────── */

        "push" => {
            g3::push();
            Ok(Value::Null)
        }
        "pop" => {
            g3::pop();
            Ok(Value::Null)
        }
        "reset" | "reset3d" => {
            g3::reset();
            Ok(Value::Null)
        }
        "translate" | "move" => {
            g3::translate_by(f_at(args, 0, 0.0), f_at(args, 1, 0.0), f_at(args, 2, 0.0));
            Ok(Value::Null)
        }
        "rotate" => {
            let axis = s_at(args, 0, "y");
            let deg = f_at(args, 1, 0.0);
            g3::rotate_by(&axis, deg);
            Ok(Value::Null)
        }
        "scale" => {
            let x = f_at(args, 0, 1.0);
            let y = f_at(args, 1, x);
            let z = f_at(args, 2, x);
            g3::scale_by(x, y, z);
            Ok(Value::Null)
        }

        /* ─────────── 3D：图元 ─────────── */

        "clear3" => {
            let c = color_at(args, 0, "#101820");
            let (w, h) = gfx::canvas_size();
            g3::clear_depth(w, h);
            match gfx::with_canvas(|cv| cv.fill(c)) {
                Some(_) => Ok(Value::Null),
                None => Err("还没有窗口：先 cogame.open(宽, 高, \"标题\")".into()),
            }
        }
        "box" | "cuboid" => {
            let (x, y, z) = (f_at(args, 0, 0.0), f_at(args, 1, 0.0), f_at(args, 2, 0.0));
            let (w, h, d) = (f_at(args, 3, 1.0), f_at(args, 4, 1.0), f_at(args, 5, 1.0));
            let c = color_at(args, 6, "#4f7cff");
            match gfx::with_canvas(|cv| g3::cuboid(cv, x, y, z, w, h, d, c)) {
                Some(_) => Ok(Value::Null),
                None => Err("还没有窗口：先 cogame.open(宽, 高, \"标题\")".into()),
            }
        }
        "cube" => {
            let (x, y, z) = (f_at(args, 0, 0.0), f_at(args, 1, 0.0), f_at(args, 2, 0.0));
            let s = f_at(args, 3, 1.0);
            let c = color_at(args, 4, "#4f7cff");
            match gfx::with_canvas(|cv| g3::cube(cv, x, y, z, s, c)) {
                Some(_) => Ok(Value::Null),
                None => Err("还没有窗口：先 cogame.open(宽, 高, \"标题\")".into()),
            }
        }
        "plane" | "floor" => {
            let y = f_at(args, 0, 0.0);
            let size = f_at(args, 1, 40.0);
            let c = color_at(args, 2, "#1b2431");
            match gfx::with_canvas(|cv| g3::plane(cv, y, size, c)) {
                Some(_) => Ok(Value::Null),
                None => Err("还没有窗口：先 cogame.open(宽, 高, \"标题\")".into()),
            }
        }
        "grid" => {
            let y = f_at(args, 0, 0.0);
            let size = f_at(args, 1, 40.0);
            let step = f_at(args, 2, 2.0);
            let c = color_at(args, 3, "#243244");
            match gfx::with_canvas(|cv| g3::grid(cv, y, size, step, c)) {
                Some(_) => Ok(Value::Null),
                None => Err("还没有窗口：先 cogame.open(宽, 高, \"标题\")".into()),
            }
        }
        "sphere" | "ball" => {
            let (x, y, z) = (f_at(args, 0, 0.0), f_at(args, 1, 0.0), f_at(args, 2, 0.0));
            let r = f_at(args, 3, 1.0).max(0.01);
            let c = color_at(args, 4, "#00d0f8");
            let seg = i_at(args, 5, 16);
            match gfx::with_canvas(|cv| g3::sphere(cv, x, y, z, r, c, seg)) {
                Some(_) => Ok(Value::Null),
                None => Err("还没有窗口：先 cogame.open(宽, 高, \"标题\")".into()),
            }
        }
        "tri3" | "triangle3" => {
            let mut p = [0.0f64; 9];
            for i in 0..9 {
                p[i] = f_at(args, i, 0.0);
            }
            let c = color_at(args, 9, "#ffffff");
            match gfx::with_canvas(|cv| g3::tri9(cv, p, c)) {
                Some(_) => Ok(Value::Null),
                None => Err("还没有窗口：先 cogame.open(宽, 高, \"标题\")".into()),
            }
        }
        "line3" => {
            let mut p = [0.0f64; 6];
            for i in 0..6 {
                p[i] = f_at(args, i, 0.0);
            }
            let c = color_at(args, 6, "#ffffff");
            let wdt = f_at(args, 7, 1.0);
            match gfx::with_canvas(|cv| g3::line3(cv, p[0], p[1], p[2], p[3], p[4], p[5], c, wdt)) {
                Some(_) => Ok(Value::Null),
                None => Err("还没有窗口：先 cogame.open(宽, 高, \"标题\")".into()),
            }
        }
        "text3" => {
            let s = s_at(args, 0, "");
            let (x, y, z) = (f_at(args, 1, 0.0), f_at(args, 2, 0.0), f_at(args, 3, 0.0));
            let size = i_at(args, 4, 20).max(6);
            let c = color_at(args, 5, "#ffffff");
            let bold = args.get(6).map(|v| v.truthy()).unwrap_or(false);
            match gfx::with_canvas(|cv| g3::text3(cv, &s, x, y, z, size, c, bold)) {
                Some(_) => Ok(Value::Null),
                None => Err("还没有窗口：先 cogame.open(宽, 高, \"标题\")".into()),
            }
        }
        // 世界坐标 → 屏幕坐标：[x, y, 1/深度]；点跑到相机后面给 null
        "project" => match g3::project(f_at(args, 0, 0.0), f_at(args, 1, 0.0), f_at(args, 2, 0.0)) {
            Some((x, y, z)) => Ok(Value::list(vec![
                Value::Float(x),
                Value::Float(y),
                Value::Float(z),
            ])),
            None => Ok(Value::Null),
        },
        // 竖直渐变（天空 / 背景氛围）
        "vgrad" => {
            let top = color_at(args, 0, "#0b0e14");
            let bot = color_at(args, 1, "#1a2640");
            match gfx::with_canvas(|cv| g3::vgrad(cv, top, bot)) {
                Some(_) => Ok(Value::Null),
                None => Err("还没有窗口：先 cogame.open(宽, 高, \"标题\")".into()),
            }
        }
        // 直接写像素 / 半透明块：粒子、残影、发光靠它
        "pixel" => {
            let (x, y) = (i_at(args, 0, 0), i_at(args, 1, 0));
            let c = color_at(args, 2, "#ffffff");
            match gfx::with_canvas(|cv| cv.put(x, y, c)) {
                Some(_) => Ok(Value::Null),
                None => Err("还没有窗口：先 cogame.open(宽, 高, \"标题\")".into()),
            }
        }
        "alpha_rect" => {
            let (x, y) = (i_at(args, 0, 0), i_at(args, 1, 0));
            let (w, h) = (i_at(args, 2, 10).max(1), i_at(args, 3, 10).max(1));
            let c = color_at(args, 4, "#ffffff");
            let a = f_at(args, 5, 0.5);
            match gfx::with_canvas(|cv| cv.rect_blend(x, y, w, h, c, a)) {
                Some(_) => Ok(Value::Null),
                None => Err("还没有窗口：先 cogame.open(宽, 高, \"标题\")".into()),
            }
        }
        "alpha_circle" => {
            let (x, y) = (i_at(args, 0, 0), i_at(args, 1, 0));
            let r = i_at(args, 2, 20).max(1);
            let c = color_at(args, 3, "#ffffff");
            let a = f_at(args, 4, 0.3);
            match gfx::with_canvas(|cv| cv.circle_blend(x, y, r, c, a)) {
                Some(_) => Ok(Value::Null),
                None => Err("还没有窗口：先 cogame.open(宽, 高, \"标题\")".into()),
            }
        }
        "glow" => {
            // 光晕：中心亮、边缘自然淡出（不是一块硬边圆）
            let (x, y) = (i_at(args, 0, 0), i_at(args, 1, 0));
            let r = i_at(args, 2, 20).max(1);
            let c = color_at(args, 3, "#ffffff");
            let a = f_at(args, 4, 0.5);
            match gfx::with_canvas(|cv| cv.radial_glow(x, y, r, c, a)) {
                Some(_) => Ok(Value::Null),
                None => Err("还没有窗口：先 cogame.open(宽, 高, \"标题\")".into()),
            }
        }
        // 矩形碰撞（AABB）：大型游戏里九成碰撞都能用它
        "hit_box" | "aabb" => {
            let (ax, ay, aw, ah) = (f_at(args, 0, 0.0), f_at(args, 1, 0.0), f_at(args, 2, 0.0), f_at(args, 3, 0.0));
            let (bx, by, bw, bh) = (f_at(args, 4, 0.0), f_at(args, 5, 0.0), f_at(args, 6, 0.0), f_at(args, 7, 0.0));
            Ok(Value::Bool(ax < bx + bw && bx < ax + aw && ay < by + bh && by < ay + ah))
        }
        other => Err(format!("COGAME 没有这个函数：cogame.{}", other)),
    }
}

pub const FUNCS: &[&str] = &[
    "open", "window", "running", "close", "clear", "rect", "circle", "dot", "ring", "line",
    "text", "flip", "key", "down", "hit", "pressed", "close_all", "snapshot",
    // 时间 / 输入
    "dt", "delta", "time", "fps", "mx", "my", "mouse_x", "mouse_y", "mouse", "mouse_down",
    "click", "mouse_click", "width", "height",
    // 3D 相机
    "camera", "persp", "look", "lookat", "up", "light", "ambient", "cull", "fog",
    // 3D 变换
    "push", "pop", "reset", "reset3d", "translate", "move", "rotate", "scale",
    // 3D 图元
    "clear3", "box", "cuboid", "cube", "plane", "floor", "grid", "sphere", "ball",
    "tri3", "triangle3", "line3", "text3", "project",
    // 2D 效果与碰撞
    "vgrad", "pixel", "alpha_rect", "alpha_circle", "glow", "hit_box", "aabb",
];

