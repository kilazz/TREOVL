import struct
import sys

path = sys.argv[1]
d = open(path, 'rb').read()
start = int(sys.argv[2], 0)

o = start
strings = []
while o + 4 <= len(d):
    n = struct.unpack_from('<I', d, o)[0]
    if 0 < n < 200 and o + 4 + n <= len(d):
        s = d[o + 4:o + 4 + n]
        if all(32 <= b < 127 for b in s):
            strings.append((o, n, s.decode('ascii')))
            o += 4 + n
            continue
    break

print('strings: %d, ends at 0x%X' % (len(strings), o))
for off, n, s in strings[:80]:
    print('  0x%06X %3d %s' % (off, n, s))
print('--- data after the strings ---')
for off in range(o, min(o + 256, len(d)), 16):
    chunk = d[off:off + 16]
    print('%06X  %s  %s' % (off, chunk.hex(' '), ''.join(chr(b) if 32 <= b < 127 else '.' for b in chunk)))
