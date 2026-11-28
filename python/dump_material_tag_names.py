"""Join Overlord serializer byte offsets to editor field names.

A material-style class has two virtual methods in the same vtable:

  slot +0   serializer  -- calls FUN_0044CAD0, then writes (field_ptr, TAG)
  slot +8   accessor    -- registers editor descriptors (name/help/type) and
                           answers get/set arms for the same field pointer

This script finds every serializer slot by searching the PE for its address as
an aligned little-endian pointer, follows slot+8 to the accessor, then parses
the accessor's raw x86 code in source order:

  C7 44 88 08 <type>    ends a 12-byte descriptor; the name pointer is stored
                        by the preceding C7 04 88 / C7 44 88 04 instruction
  81 C? <imm32>         ADD reg, imm32 -- get arm returns &object[imm32]
  8B/89/D9 8? <imm8>    MOV/FLD reg, [reg + imm8]

Those pairs are joined with the (byte offset -> TLV tag) links dumped into
docs/research/offset_to_tag_o1.json. The result is written to
docs/research/material_tag_names_o1.json.

Usage: python python/dump_material_tag_names.py <exe> <offsets.json> <out.json>
"""
import json
import struct
import sys


def pe_sections(data):
    e_lfanew = struct.unpack_from("<I", data, 0x3C)[0]
    assert data[e_lfanew:e_lfanew + 4] == b"PE\0\0"
    coff = e_lfanew + 4
    nsec = struct.unpack_from("<H", data, coff + 2)[0]
    opt_size = struct.unpack_from("<H", data, coff + 16)[0]
    opt = coff + 20
    image_base = struct.unpack_from("<I", data, opt + 28)[0]
    sec_tab = opt + opt_size
    secs = []
    for i in range(nsec):
        o = sec_tab + i * 40
        name = data[o:o + 8].rstrip(b"\0").decode("latin1")
        vsize, vaddr, rawsize, rawptr = struct.unpack_from("<IIII", data, o + 8)
        secs.append((name, vaddr, vsize, rawptr, rawsize))
    return image_base, secs


def va_to_off(va, image_base, secs):
    rel = va - image_base
    for _, vaddr, vsize, rawptr, rawsize in secs:
        if vaddr <= rel < vaddr + max(vsize, rawsize):
            off = rawptr + (rel - vaddr)
            if off < rawsize + rawptr:
                return off
    return None


def cstr(data, off, limit=256, max_len=96):
    if off is None or off >= len(data):
        return None
    end = data.find(b"\0", off, min(off + limit, len(data)))
    if end < 0:
        return None
    s = data[off:end]
    if not s or len(s) > max_len:
        return None
    try:
        t = s.decode("ascii")
    except UnicodeDecodeError:
        return None
    if not t[0].isalpha():
        return None
    return t


def find_slots(data, secs, image_base, ptr):
    needle = struct.pack("<I", ptr)
    slots = []
    for name, vaddr, vsize, rawptr, rawsize in secs:
        if name not in (".rdata", ".data"):
            continue
        lo, hi = rawptr, rawptr + rawsize
        pos = lo
        while True:
            i = data.find(needle, pos, hi)
            if i < 0:
                break
            pos = i + 1
            if (i - lo) % 4 == 0:
                slots.append(image_base + (i - rawptr + vaddr))
    return slots


