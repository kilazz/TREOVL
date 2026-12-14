use super::*;
use treovl_core::engine::assets::build_typed_container;

#[test]
fn patches_one_field_without_touching_the_rest() {
    let original = build_typed_container(
        0x0041004B,
        &[
            (20, b"\x03\0\0\0old".to_vec()),
            (21, 42i32.to_le_bytes().to_vec()),
            (22, vec![1, 2, 3, 4]),
        ],
    );
    let patched = patch_typed_field(&original, 21, &99i32.to_le_bytes()).unwrap();
    assert_eq!(patched.len(), original.len());
    assert_ne!(patched, original);
    let (_, fields) = treovl_core::engine::assets::parse_typed_container(&patched).unwrap();
    assert_eq!(fields[1], (21, 99i32.to_le_bytes().to_vec()));
    assert_eq!(fields[2], (22, vec![1, 2, 3, 4]));
}

#[test]
fn refuses_a_size_change() {
    let original = build_typed_container(0x0041004B, &[(21, vec![1, 2, 3, 4])]);
    assert!(patch_typed_field(&original, 21, &[1, 2]).is_err());
}

#[test]
fn add_and_remove_a_field_keeps_the_rest() {
    let original = build_typed_container(0x0041004B, &[(20, vec![1, 2]), (21, vec![3, 4, 5])]);
    let added = rebuild_typed_field(&original, 30, Some(&[9, 9])).unwrap();
    let (_, fields) = treovl_core::engine::assets::parse_typed_container(&added).unwrap();
    assert_eq!(fields.len(), 3);
    assert_eq!(fields[2], (30, vec![9, 9]));
    let removed = rebuild_typed_field(&added, 30, None).unwrap();
    assert_eq!(removed, original);
}

#[test]
#[ignore = "set TREOVL_TEST_CHUNK to a typed container"]
fn shipped_chunk_fields_survive_rebuild() {
    let path = std::env::var_os("TREOVL_TEST_CHUNK").expect("TREOVL_TEST_CHUNK is not set");
    let bytes = std::fs::read(std::path::Path::new(&path)).unwrap();
    let (type_id, fields) = treovl_core::engine::assets::parse_typed_container(&bytes).unwrap();
    let rebuilt = build_typed_container(type_id, &fields);
    // The table encoding may be normalised; the decoded fields must match.
    assert_eq!(
        treovl_core::engine::assets::parse_typed_container(&rebuilt).unwrap(),
        (type_id, fields)
    );
}
