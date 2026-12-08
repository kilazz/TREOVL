use bytemuck::{Pod, Zeroable};
use glam::{EulerRot, Quat, Vec2, Vec3, Vec4};
use serde::{Deserialize, Serialize};

/// The Direct3D 9 axis conversion.
///
/// The mesh chunks are authored Z-up, the world is Y-up. The skeleton chunks are
/// already stored in the Y-up world space, so they must NOT be run through this
/// conversion - doing so turns the character on its side and detaches the skeleton
/// from the model.
#[inline]
pub fn dx9_to_world(v: Vec3) -> Vec3 {
    Vec3::new(v.x, -v.z, v.y)
}

/// Inverse of [`dx9_to_world`]: world space back to the mesh chunks' Z-up space.
#[inline]
pub fn world_to_dx9(v: Vec3) -> Vec3 {
    Vec3::new(v.x, v.z, -v.y)
}

/// Rotates a world space position according to the viewport's up axis setting.
#[inline]
pub fn apply_up_axis(v: Vec3, up_axis: u32) -> Vec3 {
    match up_axis {
        1 => Vec3::new(v.x, -v.z, v.y),
        2 => Vec3::new(v.x, v.z, -v.y),
        3 => Vec3::new(v.x, -v.y, -v.z),
        4 => Vec3::new(-v.y, v.x, v.z),
        5 => Vec3::new(v.y, -v.x, v.z),
        _ => v,
    }
}

/// Maximum number of bones a single skinning palette can address.
///
/// The mesh vertex format stores joint indices as a single byte, so 256 entries is the
/// hard upper bound. Meshes with more bones than this are clamped, which corrupts the
/// affected vertices, so the diagnostics report it explicitly.
pub const MAX_SKIN_BONES: usize = 256;

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct GridVertex {
    pub position: [f32; 3],
    pub color: [f32; 4],
}

/// The `Vector*` types below are the serializable representation of the vectors. They
/// show up in the JSON exports and in the asset DTOs, while `glam` is used for the
/// matrix math. The `From` conversions below bridge the two representations so that
/// no code has to spell out the field by field copy.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Vector2 {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Vector3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Vector4 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

impl From<Vector2> for Vec2 {
    fn from(v: Vector2) -> Self {
        Vec2::new(v.x, v.y)
    }
}

impl From<Vec2> for Vector2 {
    fn from(v: Vec2) -> Self {
        Vector2 { x: v.x, y: v.y }
    }
}

impl From<Vector3> for Vec3 {
    fn from(v: Vector3) -> Self {
        Vec3::new(v.x, v.y, v.z)
    }
}

impl From<Vec3> for Vector3 {
    fn from(v: Vec3) -> Self {
        Vector3 {
            x: v.x,
            y: v.y,
            z: v.z,
        }
    }
}

impl From<Vector4> for Vec4 {
    fn from(v: Vector4) -> Self {
        Vec4::new(v.x, v.y, v.z, v.w)
    }
}

impl From<Vec4> for Vector4 {
    fn from(v: Vec4) -> Self {
        Vector4 {
            x: v.x,
            y: v.y,
            z: v.z,
            w: v.w,
        }
    }
}

impl From<Vector4> for Quat {
    fn from(v: Vector4) -> Self {
        Quat::from_xyzw(v.x, v.y, v.z, v.w)
    }
}

impl From<Quat> for Vector4 {
    fn from(q: Quat) -> Self {
        Vector4 {
            x: q.x,
            y: q.y,
            z: q.z,
            w: q.w,
        }
    }
}

impl From<&Vector2> for Vec2 {
    fn from(v: &Vector2) -> Self {
        Vec2::new(v.x, v.y)
    }
}

impl From<&Vector3> for Vec3 {
    fn from(v: &Vector3) -> Self {
        Vec3::new(v.x, v.y, v.z)
    }
}

