use super::*;

#[test]
fn disassembler_names_match_towerheart() {
    assert_eq!(opcode_name(1), "mov");
    assert_eq!(opcode_name(31), "dcl");
    assert_eq!(opcode_name(66), "texld");
    assert_eq!(opcode_name(200), "?");
    assert_eq!(register_type_name(10), "sampler");
    assert_eq!(register_name(1, 5, ShaderStage::Vertex), "v5");
    assert_eq!(register_name(3, 2, ShaderStage::Pixel), "t2");
    assert_eq!(register_name(4, 0, ShaderStage::Vertex), "oPos");
    assert!(!writes_result(0)); // nop
    assert!(!writes_result(30)); // label
    assert!(writes_result(31)); // dcl is not in TowerHeart writesResult's list
    assert!(writes_result(1));
    assert_eq!(texture_load_suffix(1 << 16), "p");
    assert_eq!(component_name(3), "w");
}

#[test]
fn console_header_consistency() {
    let mut blob = Vec::new();
    for word in [
        ConsoleHeader::VERTEX_MAGIC,
        16, // first part
        4,  // second part
        0,  // reserved
    ] {
        blob.extend_from_slice(&word.to_be_bytes());
    }
    blob.extend_from_slice(&[0u8; 4]);
    let header = ConsoleHeader::from_big_endian(&blob).unwrap();
    assert!(header.consistent(ShaderStage::Vertex, blob.len()));
    assert!(!header.consistent(ShaderStage::Pixel, blob.len()));
    assert!(!header.consistent(ShaderStage::Vertex, 24));
    assert!(ConsoleHeader::from_big_endian(&[0u8; 8]).is_err());
}

#[test]
fn record_classes_and_names_match_towerheart() {
    assert!(is_program(VERTEX_SHADER_CLASS));
    assert!(is_program(PIXEL_SHADER_CLASS));
    assert!(!is_program(SHADER_INCLUDE_CLASS));
    assert!(is_include(SHADER_INCLUDE_CLASS));
    assert_eq!(stage_name(ShaderStage::Vertex), "vertex");
    assert_eq!(register_set_name(RegisterSet::Sampler), "sampler");
    assert_eq!(
        parameter_class_name(ParameterClass::MatrixRows),
        "matrixRows"
    );
    assert_eq!(
        parameter_type_name(ParameterType::TextureCube),
        "textureCUBE"
    );
    assert_eq!(input_usage_name(InputUsage::PointSize), "psize");
}
