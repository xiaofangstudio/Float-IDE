use float_lang::api::run_text;

#[test]
fn 三维文字正对相机画出来() {
    let dir = std::env::temp_dir().join("text3_test");
    let _ = std::fs::create_dir_all(&dir);
    let out = dir.join("text3.bmp");
    let p = out.to_string_lossy().replace('\\', "/");
    let src = format!(
        r#"
import cogame3 as d3

d3.open(320, 240, "text3")
d3.begin(320, 240)
d3.camera(0, 0, 8, 0, 0, 0)
d3.clear(color"000000")
d3.text("伤害 128", 0, 0, 0, 2, color"ff4040")
d3.end()
d3.snapshot(path"{}")
print("ok")
"#,
        p
    );
    let t = run_text(&src).unwrap();
    assert!(t.contains("ok"), "{}", t);

    let b = std::fs::read(&out).unwrap();
    let (w, h) = (320usize, 240usize);
    let mut red = 0;
    for y in 0..h {
        for x in 0..w {
            let i = 54 + (y * w + x) * 4;
            if b[i + 2] > 90 && b[i + 1] < 90 {
                red += 1;
            }
        }
    }
    assert!(red > 40, "应该看到红色文字像素，实际 {} 个", red);
}