def accessor_pairs(data, image_base, secs, start, limit=0x800):
    """Return [(byte_offset, name)] in the accessor's source order."""
    off = va_to_off(start, image_base, secs)
    if off is None:
        return []
    end = min(off + limit, len(data))
    out = []
    pos = off
    while True:
        # C7 44 8x 08: MOV dword [base + index*4 + 8], imm32. The index
        # register varies between accessors (EAX/ECX/EDX...).
        i = -1
        for j in range(pos, end - 5):
            if (data[j] == 0xC7 and data[j + 1] == 0x44
                    and 0x80 <= data[j + 2] <= 0xBF and data[j + 3] == 0x08):
                i = j
                break
        if i < 0:
            break
        pos = i + 1
        typ = struct.unpack_from("<I", data, i + 4)[0]
        if not (0x400000 <= typ <= 0x470000):
            continue
        name = None
        for back in range(4, 65):
            j = i - back
            if j < off or data[j] != 0xC7:
                continue
            if not (data[j + 1] == 0x04 or
                    (data[j + 1] == 0x44 and 0x80 <= data[j + 2] <= 0xBF)):
                continue
            for imm_at in (j + 3, j + 4):
                ptr = struct.unpack_from("<I", data, imm_at)[0]
                candidate = cstr(data, va_to_off(ptr, image_base, secs))
                if candidate is not None:
                    name = candidate
                    break
            if name is not None:
                break
        if name is None:
            continue
        byte_offset = None
        for j in range(i + 5, min(i + 0x180, end) - 10):
            b = data[j]
            # ADD r32, imm32 (81 /0), e.g. 81 C9 90 00 00 00
            if b == 0x81 and data[j + 1] in (0xC0, 0xC1, 0xC2, 0xC3, 0xC8,
                                              0xC9, 0xCA, 0xCB):
                value = struct.unpack_from("<I", data, j + 2)[0]
                if 0x20 <= value <= 0x1000:
                    byte_offset = value
                    break
                continue
            # LEA r32, [r32 + disp32] (8D 8? xx xx xx xx)
            if b == 0x8D and 0x80 <= data[j + 1] <= 0xBF:
                value = struct.unpack_from("<I", data, j + 3
                                           if data[j + 1] & 7 == 4 else j + 2)[0]
                if 0x20 <= value <= 0x1000:
                    byte_offset = value
                    break
                continue
            # MOVZX / MOV / FLD with a [base + displacement] operand.
            if b == 0x0F and data[j + 1] in (0xB6, 0xB7):
                modrm, k = data[j + 2], j + 3
            elif b in (0x8B, 0x8A, 0x88, 0x89, 0xD9, 0xDD):
                modrm, k = data[j + 1], j + 2
            else:
                continue
            mod = modrm >> 6
            if mod not in (1, 2):
                continue
            if modrm & 7 == 4:  # SIB byte
                k += 1
            value = (data[k] if mod == 1
                     else struct.unpack_from("<I", data, k)[0])
            if 0x20 <= value <= 0x1000:
                byte_offset = value
                break
        if byte_offset is not None:
            out.append((byte_offset, name))
    return out


def main():
    exe, offsets_path, out_path = sys.argv[1], sys.argv[2], sys.argv[3]
    data = open(exe, "rb").read()
    image_base, secs = pe_sections(data)
    links = json.load(open(offsets_path, encoding="utf-8"))["links"]
    serializers = sorted({int(l["serializer"], 16) for l in links})
    rows = []
    for ser in serializers:
        slots = find_slots(data, secs, image_base, ser)
        ser_links = [l for l in links if int(l["serializer"], 16) == ser]
        for slot in slots:
            acc_rel = va_to_off(slot + 8, image_base, secs)
            if acc_rel is None:
                continue
            acc = struct.unpack_from("<I", data, acc_rel)[0]
            pairs = accessor_pairs(data, image_base, secs, acc)
            by_offset = {}
            for offset, name in pairs:
                by_offset.setdefault(offset, name)
            for link in ser_links:
                off = int(link["byte_offset"], 16)
                name = by_offset.get(off)
                if name is None:
                    continue
                rows.append({
                    "serializer": f"0x{ser:06X}",
                    "vtable_slot": f"0x{slot:X}",
                    "accessor": f"0x{acc:X}",
                    "byte_offset": f"0x{off:X}",
                    "tag": link["tag_dec"],
                    "name": name,
                })
    # Dedupe identical (serializer, offset, tag, name) rows from multiple vtables.
    seen = set()
    unique = []
    for row in rows:
        key = (row["serializer"], row["byte_offset"], row["tag"], row["name"])
        if key in seen:
            continue
        seen.add(key)
        unique.append(row)
    with open(out_path, "w", encoding="utf-8") as f:
        json.dump({"source": exe, "count": len(unique), "links": unique}, f,
                  indent=1, ensure_ascii=False)
    print(f"joined {len(unique)} named serializer tags to {out_path}")


if __name__ == "__main__":
    main()
