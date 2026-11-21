//! FaceFX playback runtime: `FxActorInstance`-style animation playback with a
//! state machine, transitions and crossfade blending.
//!
//! The static evaluator in [`facefx_graph_eval`](crate::facefx_graph_eval)
//! handles one frame of one clip. This module adds the SDK-level behavior:
//!
//! - [`sample_curve`] — Hermite interpolation of a clip curve at arbitrary time,
//! - [`FxAnimSet`] — named states over a set of clips,
//! - [`FxActorInstance`] — `play()` / `update(dt)` / `evaluate()` with a state
//!   machine and crossfade between the current and target state,
//! - weighted bone-pose output using the same quaternion math FaceFX uses.

use crate::facefx_graph_eval::{
    AnimClip, BoneModifier, CompiledFaceGraph, CurveKey, evaluate_graph,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Cubic Hermite interpolation of a curve at `time`, using the stored in/out
/// tangents. Before the first key returns its value; after the last, its value.
pub fn sample_curve(keys: &[CurveKey], time: f32) -> f32 {
    if keys.is_empty() {
        return 0.0;
    }
    if time <= keys[0].time {
        return keys[0].value;
    }
    let last = keys.len() - 1;
    if time >= keys[last].time {
        return keys[last].value;
    }
    let mut i = 0;
    while i < last && keys[i + 1].time < time {
        i += 1;
    }
    let a = &keys[i];
    let b = &keys[i + 1];
    let dt = b.time - a.time;
    if dt <= 0.0 {
        return b.value;
    }
    let t = (time - a.time) / dt;
    let t2 = t * t;
    let t3 = t2 * t;
    // Hermite basis with tangents scaled by the segment length.
    let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
    let h10 = t3 - 2.0 * t2 + t;
    let h01 = -2.0 * t3 + 3.0 * t2;
    let h11 = t3 - t2;
    h00 * a.value + h10 * dt * a.out_tangent + h01 * b.value + h11 * dt * b.in_tangent
}

/// Samples all curves of one clip into a name → weight map.
pub fn sample_clip(clip: &AnimClip, time: f32) -> HashMap<String, f32> {
    clip.curves
        .iter()
        .map(|c| (c.name.clone(), sample_curve(&c.keys, time)))
        .collect()
}

/// Smoothstep easing used for crossfades.
fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// One named animation state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnimState {
    pub name: String,
    pub clip: String,
    #[serde(default = "default_speed")]
    pub speed: f32,
    #[serde(default = "default_true")]
    pub looping: bool,
}

fn default_speed() -> f32 {
    1.0
}
fn default_true() -> bool {
    true
}

/// A transition between two states.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Transition {
    pub from: String,
    pub to: String,
    pub duration: f32,
}

/// A set of clips plus named states and transitions — the SDK `FxAnimSet`.
#[derive(Debug, Clone)]
pub struct FxAnimSet {
    pub clips: Vec<AnimClip>,
    pub states: Vec<AnimState>,
    pub transitions: Vec<Transition>,
    by_name: HashMap<String, usize>,
    state_by_name: HashMap<String, usize>,
}

impl FxAnimSet {
    pub fn new(clips: Vec<AnimClip>) -> Self {
        let by_name = clips
            .iter()
            .enumerate()
            .map(|(i, c)| (c.name.clone(), i))
            .collect();
        let states: Vec<AnimState> = clips
            .iter()
            .map(|c| AnimState {
                name: c.name.clone(),
                clip: c.name.clone(),
                speed: 1.0,
                looping: true,
            })
            .collect();
        let state_by_name = states
            .iter()
            .enumerate()
            .map(|(i, s)| (s.name.clone(), i))
            .collect();
        Self {
            clips,
            states,
            transitions: Vec::new(),
            by_name,
            state_by_name,
        }
    }

    pub fn add_state(&mut self, state: AnimState) {
        self.state_by_name
            .insert(state.name.clone(), self.states.len());
        self.states.push(state);
    }

    pub fn add_transition(&mut self, from: &str, to: &str, duration: f32) {
        self.transitions.push(Transition {
            from: from.into(),
            to: to.into(),
            duration,
        });
    }

    pub fn state(&self, name: &str) -> Option<&AnimState> {
        self.state_by_name
            .get(name)
            .and_then(|&i| self.states.get(i))
    }

