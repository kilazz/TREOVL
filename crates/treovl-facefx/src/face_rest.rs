//! Face-rig rest transforms from the 144-byte master bone list.
//!
//! FaceFX modifier deltas are expressed in the face rig's local space. To apply
//! them to a body skeleton without damping the amplitude, each delta must be
//! converted from the face rig's rest frame into the body rig's rest frame:
//!
//! ```text
//! translation = face_rest.translation + delta - body_rest.translation
//! rotation = body_rest⁻¹ * face_rest * delta * face_rest⁻¹ * body_rest
//! ```
//!
//! For the shipped Overlord rigs the two rest frames coincide for every facial
//! bone (verified: Jaw `(0, 0.324591, 0.156977)` in both), so the conversion is
//! the identity — but having the data lets us detect and handle rigs where it
//! is not, instead of silently damping every expression.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// One master-bone record's rest transform (the fields FaceFX needs).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FaceRigBone {
    pub name: String,
    /// Rest translation `(x, y, z)`.
    pub translation: [f32; 3],
    /// Rest quaternion `(x, y, z, w)`.
    pub rotation: [f32; 4],
}

/// Parses a run of 144-byte master bone records. Returns the longest valid run.
pub fn parse_face_rig_bones(data: &[u8]) -> Vec<FaceRigBone> {
    let mut best: Vec<FaceRigBone> = Vec::new();
    let mut o = 0usize;
    while o + 144 * 8 <= data.len() {
        let first = &data[o..o + 32];
        if !(first[0].is_ascii_alphabetic()
            && first.iter().all(|b| *b == 0 || (0x20..0x7f).contains(b)))
        {
            o += 1;
            continue;
        }
        let mut run = Vec::new();
        let mut p = o;
        while p + 144 <= data.len() {
            let raw = &data[p..p + 144];
            let name = String::from_utf8_lossy(&raw[..32])
                .chars()
                .take_while(|c| *c != '\0')
                .collect::<String>();
            let valid_name = name.len() >= 2
                && name.is_ascii()
                && name
                    .chars()
                    .all(|c| c.is_ascii_graphic() || c == '_' || c == ' ');
            let read_f32 =
                |off: usize| f32::from_le_bytes(raw[off..off + 4].try_into().unwrap_or_default());
            // Read name[32]; quaternion[4] at +96; translation[3] at +112.
            // Other bytes in each 144-byte record are not used.
            let rotation = [read_f32(96), read_f32(100), read_f32(104), read_f32(108)];
            let translation = [read_f32(112), read_f32(116), read_f32(120)];
            let ok = rotation
                .iter()
                .chain(translation.iter())
                .all(|v| v.is_finite() && v.abs() < 1.0e6);
            if !valid_name || !ok {
                break;
            }
            run.push(FaceRigBone {
                name,
                translation,
                rotation,
            });
            p += 144;
        }
        if run.len() > best.len() {
            best = run;
        }
        o += 144;
    }
    best
}

/// Indexes a bone list by name.
pub fn rest_index(bones: &[FaceRigBone]) -> HashMap<&str, &FaceRigBone> {
    bones.iter().map(|b| (b.name.as_str(), b)).collect()
}

/// Converts a FaceFX-space translation delta into body space given the face
/// and body rest translations. When the rest frames match this is a no-op;
/// otherwise it rebases the delta onto the body bone's rest position.
pub fn rebase_translation(
    face_rest: &FaceRigBone,
    body_rest: &FaceRigBone,
    delta: [f32; 3],
) -> [f32; 3] {
    [
        face_rest.translation[0] + delta[0] - body_rest.translation[0],
        face_rest.translation[1] + delta[1] - body_rest.translation[1],
        face_rest.translation[2] + delta[2] - body_rest.translation[2],
    ]
}

/// Conjugates a FaceFX-space rotation delta by the two rest rotations:
/// `q_body = body_rest⁻¹ * face_rest * q_delta * face_rest⁻¹ * body_rest`.
pub fn rebase_rotation(
    face_rest: &FaceRigBone,
    body_rest: &FaceRigBone,
    delta: [f32; 4],
) -> [f32; 4] {
    let fr = quat(face_rest.rotation);
    let br = quat(body_rest.rotation);
    let d = quat(delta);
    let out = conj(br) * fr * d * conj(fr) * br;
    [out.x, out.y, out.z, out.w]
}

fn quat(v: [f32; 4]) -> glam::Quat {
    glam::Quat::from_xyzw(v[0], v[1], v[2], v[3]).normalize()
}
fn conj(q: glam::Quat) -> glam::Quat {
    glam::Quat::from_xyzw(-q.x, -q.y, -q.z, q.w)
}

// ---------------------------------------------------------------------------
// One-time calibration from the DLL dumps (ground truth, no runtime dependency)
// ---------------------------------------------------------------------------

/// Converts a Z-up (DLL dump) translation to Y-up (native/viewer): `(x, z, -y)`.
#[inline]
pub fn zup_to_yup_translation(v: [f32; 3]) -> [f32; 3] {
    [v[0], v[2], -v[1]]
}

