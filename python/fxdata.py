import struct
import sys

path = sys.argv[1]
d = open(path, 'rb').read()
o = int(sys.argv[2], 0)
n = int(sys.argv[3]) if len(sys.argv) > 3 else 120

for i in range(n):
    off = o + i * 4
    if off + 4 > len(d):
        break
    u = struct.unpack_from('<I', d, off)[0]
    f = struct.unpack_from('<f', d, off)[0]
    print('0x%06X  %-12d  %-14g' % (off, u, f))