impl From<&Vector4> for Vec4 {
    fn from(v: &Vector4) -> Self {
        Vec4::new(v.x, v.y, v.z, v.w)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct BoneRotation {
    pub pitch: f32,
    pub yaw: f32,
    pub roll: f32,
}

impl BoneRotation {
    pub fn from_raw_i16(pitch_raw: i16, yaw_raw: i16, roll_raw: i16) -> Self {
        const SCALE: f32 = std::f32::consts::PI / 32768.0;
        Self {
            pitch: pitch_raw as f32 * SCALE,
            yaw: yaw_raw as f32 * SCALE,
            roll: roll_raw as f32 * SCALE,
        }
    }

    /// Converts Triumph Engine Euler angles into a normalized quaternion (ZYX intrinsic order).
    pub fn to_quaternion(self) -> Vector4 {
        let q = Quat::from_euler(EulerRot::ZYX, self.roll, self.yaw, self.pitch).normalize();
        q.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vector3_round_trips_through_glam() {
        let v = Vector3 {
            x: 1.0,
            y: -2.0,
            z: 3.5,
        };
        let g: Vec3 = v.into();
        assert_eq!(g, Vec3::new(1.0, -2.0, 3.5));
        assert_eq!(Vector3::from(g), v);
    }

    #[test]
    fn vector4_round_trips_through_glam() {
        let v = Vector4 {
            x: 0.1,
            y: 0.2,
            z: 0.3,
            w: 0.4,
        };
        let g: Vec4 = v.into();
        assert_eq!(Vector4::from(g), v);
    }

    #[test]
    fn quaternion_conversions_keep_the_components() {
        let q = Quat::from_xyzw(0.1, 0.2, 0.3, 0.4).normalize();
        let v: Vector4 = q.into();
        assert_eq!(v.x, q.x);
        assert_eq!(v.w, q.w);

        let back: Quat = v.into();
        assert!((back.dot(q).abs() - 1.0).abs() < 1.0e-6);
    }

    #[test]
    fn dx9_conversion_swaps_y_and_z() {
        // The mesh chunks are Z-up, the world is Y-up.
        let mesh = Vec3::new(1.0, 2.0, 3.0);
        let world = dx9_to_world(mesh);
        assert_eq!(world, Vec3::new(1.0, -3.0, 2.0));

        // The inverse of the conversion is (x, z, -y).
        assert_eq!(world_to_dx9(world), mesh);
    }

    #[test]
    fn up_axis_transforms_rotate_the_scene() {
        let p = Vec3::new(1.0, 2.0, 3.0);
        assert_eq!(apply_up_axis(p, 0), p);
        assert_eq!(apply_up_axis(p, 1), Vec3::new(1.0, -3.0, 2.0));
        assert_eq!(apply_up_axis(p, 2), Vec3::new(1.0, 3.0, -2.0));
        assert_eq!(apply_up_axis(p, 3), Vec3::new(1.0, -2.0, -3.0));
        assert_eq!(apply_up_axis(p, 4), Vec3::new(-2.0, 1.0, 3.0));
        assert_eq!(apply_up_axis(p, 5), Vec3::new(2.0, -1.0, 3.0));
    }
}

// ---------------------------------------------------------------------------
// FaceFX bone-modifier quaternion math (shared by treovl-core and treovl-facefx)
// ---------------------------------------------------------------------------

/// Quaternion in FaceFX's in-memory `(w, x, y, z)` component order, as used by
/// `FFXActorInstanceRetrieveBoneTransform` (`FaceFXDLL.dll` @ `0x100017A0`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FfxQuat {
    pub w: f32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl FfxQuat {
    /// Normal quaternion identity in rig space `(1, 0, 0, 0)` — used as `C`.
    pub const IDENTITY: Self = Self {
        w: 1.0,
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    /// FaceFX's internal identity `(−1, 0, 0, 0)` — used as the base and the
    /// accumulator (modifier quats carry `qw ≈ −1` for translation-only rows).
    pub const FACEFX_IDENTITY: Self = Self {
        w: -1.0,
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };

    pub fn dot(self, b: Self) -> f32 {
        self.w * b.w + self.x * b.x + self.y * b.y + self.z * b.z
    }
    pub fn neg_fx(self) -> Self {
        Self {
            w: -self.w,
            x: -self.x,
            y: -self.y,
            z: -self.z,
        }
    }
    /// FaceFX left-handed Hamilton product (cross term negated).
    pub fn mul_fx(self, b: Self) -> Self {
        Self {
            w: self.w * b.w - self.x * b.x - self.y * b.y - self.z * b.z,
            x: self.w * b.x + b.w * self.x + self.z * b.y - self.y * b.z,
            y: self.w * b.y + b.w * self.y + self.x * b.z - self.z * b.x,
            z: self.w * b.z + b.w * self.z + self.y * b.x - self.x * b.y,
        }
    }
    pub fn norm(self) -> Self {
        let n2 = self.dot(self);
        if (n2 - 1.0).abs() <= 1.1920929e-7 {
            return self;
        }
        let n = n2.sqrt();
        if n >= 1.1920929e-7 {
            Self {
                w: self.w / n,
                x: self.x / n,
                y: self.y / n,
                z: self.z / n,
            }
        } else {
            Self::IDENTITY
        }
    }

    /// Applies the DLL's output convention `(−x, y, z, −w, −tx, ty, tz)`.
    pub fn to_output(self, translation: [f32; 3]) -> ([f32; 4], [f32; 3]) {
        (
            [-self.x, self.y, self.z, -self.w],
            [-translation[0], translation[1], translation[2]],
        )
    }
}

/// Applies one FaceFX bone modifier to an accumulating pose. Faithful to the
/// runtime: sign selection, lerp when `dot > 0.55` else slerp, `(r ⊗ C) ⊗ acc`,
/// and weighted translation. Shared so both call sites cannot drift apart.
pub fn apply_facefx_modifier(
    base: FfxQuat,
    c: FfxQuat,
    modifier_rot: [f32; 4], // (x, y, z, w)
    weight: f32,
    modifier_trans: [f32; 3],
    acc: FfxQuat,
    translation: &mut [f32; 3],
) -> FfxQuat {
    let eps = 1.1920929e-7f32;
    if weight.abs() < eps {
        return acc;
    }
    let mq = FfxQuat {
        x: modifier_rot[0],
        y: modifier_rot[1],
        z: modifier_rot[2],
        w: modifier_rot[3],
    };
    let mut b = base;
    let plus = FfxQuat {
        w: b.w + mq.w,
        x: b.x + mq.x,
        y: b.y + mq.y,
        z: b.z + mq.z,
    };
    let minus = FfxQuat {
        w: b.w - mq.w,
        x: b.x - mq.x,
        y: b.y - mq.y,
        z: b.z - mq.z,
    };
    if plus.dot(plus) < minus.dot(minus) {
        b = b.neg_fx();
    }
    let dot = b.dot(mq);
    let r = if dot > 0.55 {
        FfxQuat {
            w: (1.0 - weight) * b.w + weight * mq.w,
            x: (1.0 - weight) * b.x + weight * mq.x,
            y: (1.0 - weight) * b.y + weight * mq.y,
            z: (1.0 - weight) * b.z + weight * mq.z,
        }
    } else {
        let theta = dot.clamp(-1.0, 1.0).acos();
        let sin_theta = theta.sin();
        if sin_theta.abs() <= eps {
            b
        } else {
            let inv = 1.0 / sin_theta;
            let k0 = ((1.0 - weight) * theta).sin() * inv;
            let k1 = (weight * theta).sin() * inv;
            FfxQuat {
                w: k0 * b.w + k1 * mq.w,
                x: k0 * b.x + k1 * mq.x,
                y: k0 * b.y + k1 * mq.y,
                z: k0 * b.z + k1 * mq.z,
            }
        }
    };
    let next_acc = r.mul_fx(c).mul_fx(acc).norm();
    translation[0] += weight * modifier_trans[0];
    translation[1] += weight * modifier_trans[1];
    translation[2] += weight * modifier_trans[2];
    next_acc
}

#[cfg(test)]
mod ffx_tests {
    use super::*;

    #[test]
    fn identity_pose_matches_dll_convention() {
        let (rot, trans) = FfxQuat::FACEFX_IDENTITY.to_output([0.0, 0.0, 0.0]);
        assert_eq!(rot, [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(trans, [0.0, 0.0, 0.0]);
    }

    #[test]
    fn zero_weight_leaves_accumulator_untouched() {
        let mut t = [0.0; 3];
        let acc = apply_facefx_modifier(
            FfxQuat::FACEFX_IDENTITY,
            FfxQuat::IDENTITY,
            [0.0, 0.0, 0.0, -1.0],
            0.0,
            [1.0, 2.0, 3.0],
            FfxQuat::FACEFX_IDENTITY,
            &mut t,
        );
        assert_eq!(acc, FfxQuat::FACEFX_IDENTITY);
        assert_eq!(t, [0.0, 0.0, 0.0]);
    }
}
