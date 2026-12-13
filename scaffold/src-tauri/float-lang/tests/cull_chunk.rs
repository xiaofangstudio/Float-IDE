use float_lang::api::run_text;

#[test]
fn 画面外的大块不提交() {
    let dir = std::env::temp_dir().join("cull_test");
    let _ = std::fs::create_dir_all(&dir);
    let out = dir.join("cull.bmp");
    let p = out.to_string_lossy().replace('\\', "/");
    let src = format!(
        r#"
import cogame3 as d3

d3.open(320, 240, "cull")
d3.begin(320, 240)
d3.camera(0, 2, 6, 0, 0, 0)
d3.clear(color"203040")
near = d3.sphere(1, 40)
far = d3.sphere(1, 40)
d3.draw(near, 0, 0, 0, 0, 0, 0, 1)
d3.draw(far, 9999, 0, 0, 0, 0, 0, 1)
d3.end()
s = d3.stats()
d3.snapshot(path"{}")
print("draws", s["draws"])
"#,
        p
    );
    let text = run_text(&src).unwrap();
    assert!(text.contains("draws 1"), "远处的球应该被整块剔掉：{}", text);
}
