# HLSL extracted from `Overlord.exe.unpacked.exe`

Target: `E:\Games\SteamLibrary\steamapps\common\Overlord\Overlord.exe.unpacked.exe`
SHA-256: `f73684ae64bc400a5b631f1fec5c63fbb5b98095e749e665f9fe92a9c28cbfc7`

Extracted 2026-11-21 with REA/Ghidra 12.1.4. These are **static observations** of
`.rdata` bytes, not original source files. Whitespace in `.rdata` is alignment
padding; the `.hlsl` files below are normalized copies. Addresses are analysis
addresses (PE image base `0x400000`).

## Sources

| File | .rdata address | Length | Profile | Compiled by |
|---|---|---|---|---|
| `color_convert_3tex.hlsl` | `0x9595D7` | 1209 | `ps_2_0` | `FUN_00401A80` |
| `color_convert_4tex.hlsl` | `0x959A90` | 1132 | `ps_2_0` | `FUN_00401A80` |
| `fade_pixel.hlsl` | `0xA5DDD0` | 1012 | `ps_2_0` | `FUN_004124F0` |
| `passthrough_vertex.hlsl` | `0xA5E1C8` | 793 | `vs_2_0` | `FUN_004124F0` |

`0x9595D7` begins with a 104-byte ASCII charset (` !"#$%&'()*+,-./0123` followed
by `b` padding) before the actual shader text — that prefix is a separate data
item that the string scanner merged with the shader.

## Compilation paths

- `FUN_00401A80` — compiles the two color-conversion pixel shaders with
  `D3DXCompileShader(src, len, 0, 0, &DAT_00959F04, "ps_2_0", 0, &bytecode, 0, 0)`.
  Results cached in globals `DAT_00A7C568` / `DAT_00A7C56C`.
- `FUN_004124F0` — compiles the passthrough vertex shader and fade pixel shader,
  then creates the corresponding D3D shader objects through the device interface
  (vtable `+0xD0` / `+0xEC`).
- `FUN_0046DC80` is the **generic HLSL compiler** for shader resources:
  - gets source via virtual call `vtable+0x8C` on the resource object;
  - defines: `NUMEXTRAFILTERSAMPLES=4`, `USEFILTERNOISE=0`;
  - profile: `vs_2_0` when `param_4 == 0`, otherwise `ps_2_0`;
  - flags: `8`, macro `&DAT_00959F04`;
  - error strings: `"No source code found!"`, `"Unknown compilation or system error!"`.

## Related shader strings in the EXE

```
TREDefaultVertexShaderList      TREDefaultPixelShaderList
TREIncludeShaderResourceList    TREVertexShaderResourceList
TREPixelShaderResourceList      TREVertexShader   TREPixelShader
TDXVertexShader                 TDXPixelShader
TREShaderBuffer  TREShaderResource  TREShader
TREVertexShaderResource  TREPixelShaderResource  TREIncludeShaderResource
Vertex Shader Version:   Pixel Shader Version:
SHADERS\VS\   SHADERS\PS\
Needed to load vertex shader '   Needed to load pixel shader '
Failed to obtain shader byte code for vertex shader '
Failed to obtain shader byte code for pixel shader '
Error creating vertex shader:   Error creating pixel shader:
Could not load shader file:   Error creating shader:
 shaders loaded   D3DXCompileShader
```

RTTI: `.?AVTREShader@@`, `.?AVTREShaderResource@@`, `.?AVTREShaderBuffer@@`,
`.?AVTREVertexShader@@`, `.?AVTREPixelShader@@`, `.?AVTDXVertexShader@@`,
`.?AVTDXPixelShader@@`, `.?AVTRE*ShaderResource@@`,
`.?AVTREDefault*ShaderList@@`.

## Overlord II — material shader templates

Target: `E:\Games\SteamLibrary\steamapps\common\Overlord II\Overlord2.exe.unpacked.exe`
SHA-256: `c5046a084d3d03b8debfa30b6240138d1873d60b3b700bb93f174d560cd4641c`.

| File | .rdata address | Role | Assembler |
|---|---|---|---|
| `overlord2_material_pixel.template.hlsl` | `0xBE09A4` | PS template with `%.2f` / `%i` placeholders | `FUN_004EBFE0`, `FUN_004E9400` |
| `overlord2_material_vertex.template.hlsl` | `0xBE20D8` | VS template with skinning/wind | `FUN_004EBFE0` |

