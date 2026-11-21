#!/usr/bin/env python3
"""Generate a native FaceFX link-function -> bone mapping AND type map for one rig.

The mapping is derived once with differential probes against the game runtime.
At editor runtime no FaceFXDLL is needed: the generated mapping is embedded in
Rust and applied to the curve weights parsed from the .fxe archive.

In addition to the bone mapping, this script derives the ``type -> curve`` table
from the face graph's 24-byte contribution records by matching their translation
deltas against the probed per-curve bone changes. The result is written to
``<out>.types.json`` so TREOVL can load it without running the probe again.

Usage:
  python facefx_mapping_probe.py \
      --actor <face_graph.fxe> --set <animation_set.fxe> --rig <rig_name> \
      --helper <facefx_dump.exe> --dll <FaceFXDLL.dll> \
      --out <mapping.json> [--clip-index 0] [--work <temp_dir>]
"""

import argparse
import json
import os
import struct
import subprocess
import sys
from collections import defaultdict


def u32(data, o):
    return struct.unpack_from("<I", data, o)[0]


def parse_names(data):
    marker = data.find(b"FxAnimGroup")
    if marker < 0:
        raise ValueError("no FxAnimGroup in animation set")
    off = marker + len(b"FxAnimGroup")
    count = u32(data, off + 2)
    first_len = u32(data, off + 6)
    off += 10
    names = [data[off:off + first_len].split(b"\x00")[0].decode("ascii", "replace")]
    off += first_len
    while len(names) < count and off + 4 <= len(data):
        n = u32(data, off)
        if n == 0 or n > 4096 or off + 4 + n > len(data):
            break
        names.append(data[off + 4:off + 4 + n].split(b"\x00")[0].decode("ascii", "replace"))
        off += 4 + n
    return names, off


def parse_palette(data, off):
    if off + 32 > len(data):
        raise ValueError("truncated curve palette")
    flags = u32(data, off + 20)
    curve_count = u32(data, off + 24)
    first = u32(data, off + 28)
    if flags != 2 or curve_count == 0 or curve_count > 100000:
        raise ValueError("bad curve palette")
    pairs = 0
    expected = first + 1
    while pairs < curve_count and off + 32 + pairs * 8 + 8 <= len(data):
        if u32(data, off + 32 + pairs * 8) != 0:
            break
        if u32(data, off + 32 + pairs * 8 + 4) != expected:
            break
        pairs += 1
        expected += 1
    return curve_count, first, off + 32 + pairs * 8 + 4


def parse_segments(data, start):
    segments = []
    cur = []
    prev = float("-inf")
    o = start
    while o + 16 <= len(data):
        key = struct.unpack_from("<4f", data, o)
        if not all(x == x and abs(x) < 1e6 for x in key):
            break
        if not (-1.0 <= key[0] <= 40.0):
            break
        if key[0] < prev - 1e-5:
            if cur:
                segments.append(cur)
                cur = []
        cur.append((o, key))
        prev = key[0]
        o += 16
    if cur:
        segments.append(cur)
    return segments


def set_values(buf, segments, value_for):
    for seg in segments:
        for off, _ in seg:
            struct.pack_into("<f", buf, off + 4, 0.0)
    for i, seg in enumerate(segments):
        v = value_for(i)
        for off, _ in seg:
            struct.pack_into("<f", buf, off + 4, v)


def parse_face_graph_contributions(path):
    """Yield (type_id, translation vector) from the 24-byte records of a face graph.

    Contribution records are ``[u32 type][u32 bone][f32 x][f32 y][f32 z][f32 w]``.
    The final float is approximately -1.0 for contributions. Bone-rest records
    interleave with them but have an implausible second field / float layout.
    """
    data = open(path, "rb").read()
    out = defaultdict(set)
    for off in range(0, len(data) - 24):
        type_id, bone = struct.unpack_from("<2I", data, off)
        x, y, z, w = struct.unpack_from("<4f", data, off + 8)
        if type_id < 200 and bone < 200 and -1.05 < w < -0.9:
            if all(abs(v) < 0.5 for v in (x, y, z)) and any(abs(v) > 1e-4 for v in (x, y, z)):
                out[type_id].add((round(x, 5), round(y, 5), round(z, 5)))
    return out


