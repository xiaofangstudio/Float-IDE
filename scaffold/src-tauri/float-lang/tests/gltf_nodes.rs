use float_lang::{cogame3, cogl, Value};

#[test]
fn 多节点多图元全部按变换摆进去() {
    let dir = std::env::temp_dir().join("gltf_nodes");
    let _ = std::fs::create_dir_all(&dir);
    let bin = dir.join("data.bin");
    let mut raw: Vec<u8> = Vec::new();
    let tri: [[f32; 3]; 3] = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
    for _ in 0..2 {
        for p in tri.iter() {
            for c in p.iter() {
                raw.extend_from_slice(&c.to_le_bytes());
            }
        }
    }
    std::fs::write(&bin, &raw).unwrap();

    let doc = format!(
        r#"{{
  "asset": {{ "version": "2.0" }},
  "buffers": [{{ "byteLength": {}, "uri": "data.bin" }}],
  "bufferViews": [
    {{ "buffer": 0, "byteOffset": 0, "byteLength": 36 }},
    {{ "buffer": 0, "byteOffset": 36, "byteLength": 36 }}
  ],
  "accessors": [
    {{ "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3" }},
    {{ "bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC3" }}
  ],
  "meshes": [
    {{ "primitives": [{{ "attributes": {{ "POSITION": 0 }} }}] }},
    {{ "primitives": [{{ "attributes": {{ "POSITION": 1 }} }}] }}
  ],
  "nodes": [
    {{ "mesh": 0, "translation": [10, 0, 0] }},
    {{ "mesh": 1, "translation": [0, 20, 0], "scale": [2, 2, 2] }}
  ],
  "scenes": [{{ "nodes": [0, 1] }}],
  "scene": 0
}}"#,
        raw.len()
    );
    let file = dir.join("two.gltf");
    std::fs::write(&file, doc).unwrap();

    let p = file.to_string_lossy().replace('\\', "/");
    let h = cogame3::call("gltf", &[Value::str(&p)]).expect("应该能加载");
    let mesh = h.as_int().unwrap() as usize;
    let verts = cogl::with_gpu(|g| g.meshes[mesh - 1].verts.clone());
    assert_eq!(verts.len(), 6, "两个 mesh 的顶点都要合进来");
    assert!(
        verts.iter().any(|v| (v.x - 10.0).abs() < 1e-3 && v.x.abs() > 1.0),
        "第一个节点的平移没生效"
    );
    assert!(
        verts.iter().any(|v| (v.y - 22.0).abs() < 1e-3),
        "第二个节点的缩放+平移没生效"
    );
}
