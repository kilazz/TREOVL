//! Extracts the curves of a FaceFX animation set with the FaceFX runtime of the game.
//!
//! The runtime is a 32 bit library, so the helper has to be built for the 32 bit
//! target:
//!
//! ```text
//! cargo build --release --bin facefx_dump --target i686-pc-windows-msvc
//! ```
//!
//! Usage:
//!
//! ```text
//! facefx_dump <facefx.dll> <actor.fxe> <set.fxe> <out.json> [fps] [max_clips] [filter]
//! ```
//!
//! The actor file holds the face rig, the set file the clips. The result is the JSON
//! the editor reads (`facefx_animation.rs`).

use std::ffi::{CString, c_void};

use TREOVL::engine::assets::media::facefx_animation::{
    FACEFX_ANIMATION_SET_VERSION, FaceFxAnimationSet, FaceFxBone, FaceFxClip, FaceFxKey,
    FaceFxTrack,
};
use TREOVL::engine::math::{Vector3, Vector4};

unsafe extern "system" {
    fn LoadLibraryA(name: *const i8) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const i8) -> *mut c_void;
}

type FnInit = unsafe extern "C" fn() -> i32;
type FnActorLoadFromFile = unsafe extern "system" fn(*const i8, *mut *mut c_void) -> i32;
type FnActorGetBoneCount = unsafe extern "system" fn(*mut c_void) -> i32;
type FnActorGetBoneName = unsafe extern "system" fn(*mut c_void, i32) -> *const i8;
type FnSetLoadFromFile = unsafe extern "system" fn(*const i8, *mut *mut c_void) -> i32;
type FnSetGetCount = unsafe extern "system" fn(*mut c_void) -> i32;
type FnSetGetName = unsafe extern "system" fn(*mut c_void, i32) -> *const i8;
type FnSetGetDuration = unsafe extern "system" fn(*mut c_void, *const i8) -> f32;
type FnActorMount = unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32;
type FnActorCreateInstance = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32;
type FnInstancePlayAnimation =
    unsafe extern "system" fn(*mut c_void, *mut c_void, *const i8) -> i32;
type FnInstanceBeginFrame = unsafe extern "system" fn(*mut c_void) -> i32;
type FnInstanceEndFrame = unsafe extern "system" fn(*mut c_void) -> i32;
type FnInstanceTick = unsafe extern "system" fn(*mut c_void, f32, f32) -> i32;
type FnInstanceRetrieveBoneTransform = unsafe extern "system" fn(*mut c_void, i32, *mut f32) -> i32;
type FnInstanceDestroy = unsafe extern "system" fn(*mut c_void);
type FnActorDestroy = unsafe extern "system" fn(*mut c_void);
type FnSetDestroy = unsafe extern "system" fn(*mut c_void);

/// The entry points of the FaceFX runtime.
struct FaceFx {
    init: FnInit,
    actor_load_from_file: FnActorLoadFromFile,
    actor_get_bone_count: FnActorGetBoneCount,
    actor_get_bone_name: FnActorGetBoneName,
    set_load_from_file: FnSetLoadFromFile,
    set_get_count: FnSetGetCount,
    set_get_name: FnSetGetName,
    set_get_duration: FnSetGetDuration,
    actor_mount: FnActorMount,
    actor_create_instance: FnActorCreateInstance,
    instance_play_animation: FnInstancePlayAnimation,
    instance_begin_frame: FnInstanceBeginFrame,
    instance_end_frame: FnInstanceEndFrame,
    instance_tick: FnInstanceTick,
    instance_retrieve_bone_transform: FnInstanceRetrieveBoneTransform,
    instance_destroy: FnInstanceDestroy,
    actor_destroy: FnActorDestroy,
    set_destroy: FnSetDestroy,
}

