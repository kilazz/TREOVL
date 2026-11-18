#!/usr/bin/env python3
"""Generate src/engine/assets/media/facefx_mapping.rs from probe JSON files.

Usage:
  python gen_facefx_mapping_all.py out1.json out2.json ... --out <facefx_mapping.rs>
"""

import argparse
import json
import os


def f(v):
    return format(float(v), ".7g") + "f32"


def emit_rust(rigs, out_path):
    lines = [
        "//! Generated FaceFX link-function to bone mappings.",
        "//! Derived once with differential runtime probes; allows native",
        "//! evaluation of curve weights without loading FaceFXDLL.",
        "",
        "use crate::engine::math::{Vector3, Vector4};",
        "",
        "pub struct FaceFxBoneTrackMapping {",
        "    pub curve: &'static str,",
        "    pub bones: &'static [FaceFxBoneContribution],",
        "}",
        "",
        "pub struct FaceFxBoneContribution {",
        "    pub bone: &'static str,",
        "    pub translation: Vector3,",
        "    pub rotation: Vector4,",
        "}",
        "",
        "pub struct FaceFxRestBone {",
        "    pub name: &'static str,",
        "    pub translation: Vector3,",
        "    pub rotation: Vector4,",
        "}",
        "",
        "pub struct FaceFxRigMapping {",
        "    pub rig: &'static str,",
        "    pub rest_bones: &'static [FaceFxRestBone],",
        "    pub mappings: &'static [FaceFxBoneTrackMapping],",
        "}",
        "",
    ]

    for ri, rig in enumerate(rigs):
        prefix = f"R{ri}"
        rest = rig["rest_bones"]
        mapping = rig["mapping"]

        lines.append(f"pub static {prefix}_REST: &[FaceFxRestBone] = &[")
        for b in rest:
            t, r = b["translation"], b["rotation"]
            lines += [
                "    FaceFxRestBone {",
                f'        name: "{b["name"]}",',
                f"        translation: Vector3 {{ x: {f(t['x'])}, y: {f(t['y'])}, z: {f(t['z'])} }},",
                f"        rotation: Vector4 {{ x: {f(r['x'])}, y: {f(r['y'])}, z: {f(r['z'])}, w: {f(r['w'])} }},",
                "    },",
            ]
        lines += ["];", ""]

        curves = []
        for idx, (curve, bones) in enumerate(mapping.items()):
            if not bones:
                continue
            arr = f"{prefix}_M{idx}"
            lines.append(f"pub static {arr}: &[FaceFxBoneContribution] = &[")
            for c in bones:
                dt, dq = c["translation"], c["rotation"]
                lines += [
                    "    FaceFxBoneContribution {",
                    f'        bone: "{c["bone"]}",',
                    f"        translation: Vector3 {{ x: {f(dt['x'])}, y: {f(dt['y'])}, z: {f(dt['z'])} }},",
                    f"        rotation: Vector4 {{ x: {f(dq['x'])}, y: {f(dq['y'])}, z: {f(dq['z'])}, w: {f(dq['w'])} }},",
                    "    },",
                ]
            lines += ["];", ""]
            curves.append((curve, idx))

        lines.append(f"pub static {prefix}_MAPS: &[FaceFxBoneTrackMapping] = &[")
        for curve, idx in curves:
            lines += [
                "    FaceFxBoneTrackMapping {",
                f'        curve: "{curve}",',
                f"        bones: {prefix}_M{idx},",
                "    },",
            ]
        lines += ["];", ""]

    lines.append("pub static FACEFX_RIG_MAPPINGS: &[FaceFxRigMapping] = &[")
    for ri, rig in enumerate(rigs):
        prefix = f"R{ri}"
        lines += [
            "    FaceFxRigMapping {",
            f'        rig: "{rig["rig"]}",',
            f"        rest_bones: {prefix}_REST,",
            f"        mappings: {prefix}_MAPS,",
            "    },",
        ]
    lines += ["];"]

    os.makedirs(os.path.dirname(out_path), exist_ok=True)
    open(out_path, "w").write("\n".join(lines) + "\n")
    print(f"wrote {out_path}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("json_files", nargs="+")
    ap.add_argument("--out", required=True)
    args = ap.parse_args()
    rigs = [json.load(open(p)) for p in args.json_files]
    emit_rust(rigs, args.out)


if __name__ == "__main__":
    main()