    pub fn clip(&self, name: &str) -> Option<&AnimClip> {
        self.by_name.get(name).and_then(|&i| self.clips.get(i))
    }
}

/// The pose of one bone after FaceFX modifiers are applied.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BonePose {
    pub translation: [f32; 3],
    pub rotation: [f32; 4], // (x, y, z, w)
}

/// A Quaternion using FaceFX's left-handed component order.
#[derive(Debug, Clone, Copy)]
struct Q {
    w: f32,
    x: f32,
    y: f32,
    z: f32,
}
impl Q {
    fn identity() -> Self {
        Self {
            w: -1.0,
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }
    fn dot(self, o: Self) -> f32 {
        self.w * o.w + self.x * o.x + self.y * o.y + self.z * o.z
    }
    fn neg(self) -> Self {
        Self {
            w: -self.w,
            x: -self.x,
            y: -self.y,
            z: -self.z,
        }
    }
    fn mul(self, o: Self) -> Self {
        Self {
            w: self.w * o.w - self.x * o.x - self.y * o.y - self.z * o.z,
            x: self.w * o.x + self.x * o.w + self.y * o.z - self.z * o.y,
            y: self.w * o.y - self.x * o.z + self.y * o.w + self.z * o.x,
            z: self.w * o.z + self.x * o.y - self.y * o.x + self.z * o.w,
        }
    }
    fn norm(self) -> Self {
        let n = (self.w * self.w + self.x * self.x + self.y * self.y + self.z * self.z).sqrt();
        if n < 1e-9 {
            Q::identity()
        } else {
            Self {
                w: self.w / n,
                x: self.x / n,
                y: self.y / n,
                z: self.z / n,
            }
        }
    }
}

/// Applies one FaceFX bone modifier to an accumulating pose. Faithful to the
/// DLL's `FFXActorInstanceRetrieveBoneTransform` math (sign selection,
/// lerp when dot > 0.55 else slerp, `(r ⊗ C) ⊗ acc`, weighted translation).
fn apply_modifier(
    base: Q,
    c: Q,
    mod_rot: [f32; 4],
    weight: f32,
    mod_trans: [f32; 3],
    acc: Q,
    translation: &mut [f32; 3],
) -> Q {
    if weight.abs() < 1.1920929e-7 {
        return acc;
    }
    let mq = Q {
        x: mod_rot[0],
        y: mod_rot[1],
        z: mod_rot[2],
        w: mod_rot[3],
    };
    let mut b = base;
    let plus = Q {
        w: b.w + mq.w,
        x: b.x + mq.x,
        y: b.y + mq.y,
        z: b.z + mq.z,
    };
    let minus = Q {
        w: b.w - mq.w,
        x: b.x - mq.x,
        y: b.y - mq.y,
        z: b.z - mq.z,
    };
    if plus.dot(plus) < minus.dot(minus) {
        b = b.neg();
    }
    let dot = b.dot(mq);
    let r = if dot > 0.55 {
        Q {
            w: (1.0 - weight) * b.w + weight * mq.w,
            x: (1.0 - weight) * b.x + weight * mq.x,
            y: (1.0 - weight) * b.y + weight * mq.y,
            z: (1.0 - weight) * b.z + weight * mq.z,
        }
    } else {
        let theta = dot.clamp(-1.0, 1.0).acos();
        let sin = theta.sin();
        if sin.abs() <= 1.1920929e-7 {
            b
        } else {
            let inv = 1.0 / sin;
            let k0 = ((1.0 - weight) * theta).sin() * inv;
            let k1 = (weight * theta).sin() * inv;
            Q {
                w: k0 * b.w + k1 * mq.w,
                x: k0 * b.x + k1 * mq.x,
                y: k0 * b.y + k1 * mq.y,
                z: k0 * b.z + k1 * mq.z,
            }
        }
    };
    let acc = r.mul(c).mul(acc).norm();
    translation[0] += weight * mod_trans[0];
    translation[1] += weight * mod_trans[1];
    translation[2] += weight * mod_trans[2];
    acc
}

/// The runtime actor instance: owns the compiled graph, the animation set,
/// bone modifiers and the current playback/transition state.
pub struct FxActorInstance {
    pub graph: CompiledFaceGraph,
    pub anim_set: FxAnimSet,
    pub modifiers: Vec<BoneModifier>,
    current_state: Option<String>,
    target_state: Option<String>,
    transition_time: f32,
    transition_duration: f32,
    time: f32,
}

impl FxActorInstance {
    pub fn new(
        graph: CompiledFaceGraph,
        anim_set: FxAnimSet,
        modifiers: Vec<BoneModifier>,
    ) -> Self {
        Self {
            graph,
            anim_set,
            modifiers,
            current_state: None,
            target_state: None,
            transition_time: 0.0,
            transition_duration: 0.0,
            time: 0.0,
        }
    }

