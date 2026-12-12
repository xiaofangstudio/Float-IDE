// 贴图裁切/缩放验收：cargo run --example imgput -- 图 输出bmp
use float_lang::{gfx, img};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 2 {
        println!("用法：imgput 图 出.bmp");
        return;
    }
    let im = img::load(&a[0]).expect("读图失败");
    println!("源图 {}x{}", im.w, im.h);
    let mut c = gfx::Canvas::offscreen(760, 300).expect("画布");
    c.fill(0xff20_1010);
    // 左：原样拉伸铺满 300x100
    c.image(&im, 20, 20, 300, 100, 1.0);
    // 右：取中间 100x100 的一块 cover 到 200x200
    let vw = (200.0f64).min(im.w as f64);
    let sx = (im.w as f64 - vw) / 2.0;
    c.image_rect(&im, sx, 0.0, vw, im.h as f64, 340, 20, 200, 200, 1.0);
    c.mark_opaque();
    gfx::save_bmp(&a[1], &c).expect("存图");
    println!("已存 {}", a[1]);
}
