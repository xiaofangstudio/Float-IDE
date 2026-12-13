//! 源码预处理里的两件"看起来像糖、其实零成本"的事：
//!
//! 1. **模块别名**：`import cogl as g` 之后，`g.draw(...)` 直接当 `cogl.draw(...)` 用。
//!    内建库没有文件可摊平，名字就是命名空间；这一层把别名在文本上换掉，
//!    解析器/VM/AOT 全都不用知道"别名"这个词存在。
//! 2. **标签字符串**：`path"res/a.png"` 就是普通字符串；`color"101820"` 直接落成
//!    整数 `0x101820`。写起来读得懂，跑起来没有任何运行期开销。
//!
//! 两条都是逐行原地替换，**行数一个不动**——报错行号照样对得上原文件。

use std::collections::HashMap;

pub fn expand(src: &str, aliases: &HashMap<String, String>) -> String {
    let mut out = String::with_capacity(src.len() + 16);
    let mut first = true;
    for line in src.split('\n') {
        if !first {
            out.push('\n');
        }
        first = false;
        rewrite_line(line, aliases, &mut out);
    }
    out
}

fn rewrite_line(line: &str, aliases: &HashMap<String, String>, out: &mut String) {
    let chars: Vec<char> = line.chars().collect();
    let n = chars.len();
    let mut i = 0;
    while i < n {
        let c = chars[i];
        // 字符串原样抄：里面的 g.xxx / color"…" 都是数据，不是代码
        if c == '"' || c == '\'' {
            let q = c;
            out.push(q);
            i += 1;
            while i < n {
                let ch = chars[i];
                if ch == '\\' && i + 1 < n {
                    out.push(ch);
                    out.push(chars[i + 1]);
                    i += 2;
                    continue;
                }
                out.push(ch);
                i += 1;
                if ch == q {
                    break;
                }
            }
            continue;
        }
        // 注释剩下的原样抄
        if c == '#' || (c == '/' && i + 1 < n && chars[i + 1] == '/') {
            out.extend(chars[i..].iter());
            return;
        }
        if c.is_alphanumeric() || c == '_' {
            let start = i;
            while i < n && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            // 标签字符串：标识符后面紧贴一个左引号
            if i < n && chars[i] == '"' && (word == "path" || word == "color") {
                let mut s = String::new();
                i += 1;
                while i < n {
                    let ch = chars[i];
                    if ch == '\\' && i + 1 < n {
                        s.push(chars[i + 1]);
                        i += 2;
                        continue;
                    }
                    i += 1;
                    if ch == '"' {
                        break;
                    }
                    s.push(ch);
                }
                if word == "color" {
                    out.push_str(&color_to_int(&s));
                } else {
                    out.push('"');
                    out.push_str(&s);
                    out.push('"');
                }
                continue;
            }
            // 模块别名：只换标识符本身，点号留给下一轮
            if i < n && chars[i] == '.' {
                match aliases.get(&word) {
                    Some(real) => out.push_str(real),
                    None => out.push_str(&word),
                }
                continue;
            }
            out.push_str(&word);
            continue;
        }
        out.push(c);
        i += 1;
    }
}

/// `"101820"` → `0x101820`；`"#fff"` → `0xffffff`。
/// 认不出来就原样当整数写出去，让解析器去报那一行，不在这里瞎猜。
fn color_to_int(s: &str) -> String {
    let h = s.trim().trim_start_matches('#');
    let all_hex = !h.is_empty() && h.chars().all(|c| c.is_ascii_hexdigit());
    if !all_hex {
        return format!("0x{}", h);
    }
    let full = if h.len() == 3 {
        h.chars().flat_map(|c| [c, c]).collect::<String>()
    } else {
        h.to_string()
    };
    format!("0x{}", full)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(line: &str) -> String {
        expand(line, &HashMap::new())
    }

    #[test]
    fn 路径标签就是字符串() {
        assert_eq!(one(r#"a = path"res/图.png""#), r#"a = "res/图.png""#);
    }

    #[test]
    fn 颜色落成整数() {
        assert_eq!(one(r#"g.clear(color"101820")"#), "g.clear(0x101820)");
        assert_eq!(one(r##"c = color"#fff""##), "c = 0xffffff");
    }

    #[test]
    fn 字符串里的东西不动() {
        assert_eq!(one(r##"s = "path\"x\" color\"fff\"""##), r##"s = "path\"x\" color\"fff\"""##);
    }

    #[test]
    fn 别名换掉前缀() {
        let mut m = HashMap::new();
        m.insert("g".to_string(), "cogl".to_string());
        assert_eq!(expand("g.draw(1)", &m), "cogl.draw(1)");
        assert_eq!(expand(r#"g.text("g.x")"#, &m), r#"cogl.text("g.x")"#);
        assert_eq!(expand("gg.draw(1)", &m), "gg.draw(1)");
    }

    #[test]
    fn 行数不变() {
        let src = "a = 1\nb = 2\n\nc = 3\n";
        assert_eq!(src.lines().count(), expand(src, &HashMap::new()).lines().count());
    }
}
