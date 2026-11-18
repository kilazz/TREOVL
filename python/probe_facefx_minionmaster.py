import struct, json, subprocess, os, sys

FACE_DIR = r"E:\Games\SteamLibrary\steamapps\common\Overlord\Resources\zzzzzzzzzzzzzz\assets\facefx"
SET = os.path.join(FACE_DIR, "minionmaster.fxe")
ACTOR = os.path.join(FACE_DIR, "chunk_0063_id0x0_face.fxe")
HELPER = r"F:\Dev\Edit\TREOVL\target\i686-pc-windows-msvc\release\examples\facefx_dump.exe"
DLL = r"F:\Dev\Edit\TREOVL\bin\FaceFXDLL.dll"
WORK = r"C:\Users\Zed\AppData\Local\Temp\opencode\curve_probe"
os.makedirs(WORK, exist_ok=True)


def u32(data, o):
    return struct.unpack_from("<I", data, o)[0]


def f32(data, o):
    return struct.unpack_from("<f", data, o)[0]


def find_subslice(data, needle):
    return data.find(needle)


def parse_names(data):
    marker = find_subslice(data, b"FxAnimGroup")
    if marker < 0:
        raise ValueError("no FxAnimGroup")
    off = marker + len(b"FxAnimGroup")
    count = u32(data, off + 2)
    first_len = u32(data, off + 6)
    off += 10
    names = []
    raw = data[off:off+first_len]
    names.append(raw.split(b"\x00")[0].decode("ascii", "replace"))
    off += first_len
    while len(names) < count and off + 4 <= len(data):
        n = u32(data, off)
        if n == 0 or n > 4096 or off + 4 + n > len(data):
            break
        names.append(data[off+4:off+4+n].split(b"\x00")[0].decode("ascii", "replace"))
        off += 4 + n
    return names, off


def parse_palette(data, off):
    if data[off:off+8] != b"\x00"*8 or u32(data, off+8) != 1 or data[off+12:off+16] != b"\x00"*4:
        raise ValueError("bad palette header")
    clip_count = u32(data, off+16)
    flags = u32(data, off+20)
    curve_count = u32(data, off+24)
    first = u32(data, off+28)
    if flags != 2 or curve_count == 0 or curve_count > 100000:
        raise ValueError("bad palette values")
    pair_count = 0
    expected = first + 1
    while pair_count < curve_count and off+32+pair_count*8+8 <= len(data):
        p0 = u32(data, off+32+pair_count*8)
        p1 = u32(data, off+32+pair_count*8+4)
        if p0 != 0 or p1 != expected:
            break
        pair_count += 1
        expected += 1
    return clip_count, curve_count, first, off+32+pair_count*8+4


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


def dump(set_path, out_path):
    cmd = [HELPER, DLL, ACTOR, set_path, out_path, "30", "1"]
    r = subprocess.run(cmd, capture_output=True, text=True)
    if r.returncode != 0 and not os.path.exists(out_path):
        raise RuntimeError(r.stderr[-500:])
    return json.load(open(out_path))


def main():
    data = bytearray(open(SET, "rb").read())
    names, name_end = parse_names(data)
    clip_count, curve_count, first, curves_off = parse_palette(data, name_end)
    segments = parse_segments(data, curves_off + 4)
    print("names", len(names), "curves", curve_count, "segments", len(segments))
    for i, seg in enumerate(segments[:5]):
        print(i, names[first+i], len(seg), hex(seg[0][0]), seg[0][1], seg[-1][1])

    baseline_path = os.path.join(WORK, "baseline.fxe")
    baseline_json = os.path.join(WORK, "baseline.json")
    patched_path = os.path.join(WORK, "patched.fxe")
    patched_json = os.path.join(WORK, "patched.json")

    def set_values(buf, segments, value_for):
        # zero all value slots first
        for seg in segments:
            for off, _ in seg:
                struct.pack_into("<f", buf, off+4, 0.0)
        # apply values
        for idx, seg in enumerate(segments):
            v = value_for(idx)
            for off, _ in seg:
                struct.pack_into("<f", buf, off+4, v)

    base = bytearray(data)
    set_values(base, segments, lambda i: 0.0)
    open(baseline_path, "wb").write(base)
    base_dump = dump(baseline_path, baseline_json)
    print("baseline clips", len(base_dump["clips"]))

    mapping = {}
    for i, seg in enumerate(segments):
        buf = bytearray(data)
        set_values(buf, segments, lambda j, i=i: 1.0 if j == i else 0.0)
        open(patched_path, "wb").write(buf)
        try:
            d = dump(patched_path, patched_json)
        except Exception as e:
            print(i, names[first+i], "FAILED", e)
            continue
        changes = []
        if d["clips"] and base_dump["clips"]:
            pb = {t["bone_name"]: t["keys"][0] for t in base_dump["clips"][0]["tracks"]}
            for t in d["clips"][0]["tracks"]:
                k = t["keys"][0]
                b = pb.get(t["bone_name"])
                if b is None:
                    continue
                dt = {axis: k["translation"][axis] - b["translation"][axis] for axis in "xyz"}
                dq = {axis: k["rotation"][axis] - b["rotation"][axis] for axis in "xyzw"}
                if any(abs(v) > 1e-4 for v in dt.values()) or any(abs(v) > 1e-4 for v in dq.values()):
                    changes.append((t["bone_name"], dt, dq))
        mapping[names[first+i]] = changes
        print(i, names[first+i], "changed bones", len(changes), changes[:2])

    json.dump(mapping, open(os.path.join(WORK, "mapping.json"), "w"), indent=1)
    print("wrote mapping.json")


if __name__ == "__main__":
    main()
