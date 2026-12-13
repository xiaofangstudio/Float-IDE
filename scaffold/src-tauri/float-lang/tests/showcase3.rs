use float_lang::api::run_text;

/// 综合场景：地面 + 立方体 + 阴影 + 三维文字。出图给验收看。
#[test]
fn 世界里有影子也有字() {
    let dir = std::env::temp_dir().join("g3_show");
    let _ = std::fs::create_dir_all(&dir);
    let out = dir.join("show.bmp");
    let p = out.to_string_lossy().replace('\\', "/");
    let src = format!(
        r#"
import cogame3 as d3

d3.open(480, 300, "show")
d3.begin(480, 300)
d3.camera(0, 4, 9, 0, 0.6, 0)
d3.clear(color"8fb4d9")
d3.light(-0.5, -1.0, -0.4, 0.4)

g = d3.plane(14, 6)
c = d3.cube(1.5, 1.5, 1.5)
s = d3.sphere(0.9, 32)

d3.shadow(true, 0x50000000)
d3.draw(g, 0, -0.01, 0, 0, 0, 0, 1)
d3.draw_tint(c, -2, 0.75, 0, 1, color"d95f4a")
d3.draw_tint(c, 1.4, 0.75, -1.2, 0.8, color"4a9bd9")
d3.draw(s, 2.6, 0.9, 1.4, 0, 0, 0, 1)
d3.text("COGAME3", 0, 2.6, 0, 1.1, color"ffffff")
d3.end()
d3.snapshot(path"{}")
print("draws", d3.stats()["draws"])
"#,
        p
    );
    let t = run_text(&src).unwrap();
    assert!(t.contains("draws"), "{}", t);
}