impl FaceFx {
    /// Loads the runtime and resolves its entry points.
    ///
    /// The exports of the runtime use the `stdcall` convention, only `FFXInitialize`
    /// is a `cdecl` function without arguments.
    fn load(path: &str) -> Result<Self, String> {
        unsafe {
            let cpath = CString::new(path).map_err(|e| e.to_string())?;
            let lib = LoadLibraryA(cpath.as_ptr());
            if lib.is_null() {
                return Err(format!("Cannot load {path}"));
            }

            Ok(Self {
                init: resolve(lib, "FFXInitialize")?,
                actor_load_from_file: resolve(lib, "FFXActorLoadFromFile")?,
                actor_get_bone_count: resolve(lib, "FFXActorGetBoneCount")?,
                actor_get_bone_name: resolve(lib, "FFXActorGetBoneName")?,
                set_load_from_file: resolve(lib, "FFXAnimationSetLoadFromFile")?,
                set_get_count: resolve(lib, "FFXAnimationSetGetCount")?,
                set_get_name: resolve(lib, "FFXAnimationSetGetName")?,
                set_get_duration: resolve(lib, "FFXAnimationSetGetDuration")?,
                actor_mount: resolve(lib, "FFXActorMount")?,
                actor_create_instance: resolve(lib, "FFXActorCreateInstance")?,
                instance_play_animation: resolve(lib, "FFXActorInstancePlayAnimation")?,
                instance_begin_frame: resolve(lib, "FFXActorInstanceBeginFrame")?,
                instance_end_frame: resolve(lib, "FFXActorInstanceEndFrame")?,
                instance_tick: resolve(lib, "FFXActorInstanceTick")?,
                instance_retrieve_bone_transform: resolve(
                    lib,
                    "FFXActorInstanceRetrieveBoneTransform",
                )?,
                instance_destroy: resolve(lib, "FFXActorInstanceDestroy")?,
                actor_destroy: resolve(lib, "FFXActorDestroy")?,
                set_destroy: resolve(lib, "FFXAnimationSetDestroy")?,
            })
        }
    }
}

/// Resolves one export of the runtime.
unsafe fn resolve<T: Copy>(lib: *mut c_void, name: &str) -> Result<T, String> {
    unsafe {
        let cname = CString::new(name).map_err(|e| e.to_string())?;
        let mut address = GetProcAddress(lib, cname.as_ptr());
        if address.is_null() {
            // The exports of the runtime are not decorated, but a `stdcall` build of a
            // library would export them with the size of the arguments appended.
            for bytes in (4..=16).step_by(4) {
                let decorated =
                    CString::new(format!("_{name}@{bytes}")).map_err(|e| e.to_string())?;
                address = GetProcAddress(lib, decorated.as_ptr());
                if !address.is_null() {
                    break;
                }
            }
        }
        if address.is_null() {
            return Err(format!("The runtime does not export {name}"));
        }
        Ok(std::mem::transmute_copy(&address))
    }
}

/// Reads a NUL terminated string of the runtime.
unsafe fn read_string(pointer: *const i8, max_len: usize) -> String {
    if pointer.is_null() {
        return String::new();
    }
    unsafe {
        let mut len = 0usize;
        while len < max_len && *pointer.add(len) != 0 {
            len += 1;
        }
        String::from_utf8_lossy(std::slice::from_raw_parts(pointer as *const u8, len)).into_owned()
    }
}

/// The transform of a bone, as the runtime reports it.
#[derive(Clone, Copy)]
struct BonePose {
    rotation: Vector4,
    translation: Vector3,
}

impl BonePose {
    /// Reads the transform of one bone out of the matrix the runtime fills.
    ///
    /// The runtime writes the quaternion (x, y, z, w), the translation and the scale
    /// of the bone into the first eight floats.
    fn from_matrix(matrix: &[f32; 16]) -> Self {
        BonePose {
            rotation: Vector4 {
                x: matrix[0],
                y: matrix[1],
                z: matrix[2],
                w: matrix[3],
            },
            translation: Vector3 {
                x: matrix[4],
                y: matrix[5],
                z: matrix[6],
            },
        }
    }

    /// Keeps the sign of the quaternion stable, so the curve does not flip.
    fn aligned_to(&self, previous: &BonePose) -> BonePose {
        let dot = self.rotation.x * previous.rotation.x
            + self.rotation.y * previous.rotation.y
            + self.rotation.z * previous.rotation.z
            + self.rotation.w * previous.rotation.w;
        if dot < 0.0 {
            BonePose {
                rotation: Vector4 {
                    x: -self.rotation.x,
                    y: -self.rotation.y,
                    z: -self.rotation.z,
                    w: -self.rotation.w,
                },
                translation: self.translation,
            }
        } else {
            *self
        }
    }
}

/// The tolerance the curve simplification works with.
const ROTATION_TOLERANCE: f32 = 5.0e-3;
const TRANSLATION_TOLERANCE: f32 = 3.0e-4;

/// The distance of two poses, used to simplify the curves.
fn pose_distance(a: &BonePose, b: &BonePose) -> f32 {
    let dot = (a.rotation.x * b.rotation.x
        + a.rotation.y * b.rotation.y
        + a.rotation.z * b.rotation.z
        + a.rotation.w * b.rotation.w)
        .abs();
    // The quaternion separation term, 2*sqrt(1 - clamped |dot|).
    let angle = 2.0 * (1.0 - dot.clamp(0.0, 1.0)).max(0.0).sqrt();
    let translation = ((a.translation.x - b.translation.x).powi(2)
        + (a.translation.y - b.translation.y).powi(2)
        + (a.translation.z - b.translation.z).powi(2))
    .sqrt();
    angle / ROTATION_TOLERANCE + translation / TRANSLATION_TOLERANCE
}