/// Conjugates a quaternion by the −90° X rotation that maps Z-up to Y-up.
/// `q_yup = C ⊗ q_zup ⊗ C⁻¹`, `C = (cos(-45°), sin(-45°), 0, 0)` in (w,x,y,z).
pub fn zup_to_yup_rotation(q: [f32; 4]) -> [f32; 4] {
    let c = glam::Quat::from_xyzw(
        -std::f32::consts::FRAC_1_SQRT_2,
        0.0,
        0.0,
        std::f32::consts::FRAC_1_SQRT_2,
    )
    .normalize();
    let out = c * quat(q) * conj(c);
    [out.x, out.y, out.z, out.w]
}

/// A minimal view of the `bones` array in a DLL dump JSON.
#[derive(Deserialize)]
struct Vec3Json {
    x: f32,
    y: f32,
    z: f32,
}
#[derive(Deserialize)]
struct QuatJson {
    x: f32,
    y: f32,
    z: f32,
    w: f32,
}

#[derive(Deserialize)]
struct DllBone {
    name: String,
    translation: Vec3Json,
    rotation: QuatJson,
}

#[derive(Deserialize)]
struct DllDump {
    bones: Vec<DllBone>,
}

/// Reads every `*.facefx.json` in `dll_dir` and returns the face-rig rest
/// transforms converted into Y-up. This is a **one-time calibration**: the
/// DLL dumps are shipped ground truth from the runtime actor and contain rest
/// positions for face-only bones (`Head25`, `Lips_Lower_C3`, ...) that are
/// absent from all static PRP/objects bone lists. No DLL is loaded here.
pub fn calibrate_from_dll_dumps(dll_dir: &std::path::Path) -> Vec<FaceRigBone> {
    let Ok(entries) = std::fs::read_dir(dll_dir) else {
        return Vec::new();
    };
    let mut out: Vec<FaceRigBone> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if !name.ends_with(".facefx.json") {
            continue;
        }
        let Ok(bytes) = std::fs::read(e.path()) else {
            continue;
        };
        let Ok(dump) = serde_json::from_slice::<DllDump>(&bytes) else {
            continue;
        };
        for b in dump.bones {
            if !seen.insert(b.name.clone()) {
                continue;
            }
            out.push(FaceRigBone {
                name: b.name,
                translation: zup_to_yup_translation([
                    b.translation.x,
                    b.translation.y,
                    b.translation.z,
                ]),
                // DLL rotation is (x, y, z, w); our FaceRigBone uses the same.
                rotation: zup_to_yup_rotation([
                    b.rotation.x,
                    b.rotation.y,
                    b.rotation.z,
                    b.rotation.w,
                ]),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rebases_translation_between_rest_frames() {
        let face = FaceRigBone {
            name: "Jaw".into(),
            translation: [0.0, 0.324591, 0.156977],
            rotation: [0.0, 0.0, 0.0, 1.0],
        };
        // Identical body rest frame → no change.
        let same = rebase_translation(&face, &face, [0.0, 0.18, 0.05]);
        for (a, b) in same.iter().zip([0.0, 0.18, 0.05].iter()) {
            assert!(
                (a - b).abs() < 1e-6,
                "same-rest rebase must be identity: {same:?}"
            );
        }
        // Different rest frame → delta is rebased.
        let body = FaceRigBone {
            name: "Jaw".into(),
            translation: [0.0, 0.5, 0.0],
            rotation: [0.0, 0.0, 0.0, 1.0],
        };
        let got = rebase_translation(&face, &body, [0.0, 0.18, 0.05]);
        assert!((got[1] - 0.004591).abs() < 1e-5, "got {got:?}");
    }

    #[test]
    fn zup_to_yup_matches_dll_native_pairs() {
        // DLL Eye_L (0.0628, -0.0069, 0.2536) → native (0.0628, 0.2536, 0.0069)
        let dll = [0.0628, -0.0069, 0.2536];
        let got = zup_to_yup_translation(dll);
        assert!((got[0] - 0.0628).abs() < 1e-6);
        assert!((got[1] - 0.2536).abs() < 1e-6);
        assert!((got[2] - 0.0069).abs() < 1e-6);
        // DLL Jaw (0, -0.157, 0.3246) → native (0, 0.3246, 0.157)
        let jaw = zup_to_yup_translation([0.0, -0.157, 0.3246]);
        assert!((jaw[1] - 0.3246).abs() < 1e-6 && (jaw[2] - 0.157).abs() < 1e-6);
    }

    #[test]
    fn rebase_rotation_is_identity_when_rests_match() {
        let rest = FaceRigBone {
            name: "Jaw".into(),
            translation: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
        };
        let delta = [0.442, 0.0, 0.0, -0.897];
        let got = rebase_rotation(&rest, &rest, delta);
        for (a, b) in got.iter().zip(delta.iter()) {
            assert!((a - b).abs() < 1e-3, "got {got:?} expected {delta:?}");
        }
    }
}
