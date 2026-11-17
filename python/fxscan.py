"""Scans the float records of a .fxe and reports which clip and bone react."""
import json
import os
import struct
import subprocess
import sys

SRC = r"C:\Users\Zed\AppData\Local\Temp\opencode\mmfacefx\assets\facefx"
WORK = r"C:\Users\Zed\AppData\Local\Temp\opencode\fxprobe"
DUMP = r"F:\Dev\Edit\TREOVL\target\i686-pc-windows-msvc\debug\examples\facefx_dump.exe"
DLL = r"F:\Dev\Edit\TREOVL\bin\FaceFXDLL.dll"
ACTOR = os.path.join(SRC, "chunk_0014_id0x0_face.fxe")
SET = os.path.join(SRC, "minionbrown.fxe")

os.makedirs(WORK, exist_ok=True)


def dump(set_path, out):
    result = subprocess.run(
        [DUMP, DLL, ACTOR, set_path, out, "30", "0"],
        capture_output=True, text=True)
    if result.returncode != 0:
        return None
    data = json.load(open(out))
    clips = {}
    for clip in data['clips']:
        clips[clip['name']] = (clip['duration_seconds'],
                               {t['bone_name']: t['keys'] for t in clip['tracks']})
    return clips


def patch(path, offset, value):
    d = bytearray(open(path, 'rb').read())
    d[offset:offset + 4] = struct.pack('<f', value)
    open(path, 'wb').write(bytes(d))


base = dump(SET, os.path.join(WORK, "base.json"))
patched_file = os.path.join(WORK, "patched.fxe")

start = int(sys.argv[1], 0)
count = int(sys.argv[2]) if len(sys.argv) > 2 else 16
value = float(sys.argv[3]) if len(sys.argv) > 3 else 0.777

print('baseline clips: %s' % {n: round(v[0], 4) for n, v in base.items()})
for i in range(count):
    offset = start + i * 4
    open(patched_file, 'wb').write(open(SET, 'rb').read())
    patch(patched_file, offset, value)
    result = dump(patched_file, os.path.join(WORK, "patched.json"))
    if result is None:
        print('0x%06X  load failed' % offset)
        continue
    report = []
    for name, (duration, tracks) in result.items():
        if name not in base:
            continue
        base_duration, base_tracks = base[name]
        changed = [n for n in base_tracks if n in tracks and base_tracks[n] != tracks[n]]
        if abs(duration - base_duration) > 1e-6 or changed:
            report.append('%s(dur %.4f->%.4f, %d bones)' % (name, base_duration, duration, len(changed)))
    print('0x%06X  %s' % (offset, '; '.join(report) if report else 'no effect'))
