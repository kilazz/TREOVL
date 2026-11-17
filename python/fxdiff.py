"""Differential probe: patch one float of a .fxe and see which bones react."""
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
        [DUMP, DLL, ACTOR, set_path, out, "30", "0", "Hunting_Grounds@100@10"],
        capture_output=True, text=True)
    if result.returncode != 0:
        print("dump failed:", result.stderr[-300:])
        sys.exit(1)
    data = json.load(open(out))
    clip = data['clips'][0]
    print('  clip duration: %.4f  keys: %d' % (clip['duration_seconds'], len(clip['tracks'][0]['keys'])))
    return {t['bone_name']: t['keys'] for t in clip['tracks']}


def patch(path, offset, value):
    d = bytearray(open(path, 'rb').read())
    d[offset:offset + 4] = struct.pack('<f', value)
    open(path, 'wb').write(bytes(d))


baseline = dump(SET, os.path.join(WORK, "base.json"))

offset = int(sys.argv[1], 0)
value = float(sys.argv[2]) if len(sys.argv) > 2 else -0.9
patched = os.path.join(WORK, "patched.fxe")
open(patched, 'wb').write(open(SET, 'rb').read())
patch(patched, offset, value)

after = dump(patched, os.path.join(WORK, "patched.json"))

changed = [name for name in baseline if name in after and baseline[name] != after[name]]
print('patched the float at 0x%X -> %s' % (offset, value))
print('bones that changed at t=0: %d of %d' % (len(changed), len(baseline)))
for name in changed[:10]:
    print('   %-22s before rot=%s tr=%s' % (name, baseline[name][0], baseline[name][1]))
    print('   %-22s after  rot=%s tr=%s' % ('', after[name][0], after[name][1]))
