use float_lang::api::run_text;

fn center_px(path: &std::path::Path, w: usize, h: usize) -> (u8, u8, u8) {
    let b = std::fs::read(path).expect("bmp 应该存在");
    // 32 位 top-down BMP：54 字节头，之后每行 w*4 字节，BGRA
    let row = h / 2;
    let col = w / 2;
    let i = 54 + (row * w + col) * 4;
    (b[i + 2], b[i + 1], b[i])
}

#[test]
fn 雾把远处的东西推向天空色() {
    let dir = std::env::temp_dir().join("fog_test");
    let _ = std::fs::create_dir_all(&dir);
    let on = dir.join("fog_on.bmp");
    let off = dir.join("fog_off.bmp");
    let p = |x: &std::path::Path| x.to_string_lossy().replace('\\', "/");
    let src = format!(
        r#"
import cogl as g

g.offline(64, 64)
p = g.pipe("flat")
m = g.mesh()
g.rgba(m, 1.0, 0.0, 0.0, 1.0)
g.quad(m, -200, -200, 400, 400)
cam = g.persp(60, 1.0, 0.1, 200)
mvp = g.mul(cam, g.trans(0, 0, -60))

g.fog(1, 50)
g.begin()
g.clear(color"ffffff")
g.draw(p, m, mvp, 0)
g.end()
g.snapshot(path"{}")

g.fog_off()
g.begin()
g.clear(color"ffffff")
g.draw(p, m, mvp, 0)
g.end()
g.snapshot(path"{}")
print("ok")
"#,
        p(&on),
        p(&off)
    );
    let text = run_text(&src).unwrap();
    assert!(text.contains("ok"), "{}", text);

    let (r_on, g_on, b_on) = center_px(&on, 64, 64);
    let (r_off, g_off, b_off) = center_px(&off, 64, 64);
    // 不开雾：纯红
    assert!(r_off > 200 && g_off < 40 && b_off < 40, "没开雾时应该是红的：{},{},{}", r_off, g_off, b_off);
    // 开雾（距离 60 > far 50）：整片被推成天空色（白）
    assert!(
        r_on > 235 && g_on > 235 && b_on > 235,
        "开雾后应该接近天空色：{},{},{}",
        r_on,
        g_on,
        b_on
    );
}
