use super::{
    InputUsage, SamplerKind, ShaderStage, disassemble, parse_constant_table, parse_shader_bytecode,
    sampler_kind_name, sanitize_hlsl_for_fxc,
};

#[test]
fn collapses_a_single_member_struct_array() {
    let src = "struct struct1\n{\n float3 Dir;\n float4 Color;\n};\n\
                   float4 FogValues : register(c8);\n\
                   struct1 DL[4] : register(c2);\n\
                   float3 t = DL[0].Dir + DL[2].Dir + FogValues.xyz;\n";
    let out = sanitize_hlsl_for_fxc(src);
    assert!(out.contains("float3 DL[4] : register(c2);"));
    assert!(out.contains("DL[0] + DL[2]"));
    assert!(!out.contains("struct1"));
    assert!(out.contains("float4 FogValues : register(c8);"));
}

#[test]
fn internal_hlsl_uses_element_50_and_keeps_the_real_name() {
    use crate::engine::assets::build_typed_container;
    use crate::engine::format::write_length_prefixed_string;
    let source = b"struct TLight { float3 Dir; };\r\n";
    let mut source_element = (source.len() as u32).to_le_bytes().to_vec();
    source_element.extend_from_slice(source);
    let chunk = build_typed_container(
        0x0041_00BB,
        &[
            (20, write_length_prefixed_string("[SHADERS]VS\\0")),
            (21, write_length_prefixed_string("VSTypes")),
            (50, source_element),
            (19, vec![0xff; 4]),
            (1, vec![0]),
        ],
    );
    let (bytes, kind, name) = super::export_shader(&chunk).unwrap();
    assert_eq!(kind, super::ShaderType::InternalHLSL);
    assert_eq!(name, "VSTypes");
    assert_eq!(bytes, source);
}

#[test]
fn keeps_structs_with_several_used_members() {
    let src = "struct struct2\n{\n float4 Color;\n float3 Pos;\n};\n\
                   struct2 PL[5] : register(c21);\n\
                   float3 x = PL[0].Pos + PL[1].Color.xyz;\n";
    let out = sanitize_hlsl_for_fxc(src);
    assert!(out.contains("struct2 PL[5] : register(c21);"));
    assert!(out.contains("PL[0].Pos"));
    assert!(out.contains("PL[1].Color"));
}

#[test]
fn parses_constant_table() {
    let mut table = vec![0u8; 96];
    let put32 = |at: usize, value: u32, buf: &mut Vec<u8>| {
        buf[at..at + 4].copy_from_slice(&value.to_le_bytes());
    };
    let put16 = |at: usize, value: u16, buf: &mut Vec<u8>| {
        buf[at..at + 2].copy_from_slice(&value.to_le_bytes());
    };
    put32(0, 28, &mut table);
    put32(4, 28, &mut table); // creator
    put32(8, 0xFFFE0200, &mut table);
    put32(12, 1, &mut table); // one constant
    put32(16, 44, &mut table); // info offset
    put32(20, 8, &mut table); // row-major
    put32(24, 36, &mut table); // target
    table[28..36].copy_from_slice(b"creator\0");
    table[36..43].copy_from_slice(b"vs_2_0\0");
    put32(44, 64, &mut table); // name
    put16(48, 2, &mut table); // Float4
    put16(50, 19, &mut table);
    put16(52, 1, &mut table);
    put32(56, 72, &mut table); // type info
    put32(60, 0, &mut table); // no default
    table[64..70].copy_from_slice(b"Light\0");
    put16(72, 1, &mut table); // Vector
    put16(74, 3, &mut table); // Float
    put16(76, 1, &mut table); // rows
    put16(78, 3, &mut table); // columns
    put16(80, 1, &mut table); // elements
    let parsed = parse_constant_table(&table).unwrap();
    assert_eq!(parsed.target, "vs_2_0");
    assert_eq!(parsed.creator, "creator");
    assert_eq!(parsed.version, 0xFFFE0200);
    let constant = parsed.find("Light").unwrap();
    assert_eq!(constant.register_set, 2);
    assert_eq!(constant.register_index, 19);
    assert_eq!(constant.type_.parameter_type, 3);
    assert_eq!(constant.type_.columns, 3);
}

