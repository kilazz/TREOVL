import json, os

OUT = r"F:\Dev\Edit\TREOVL\src\engine\assets\media\facefx_mapping.rs"

rigs = [
    {
        "rig": "minionmaster",
        "work": r"C:\Users\Zed\AppData\Local\Temp\opencode\curve_probe",
        "mapping": "mapping.json",
        "rest": "baseline.json",
        "rest_key": "bones",
    },
    {
        "rig": "scarecrow",
        "work": r"C:\Users\Zed\AppData\Local\Temp\opencode\scarecrow_probe",
        "mapping": "mapping.json",
        "rest": "rest.json",
        "rest_key": None,
    },
]


def f(v):
    return format(float(v), ".7g") + "f32"


lines = []
lines.append("//! Generated FaceFX link-function to bone mappings.")
lines.append("//! Derived once from differential runtime probes; allows native")
lines.append("//! evaluation of curve weights without loading FaceFXDLL.")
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
lines.append("pub struct FaceFxRigMapping {")
lines.append("    pub rig: &'static str,")
lines.append("    pub rest_bones: &'static [FaceFxRestBone],")
lines.append("    pub mappings: &'static [FaceFxBoneTrackMapping],")
lines.append("}")
lines.append("")

for ri, rig in enumerate(rigs):
    mapping = json.load(open(os.path.join(rig["work"], rig["mapping"])))
    rest_raw = json.load(open(os.path.join(rig["work"], rig["rest"])))
    rest = rest_raw[rig["rest_key"]] if rig["rest_key"] else rest_raw
    prefix = f"R{ri}"

    lines.append(f"pub static {prefix}_REST: &[FaceFxRestBone] = &[")
    for b in rest:
        t, r = b["translation"], b["rotation"]
        lines.append("    FaceFxRestBone {")
        lines.append(f'        name: "{b["name"]}",')
        lines.append(f"        translation: Vector3 {{ x: {f(t['x'])}, y: {f(t['y'])}, z: {f(t['z'])} }},")
        lines.append(f"        rotation: Vector4 {{ x: {f(r['x'])}, y: {f(r['y'])}, z: {f(r['z'])}, w: {f(r['w'])} }},")
        lines.append("    },")
    lines.append("];")
    lines.append("")

    curves = []
    for idx, (curve, bones) in enumerate(mapping.items()):
        if not bones:
            continue
        arr = f"{prefix}_M{idx}"
        lines.append(f"pub static {arr}: &[FaceFxBoneContribution] = &[")
        for name, dt, dq in bones:
            lines.append("    FaceFxBoneContribution {")
            lines.append(f'        bone: "{name}",')
            lines.append(f"        translation: Vector3 {{ x: {f(dt['x'])}, y: {f(dt['y'])}, z: {f(dt['z'])} }},")
            lines.append(f"        rotation: Vector4 {{ x: {f(dq['x'])}, y: {f(dq['y'])}, z: {f(dq['z'])}, w: {f(dq['w'])} }},")
            lines.append("    },")
        lines.append("];")
        curves.append((curve, idx))
    lines.append("")

    lines.append(f"pub static {prefix}_MAPS: &[FaceFxBoneTrackMapping] = &[")
    for curve, idx in curves:
        lines.append("    FaceFxBoneTrackMapping {")
        lines.append(f'        curve: "{curve}",')
        lines.append(f"        bones: {prefix}_M{idx},")
        lines.append("    },")
    lines.append("];")
    lines.append("")

lines.append("pub static FACEFX_RIG_MAPPINGS: &[FaceFxRigMapping] = &[")
for ri, rig in enumerate(rigs):
    prefix = f"R{ri}"
    lines.append("    FaceFxRigMapping {")
    lines.append(f'        rig: "{rig["rig"]}",')
    lines.append(f"        rest_bones: {prefix}_REST,")
    lines.append(f"        mappings: {prefix}_MAPS,")
    lines.append("    },")
lines.append("];")

open(OUT, "w").write("\n".join(lines) + "\n")
print("wrote", OUT)
