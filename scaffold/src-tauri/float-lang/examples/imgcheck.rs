// 图片解码验收：cargo run --example imgcheck -- 图1 图2 ... 输出目录
use float_lang::{gfx, img};

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let out_dir = if args.len() > 1 { args.pop().unwrap() } else { ".".to_string() };
    std::fs::create_dir_all(&out_dir).ok();
    for p in args {
        match img::load(&p) {
            Ok(im) => {
                println!("{} -> {}x{} 字节 {}", p, im.w, im.h, im.px.len());
                // 拼到一块画布上，存 BMP 方便肉眼看
                let cw = im.w + 40;
                let ch = im.h + 40;
                if let Ok(mut c) = gfx::Canvas::offscreen(cw, ch) {
                    c.fill(0x0020_1010);
                    c.image(&im, 20, 20, im.w, im.h, 1.0);
                    c.mark_opaque();
                    let name = std::path::Path::new(&p)
                        .file_stem()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_else(|| "img".into());
                    let dst = format!("{}/{}.bmp", out_dir.replace('\\', "/"), name);
                    match gfx::save_bmp(&dst, &c) {
                        Ok(_) => println!("  已存 {dst}"),
                        Err(e) => println!("  存图失败：{e}"),
                    }
                }
            }
            Err(e) => println!("{} -> 失败：{}", p, e),
        }
    }
}