`FUN_004EBFE0` assembles the shader **line by line** with `FUN_004453C0`
(append-string) and branches on material object flags/fields at offsets
`+0xA8`, `+0xF8`, `+0x148`, `+0x160`, `+0x17C`, `+0x180`, `+0x190`, `+0x23C`.
It conditionally emits `VSOptions`, `DitherOffset`, `LOD`, `PL[5]`,
`DeformSettings1/2`, `PulseSettings[5]` and their `#define`s. This is why
`SpecularPower`, `SpecularStrength`, `ReliefStrength`, `FresnelMin/Max` are
`#define %.2f` placeholders rather than serialized TLV tags: the values are
taken from the material object's fields and formatted into the HLSL source
before `D3DXCompileShader`.

The two templates contain null-separated alternative statements (e.g. three
versions of `float2 TX`, four of `SpecularDL0`). These are generator variants
selected by feature flags; the extracted `.hlsl` files keep them all with
comments, so they are **not directly compilable**.

Other O2 built-in shaders (similar to O1): color-convert @ `0xBCEFB7`/`0xBCF3D8`
(compiled by `FUN_00401E10`), fade @ `0xD53140`, passthrough VS @ `0xD534D0`,
profiles `ps_2_0`/`vs_2_0` @ `0xBDF844`/`0xBD0998` and `ps_3_0`/`vs_3_0`
@ `0xBD9B6C`/`0xBD9B64` (used by `FUN_00482920`).

## Where shaders live

- Built-in HLSL above is inside the EXE (compiled at runtime).
- ~~Shader containers in PRP archives~~ — **retracted (2026-11-21).** A raw byte
  scan produced 658/528/130 hits for `02 00 41 00` / `03 00 41 00` / `BB 00 41 00`,
  but a control pattern `02 00 42 00` produced 625 hits and `04 00 41 00` 516 —
  i.e. these are coincidental byte sequences inside texture/audio data. Unpacking
  `Character Sheep.prp` yielded 90 chunks and **zero** shader containers (no chunk
  starts with those type IDs). The `export-shader` CLI path in TREOVL is therefore
  **unverified against a real game shader chunk**.
- No external `SHADERS\` directory exists in either game installation. Overlord I
  contains no material-shader templates at all (no `Material Creator`, `PSTypes.fpa`,
  `SpecularPower`, `DiffuseS` strings) — only the four utility shaders above;
  Overlord II carries the full material templates and compiles them at runtime.
- PE resources of the EXE contain only icons/cursors/version/manifest — no shader
  blobs. `paul.dll` (engine support DLL) has no shader strings either.

**How Overlord I renders without material shaders (2026-11-21 assessment):**

- `d3d9.dll` contributes **only `Direct3DCreate9`** to the import table — every
  other D3D9 call goes through the device COM vtable, so shader/material calls are
  invisible in imports by name. `D3DXCompileShader` is imported from `d3dx9_29.dll`.
- The four embedded HLSL programs are **utility shaders** (video color conversion,
  UI fade/passthrough), not material shaders. They are compiled lazily and cached
  (`FUN_00401A80` → `DAT_00A7C568/6C`).
- Overlord I has **no material-shader templates** in the binary (no `Material
  Creator`, `PSTypes.fpa`, `SpecularPower`, `DiffuseS` strings, unlike O2). The
  most likely explanation is the **D3D9 fixed-function pipeline** — render states,
  texture-stage blending and `D3DMATERIAL9`-style constants. The editor label
  `Specular Power (1.0-64.0)` matches the fixed-function specular exponent range;
  `GlowColorR/G/B` maps naturally to an emissive term. This is an **inference**
  from the parameter ranges and the absence of shaders, not a decompiled proof.
- **The `ps_3_0` tokens are NOT shader bytecode (resolved 2026-11-21).** All 20
  occurrences are part of two 16-byte-entry tables at `0x8D27F8` and `0x8D30C0`
  in `.text`:

  ```text
  [ IID pointer (4) ][ field offset (4) ][ 0xFFFF0300 ][ flags (4) ]
  ```

  The IID pointers point to a family of custom GUIDs at `0x9548F4..0x954984`:
  `{A36D02Ex-C9F3-11CF-BFC7-444553540000}` (low bytes E0,E1,E2,E3,E4,F0,F2,F4,F5).
  `0xFFFF0300` is `D3DPS_VERSION(3,0)` used as a **capability requirement value**,
  not as the first token of compiled bytecode. Flags are `0x00010080`,
  `0x00020080`, `0x00030080`, `0x00040080` in successive sub-tables (one entry
  has `0xFFFF1000` instead, meaning is unknown). Field offsets are byte offsets
  into an object (0,4,8,…,0x20 / 0xB0,0xB4,…,0x100).
  `FUN_0055F940` is a 16-byte GUID comparison; code at `0x55D5xx` compares an
  object's IID against these entries and tests a flag at `[object+0x1C] & 0x100`.
  So these are IID-keyed capability/feature descriptors, not executable shaders.
- Overlord II is the game that carries full runtime-compiled material shaders.
