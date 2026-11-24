# Shaders

All WGSL shaders used by `treovl-render` live in this directory (no inline
shader source in Rust files).

- `mesh.wgsl` — main scene pipeline: mesh vertex/fragment, normal mapping,
  skeletal skinning, 3-point studio lighting, key-light shadow map sampling,
  skin-binding debug views, grid/gizmo/skeleton line shaders.
- `cortao/prepass.wgsl` — CORTAO prepass (linear depth + packed normal, 8 mips).
- `cortao/main.wgsl` — CORTAO main pass (circular occluder raytracing,
  bent normals, 16 rays).
- `cortao/filter.wgsl` — CORTAO bilateral prefilter.

## Third-party assets

`cortao/*.wgsl` are a WGSL port of the CORTAO reference implementation
v1.0.3 by Daniel Isheden (MIT), https://github.com/theagentd/CORTAO.

Lookup tables in `cortao/` are taken from the same repository:

- `occluder_16rays_24x24x16_r16uint.bin` — 24x24x16 occluder mask table, 16 rays.
- `bent_normal_16rays.h` — original C header (provenance).
- `bent_normal_16rays_r8snorm.bin` — extracted 256x256 R8G8Snorm texture data.

The 8-ray variants are kept for reference/debug only; the active configuration
uses 16 rays.
