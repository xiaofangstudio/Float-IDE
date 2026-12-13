/* 教程代码守卫：三卷图形教程里每个 copper 代码块都必须能编译。
 *
 * 只编译、不运行——所以开窗口、while 循环都不影响（不会真的跑）。
 * 这样改库改出破坏性变更、或者教程里手滑写错语法，测试会先炸。
 */
use float_lang::api::compile_source;
use std::path::PathBuf;

fn 反转义(raw: &str) -> String {
    let b: Vec<char> = raw.chars().collect();
    let mut s = String::new();
    let mut j = 0;
    while j < b.len() {
        if b[j] == '\\' && j + 1 < b.len() {
            match b[j + 1] {
                'n' => s.push('\n'),
                't' => s.push('\t'),
                'r' => s.push('\r'),
                '"' => s.push('"'),
                '\\' => s.push('\\'),
                '/' => s.push('/'),
                'u' => {
                    // \uXXXX：够用即可，教程里基本不出现
                    let hex: String = b.iter().skip(j + 2).take(4).collect();
                    if let Ok(n) = u32::from_str_radix(&hex, 16) {
                        if let Some(c) = char::from_u32(n) {
                            s.push(c);
                        }
                    }
                    j += 6;
                    continue;
                }
                o => s.push(o),
            }
            j += 2;
        } else {
            s.push(b[j]);
            j += 1;
        }
    }
    s
}

fn 抽出代码(json: &str) -> Vec<String> {
    let b: Vec<char> = json.chars().collect();
    let key: Vec<char> = "\"code\": \"".chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i + key.len() <= b.len() {
        if b[i..i + key.len()] == key[..] {
            let start = i + key.len();
            let mut j = start;
            let mut raw = String::new();
            while j < b.len() && b[j] != '"' {
                if b[j] == '\\' && j + 1 < b.len() {
                    raw.push(b[j]);
                    raw.push(b[j + 1]);
                    j += 2;
                } else {
                    raw.push(b[j]);
                    j += 1;
                }
            }
            out.push(反转义(&raw));
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

#[test]
fn 图形教程的代码块都能编译() {
    let docs: PathBuf = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("..")
        .join("copper_env")
        .join("docs");
    let files = ["tutorial-cogl.json", "tutorial-cogame2.json", "tutorial-cogame3.json"];
    let mut total = 0;
    for f in files {
        let path = docs.join(f);
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("读不到 {}：{}", path.display(), e));
        let codes = 抽出代码(&text);
        assert!(!codes.is_empty(), "{} 里没抽到代码块", f);
        for (k, code) in codes.iter().enumerate() {
            total += 1;
            if let Err(e) = compile_source("t.co", code, None) {
                panic!("{} 第 {} 段编译失败：{}\n---\n{}", f, k + 1, e, code);
            }
        }
    }
    assert!(total >= 30, "代码块数量不对：{}", total);
}

/// 能跑的那部分示例，真的跑一遍：不许开窗、不许读外部资源，其余必须在 VM 里跑通。
#[test]
fn 不开窗的示例真能跑出结果() {
    let docs: PathBuf = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("..")
        .join("copper_env")
        .join("docs");
    let files = ["tutorial-cogl.json", "tutorial-cogame2.json", "tutorial-cogame3.json"];
    let danger = [
        "open(", "begin(", "snapshot", "texture(", "obj(", "gltf(", "sound(", "music(", "while ",
    ];
    let mut ran = 0;
    for f in files {
        let text = std::fs::read_to_string(docs.join(f)).unwrap();
        for (k, code) in 抽出代码(&text).iter().enumerate() {
            if !code.contains("import ") {
                continue;
            }
            if danger.iter().any(|d| code.contains(d)) {
                continue;
            }
            match float_lang::api::run_text(code) {
                Ok(_) => ran += 1,
                Err(e) => panic!("{} 第 {} 段运行失败：{}\n---\n{}", f, k + 1, e, code),
            }
        }
    }
    assert!(ran >= 8, "实际只跑通 {} 段，太少了（过滤条件可能写错了）", ran);
}
