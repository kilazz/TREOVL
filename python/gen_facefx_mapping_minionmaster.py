import json, os

work = r"C:\Users\Zed\AppData\Local\Temp\opencode\curve_probe"
out = r"F:\Dev\Edit\TREOVL\src\engine\assets\media\facefx_mapping.rs"

mapping = json.load(open(os.path.join(work, "mapping.json")))
base = json.load(open(os.path.join(work, "baseline.json")))

rest = base["bones"]

def f(v):
    # f32 has ~7 significant digits; 9g preserves the exact f32 value while
    # avoiding clippy's excessive-precision warning.
    return format(float(v), ".7g") + "f32"

lines = []
lines.append("//! Generated FaceFX link-function to bone mapping for the minionmaster rig.")
lines.append("//! Produced with differential probes against the game runtime; allows")
lines.append("//! native evaluation of curve weights without loading FaceFXDLL.")
lines.append("")
lines.append("use crate::engine::math::{Vector3, Vector4};")
lines.append("")
lines.append("pub struct FaceFxBoneTrackMapping {")
lines.append("    pub curve: &'static str,")
lines.append("    pub bones: &'static [FaceFxBoneContribution],")
lines.append("}")
lines.append("")
lines.append("pub struct FaceFxBoneContribution {")
lines.append("    pub bone: &'static str,")
lines.append("    pub translation: Vector3,")
lines.append("    pub rotation: Vector4,")
lines.append("}")
lines.append("")
lines.append("pub struct FaceFxRestBone {")
lines.append("    pub name: &'static str,")
lines.append("    pub translation: Vector3,")
lines.append("    pub rotation: Vector4,")
lines.append("}")
lines.append("")
lines.append("pub static FACEFX_REST_BONES: &[FaceFxRestBone] = &[")
for b in rest:
    t = b["translation"]
    r = b["rotation"]
    name = b["name"].replace('"', '\\"')
    lines.append("    FaceFxRestBone {")
    lines.append(f'        name: "{name}",')
    lines.append(f"        translation: Vector3 {{ x: {f(t['x'])}, y: {f(t['y'])}, z: {f(t['z'])} }},")
    lines.append(f"        rotation: Vector4 {{ x: {f(r['x'])}, y: {f(r['y'])}, z: {f(r['z'])}, w: {f(r['w'])} }},")
    lines.append("    },")
lines.append("];")
lines.append("")

contribs = []
for curve, bones in mapping.items():
    if not bones:
        continue
    body = []
    for name, dt, dq in bones:
        name = name.replace('"', '\\"')
        body.append("    FaceFxBoneContribution {")
        body.append(f'        bone: "{name}",')
        body.append(f"        translation: Vector3 {{ x: {f(dt['x'])}, y: {f(dt['y'])}, z: {f(dt['z'])} }},")
        body.append(f"        rotation: Vector4 {{ x: {f(dq['x'])}, y: {f(dq['y'])}, z: {f(dq['z'])}, w: {f(dq['w'])} }},")
        body.append("    },")
    cname = curve.replace('"', '\\"')
    idx = len(contribs)
    lines.append(f'pub static M_{idx}: &[FaceFxBoneContribution] = &[')
    lines.extend(body)
    lines.append("];")
    contribs.append((curve, idx))

lines.append("")
lines.append("pub static FACEFX_MAPPINGS: &[FaceFxBoneTrackMapping] = &[")
for curve, idx in contribs:
    cname = curve.replace('"', '\\"')
    lines.append("    FaceFxBoneTrackMapping {")
    lines.append(f'        curve: "{cname}",')
    lines.append(f"        bones: M_{idx},")
    lines.append("    },")
lines.append("];")

open(out, "w").write("\n".join(lines) + "\n")
print("wrote", out, "rest", len(rest), "mappings", len(contribs))
