//! COGAME 2D 的守门测试：真开窗、真画帧、真截图。
//! 窗口只活 30 帧（约半秒），跑完自己关，不打扰桌面。

#[test]
fn cogame_能开窗画帧并截图() {
    let shot = std::env::temp_dir().join("cogame_smoke.bmp");
    let _ = std::fs::remove_file(&shot);
    let path = shot.display().to_string().replace('\\', "/");
    let src = format!(
        r##"import cogame
cogame.open(480, 320, "COGAME 2D 冒烟")
int i = 0
while cogame.running() and i < 30
    cogame.clear("#101820")
    cogame.rect(20 + i * 8, 220, 44, 44, "#00d0f8")
    cogame.circle(400, 70, 26, "#ff6b6b")
    cogame.ring(90, 70, 30, 6, "#4f7cff")
    cogame.line(20, 120, 460, 120, "#2a3646", 2)
    cogame.text("COGAME 2D", 20, 20, 28, "#ffffff", true)
    if i == 20
        cogame.snapshot("{path}")
    cogame.flip()
    i = i + 1
cogame.close()
print("ok")
"##
    );
    let out = float_lang::run_text(&src).expect("COGAME 应该能跑起来");
    assert!(out.contains("ok"), "{}", out);
    let meta = std::fs::metadata(&shot).expect("截图没生成");
    assert!(meta.len() > 480 * 320 * 2, "截图太小：{}", meta.len());
}

/// 3D：相机 + z-buffer + 立方体 / 球 / 地面网格。真开窗跑 24 帧再截图。
#[test]
fn cogame_3d能开窗渲染并截图() {
    let shot = std::env::temp_dir().join("cogame_3d.bmp");
    let _ = std::fs::remove_file(&shot);
    let path = shot.display().to_string().replace('\\', "/");
    let src = format!(
        r##"import cogame
cogame.open(560, 360, "COGAME 3D 冒烟")
cogame.camera(58, 0.1, 500)
cogame.look(6, 4.2, 8, 0, 0.8, 0)
cogame.light(-0.5, -1, -0.4)
int i = 0
while cogame.running() and i < 24
    cogame.clear3("#0b1220")
    cogame.plane(0, 60, "#16202e")
    cogame.grid(0, 60, 4, "#22303f")
    cogame.reset()
    cogame.translate(0, 0.8, 0)
    cogame.rotate("y", i * 6)
    cogame.cube(0, 0, 0, 1.6, "#4f7cff")
    cogame.reset()
    cogame.translate(3.2, 1.1, -1.5)
    cogame.sphere(0, 0, 0, 1.1, "#00d0f8", 14)
    cogame.reset()
    cogame.translate(-3.2, 0.5, -1.2)
    cogame.box(0, 0, 0, 1.2, 1.0, 1.2, "#ff9f43")
    cogame.text3("3D", -0.4, 2.2, -1.2, 26, "#ffffff", true)
    if i == 18
        cogame.snapshot("{path}")
    cogame.flip()
    i = i + 1
cogame.close()
print("3d ok")
"##
    );
    let out = float_lang::run_text(&src).expect("COGAME 3D 应该能跑起来");
    assert!(out.contains("3d ok"), "{}", out);
    let meta = std::fs::metadata(&shot).expect("3D 截图没生成");
    assert!(meta.len() > 560 * 360 * 2, "截图太小：{}", meta.len());
}

