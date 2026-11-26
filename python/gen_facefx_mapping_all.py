#!/usr/bin/env python3
"""Generate crates/treovl-facefx/assets/facefx_rig_mappings.json from probe JSON.

Usage:
  python gen_facefx_mapping_all.py out1.json out2.json ... --out <facefx_rig_mappings.json>
"""

import argparse
import json
import os


def vec3(v):
    return [float(v["x"]), float(v["y"]), float(v["z"])]


def vec4(v):
    return [float(v["x"]), float(v["y"]), float(v["z"]), float(v["w"])]


def emit_json(rigs, out_path):
    data = {"rigs": []}
    for rig in rigs:
        entry = {
            "rig": rig["rig"],
            "rest_bones": [
                {
                    "name": bone["name"],
                    "translation": vec3(bone["translation"]),
                    "rotation": vec4(bone["rotation"]),
                }
                for bone in rig["rest_bones"]
            ],
            "mappings": [],
        }
        for curve, bones in rig["mapping"].items():
            if not bones:
                continue
            entry["mappings"].append(
                {
                    "curve": curve,
                    "bones": [
                        {
                            "bone": bone["bone"],
                            "translation": vec3(bone["translation"]),
                            "rotation": vec4(bone["rotation"]),
                        }
                        for bone in bones
                    ],
                }
            )
        data["rigs"].append(entry)

    os.makedirs(os.path.dirname(out_path), exist_ok=True)
    with open(out_path, "w") as f:
        json.dump(data, f, indent=2)
        f.write("\n")
    print(f"wrote {out_path}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("json_files", nargs="+")
    ap.add_argument("--out", required=True)
    args = ap.parse_args()
    rigs = [json.load(open(p)) for p in args.json_files]
    emit_json(rigs, args.out)


if __name__ == "__main__":
    main()