/// Interpolates between two poses.
fn interpolate(a: &BonePose, b: &BonePose, factor: f32) -> BonePose {
    let mut rotation = Vector4 {
        x: a.rotation.x + (b.rotation.x - a.rotation.x) * factor,
        y: a.rotation.y + (b.rotation.y - a.rotation.y) * factor,
        z: a.rotation.z + (b.rotation.z - a.rotation.z) * factor,
        w: a.rotation.w + (b.rotation.w - a.rotation.w) * factor,
    };
    let length = (rotation.x * rotation.x
        + rotation.y * rotation.y
        + rotation.z * rotation.z
        + rotation.w * rotation.w)
        .sqrt();
    if length > 1.0e-6 {
        rotation.x /= length;
        rotation.y /= length;
        rotation.z /= length;
        rotation.w /= length;
    }
    BonePose {
        rotation,
        translation: Vector3 {
            x: a.translation.x + (b.translation.x - a.translation.x) * factor,
            y: a.translation.y + (b.translation.y - a.translation.y) * factor,
            z: a.translation.z + (b.translation.z - a.translation.z) * factor,
        },
    }
}

/// Reduces the samples of a curve to the keys that are needed.
///
/// A sample is dropped when the straight line between its neighbours describes it
/// well enough, which keeps the dump small without changing what the viewport shows.
fn simplify(samples: &[BonePose]) -> Vec<usize> {
    if samples.len() <= 2 {
        return (0..samples.len()).collect();
    }

    let mut kept = vec![0usize];
    let mut anchor = 0usize;

    while anchor + 1 < samples.len() {
        let mut best = anchor + 1;
        let mut candidate = anchor + 1;
        while candidate + 1 < samples.len() {
            let span = candidate - anchor;
            let mut worst = 0.0f32;
            for inner in anchor + 1..=candidate {
                let factor = (inner - anchor) as f32 / span as f32;
                let linear = interpolate(&samples[anchor], &samples[candidate], factor);
                worst = worst.max(pose_distance(&linear, &samples[inner]));
                if worst > 1.0 {
                    break;
                }
            }
            if worst > 1.0 {
                break;
            }
            best = candidate;
            candidate += 1;
        }
        kept.push(best);
        anchor = best;
    }

    kept
}

