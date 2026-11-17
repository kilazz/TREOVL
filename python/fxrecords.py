import re
import struct
import sys

path = sys.argv[1]
d = open(path, 'rb').read()

names = [b'FxObject', b'FxAnim', b'FxAnimSet', b'FxNamedObject', b'FxName', b'FxAnimCurve',
         b'FxAnimGroup', b'FxBone', b'FxCompiledFaceGraph', b'FxActor', b'FxMasterBoneList',
         b'FxPhonemeMap', b'FxLinkFnParameters']

hits = []
for m in re.finditer(rb'Fx[A-Za-z]{2,30}', d):
    name = m.group(0)
    if name not in names:
        continue
    start = m.start() - 4
    if start < 0:
        continue
    n = struct.unpack_from('<I', d, start)[0]
    if n != len(name):
        continue
    flags = struct.unpack_from('<H', d, m.end())[0]
    a = struct.unpack_from('<I', d, m.end() + 2)[0]
    b = struct.unpack_from('<I', d, m.end() + 6)[0]
    hits.append((start, name.decode(), flags, a, b, m.end() + 10))

print('records: %d' % len(hits))
for off, name, flags, a, b, body in hits:
    print('0x%06X %-22s flags=%d a=%-6d b=%-6d body=0x%06X' % (off, name, flags, a, b, body))
