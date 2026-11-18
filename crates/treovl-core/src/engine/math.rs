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
        assert_eq!(Vec3::new(world.x, world.z, -world.y), mesh);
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