    /// Starts playing a state. If a different state is active, a transition
    /// (optionally from the registered table) begins.
    pub fn play(&mut self, state: &str) -> bool {
        if self.anim_set.state(state).is_none() {
            return false;
        }
        if self.current_state.as_deref() == Some(state) {
            return true;
        }
        let duration = self
            .anim_set
            .transitions
            .iter()
            .find(|t| Some(t.from.as_str()) == self.current_state.as_deref() && t.to == state)
            .map(|t| t.duration)
            .unwrap_or(0.25);
        if self.current_state.is_none() || duration <= 0.0 {
            self.current_state = Some(state.into());
            self.target_state = None;
            self.transition_time = 0.0;
            self.transition_duration = 0.0;
            self.time = 0.0;
        } else {
            self.target_state = Some(state.into());
            self.transition_time = 0.0;
            self.transition_duration = duration;
        }
        true
    }

    /// Advances the instance by `dt` seconds.
    pub fn update(&mut self, dt: f32) {
        self.time += dt;
        if self.transition_duration > 0.0 {
            self.transition_time += dt;
            if self.transition_time >= self.transition_duration {
                self.current_state = self.target_state.take();
                self.transition_time = 0.0;
                self.transition_duration = 0.0;
                self.time = 0.0;
            }
        }
    }

    pub fn is_transitioning(&self) -> bool {
        self.transition_duration > 0.0 && self.target_state.is_some()
    }

    pub fn current_state(&self) -> Option<&str> {
        self.current_state.as_deref()
    }
    pub fn time(&self) -> f32 {
        self.time
    }

    /// Samples the active state(s), blends their curve weights, evaluates the
    /// compiled graph and returns the node-name → value map.
    pub fn evaluate(&mut self) -> HashMap<String, f32> {
        let Some(state_name) = self.current_state.clone() else {
            return HashMap::new();
        };
        let from = self.anim_set.state(&state_name).cloned();
        let from_weights = from
            .as_ref()
            .and_then(|s| self.anim_set.clip(&s.clip))
            .map(|c| sample_clip(c, self.time * s_speed(from.as_ref())))
            .unwrap_or_default();

        let mut weights = from_weights;
        if let Some(ref to_name) = self.target_state
            && self.transition_duration > 0.0
        {
            let t = smoothstep(self.transition_time / self.transition_duration);
            let to = self.anim_set.state(to_name).cloned();
            let to_weights = to
                .as_ref()
                .and_then(|s| self.anim_set.clip(&s.clip))
                .map(|c| sample_clip(c, self.time * s_speed(to.as_ref())))
                .unwrap_or_default();
            // Union of keys, lerped.
            let mut keys: Vec<String> = weights.keys().cloned().collect();
            for k in to_weights.keys() {
                if !weights.contains_key(k) {
                    keys.push(k.clone());
                }
            }
            for k in keys {
                let a = *weights.get(&k).unwrap_or(&0.0);
                let b = *to_weights.get(&k).unwrap_or(&0.0);
                weights.insert(k, a * (1.0 - t) + b * t);
            }
        }
        evaluate_graph(&mut self.graph, &weights);
        self.graph
            .nodes
            .iter()
            .enumerate()
            .filter_map(|(i, n)| {
                self.graph
                    .names
                    .get(n.name_idx as usize)
                    .and_then(|name| self.graph.values.get(i).copied().map(|v| (name.clone(), v)))
            })
            .collect()
    }

