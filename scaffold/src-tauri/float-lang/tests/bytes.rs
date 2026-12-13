use float_lang::api::run_text;

#[test]
fn 读写下标与二进制整数() {
    let out = run_text(
        r#"
b = bytes(16)
b[0] = 255
b[1] = 1
b.write16(2, 4660)
b.write32le(4, 305419896)
out = str(b[0]) + " " + str(b[1]) + " " + str(b.read16(2)) + " " + str(b.read32le(4))
print(out)
"#,
    )
    .unwrap();
    assert!(out.contains("255 1 4660 305419896"), "{}", out);
}

#[test]
fn 字符串转字节与遍历() {
    let out = run_text(
        r#"
s = bytes("小方")
n = len(s)
t = s.to_str()
acc = 0
for x in bytes(3) {
    acc = acc + x
}
print(str(n) + " " + t + " " + str(acc))
"#,
    )
    .unwrap();
    assert!(out.contains("6 小方 0"), "{}", out);
}

#[test]
fn 切片与越界报错() {
    let ok = run_text(
        r#"
b = bytes("abcdef")
print(b[1:3].to_str())
"#,
    )
    .unwrap();
    assert!(ok.contains("bc"), "{}", ok);

    let err = run_text(
        r#"
b = bytes(2)
x = b.read32(0)
"#,
    )
    .unwrap_err();
    assert!(err.to_string().contains("越界"), "{}", err);
}

#[test]
fn 浮点往返() {
    let out = run_text(
        r#"
b = bytes(12)
b.writef32(0, 1.5)
b.writef64(4, 2.25)
print(str(b.readf32(0)) + " " + str(b.readf64(4)))
"#,
    )
    .unwrap();
    assert!(out.contains("1.5 2.25"), "{}", out);
}
