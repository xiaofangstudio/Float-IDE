use float_lang::api::run_text;

#[test]
fn 离屏画个立方体并出图() {
    let dir = std::env::temp_dir().join("cogl_test");
    let _ = std::fs::create_dir_all(&dir);
    let out = dir.join("cube.bmp");
    let src = format!(
        r#"
import cogl as g

g.offline(320, 240)
p = g.pipe("texlit")
m = g.mesh()
g.rgba(m, 1.0, 1.0, 1.0, 1.0)
g.cube(m, 1.0)
g.light(0.4, 0.8, 0.3, 0.3)
proj = g.persp(60, 320 / 240, 0.1, 50)
view = g.look(2.6, 2.0, 2.6, 0, 0, 0, 0, 1, 0)
g.begin()
g.clear(color"101418")
g.draw(p, m, g.mul(proj, view), 0)
g.end()
g.snapshot(path"{}")
s = g.stats()
print(str(s["draws"]) + " " + str(s["tris"]))
"#,
        out.to_string_lossy().replace('\\', "/")
    );
    let text = run_text(&src).unwrap();
    assert!(text.contains("1 12"), "{}", text);
    let meta = std::fs::metadata(&out).expect("bmp 应该已经写出来");
    assert!(meta.len() > 54 + 320 * 240 * 4 - 10, "bmp 大小不对：{}", meta.len());
}
