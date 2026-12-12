// 直接跑一个 .co 文件（调试/验收用）：cargo run --example run_file -- 路径.co
fn main() {
    let path = std::env::args().nth(1).expect("用法：run_file <文件.co>");
    let body = std::fs::read_to_string(&path).expect("读源码失败");
    let file = std::path::Path::new(&path)
        .file_name()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| "main.co".into());
    let dir = std::path::Path::new(&path)
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| ".".into());
    match float_lang::api::run_from_stdin(&file, &body, Some(std::path::Path::new(&dir))) {
        Ok(o) => print!("{}", o.output),
        Err(e) => {
            eprintln!("错误：{}", e.message);
            std::process::exit(1);
        }
    }
}