#[test]
fn parses_shader_token_stream() {
    let mut tokens = Vec::new();
    tokens.extend_from_slice(&0xFFFE0200u32.to_le_bytes()); // vs_2_0
    tokens.extend_from_slice(&0u32.to_le_bytes()); // opcode 0, no parameters
    tokens.extend_from_slice(&66u32.to_le_bytes()); // texld, no parameters
    tokens.extend_from_slice(&0x0000_FFFFu32.to_le_bytes()); // end
    let code = parse_shader_bytecode(&tokens).unwrap();
    assert_eq!(code.stage, ShaderStage::Vertex);
    assert_eq!(code.profile(), "vs_2_0");
    assert_eq!(code.instructions, 2);
    assert_eq!(code.texture_loads, 1);
    assert!(parse_shader_bytecode(&[0u8; 8]).is_err());
}

#[test]
fn parses_dcl_declarations() {
    let mut tokens = Vec::new();
    tokens.extend_from_slice(&0xFFFE0200u32.to_le_bytes());
    tokens.extend_from_slice(&(31u32 | (2 << 24)).to_le_bytes()); // dcl, 2 params
    tokens.extend_from_slice(&0u32.to_le_bytes()); // position, usage index 0
    tokens.extend_from_slice(&(0x1000_0000u32 | 5).to_le_bytes()); // input v5
    tokens.extend_from_slice(&(31u32 | (2 << 24)).to_le_bytes()); // dcl, 2 params
    tokens.extend_from_slice(&(3u32 << 27).to_le_bytes()); // cube
    let target = ((10u32 & 7) << 28) | (((10u32 >> 3) & 3) << 11) | 2;
    tokens.extend_from_slice(&target.to_le_bytes()); // sampler s2
    tokens.extend_from_slice(&0x0000_FFFFu32.to_le_bytes());
    let code = parse_shader_bytecode(&tokens).unwrap();
    assert_eq!(code.instructions, 0);
    assert_eq!(code.inputs.len(), 1);
    assert_eq!(code.inputs[0].usage, InputUsage::Position);
    assert_eq!(code.inputs[0].register_index, 5);
    assert!(code.declares_input(InputUsage::Position));
    assert_eq!(code.samplers.len(), 1);
    assert_eq!(code.samplers[0].kind, SamplerKind::Cube);
    assert_eq!(code.samplers[0].register_index, 2);
    assert_eq!(sampler_kind_name(SamplerKind::Cube), "cube");
}

#[test]
fn disassembles_instructions_to_assembly_text() {
    let mut tokens = Vec::new();
    tokens.extend_from_slice(&0xFFFE0200u32.to_le_bytes()); // vs_2_0
    tokens.extend_from_slice(&(1u32 | (2 << 24)).to_le_bytes()); // mov, dest + source
    tokens.extend_from_slice(&(0xFu32 << 16).to_le_bytes()); // destination r0, full mask
    let source = (1u32 << 28) | 1 | (1 << 18) | (2 << 20) | (3 << 22); // v1, xyz swizzle identity
    tokens.extend_from_slice(&source.to_le_bytes());
    tokens.extend_from_slice(&(81u32 | (5 << 24)).to_le_bytes()); // def, 4 constants
    tokens.extend_from_slice(&((2u32 << 28) | (0xF << 16)).to_le_bytes()); // c0
    for value in [1.0f32, 2.0, 3.0, 4.0] {
        tokens.extend_from_slice(&value.to_le_bytes());
    }
    tokens.extend_from_slice(&0x0000_FFFFu32.to_le_bytes());
    let listing = disassemble(&tokens).unwrap();
    assert_eq!(listing.profile(), "vs_2_0");
    assert_eq!(listing.instructions.len(), 2);
    assert_eq!(listing.instructions[0].text(), "mov r0, v1");
    assert_eq!(listing.instructions[1].text(), "def c0, 1, 2, 3, 4");
    assert!(listing.text().contains("vs_2_0\nmov r0, v1\n"));
}
