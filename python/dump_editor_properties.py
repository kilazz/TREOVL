"""Dump Overlord editor property descriptors from Overlord.exe.unpacked.exe.

The editor registers each editable field with a 12-byte descriptor built in code:

    C7 04 88 <name_ptr>       descriptor[+0]
    C7 44 88 04 <help_ptr>    descriptor[+4]
    C7 44 88 08 <type>        descriptor[+8]

This script scans .text for the third store, recovers the type and the name pointer,
and resolves the pointer through the PE section table. No REA needed.

Usage: python python/dump_editor_properties.py <exe> <out.json>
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


def cstr(data, off, limit=128, max_len=96):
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


def main():
    exe, out = sys.argv[1], sys.argv[2]
    data = open(exe, "rb").read()
    image_base, secs = pe_sections(data)
    text = next((s for s in secs if s[0] == ".text"), None)
    if text is None:
        raise SystemExit("no .text section")
    _, vaddr, vsize, rawptr, rawsize = text
    lo, hi = rawptr, rawptr + min(vsize, rawsize)

    pat = b"\xC7\x44\x88\x08"
    rows = []
    pos = lo
    while True:
        i = data.find(pat, pos, hi)
        if i < 0:
            break
        pos = i + 1
        typ = struct.unpack_from("<I", data, i + 4)[0]
        if not (0x400000 <= typ <= 0x470000):
            continue
        # Register allocation varies between registration functions, so the name/help
        # stores are not always at fixed offsets before the type store. Walk back over
        # up to 48 bytes and collect immediates that resolve to readable ASCII text.
        candidates = []
        for back in range(4, 49):
            off = i - back
            if off < lo:
                break
            if data[off] != 0xC7:
                continue
            # `C7 04 88 imm32` (no displacement) puts the pointer at +3,
            # `C7 44 88 04 imm32` (with +4) puts it at +4.
            for imm_at in (off + 3, off + 4):
                ptr = struct.unpack_from("<I", data, imm_at)[0]
                off2 = va_to_off(ptr, image_base, secs)
                text = cstr(data, off2, 512, 320)
                if text is not None:
                    candidates.append((off, text))
                    break
        # The name store comes first (lower address), the help store second.
        candidates.sort()
        if len(candidates) < 1:
            continue
        name = candidates[0][1]
        help_text = candidates[1][1] if len(candidates) > 1 else None
        # The get/set arms next to the descriptor read/write the field at a fixed
        # byte offset in the object. Recognize the common x86 forms and record the
        # displacement heuristically (None when no form matches).
        byte_offset = None
        window = data[i:i + 128]
        for j in range(len(window) - 5):
            b = window[j]
            if b == 0x0F and window[j + 1] in (0xB6, 0xB7) and window[j + 2] in (0x41, 0x42, 0x48, 0x49, 0x4A, 0x4B):
                byte_offset = window[j + 3]
                break
            if b in (0x8B, 0x89) and window[j + 1] in (0x41, 0x42, 0x48, 0x49, 0x4A, 0x4B):
                byte_offset = window[j + 2]
                break
            if b == 0xD9 and window[j + 1] in (0x41, 0x42, 0x48, 0x49, 0x4A, 0x4B):
                byte_offset = window[j + 2]
                break
        rows.append({
            "address": f"0x{image_base + (i - rawptr + vaddr):X}",
            "name": name,
            "type": f"0x{typ:08X}",
            "help": help_text,
            "byte_offset": f"0x{byte_offset:X}" if byte_offset is not None else None,
        })

    with open(out, "w", encoding="utf-8") as f:
        json.dump({"source": exe, "count": len(rows), "properties": rows}, f,
                  indent=1, ensure_ascii=False)
    print(f"dumped {len(rows)} descriptors to {out}")


if __name__ == "__main__":
    main()
