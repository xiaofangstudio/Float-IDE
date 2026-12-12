use float_lang::run_text;

fn out(src: &str) -> String {
    match run_text(src) {
        Ok(s) => s,
        Err(e) => panic!("运行失败：{}", e),
    }
}

#[test]
fn f_前缀字符串当插值() {
    assert_eq!(out("print(f\"{1+1}\")"), "2\n");
    assert_eq!(out("string name = \"小方\"\nprint(f\"你好 {name}！\")"), "你好 小方！\n");
    assert_eq!(out("print(f\"\")"), "\n");
}

#[test]
fn f_前缀与普通插值等价() {
    assert_eq!(out("print(f\"共 {3} 个\")"), out("print(\"共 {3} 个\")"));
}

#[test]
fn f_花括号拼接仍然可用() {
    assert_eq!(out("print(f{\"共\", 3, \"个\"})"), "共3个\n");
}

#[test]
fn f_前缀里转义照旧() {
    assert_eq!(out("print(f\"\\{不是插值\\}\")"), "{不是插值}\n");
}

#[test]
fn f_前缀能走_aot() {
    let prog = float_lang::parser::parse_program("t.co", "string n = \"小方\"\nprint(f\"你好 {n}！\")\n");
    assert!(prog.errors.is_empty(), "{:?}", prog.errors);
    let r = float_lang::aot::emit(&prog).expect("f 前缀应该能翻成 Rust");
    assert!(r.contains("println!"), "缺 println");
}