/// Reads the transform of every bone of the actor.
unsafe fn read_poses(fx: &FaceFx, instance: *mut c_void, bone_count: usize) -> Vec<BonePose> {
    let mut poses = Vec::with_capacity(bone_count);
    for bone in 0..bone_count {
        let mut matrix = [0.0f32; 16];
        unsafe {
            (fx.instance_retrieve_bone_transform)(instance, bone as i32, matrix.as_mut_ptr());
        }
        poses.push(BonePose::from_matrix(&matrix));
    }
    poses
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 5 {
        eprintln!(
            "usage: {} <facefx.dll> <actor.fxe> <set.fxe> <out.json> [fps] [max_clips] [filter]",
            args.first().map(String::as_str).unwrap_or("facefx_dump")
        );
        std::process::exit(2);
    }

    let dll = &args[1];
    let actor_file = &args[2];
    let set_file = &args[3];
    let out_file = &args[4];
    let fps: f32 = args.get(5).and_then(|v| v.parse().ok()).unwrap_or(30.0);
    // A limit of zero means that every clip is dumped.
    let max_clips: usize = match args.get(6).and_then(|v| v.parse().ok()) {
        Some(0) | None => usize::MAX,
        Some(limit) => limit,
    };
    let filter = args.get(7).cloned().unwrap_or_default();

    let fx = match FaceFx::load(dll) {
        Ok(fx) => fx,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };

    unsafe {
        (fx.init)();

        let actor_path = match CString::new(actor_file.as_str()) {
            Ok(path) => path,
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        };
        let set_path = match CString::new(set_file.as_str()) {
            Ok(path) => path,
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        };

        let mut actor: *mut c_void = std::ptr::null_mut();
        if (fx.actor_load_from_file)(actor_path.as_ptr(), &mut actor) != 0 || actor.is_null() {
            eprintln!("Cannot read the actor {actor_file}");
            std::process::exit(1);
        }
        let mut set: *mut c_void = std::ptr::null_mut();
        if (fx.set_load_from_file)(set_path.as_ptr(), &mut set) != 0 || set.is_null() {
            eprintln!("Cannot read the animation set {set_file}");
            (fx.actor_destroy)(actor);
            std::process::exit(1);
        }

        // The actor often carries the animation set already, in which case mounting it
        // again is refused. The clips are played either way.
        let mounted = (fx.actor_mount)(actor, set) == 0;
        if !mounted {
            eprintln!("note: the actor already carries this animation set");
        }

        let bone_count = (fx.actor_get_bone_count)(actor).max(0) as usize;
        let mut bone_names = Vec::with_capacity(bone_count);
        for bone in 0..bone_count {
            bone_names.push(read_string(
                (fx.actor_get_bone_name)(actor, bone as i32),
                256,
            ));
        }

        let mut instance: *mut c_void = std::ptr::null_mut();
        (fx.actor_create_instance)(actor, &mut instance);
        if instance.is_null() {
            eprintln!("Cannot create an instance of the actor");
            (fx.set_destroy)(set);
            (fx.actor_destroy)(actor);
            std::process::exit(1);
        }

        // The rest pose of the rig, before anything is played.
        let rest = read_poses(&fx, instance, bone_count);
        let bones: Vec<FaceFxBone> = bone_names
            .iter()
            .enumerate()
            .map(|(index, name)| FaceFxBone {
                name: name.clone(),
                translation: rest[index].translation,
                rotation: rest[index].rotation,
            })
            .collect();

        let clip_count = (fx.set_get_count)(set).max(0) as usize;
        let mut clips = Vec::new();

        for clip_index in 0..clip_count.min(max_clips) {
            let clip_name = read_string((fx.set_get_name)(set, clip_index as i32), 256);
            if clip_name.is_empty() {
                continue;
            }
            if !filter.is_empty() && !clip_name.contains(&filter) {
                continue;
            }
            let name = CString::new(clip_name.clone()).unwrap_or_default();
            let duration = (fx.set_get_duration)(set, name.as_ptr());
            if (fx.instance_play_animation)(instance, set, name.as_ptr()) != 0 {
                eprintln!("skip '{}': the clip cannot be played", clip_name);
                continue;
            }

            let duration = if duration.is_finite() && duration > 0.0 {
                duration
            } else {
                1.0
            };
            let steps = ((duration * fps).ceil() as usize).max(1);

            let mut tracks: Vec<FaceFxTrack> = Vec::with_capacity(bone_count);
            let mut samples: Vec<Vec<BonePose>> = Vec::with_capacity(steps + 1);

            for step in 0..=steps {
                let time = step as f32 / fps;
                (fx.instance_begin_frame)(instance);
                (fx.instance_tick)(instance, time, time);
                let mut poses = read_poses(&fx, instance, bone_count);
                (fx.instance_end_frame)(instance);

                // Keep the sign of the quaternion stable, so the curve does not flip.
                if let Some(previous) = samples.last() {
                    for bone in 0..bone_count {
                        poses[bone] = poses[bone].aligned_to(&previous[bone]);
                    }
                }
                samples.push(poses);
            }

            for bone in 0..bone_count {
                let curve: Vec<BonePose> = samples.iter().map(|sample| sample[bone]).collect();
                let indices = simplify(&curve);
                let keys: Vec<FaceFxKey> = indices
                    .iter()
                    .map(|index| FaceFxKey {
                        time_seconds: *index as f32 / fps,
                        rotation: curve[*index].rotation,
                        translation: curve[*index].translation,
                    })
                    .collect();
                if keys.is_empty() {
                    continue;
                }
                tracks.push(FaceFxTrack {
                    bone_name: bone_names[bone].clone(),
                    keys,
                });
            }

            eprintln!(
                "clip {}/{}: '{}' ({:.3}s, {} tracks)",
                clip_index + 1,
                clip_count,
                clip_name,
                duration,
                tracks.len()
            );

            clips.push(FaceFxClip {
                name: clip_name,
                duration_seconds: duration,
                frame_rate: fps,
                tracks,
            });
        }

        (fx.instance_destroy)(instance);
        (fx.set_destroy)(set);
        (fx.actor_destroy)(actor);

        let rig_name = set_file
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or(set_file)
            .trim_end_matches(".fxe")
            .to_string();

        let dump = FaceFxAnimationSet {
            version: FACEFX_ANIMATION_SET_VERSION,
            actor_file: actor_file.to_string(),
            rig_name,
            bones,
            clips,
        };

        let json = match serde_json::to_string(&dump) {
            Ok(json) => json,
            Err(e) => {
                eprintln!("Cannot write the dump: {e}");
                std::process::exit(1);
            }
        };
        if let Err(e) = std::fs::write(out_file, json) {
            eprintln!("Cannot write {out_file}: {e}");
            std::process::exit(1);
        }
        eprintln!("wrote {out_file}");
    }
}
