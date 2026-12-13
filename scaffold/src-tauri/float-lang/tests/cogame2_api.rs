use float_lang::api::run_text;

fn px(path: &std::path::Path, w: usize, x: usize, y: usize) -> (u8, u8, u8) {
    let b = std::fs::read(path).expect("bmp 应该存在");
    let i = 54 + (y * w + x) * 4;
    (b[i + 2], b[i + 1], b[i])
}

#[test]
fn 描边三角形折行居中一起出图() {
    let dir = std::env::temp_dir().join("cg2_api");
    let _ = std::fs::create_dir_all(&dir);
    let out = dir.join("api.bmp");
    let p = out.to_string_lossy().replace('\\', "/");
    let src = format!(
        r#"
import cogame2 as g2

g2.begin(200, 200)
g2.clear(color"101820")
g2.rect_line(10, 10, 60, 40, 4, color"ff0000")
g2.triangle(80, 10, 130, 60, 80, 60, color"00ff00")
n = g2.text_box("手机端写代码要自动折行，这句话很长，肯定要断成两行以上", 10, 90, 100, 14, color"ffffff")
g2.text("居中", 100, 168, 16, color"ffff00", "center")
g2.end()
g2.snapshot(path"{}")
print("lines", n)
"#,
        p
    );
    let text = run_text(&src).unwrap();
    assert!(text.contains("lines"), "{}", text);

    // 描边：边上是红，内部是底色
    let (xr, xg, xb) = px(&out, 200, 11, 11);
    assert!(xr > 200 && xg < 40 && xb < 40, "描边应该是红：{},{},{}", xr, xg, xb);
    let (ir, ig, ib) = px(&out, 200, 35, 30);
    assert!(ir < 60 && ig < 60 && ib < 60, "描边内部应该还是底色：{},{},{}", ir, ig, ib);
    // 三角形填充
    let (tr, tg, tb) = px(&out, 200, 88, 45);
    assert!(tg > 200 && tr < 40 && tb < 40, "三角形应该是绿：{},{},{}", tr, tg, tb);
}
