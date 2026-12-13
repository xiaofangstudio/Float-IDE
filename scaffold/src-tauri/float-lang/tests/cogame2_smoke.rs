use float_lang::api::run_text;

/// 2D：矩形 / 圆 / 线 / 文字都能画，批处理把 2000 个精灵压成一次 draw
#[test]
fn 二维场景出图且批处理() {
    let dir = std::env::temp_dir().join("cogame2_test");
    let _ = std::fs::create_dir_all(&dir);
    let out = dir.join("scene.bmp");
    let src = format!(
        r#"
import cogame2 as s

s.begin(800, 450)
s.clear(color"0b0f14")
for i in range(2000) {{
    x = (i % 50) * 16
    y = (i / 50) * 10
    s.rect(x, y, 12, 8, color"1f6f8b")
}}
s.rect(40, 40, 240, 120, color"d94f3d")
s.circle(400, 220, 90, color"f2c14e")
s.line(0, 0, 800, 450, color"7bd389", 3)
s.text("COGAME2 批量渲染", 60, 240, 28, color"ffffff")
s.end()
st = s.stats()
print(str(st["draws"]) + " draws / " + str(st["tris"]) + " tris")
s.snapshot(path"{}")
"#,
        out.to_string_lossy().replace('\\', "/")
    );
    let t = run_text(&src).unwrap();
    // 两个纹理（白块 + 文字）+ 少量，绝不可能是 2000+
    let draws: i32 = t.split_whitespace().next().unwrap().parse().unwrap();
    assert!(draws <= 4, "批处理失效：{}", t);
    assert!(std::fs::metadata(&out).unwrap().len() > 1000, "{}", t);
}
