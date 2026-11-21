//! Face-rig rest transforms from the 144-byte master bone list.
//!
//! FaceFX modifier deltas are expressed in the face rig's local space. To apply
//! them to a body skeleton without damping the amplitude, each delta must be
//! converted from the face rig's rest frame into the body rig's rest frame:
//!
//! ```text
//! face_anim = face_rest ∘ face_delta
//! body_delta = body_rest⁻¹ ∘ face_anim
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
            // Layout: name[32], matrix[16 f64? -> 16 f32], rotation[4], translation[3].
            // The implementation below mirrors `RawObjectBone` (64 + 16 + 12...).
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
