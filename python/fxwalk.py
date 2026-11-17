import struct
import sys

path = sys.argv[1]
d = open(path, 'rb').read()
limit = int(sys.argv[2]) if len(sys.argv) > 2 else 6


def header(d):
    o = 4
    ver = struct.unpack_from('<I', d, o)[0]
    o += 4
    alen = struct.unpack_from('<I', d, o)[0]
    o += 4
    app = d[o:o + alen - 1].decode('utf-8', 'replace')
    o += alen
    plen = struct.unpack_from('<I', d, o)[0]
    o += 4
    proj = d[o:o + plen - 1].decode('utf-8', 'replace')
    o += plen
    a = struct.unpack_from('<I', d, o)[0]
    o += 4
    b = struct.unpack_from('<H', d, o)[0]
    o += 2
    c = struct.unpack_from('<I', d, o)[0]
    o += 4
    return ver, app, proj, a, b, c, o


def walk(d, o, end, depth, out):
    """Walks the records; a record is [len][name][flags:u16][size:u32][count:u32][children]."""
    while o < end:
        if o + 4 > end:
            break
        nlen = struct.unpack_from('<I', d, o)[0]
        if nlen == 0 or nlen > 512 or o + 4 + nlen > end:
            break
        name = d[o + 4:o + 4 + nlen].decode('utf-8', 'replace')
        h = o + 4 + nlen
        flags = struct.unpack_from('<H', d, h)[0]
        size = struct.unpack_from('<I', d, h + 2)[0]
        count = struct.unpack_from('<I', d, h + 6)[0]
        body = h + 10
        out.append('%s%s flags=0x%x size=%d count=%d body=0x%X' % ('  ' * depth, name, flags, size, count, body))
        if depth < limit:
            walk(d, body, body + size, depth + 1, out)
        o = body + size


ver, app, proj, a, b, c, o = header(d)
print('ver=%d app=%r proj=%r a=%d b=%d c=%d records@0x%X' % (ver, app, proj, a, b, c, o))
print('extra: %d %d' % struct.unpack_from('<II', d, o))
o += 8
out = []
walk(d, o, len(d), 0, out)
for line in out[:400]:
    print(line)
print('records:', len(out))