    /// Computes weighted bone poses from the last evaluation's node values.
    pub fn bone_poses(&self, values: &HashMap<String, f32>) -> HashMap<String, BonePose> {
        let mut out = HashMap::new();
        for m in &self.modifiers {
            let bone = match self.graph.names.get(m.bone_index as usize) {
                Some(n) => n.clone(),
                None => continue,
            };
            let weight = self
                .graph
                .nodes
                .get(m.node_index as usize)
                .and_then(|n| self.graph.names.get(n.name_idx as usize))
                .and_then(|name| values.get(name))
                .copied()
                .unwrap_or(0.0);
            let mut translation = [0.0f32; 3];
            let acc = apply_modifier(
                Q::identity(),
                Q::identity(),
                [m.rotation[0], m.rotation[1], m.rotation[2], m.rotation[3]],
                weight,
                [m.translation[0], m.translation[1], m.translation[2]],
                Q::identity(),
                &mut translation,
            );
            let pose = out.entry(bone).or_insert(BonePose {
                translation: [0.0; 3],
                rotation: [-1.0, 0.0, 0.0, 0.0],
            });
            pose.translation[0] += translation[0];
            pose.translation[1] += translation[1];
            pose.translation[2] += translation[2];
            pose.rotation = [acc.x, acc.y, acc.z, acc.w];
        }
        out
    }
}

fn s_speed(state: Option<&AnimState>) -> f32 {
    state.map(|s| s.speed).unwrap_or(1.0)
}

/// Bakes the SDK runtime's per-frame bone poses into the existing
/// `FaceFxClip` / `FaceFxTrack` dump format, which the project's renderer
/// already consumes via `facefx_animation_set_to_clips()` → `merge_clips()` →
/// `compute_skinning_matrices()` → `BonesUniform`.
///
/// This is the practical "renderer wiring" for shipped Overlord data: the
/// face is entirely bone-driven (there are no morph deltas in the meshes and
/// no kind-6 material nodes in the graphs), so the correct destination for
/// FaceFX semantic values is the skinning path, not a new morph system.
///
/// `step` is the sampling interval in seconds. Returns `None` if the state is
/// unknown or no bone modifiers are present.
pub fn bake_to_facefx_clip(
    actor: &mut FxActorInstance,
    state: &str,
    duration: f32,
    step: f32,
) -> Option<crate::facefx_animation::FaceFxClip> {
    use crate::facefx_animation::{FaceFxClip, FaceFxKey, FaceFxTrack};
    use treovl_base::math::{Vector3, Vector4};

    if actor.modifiers.is_empty() || !actor.play(state) || step <= 0.0 {
        return None;
    }
    let bone_count = {
        let mut set = std::collections::BTreeSet::new();
        for m in &actor.modifiers {
            if let Some(n) = actor.graph.names.get(m.bone_index as usize) {
                set.insert(n.clone());
            }
        }
        set
    };
    let mut tracks: Vec<FaceFxTrack> = bone_count
        .into_iter()
        .map(|bone_name| FaceFxTrack {
            bone_name,
            keys: Vec::new(),
        })
        .collect();

    let steps = (duration / step).ceil() as usize;
    for s in 0..=steps {
        let time = (s as f32 * step).min(duration);
        // Seek by resetting time directly (play() already initialised state).
        actor.time = time;
        let values = actor.evaluate();
        let poses = actor.bone_poses(&values);
        for track in &mut tracks {
            if let Some(pose) = poses.get(&track.bone_name) {
                track.keys.push(FaceFxKey {
                    time_seconds: time,
                    rotation: Vector4 {
                        x: pose.rotation[0],
                        y: pose.rotation[1],
                        z: pose.rotation[2],
                        w: pose.rotation[3],
                    },
                    translation: Vector3 {
                        x: pose.translation[0],
                        y: pose.translation[1],
                        z: pose.translation[2],
                    },
                });
            }
        }
    }
    tracks.retain(|t| !t.keys.is_empty());
    Some(FaceFxClip {
        name: state.to_string(),
        duration_seconds: duration,
        frame_rate: 1.0 / step,
        tracks,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facefx_graph_eval::GraphNode;

    fn keys() -> Vec<CurveKey> {
        vec![
            CurveKey {
                time: 0.0,
                value: 0.0,
                in_tangent: 0.0,
                out_tangent: 1.0,
            },
            CurveKey {
                time: 1.0,
                value: 1.0,
                in_tangent: 1.0,
                out_tangent: 0.0,
            },
        ]
    }

    #[test]
    fn hermite_interpolation() {
        assert_eq!(sample_curve(&keys(), -1.0), 0.0);
        assert_eq!(sample_curve(&keys(), 0.0), 0.0);
        assert!((sample_curve(&keys(), 0.5) - 0.5).abs() < 1e-6);
        assert_eq!(sample_curve(&keys(), 1.0), 1.0);
        assert_eq!(sample_curve(&keys(), 2.0), 1.0);
    }

    #[test]
    fn bake_to_facefx_clip_produces_renderable_tracks() {
        use crate::facefx_archive::parse_facefx_name_table;
        use crate::facefx_graph_eval::{
            parse_anim_clips, parse_bone_modifiers, parse_compiled_face_graph,
        };
        let dir = r"E:\Games\SteamLibrary\steamapps\common\Overlord II\Resources\FaceFX";
        let Ok(anim_data) = std::fs::read(format!("{dir}\\minionmaster.fxe")) else {
            return;
        };
        let Ok(graph_data) = std::fs::read(format!("{dir}\\minionmaster.fxa")) else {
            return;
        };
        let (names, _) = parse_facefx_name_table(&anim_data).expect("name table");
        let clips = parse_anim_clips(&anim_data, &names);
        let clip = clips
            .iter()
            .find(|c| c.name == "idle_minionmaster")
            .expect("clip");
        let graph = parse_compiled_face_graph(&graph_data).expect("graph");
        let modifiers = parse_bone_modifiers(&graph_data, graph.names.len() as u32);
        let mut actor = FxActorInstance::new(graph, FxAnimSet::new(vec![clip.clone()]), modifiers);
        let baked = bake_to_facefx_clip(&mut actor, "idle_minionmaster", 0.4, 0.2).expect("bake");
        assert_eq!(baked.duration_seconds, 0.4);
        assert!(!baked.tracks.is_empty(), "baked clip must have bone tracks");
        assert!(
            baked.tracks.iter().all(|t| t.keys.len() == 3),
            "3 samples per track"
        );
        assert_eq!(baked.frame_rate, 5.0);
    }

    #[test]
    fn state_machine_and_blending() {
        let clip_a = AnimClip {
            name: "idle".into(),
            curves: vec![crate::facefx_graph_eval::ClipCurve {
                name: "Jaw".into(),
                keys: keys(),
            }],
        };
        let clip_b = AnimClip {
            name: "talk".into(),
            curves: vec![crate::facefx_graph_eval::ClipCurve {
                name: "Jaw".into(),
                keys: vec![
                    CurveKey {
                        time: 0.0,
                        value: 1.0,
                        in_tangent: 0.0,
                        out_tangent: 0.0,
                    },
                    CurveKey {
                        time: 1.0,
                        value: 0.0,
                        in_tangent: 0.0,
                        out_tangent: 0.0,
                    },
                ],
            }],
        };
        let mut set = FxAnimSet::new(vec![clip_a, clip_b]);
        set.add_transition("idle", "talk", 1.0);
        let graph = CompiledFaceGraph {
            nodes: vec![GraphNode {
                kind: 4,
                name_idx: 0,
                floats: [0.0, 1.0, 1.0, 1.0],
                flags: 0,
                links: vec![],
                props_raw: vec![],
            }],
            names: vec!["Jaw".into()],
            values: vec![0.0],
            array_offset: 0,
            array_end: 0,
        };
        let mut actor = FxActorInstance::new(graph, set, vec![]);
        assert!(actor.play("idle"));
        actor.update(0.5);
        let values = actor.evaluate();
        assert!((values["Jaw"] - 0.5).abs() < 1e-6);
        // Start a 1s transition to "talk".
        assert!(actor.play("talk"));
        assert!(actor.is_transitioning());
        actor.update(0.5); // halfway
        let values = actor.evaluate();
        // idle=0.5, talk=0.5 → blended 0.5 (smoothstep(0.5)=0.5)
        assert!((values["Jaw"] - 0.5).abs() < 1e-5);
        actor.update(0.6); // transition completes
        assert!(!actor.is_transitioning());
        assert_eq!(actor.current_state(), Some("talk"));
    }
}
