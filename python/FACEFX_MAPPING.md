# FaceFX mapping generation

Native FaceFX bone tracks need a one-time mapping from link functions (curve names)
to bone transform deltas. The mapping is generated with differential probes while
the game runtime is available, then embedded in Rust. After that the editor does
not load `FaceFXDLL.dll`.

## Add a rig

```bat
python python\facefx_mapping_probe.py ^
  --actor "<path>\chunk_XXXX_id0x0_face.fxe" ^
  --set   "<path>\<actor>.fxe" ^
  --rig   "<rig_name>" ^
  --helper "F:\Dev\Edit\TREOVL\target\i686-pc-windows-msvc\release\examples\facefx_dump.exe" ^
  --dll    "F:\Dev\Edit\TREOVL\bin\FaceFXDLL.dll" ^
  --out    "python\out\<rig_name>.json"
```

Then regenerate the Rust table:

```bat
python python\gen_facefx_mapping_all.py python\out\*.json --out src\engine\assets\media\facefx_mapping.rs
cargo build
```

The rig name is matched against the first name in the `.fxe` name table
(`--rig minionmaster`, `--rig scarecrow`, ...).

## Scripts

- `facefx_mapping_probe.py` — universal probe for one rig.
- `gen_facefx_mapping_all.py` — generates `facefx_mapping.rs` from probe JSON files.
- `probe_facefx_minionmaster.py`, `probe_facefx_scarecrow.py`,
  `gen_facefx_mapping_minionmaster.py`, `gen_facefx_mapping.py` — earlier
  one-off scripts kept for reference.