def derive_type_map(actor, bone_mapping):
    """Match contribution deltas against probed per-curve deltas to get type -> curve."""
    contrib = parse_face_graph_contributions(actor)
    # vectors of each curve (translation only; rotations are not stored in the stream)
    curve_vecs = defaultdict(set)
    for curve, changes in bone_mapping.items():
        for change in changes:
            t = change["translation"]
            curve_vecs[curve].add((round(t["x"], 5), round(t["y"], 5), round(t["z"], 5)))
    result = {}
    for type_id, vecs in contrib.items():
        best_curve, best_score = None, 0
        for vec in vecs:
            for curve, cvecs in curve_vecs.items():
                if vec in cvecs:
                    score = 1
                    if score > best_score:
                        best_curve, best_score = curve, score
        if best_curve:
            result[type_id] = best_curve
    return result


def dump(helper, dll, actor, set_path, out_path, clip_index):
    cmd = [helper, dll, actor, set_path, out_path, "30", str(clip_index + 1)]
    r = subprocess.run(cmd, capture_output=True, text=True)
    if r.returncode != 0 and not os.path.exists(out_path):
        raise RuntimeError(r.stderr[-400:])
    return json.load(open(out_path))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--actor", required=True, help="face graph .fxe (chunk_*_face.fxe)")
    ap.add_argument("--set", required=True, help="animation set .fxe")
    ap.add_argument("--rig", required=True, help="rig name used for matching in the editor")
    ap.add_argument("--helper", default=r"F:\Dev\Edit\TREOVL\target\i686-pc-windows-msvc\release\facefx_dump.exe")
    ap.add_argument("--dll", default=r"F:\Dev\Edit\TREOVL\bin\FaceFXDLL.dll")
    ap.add_argument("--out", required=True, help="output mapping JSON")
    ap.add_argument("--types-out", default=None,
                    help="output type-map JSON (default: <rig>.types.json beside --out)")
    ap.add_argument("--clip-index", type=int, default=0)
    ap.add_argument("--work", default=os.path.join(os.environ.get("TEMP", "."), "facefx_probe"))
    args = ap.parse_args()

    os.makedirs(args.work, exist_ok=True)
    data = bytearray(open(args.set, "rb").read())
    names, name_end = parse_names(data)
    curve_count, first, curves_off = parse_palette(data, name_end)
    segments = parse_segments(data, curves_off + 4)
    print(f"rig={args.rig} names={len(names)} curves={curve_count} segments={len(segments)}")

    base_path = os.path.join(args.work, "base.fxe")
    base_json = os.path.join(args.work, "base.json")
    buf = bytearray(data)
    set_values(buf, segments, lambda i: 0.0)
    open(base_path, "wb").write(buf)
    base = dump(args.helper, args.dll, args.actor, base_path, base_json, args.clip_index)
    if not base.get("clips"):
        raise RuntimeError("baseline dump has no clips")

    base_tracks = {t["bone_name"]: t["keys"][0] for t in base["clips"][0]["tracks"]}
    mapping = {}
    patch_path = os.path.join(args.work, "patch.fxe")
    patch_json = os.path.join(args.work, "patch.json")
    for i, seg in enumerate(segments):
        buf = bytearray(data)
        set_values(buf, segments, lambda j, i=i: 1.0 if j == i else 0.0)
        open(patch_path, "wb").write(buf)
        try:
            d = dump(args.helper, args.dll, args.actor, patch_path, patch_json, args.clip_index)
        except Exception as e:
            print(f"  {i}: skipped ({e})", file=sys.stderr)
            continue
        changes = []
        if d.get("clips"):
            for t in d["clips"][0]["tracks"]:
                b = base_tracks.get(t["bone_name"])
                if b is None:
                    continue
                k = t["keys"][0]
                dt = {a: k["translation"][a] - b["translation"][a] for a in "xyz"}
                dq = {a: k["rotation"][a] - b["rotation"][a] for a in "xyzw"}
                if any(abs(v) > 1e-4 for v in dt.values()) or any(abs(v) > 1e-4 for v in dq.values()):
                    changes.append({"bone": t["bone_name"], "translation": dt, "rotation": dq})
        name = names[first + i] if first + i < len(names) else f"curve_{i}"
        mapping[name] = changes
        print(f"  {i:2} {name}: {len(changes)} bones")

    out = {
        "rig": args.rig,
        "rest_bones": base["bones"],
        "mapping": mapping,
    }
    json.dump(out, open(args.out, "w"), indent=1)
    print(f"wrote {args.out}")

    # Derive type -> curve from the face graph and the probed bone mapping.
    type_map = derive_type_map(args.actor, mapping)
    types_path = args.types_out or os.path.join(
        os.path.dirname(args.out), f"{args.rig}.types.json"
    )
    json.dump(
        {"rig": args.rig, "types": {str(k): v for k, v in sorted(type_map.items())}},
        open(types_path, "w"),
        indent=1,
    )
    print(f"wrote {types_path} ({len(type_map)} bindings)")


if __name__ == "__main__":
    main()
