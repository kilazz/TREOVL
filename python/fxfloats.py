import struct
import sys

path = sys.argv[1]
d = open(path, 'rb').read()
limit = int(sys.argv[2]) if len(sys.argv) > 2 else 200000


def f32(o):
    return struct.unpack_from('<f', d, o)[0]


# Looks for runs of floats that could be keyframe times: increasing, inside a clip.
best = []
for base in range(0, min(len(d), limit) - 16, 4):
    run = 0
    prev = None
    for i in range(64):
        o = base + i * 4
        if o + 4 > len(d):
            break
        v = f32(o)
        if v != v or v < -0.001 or v > 30.0:
            break
        if prev is not None and v < prev - 1e-6:
            break
        prev = v
        run += 1
    if run >= 6:
        best.append((run, base))

best.sort(reverse=True)
seen = set()
for run, base in best[:40]:
    if any(abs(base - s) < 64 for s in seen):
        continue
    seen.add(base)
    vals = [round(f32(base + i * 4), 4) for i in range(min(run, 10))]
    print('0x%06X run=%3d %s' % (base, run, vals))
