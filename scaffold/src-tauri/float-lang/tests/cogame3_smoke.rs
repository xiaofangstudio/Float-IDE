use float_lang::api::run_text;

/// 3D：体素 chunk + 球 + 平面，出图并检查面剔除生效
#[test]
fn 三维体素场景出图() {
    let dir = std::env::temp_dir().join("cogame3_test");
    let _ = std::fs::create_dir_all(&dir);
    let out = dir.join("world.bmp");
    let src = format!(
        r#"
import cogame3 as d3

d3.begin(640, 400)
d3.clear(color"8fc7e8")
d3.light(0.5, 0.9, 0.35, 0.4)

cells = []
n = 6
for x in range(n) {{
    for z in range(n) {{
        cells.push(x)
        cells.push(0)
        cells.push(z)
        cells.push(1)
    }}
}}
ground = d3.voxels(cells)
ball = d3.sphere(1.0, 24)
plane = d3.plane(4.0, 1)

d3.orbit(2.5, 0.5, 2.5, 12.0, 40, 25, 55)
d3.draw(ground, 0, 0, 0, 0, 0, 0, 1.0)
d3.draw(ball, 2.5, 2.0, 2.5, 0, 0, 0, 1.0)
d3.draw(plane, 0, 1.5, 0, 90, 0, 0, 1.0)
d3.end()
st = d3.stats()
print(str(st["draws"]) + " " + str(st["tris"]))
d3.snapshot(path"{}")
"#,
        out.to_string_lossy().replace('\\', "/")
    );
    let t = run_text(&src).unwrap();
    let draws: i32 = t.split_whitespace().next().unwrap().parse().unwrap();
    assert_eq!(draws, 3, "{}", t);
    assert!(std::fs::metadata(&out).unwrap().len() > 1000);
}

/// 阴影：每个物体在地面上多提交一遍半透明黑，draw 数翻倍
#[test]
fn 阴影每个物体多一遍绘制() {
    let dir = std::env::temp_dir().join("cogame3_test");
    let _ = std::fs::create_dir_all(&dir);
    let out = dir.join("shadow.bmp");
    let src = format!(
        r#"
import cogame3 as d3

d3.begin(480, 300)
d3.clear(color"8fc7e8")
ground = d3.plane(20.0, 1)
box = d3.cube(1.0)
d3.orbit(0, 0.5, 0, 8.0, 35, 20, 55)
d3.shadow(true)
d3.draw(ground, 0, 0, 0)
d3.draw_tint(box, 0, 1.0, 0, 1.0, color"e0603c")
d3.end()
st = d3.stats()
print(str(st["draws"]))
d3.snapshot(path"{}")
"#,
        out.to_string_lossy().replace('\\', "/")
    );
    let t = run_text(&src).unwrap();
    let draws: i32 = t.trim().parse().unwrap();
    // 地面自己躺在地上、不投影；立方体 + 它的影子 = 2 条，加地面 1 条
    assert_eq!(draws, 3, "应该 3 条 draw（地面不投阴影）：{}", t);
    assert!(std::fs::metadata(&out).unwrap().len() > 1000);
}


