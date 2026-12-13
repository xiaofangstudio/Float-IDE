use float_lang::api::run_text;

fn px(path: &std::path::Path, w: usize, x: usize, y: usize) -> (u8, u8, u8) {
    let b = std::fs::read(path).expect("bmp 应该存在");
    let i = 54 + (y * w + x) * 4;
    (b[i + 2], b[i + 1], b[i])
}

#[test]
fn 加色和正片叠底各按自己的规矩混() {
    let dir = std::env::temp_dir().join("blend_test");
    let _ = std::fs::create_dir_all(&dir);
    let add = dir.join("add.bmp");
    let mul = dir.join("mul.bmp");
    let p = |x: &std::path::Path| x.to_string_lossy().replace('\\', "/");
    let src = format!(
        r#"
import cogl as g

g.offline(64, 64)
mvp = g.ortho(0, 64, 64, 0, -1, 1)

/* 加色：黑底 + 两次半透明红 = 亮红 */
pa = g.pipe("flat")
g.pipe_set(pa, "blend", "add")
g.pipe_set(pa, "depth", false)
g.pipe_set(pa, "depth_write", false)
ma = g.mesh()
g.rgba(ma, 1.0, 0.0, 0.0, 0.5)
g.quad(ma, 0, 0, 64, 64)
g.begin()
g.clear(color"000000")
g.draw(pa, ma, mvp, 0)
g.draw(pa, ma, mvp, 0)
g.end()
g.snapshot(path"{}")

/* 正片叠底：白底 × 中灰 = 中灰 */
pm = g.pipe("flat")
g.pipe_set(pm, "blend", "mul")
g.pipe_set(pm, "depth", false)
g.pipe_set(pm, "depth_write", false)
mm = g.mesh()
g.rgba(mm, 0.5, 0.5, 0.5, 1.0)
g.quad(mm, 0, 0, 64, 64)
g.begin()
g.clear(color"ffffff")
g.draw(pm, mm, mvp, 0)
g.end()
g.snapshot(path"{}")
print("ok")
"#,
        p(&add),
        p(&mul)
    );
    let out = run_text(&src).unwrap();
    assert!(out.contains("ok"), "{}", out);

    let (ar, ag, ab) = px(&add, 64, 5, 10);
    assert!(ar > 240 && ag < 20 && ab < 20, "加色两次应该接近纯红：{},{},{}", ar, ag, ab);

    let (mr, mg, mb) = px(&mul, 64, 5, 10);
    assert!(
        (100..=160).contains(&mr) && (100..=160).contains(&mg) && (100..=160).contains(&mb),
        "正片叠底后应该是中灰：{},{},{}",
        mr,
        mg,
        mb
    );
}
