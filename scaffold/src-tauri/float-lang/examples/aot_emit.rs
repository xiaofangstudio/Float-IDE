// 把一段 Copper 源码翻成 Rust（AOT 的中间产物），打到 stdout。
// 用法：cargo run --example aot_emit -- 路径.co > main.rs
//
// 存在的意义：验收「AST → AOT」这一段时不用整台 IDE，
// 一条命令就能看某个语法/标准库调用被翻成了什么。
// 注意：必须先过 api::prepare（展开 import、宏），再把合并后的源码交给 parser。

use float_lang::{api, aot, parser};

fn main() {
    let path = std::env::args().nth(1).expect("用法：aot_emit <文件.co>");
    let src = std::fs::read_to_string(&path).expect("读源码失败");
    let dir = std::path::Path::new(&path).parent().map(|p| p.to_path_buf());
    let file = std::path::Path::new(&path)
        .file_name()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| "main.co".into());
    let p = match api::prepare(&file, &src, dir.as_deref()) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("准备失败：{}", e.message);
            std::process::exit(1);
        }
    };
    let prog = parser::parse_program(&file, &p.source);
    if !prog.errors.is_empty() {
        for e in &prog.errors {
            let e = api::remap_error(e.clone(), &p, &file);
            eprintln!("语法错误：{} 第 {} 行：{}", path, e.span.line, e.message);
        }
        std::process::exit(1);
    }
    match aot::emit(&prog) {
        Ok(code) => print!("{}", code),
        Err(e) => {
            eprintln!("AOT 失败（第 {} 行）：{}", e.line, e.message);
            std::process::exit(2);
        }
    }
}
