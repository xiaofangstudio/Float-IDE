use float_lang::api::run_text;

/// draw call 吞吐。release 下跑：
/// `cargo test --release --test cogl_bench -- --ignored --nocapture`
#[test]
#[ignore]
fn 五万次绘制吞吐() {
    for n in [5000usize, 20000, 50000] {
        let src = format!(
            r#"
import cogl as g

g.offline(960, 540)
p = g.pipe("flat")
g.pipe_set(p, "cull", false)
m = g.mesh()
g.quad(m, -0.4, -0.4, 0.8, 0.8)
cam = g.ortho(-100, 100, 100, -100, -1, 1)
best = 99999.0
for f in range(20) {{
    g.begin()
    g.clear(color"101418")
    for i in range({n}) {{
        x = (i % 250) * 0.8 - 100
        y = (i / 250) * 0.8 - 80
        g.draw(p, m, g.mul(cam, g.trans(x, y, 0)), 0)
    }}
    g.end()
    st = g.stats()
    if st["ms"] < best {{
        best = st["ms"]
    }}
}}
print("n={n} best=" + str(best) + " tris=" + str(g.stats()["tris"]))
"#,
            n = n
        );
        let out = run_text(&src).unwrap();
        println!("{}", out.trim());
    }
}
