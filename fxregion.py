"""Finds the region of a .fxe that carries the animation data."""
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


base = dump(SET, os.path.join(WORK, "base.json"))
patched_file = os.path.join(WORK, "patched.fxe")

start = int(sys.argv[1], 0)
end = int(sys.argv[2], 0)
step = int(sys.argv[3]) if len(sys.argv) > 3 else 1024

for offset in range(start, end, step):
    open(patched_file, 'wb').write(open(SET, 'rb').read())
    d = bytearray(open(patched_file, 'rb').read())
    for i in range(offset, min(offset + step, len(d)), 4):
        d[i:i + 4] = struct.pack('<f', 0.777)
    open(patched_file, 'wb').write(bytes(d))

    result = dump(patched_file, os.path.join(WORK, "patched.json"))
    if result is None:
        print('0x%06X  load failed (structural)' % offset)
        continue
    report = []
    for name, (duration, tracks) in result.items():
        base_duration, base_tracks = base[name]
        changed = [n for n in base_tracks if n in tracks and base_tracks[n] != tracks[n]]
        if abs(duration - base_duration) > 1e-6 or changed:
            report.append('%s(dur %.3f, %d bones)' % (name, duration, len(changed)))
    print('0x%06X  %s' % (offset, '; '.join(report) if report else 'no effect'))
