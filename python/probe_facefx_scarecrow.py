import struct, json, subprocess, os

FACE_DIR = r"E:\Games\SteamLibrary\steamapps\common\Overlord\Resources\zzzzzzzzzzzzzz\assets\facefx"
SET = os.path.join(FACE_DIR, "scarecrow.fxe")
ACTOR = os.path.join(FACE_DIR, "chunk_0051_id0x0_face.fxe")
HELPER = r"F:\Dev\Edit\TREOVL\target\i686-pc-windows-msvc\release\examples\facefx_dump.exe"
DLL = r"F:\Dev\Edit\TREOVL\bin\FaceFXDLL.dll"
WORK = r"C:\Users\Zed\AppData\Local\Temp\opencode\scarecrow_probe"
os.makedirs(WORK, exist_ok=True)


def u32(data, o):
    return struct.unpack_from("<I", data, o)[0]


def parse_names(data):
    marker = data.find(b"FxAnimGroup")
    off = marker + len(b"FxAnimGroup")
    count = u32(data, off + 2)
    first_len = u32(data, off + 6)
    off += 10
    names = [data[off:off+first_len].split(b"\x00")[0].decode("ascii", "replace")]
    off += first_len
    while len(names) < count:
        n = u32(data, off)
        names.append(data[off+4:off+4+n].split(b"\x00")[0].decode("ascii", "replace"))
        off += 4 + n
    return names, off


def parse_palette(data, off):
    clip_count = u32(data, off+16)
    flags = u32(data, off+20)
    curve_count = u32(data, off+24)
    first = u32(data, off+28)
    pairs = 0
    expected = first + 1
    while pairs < curve_count and u32(data, off+32+pairs*8) == 0 and u32(data, off+32+pairs*8+4) == expected:
        pairs += 1; expected += 1
    return clip_count, curve_count, first, off+32+pairs*8+4


def parse_segments(data, start):
    segments, cur, prev, o = [], [], float("-inf"), start
    while o + 16 <= len(data):
        key = struct.unpack_from("<4f", data, o)
        if not all(x == x and abs(x) < 1e6 for x in key) or not (-1.0 <= key[0] <= 40.0):
            break
        if key[0] < prev - 1e-5:
            if cur: segments.append(cur); cur = []
        cur.append((o, key)); prev = key[0]; o += 16
    if cur: segments.append(cur)
    return segments


def dump(set_path, out_path):
    r = subprocess.run([HELPER, DLL, ACTOR, set_path, out_path, "30", "1"], capture_output=True, text=True)
    if r.returncode != 0 and not os.path.exists(out_path):
        raise RuntimeError(r.stderr[-300:])
    return json.load(open(out_path))


def main():
    data = bytearray(open(SET, "rb").read())
    names, ne = parse_names(data)
    cc, curve_count, first, co = parse_palette(data, ne)
    segs = parse_segments(data, co+4)
    print("curves", curve_count, "segments", len(segs))

    def set_values(buf, value_for):
        for seg in segs:
            for off, _ in seg:
                struct.pack_into("<f", buf, off+4, 0.0)
        for i, seg in enumerate(segs):
            v = value_for(i)
            for off, _ in seg:
                struct.pack_into("<f", buf, off+4, v)

    base_path = os.path.join(WORK, "base.fxe")
    base_json = os.path.join(WORK, "base.json")
    buf = bytearray(data); set_values(buf, lambda i: 0.0)
    open(base_path, "wb").write(buf)
    base = dump(base_path, base_json)

    mapping = {}
    patch_path = os.path.join(WORK, "p.fxe")
    patch_json = os.path.join(WORK, "p.json")
    for i, seg in enumerate(segs):
        buf = bytearray(data); set_values(buf, lambda j, i=i: 1.0 if j == i else 0.0)
        open(patch_path, "wb").write(buf)
        try:
            d = dump(patch_path, patch_json)
        except Exception as e:
            print(i, "FAILED", e); continue
        changes = []
        if d["clips"] and base["clips"]:
            pb = {t["bone_name"]: t["keys"][0] for t in base["clips"][0]["tracks"]}
            for t in d["clips"][0]["tracks"]:
                k = t["keys"][0]; b = pb.get(t["bone_name"])
                if not b: continue
                dt = {a: k["translation"][a]-b["translation"][a] for a in "xyz"}
                dq = {a: k["rotation"][a]-b["rotation"][a] for a in "xyzw"}
                if any(abs(v) > 1e-4 for v in dt.values()) or any(abs(v) > 1e-4 for v in dq.values()):
                    changes.append((t["bone_name"], dt, dq))
        name = names[first+i] if first+i < len(names) else f"curve_{i}"
        mapping[name] = changes
        print(i, name, "changed", len(changes))

    json.dump(mapping, open(os.path.join(WORK, "mapping.json"), "w"), indent=1)
    json.dump(base["bones"], open(os.path.join(WORK, "rest.json"), "w"), indent=1)
    print("done")


if __name__ == "__main__":
    main()
