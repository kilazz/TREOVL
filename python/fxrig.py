import struct
import sys

path = sys.argv[1]
d = open(path, 'rb').read()
o = int(sys.argv[2], 0)
count = int(sys.argv[3]) if len(sys.argv) > 3 else 0

names = []
for _ in range(count):
    n = struct.unpack_from('<I', d, o)[0]
    o += 4
    names.append(d[o:o + n].decode('ascii', 'replace'))
    o += n
print('names: %d, list ends at 0x%X' % (len(names), o))
print('first: %s' % names[:4])
print('last: %s' % names[-4:])

print('--- data after the list ---')
for off in range(o, min(o + 320, len(d)), 16):
    chunk = d[off:off + 16]
    print('%06X  %s  %s' % (off, chunk.hex(' '), ''.join(chr(b) if 32 <= b < 127 else '.' for b in chunk)))
