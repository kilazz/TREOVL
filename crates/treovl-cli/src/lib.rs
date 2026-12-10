mod commands;
mod lua_api;
mod mcp;
mod mod_recipes;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::fs;
use std::path::PathBuf;

use treovl_core::engine::assets::animation::{parse_animation_clip, parse_facefx_master_bones};
use treovl_core::engine::assets::dta::{
    decompress_dta_payload, export_dta_to_json, import_dta_from_json,
};
use treovl_core::engine::assets::lua::{
    decompile_lua_bytecode, disassemble_lua_bytecode, inspect_lua_bytecode,
};
use treovl_core::engine::assets::map::{
    assemble_level_scene_glb, export_level_to_glb, parse_omp_map,
};
use treovl_core::engine::assets::media::facefx_animation::{
    parse_facefx_animation_set, split_animation_set,
};
use treovl_core::engine::assets::shader::{ShaderType, export_shader};
use treovl_core::engine::assets::sniffer::AssetKind;
use treovl_core::engine::assets::spf::{export_spf_to_json, import_spf_from_json, parse_spf};
use treovl_core::engine::assets::ui::layout::UiControl;
use treovl_core::engine::container::identity::IdentityMap;
use treovl_core::engine::container::project::{pack_archive, unpack_archive_with_options};
use treovl_core::engine::container::schema::{parse_chunk_elements_as_values, parse_with_schema};
use treovl_core::engine::container::sync::{
    clean_rebuild_project, export_smart_assets, revert_single_asset, sync_assets_to_chunks,
};
use treovl_core::engine::container::validator::{
    build_tag_tree, format_report, tag_tree_dump, validate_container,
};
use treovl_core::engine::format::{extract_slices_from_table, parse_raw_container_table};
use treovl_core::engine::project::library::AssetLibrary;
use treovl_core::engine::project::scan::scan_project_assets;
use treovl_core::engine::service;
use treovl_core::utils::diff::{apply_patch, create_diff};

#[derive(Parser)]
#[command(
    name = "TREOVL",
    version = "1.0.0",
    about = "Triumph Engine Overlord Toolkit (TREOVL) — Modern Reverse Engineering & Modding Toolkit",
    long_about = None
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Extract PRP/RPK archive into a project folder and populate smart assets
    Unpack {
        /// Source .prp, .pvp, .psp, or .rpk archive path
        archive: PathBuf,
        /// Target project output directory (default: <game>/Extract/<pack>)
        out_dir: Option<PathBuf>,
        /// Write derived tag-tree/schema dumps and a validation report
        #[arg(long, default_value_t = false)]
        diagnostics: bool,
    },
    /// Compare <game>/Extract with the game's packs and report missing or extra records
    VerifyExtract {
        /// Game installation root (holding Resources and Extract)
        game_root: PathBuf,
        /// Print the report as JSON
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    /// Unpack every PRP/PSP/OMP in a folder into per-archive projects
    MassUnpack {
        /// Folder containing the archives
        src: PathBuf,
        /// Destination root (e.g. <game>\Extract)
        dst: PathBuf,
        /// Optional text log path
        #[arg(long)]
        log: Option<PathBuf>,
    },
    /// Sync modified assets and pack the project directory back into an archive
    Pack {
        /// Project directory containing project.json
        project_dir: PathBuf,
        /// Output .prp archive file
        out_archive: PathBuf,
        /// Zlib compression level: 0 = Store (Fastest, No compression), 1 = Fast, 6 = Balanced, 9 = Maximum
        #[arg(short, long, default_value_t = 0)]
        compression: u32,
    },
    /// Sync modified files from 'edit/' into 'data/' using pristine baseline
    Sync {
        /// Project directory containing project.json
        project_dir: PathBuf,
    },
    /// Clean rebuild all chunks from baseline.prp and freshly apply edits
    CleanRebuild {
        /// Project directory containing project.json
        project_dir: PathBuf,
    },
    /// Revert a specific chunk and its smart asset back to pristine baseline
    Revert {
        /// Project directory containing project.json
        project_dir: PathBuf,
        /// Relative path or filename of the chunk (e.g. chunk_0001_id0x0.bin)
        chunk: String,
    },
    /// Re-export all smart editable assets into 'edit/' from raw chunks
    ExportAssets {
        /// Project directory containing data/
        project_dir: PathBuf,
    },
    /// Export 3D mesh chunk to glTF 2.0 Binary (.glb)
    ExportGlb {
        /// Input mesh chunk (.bin)
        mesh: PathBuf,
        /// Output .glb file
        output: PathBuf,
    },
    /// Inject glTF 2.0 Binary (.glb) back into a mesh chunk
    ImportGlb {
        /// Target mesh chunk (.bin)
        mesh: PathBuf,
        /// Input .glb file
        input: PathBuf,
    },
    /// Export 3D mesh chunk to Wavefront OBJ
    ExportObj {
        /// Input mesh chunk (.bin)
        mesh: PathBuf,
        /// Output .obj file
        output: PathBuf,
    },
    /// Inject Wavefront OBJ back into a mesh chunk
    ImportObj {
        /// Target mesh chunk (.bin)
        mesh: PathBuf,
        /// Input .obj file
        input: PathBuf,
    },
    /// Export terrain heightmap to glTF 2.0 with vertex colors
    ExportTerrainGlb {
        /// Input terrain chunk (.bin)
        terrain: PathBuf,
        /// Output .glb file
        output: PathBuf,
    },
    /// Inject terrain heightmap from 3D glTF 2.0 Binary (.glb) into terrain chunk
    ImportTerrainGlb {
        /// Target terrain chunk (.bin)
        terrain: PathBuf,
        /// Input .glb file
        input: PathBuf,
    },
    /// Export 3D collision boundary (.clb) to glTF 2.0 Binary (.glb)
    ExportCollisionGlb {
        /// Input collision chunk (.bin or .clb)
        collision: PathBuf,
        /// Output .glb file
        output: PathBuf,
    },
    /// Inject 3D collision boxes from glTF 2.0 Binary (.glb) back into collision chunk (.clb)
    ImportCollisionGlb {
        /// Target collision chunk (.bin or .clb)
        collision: PathBuf,
        /// Input .glb file
        input: PathBuf,
    },
    /// Export complete level scene with terrain and entity locators (.omp to .glb)
    ExportLevelGlb {
        /// Input level map (.omp)
        level: PathBuf,
        /// Output .glb file
        output: PathBuf,
    },
    /// Assemble level scene into .glb instancing real 3D models with PBR textures
    AssembleLevel {
        /// Input level map (.omp)
        level: PathBuf,
        /// Extracted assets directory containing meshes/ and textures/
        assets_dir: PathBuf,
        /// Output .glb file
        output: PathBuf,
    },
    /// Export skeletal animation to glTF 2.0 timeline for Blender
    ExportAnim {
        /// Input animation chunk (.bin)
        anim: PathBuf,
        /// Output .glb file
        output: PathBuf,
    },
    /// Dump animation keyframes and timestamps to readable JSON
    ExportAnimJson {
        /// Input animation chunk (.bin)
        anim: PathBuf,
        /// Output .json file
        output: PathBuf,
    },
    /// Inspect animation clip duration, frame rate, and bone tracks
    InspectAnim {
        /// Input animation chunk (.bin)
        anim: PathBuf,
    },
    /// Inspect Overlord Map Package, entities, and spawn point
    InspectMap {
        /// Input map package (.omp)
        level: PathBuf,
    },
    /// Write an OMP back byte-exactly, optionally patching entity positions
    PackOmp {
        /// Input map package (.omp)
        input: PathBuf,
        /// Output map package (.omp)
        output: PathBuf,
        /// Optional JSON object mapping entity index to [x, y, z]
        #[arg(long)]
        positions: Option<PathBuf>,
    },
    /// Inspect a voice package (.pvp / .debug-vpk / .vpk)
    InspectVoice {
        /// Input voice package
        voice: PathBuf,
    },
    /// Extract embedded RIFF/WAVE samples from a voice package
    ExtractVoiceSamples {
        /// Input voice package (.pvp)
        voice: PathBuf,
        /// Output directory for .wav files
        out_dir: PathBuf,
    },
    /// Export a voice package to JSON
    ExportVoice {
        /// Input voice package
        voice: PathBuf,
        /// Output .json file
        output: PathBuf,
    },
    /// Export all localized lines found in unpacked workbooks to JSON
    ExportLocalization {
        /// Game Resources directory
        resources: PathBuf,
        /// Output .json file
        output: PathBuf,
    },
    /// Scan the whole game's Resources folder into a typed asset library
    InspectLibrary {
        /// Game Resources directory
        resources: PathBuf,
    },
    /// Inspect quest archive (.spf), its records and embedded Lua scripts
    InspectSpf {
        /// Input quest archive (.spf)
        spf: PathBuf,
    },
    /// Export quest archive (.spf) to human readable JSON
    ExportSpf {
        /// Input quest archive (.spf)
        spf: PathBuf,
        /// Output .json file
        output: PathBuf,
    },
    /// Compile edited quest JSON back into a .spf archive
    ImportSpf {
        /// Edited quest JSON
        json: PathBuf,
        /// Original .spf used as baseline
        baseline: PathBuf,
        /// Output .spf file
        output: PathBuf,
    },
    /// Export Lighting Set (.dta) to structured JSON
    ExportDta {
        /// Input .dta file
        input: PathBuf,
        /// Output .json file
        output: PathBuf,
    },
    /// Recompile structured JSON back into a Lighting Set binary (.dta)
    ImportDta {
        /// Input .json file
        input: PathBuf,
        /// Baseline original .dta file
        baseline: PathBuf,
        /// Output .dta file
        output: PathBuf,
    },
    /// Inspect Lighting Set (.dta) headers, block counts, and light records
    InspectDta {
        /// Input .dta file
        dta: PathBuf,
    },
    /// Verify Lua 5.0.2 bytecode and extract string constants
    InspectLua {
        /// Input Lua script chunk (.bin or .luac)
        script: PathBuf,
    },
    /// Disassemble Lua 5.0.2 bytecode into readable pseudocode
    DisasmLua {
        /// Input Lua script chunk (.bin or .luac)
        script: PathBuf,
        /// Optional output file path
        out: Option<PathBuf>,
    },
    /// Compile Lua source into Overlord I game-format bytecode
    CompileLua {
        /// UTF-8 Lua source file
        source: PathBuf,
        /// Output .luac file
        output: PathBuf,
        /// Keep fractional numerals at double precision instead of the game's float precision
        #[arg(long)]
        double: bool,
    },
    /// Add a field to a typed container, rebuilding its table
    AddTableField {
        /// Raw chunk file
        chunk: PathBuf,
        /// Field id to add
        field: u32,
        /// New value: decimal i32, hex bytes (0x...), or f32 with --float
        value: String,
        /// Output file
        output: PathBuf,
        #[arg(long)]
        float: bool,
    },
    /// Remove a field from a typed container, rebuilding its table
    RemoveTableField {
        /// Raw chunk file
        chunk: PathBuf,
        /// Field id to remove
        field: u32,
        /// Output file
        output: PathBuf,
    },
    /// Patch one scalar field of a typed container, keeping every other byte
    EditTableField {
        /// Raw chunk file inside a System.psp project
        chunk: PathBuf,
        /// Field id to replace
        field: u32,
        /// New value: decimal i32, or hex bytes (0x...)
        value: String,
        /// Output file (the source is never modified)
        output: PathBuf,
        /// Read the value as an f32 instead of an integer
        #[arg(long)]
        float: bool,
    },
    /// Inspect System.psp data tables with imported field names
    InspectSystemTables {
        /// Unpacked System.psp project directory
        project: PathBuf,
        /// Only this top-level item (60..=91), or all tables
        #[arg(long)]
        item: Option<u32>,
        /// Maximum number of records to print
        #[arg(long, default_value_t = 12)]
        limit: usize,
    },
    /// Inspect an Overlord I window layout record
    InspectUiLayout {
        /// Raw layout chunk (type 0x00710023)
        chunk: PathBuf,
        /// Maximum number of controls to print
        #[arg(long, default_value_t = 30)]
        limit: usize,
    },
    /// Inspect an Overlord I save slot (slotN.osg.tzf)
    InspectSave {
        /// Save slot file
        slot: PathBuf,
        /// Maximum number of meta values to print
        #[arg(long, default_value_t = 40)]
        limit: usize,
    },
    /// List the calls of a Lua 5.0 chunk with their literal arguments
    LuaCalls {
        /// Input .luac / Lua chunk
        script: PathBuf,
        /// Report whether each call of the main function runs
        #[arg(long)]
        reach: bool,
    },
    /// Decompile Lua 5.0 bytecode into readable pseudocode
    DecompileLua {
        /// Input .luac / Lua chunk
        script: PathBuf,
        /// Optional output file
        out: Option<PathBuf>,
    },
    /// Rewrite one cell of a SpreadsheetML workbook, byte-exact for the rest
    RewriteCell {
        /// `.xml` SpreadsheetML workbook
        file: PathBuf,
        /// Row in the order written, 0-based
        row: usize,
        /// Column, 0-based
        column: usize,
        /// New cell text
        text: String,
        /// Optional output file; prints to stdout when omitted
        out: Option<PathBuf>,
    },
    /// Print the rows of a SpreadsheetML workbook as JSON
    ParseSheet {
        /// `.xml` SpreadsheetML workbook
        file: PathBuf,
    },
    /// Probe a WAV/MP3 blob without decoding it (audio::probe)
    ProbeAudio {
        /// WAV or MP3 file
        file: PathBuf,
    },
    /// List voice lines of a `.pvp` pack as JSON (audio::listVoicePack)
    ListVoicePack {
        /// `.pvp` voice pack
        file: PathBuf,
    },
    /// Probe a Bink video header without decoding frames
    InspectVideo {
        /// .bik file
        video: PathBuf,
    },
    /// Read particle effects and sound actions of a pack or a record chunk
    InspectEffect {
        /// Pack file or one effect / action record
        file: PathBuf,
        /// Print JSON instead of a summary
        #[arg(long)]
        json: bool,
        /// Maximum effects and actions to print
        #[arg(long, default_value_t = 20)]
        limit: usize,
        /// Print the target priority links of an object template record
        #[arg(long)]
        links: bool,
        /// Print item 78 of System.psp: the engine events bound to a record
        #[arg(long)]
        slots: bool,
    },
    /// Change the name or the flag of one effect / action record
    EffectEdit {
        /// Pack file (.prp / .psp)
        pack: PathBuf,
        /// Global id: field 22 of the record
        id: u32,
        /// New name, field 21
        #[arg(long)]
        name: Option<String>,
        /// New flag byte, field 23 (0 or 1 in the shipped data)
        #[arg(long)]
        flag: Option<u8>,
        /// Output pack (may be the input)
        output: PathBuf,
    },
    /// Set one field of a particle type or of one of its events
    EffectSetField {
        /// Pack file (.prp / .psp)
        pack: PathBuf,
        /// Global id of the effect record (field 22)
        effect: u32,
        /// Particle type id (field 1 of the particle record)
        #[arg(long)]
        emitter: i32,
        /// Event id; without it the field belongs to the particle type
        #[arg(long)]
        event: Option<i32>,
        /// Field id to replace
        #[arg(long)]
        field: u32,
        /// New value as a 32 bit integer
        #[arg(long, allow_hyphen_values = true)]
        int: Option<i32>,
        /// New value as a 32 bit float
        #[arg(long, allow_hyphen_values = true)]
        float: Option<f32>,
        /// New value as a length prefixed string
        #[arg(long)]
        text: Option<String>,
        /// Output pack (may be the input)
        output: PathBuf,
    },
    /// Set one string of a .8ld table and write it enciphered again
    SetL10nString {
        /// Language/*.8ld file
        file: PathBuf,
        /// TAG@SCENE ID@TEXT ID
        key: String,
        /// New text
        text: String,
        /// ENGLISH, FRENCH, GERMAN, SPANISH or ITALIAN (default: Language.dat)
        #[arg(long)]
        language: Option<String>,
        /// Output .8ld (may be the input)
        output: PathBuf,
    },
    /// Read the shipped string tables (Language/*.8ld) and resolve a key
    InspectL10n {
        /// Game root, or one .8ld file
        path: PathBuf,
        /// Key TAG@SCENE ID@TEXT ID to print in every language
        #[arg(long)]
        key: Option<String>,
        /// ENGLISH, FRENCH, GERMAN, SPANISH or ITALIAN (default: Language.dat)
        #[arg(long)]
        language: Option<String>,
        /// Maximum tables to list
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    /// Decode one frame of a Bink 1 video through the ffmpeg sidecar
    DecodeVideoFrame {
        /// .bik file (Bink 1)
        video: PathBuf,
        /// Zero-based frame index
        #[arg(long, default_value_t = 0)]
        frame: u32,
        /// Output image (binary PPM)
        output: PathBuf,
    },
    /// Export a Bink 1 video to MP4 through the ffmpeg sidecar
    EncodeVideo {
        /// .bik file (Bink 1)
        video: PathBuf,
        /// Output .mp4
        output: PathBuf,
        /// Start at N seconds
        #[arg(long)]
        start: Option<f64>,
        /// Export only N seconds
        #[arg(long)]
        duration: Option<f64>,
        /// x264 CRF (0-51, lower is better)
        #[arg(long, default_value_t = 20)]
        crf: u8,
        /// x264 preset (ultrafast … veryslow)
        #[arg(long, default_value = "medium")]
        preset: String,
    },
    /// Decode a PCM16/IMA-ADPCM WAV or MP3 file to 16-bit PCM
    DecodeAudio {
        /// Input PCM16 WAV, tag-17 IMA ADPCM WAV, or MP3
        input: PathBuf,
        /// Output PCM16 WAV
        output: PathBuf,
    },
    /// Set the time field of a named OMP cutscene event (same-size patch)
    SetCutsceneEventTime {
        /// Input .omp
        map: PathBuf,
        /// Event name (field 21), e.g. Cam_1
        event_name: String,
        /// New time in seconds
        seconds: f32,
        /// Output .omp
        output: PathBuf,
        /// Occurrence index when several events share the name
        #[arg(long, default_value_t = 0)]
        match_index: usize,
    },
    /// Add a minimal end-point event to a cutscene track
    CutsceneAddEvent {
        map: PathBuf,
        body: usize,
        track: usize,
        time: f32,
        /// Field 22 override; defaults to 0x00FF_FFFF (the shipped end-point marker)
        #[arg(long)]
        order: Option<i32>,
        output: PathBuf,
    },
    /// Set field 22 (editor order) of an existing cutscene event
    CutsceneSetEventOrder {
        map: PathBuf,
        body: usize,
        track: usize,
        event: usize,
        order: i32,
        output: PathBuf,
    },
    /// Remove a cutscene event by index
    CutsceneRemoveEvent {
        map: PathBuf,
        body: usize,
        track: usize,
        event: usize,
        output: PathBuf,
    },
    /// Add a minimal cutscene track
    CutsceneAddTrack {
        map: PathBuf,
        body: usize,
        title: String,
        output: PathBuf,
    },
    /// Remove a cutscene track by index
    CutsceneRemoveTrack {
        map: PathBuf,
        body: usize,
        track: usize,
        output: PathBuf,
    },
    /// Add a minimal cutscene body
    CutsceneAddBody {
        map: PathBuf,
        name: String,
        output: PathBuf,
    },
    /// Remove a cutscene body by index
    CutsceneRemoveBody {
        map: PathBuf,
        body: usize,
        output: PathBuf,
    },
    /// Rename a cutscene body
    CutsceneRenameBody {
        map: PathBuf,
        body: usize,
        name: String,
        output: PathBuf,
    },
    /// Set a cutscene body's camera id
    CutsceneSetCamera {
        map: PathBuf,
        body: usize,
        camera_id: u32,
        output: PathBuf,
    },
    /// Set Lua source of a SCRIPT event. `--source-file` reads the source from a file
    CutsceneSetScript {
        map: PathBuf,
        body: usize,
        track: usize,
        event: usize,
        source: String,
        #[arg(long)]
        source_file: Option<PathBuf>,
        output: PathBuf,
    },
    /// Capture a mod recipe from an original and an edited file
    CaptureModRecipe {
        /// Original file from the installation
        original: PathBuf,
        /// Edited file
        edited: PathBuf,
        /// Path below the game root, forward slashes
        file: String,
        /// Mod folder to write into
        out: PathBuf,
    },
    /// Replay a mod recipe onto a copy of an installation
    ApplyModRecipe {
        /// Recipe JSON produced by capture-mod-recipe
        recipe: PathBuf,
        /// Game root the recipe is replayed against
        game_root: PathBuf,
        /// Folder the patched file is written to (never the game root)
        out: PathBuf,
    },
    /// Run a minimal MCP server over stdio for read-only tools
    Serve {
        /// Game root (the folder holding Resources)
        game_root: PathBuf,
        /// Extra folder the calls may read
        #[arg(long)]
        read: Vec<PathBuf>,
    },
    /// Search the imported catalogue of Overlord I script functions
    LuaApi {
        /// Function name or fragment (case-insensitive)
        name: String,
        /// Print every match instead of the first eight
        #[arg(long)]
        all: bool,
    },
    /// Export texture chunk to DDS/TGA
    ExportDds {
        /// Input texture chunk (.bin)
        texture: PathBuf,
        /// Output image file (.dds or .tga)
        output: PathBuf,
    },
    /// Inject DDS/TGA into texture chunk
    ImportDds {
        /// Target texture chunk (.bin)
        texture: PathBuf,
        /// Input image file (.dds or .tga)
        input: PathBuf,
    },
    /// Export shader binary to HLSL or DXBC
    ExportShader {
        /// Input shader chunk (.bin)
        shader: PathBuf,
        /// Output directory
        out_dir: PathBuf,
    },
    /// Create a non-destructive mod patch (.json) comparing base and modded folders
    CreatePatch {
        /// Base/Vanilla project directory
        base: PathBuf,
        /// Modified project directory
        mod_dir: PathBuf,
        /// Output patch file (.json)
        patch: PathBuf,
    },
    /// Apply mod patch to target project directory
    ApplyPatch {
        /// Target project directory
        target_dir: PathBuf,
        /// Input patch file (.json)
        patch: PathBuf,
    },
    /// Validate typed-container structure (roundtrip, coverage, unknown tags)
    Validate {
        /// Chunk file or directory of chunks
        path: PathBuf,
    },
    /// Show every chunk, its sniffed class and its identity kind
    Coverage {
        /// Project directory containing data/ and named_map.json
        project_dir: PathBuf,
        /// Emit machine-readable JSON instead of a table
        #[arg(long)]
        json: bool,
    },
    /// Dump raw tag tree for a chunk (offset/tag/type/raw bytes)
    DumpTagTree {
        /// Input chunk file
        chunk: PathBuf,
        /// Optional output text file
        out: Option<PathBuf>,
        /// Show every child node instead of the first/last few
        #[arg(long)]
        full: bool,
    },
    /// Compare tag type signatures across many chunks
    CrossValidate {
        /// Directory of chunks
        dir: PathBuf,
    },
    /// Dump schema-driven parsed value tree as JSON
    DumpSchema {
        /// Input chunk file
        chunk: PathBuf,
        /// Optional output JSON file
        out: Option<PathBuf>,
    },
    /// Split a large FaceFX dump into one small JSON per animation clip
    SplitFaceFxDump {
        /// The dumped *.facefx.json file
        dump: PathBuf,
        /// Output directory (defaults to the dump's own directory)
        out_dir: Option<PathBuf>,
        /// Keep the original dump as-is (the GUI would then discover its clips twice)
        #[arg(long)]
        keep_full: bool,
    },
    /// Extract a FaceFX master-bone list (Overlord 1 face rig) from a raw file
    DumpFaceBones {
        /// Source file (.prp, .bin, or a raw blob)
        file: PathBuf,
        /// Start offset in hex (0x...) or decimal; scans the whole file if omitted
        offset: Option<String>,
    },
}

fn cli_inspect_voice(voice: &std::path::Path) -> Result<()> {
    use treovl_core::engine::assets::vpk::parse_voice_package;
    let data = fs::read(voice)?;
    let package = parse_voice_package(&data)?;
    println!("--- VOICE PACKAGE ---");
    println!("File:        {}", voice.display());
    println!("Package:     {}", package.package_name);
    println!("Bank id:     {}", package.voice_bank_id);
    println!("Base CLB:    {}", package.base_voice_clb);
    println!("Cues:        {}", package.voice_cues.len());
    for cue in package.voice_cues.iter().take(12) {
        println!("  {:>5} | {}", cue.cue_id, cue.sample_id);
    }
    use treovl_core::engine::assets::vpk::extract_voice_samples;
    let samples = extract_voice_samples(&data);
    println!("Samples:     {}", samples.len());
    for sample in samples.iter().take(8) {
        println!(
            "  slot {:>3} | {} -> {}",
            sample
                .slot
                .map(|s| s.to_string())
                .unwrap_or_else(|| "-".into()),
            sample.cue_name,
            sample.wav_name
        );
    }
    use treovl_core::engine::assets::vpk::{map_cues_to_samples, parse_voice_sample_records};
    if let Ok(records) = parse_voice_sample_records(&data) {
        println!("Cue to sample mapping (inferred):");
        for mapping in map_cues_to_samples(&package, &records) {
            println!(
                "  cue {:>3} | {} -> slot {:>3} | {} -> {}",
                mapping.cue_id, mapping.sample_id, mapping.slot, mapping.cue_name, mapping.wav_name
            );
        }
    }
    Ok(())
}

fn cli_extract_voice(voice: &std::path::Path, out_dir: &std::path::Path) -> Result<()> {
    use treovl_core::engine::assets::vpk::extract_voice_samples;
    let data = fs::read(voice)?;
    let samples = extract_voice_samples(&data);
    fs::create_dir_all(out_dir)?;
    for sample in &samples {
        let path = out_dir.join(sample.file_name());
        fs::write(path, &sample.wav)?;
    }
    println!(
        "[+] Extracted {} WAV samples into {:?}",
        samples.len(),
        out_dir
    );
    if let Some(first) = samples.first() {
        println!(
            "    First: {} Hz, {} channel(s), {} bit",
            first.sample_rate, first.channels, first.bits_per_sample
        );
    }
    Ok(())
}

fn cli_export_localization(resources: &std::path::Path, output: &std::path::Path) -> Result<()> {
    use treovl_core::engine::assets::localization::export_localization_to_json;
    let lib = AssetLibrary::scan(resources)?;
    let json = export_localization_to_json(&lib.localization)?;
    fs::write(output, json.as_bytes())?;
    println!(
        "[+] Exported {} localized lines: {:?}",
        lib.localization.len(),
        output
    );
    Ok(())
}

pub fn handle_cli() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::SplitFaceFxDump {
            dump,
            out_dir,
            keep_full,
        } => {
            let data = fs::read(&dump).with_context(|| format!("read {}", dump.display()))?;
            let set = parse_facefx_animation_set(&data)?;
            let dir = out_dir.unwrap_or_else(|| {
                dump.parent()
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("."))
            });
            let mut stem = dump
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "facefx".into());
            if let Some(base) = stem.strip_suffix(".facefx") {
                stem = base.to_string();
            }
            let paths = split_animation_set(&set, &dir, &stem)?;
            println!(
                "[+] wrote {} clip files into {}",
                paths.len(),
                dir.display()
            );
            if !keep_full {
                let full = dump.with_extension("full");
                fs::rename(&dump, &full)
                    .with_context(|| format!("rename full dump to {}", full.display()))?;
                println!("[+] full dump kept as {}", full.display());
            }
        }
        Commands::DumpFaceBones { file, offset } => {
            let data = fs::read(&file).with_context(|| format!("read {}", file.display()))?;
            let start = match offset {
                Some(s) => {
                    let s = s.trim();
                    let value =
                        if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
                            usize::from_str_radix(hex, 16)?
                        } else {
                            s.parse::<usize>()?
                        };
                    if value >= data.len() {
                        anyhow::bail!("offset {} is past the end of {}", value, file.display());
                    }
                    value
                }
                None => 0,
            };
            let bones = parse_facefx_master_bones(&data[start..])
                .ok_or_else(|| anyhow::anyhow!("no FaceFX master-bone run found"))?;
            let json = serde_json::json!({
                "file": file.to_string_lossy(),
                "offset": start,
                "bone_count": bones.len(),
                "bones": bones.iter().map(|b| serde_json::json!({
                    "name": b.name,
                    "bone_id": b.bone_id,
                    "parent": b.parent_index,
                    "translation": [b.translation.x, b.translation.y, b.translation.z],
                })).collect::<Vec<_>>(),
            });
            println!("{}", serde_json::to_string_pretty(&json)?);
        }
        c @ Commands::Unpack { .. } => commands::unpack(c)?,
        Commands::MassUnpack { src, dst, log } => {
            let summary =
                treovl_core::engine::project::mass_unpack(&src, &dst, None, log.as_deref())?;
            println!(
                "[+] Mass unpack: {} archives, {} unpacked, {} skipped, {} failed, {} chunks",
                summary.archives, summary.unpacked, summary.skipped, summary.failed, summary.chunks
            );
        }
        Commands::VerifyExtract { game_root, json } => {
            let report = treovl_core::engine::project::verify_extract(&game_root)?;
            if json {
                println!(
                    "{}",
                    serde_json::json!({
                        "packs_checked": report.packs_checked,
                        "packs_absent": report.packs_absent,
                        "pack_records": report.pack_records,
                        "extract_files": report.extract_files,
                        "missing": report.missing,
                        "extra": report.extra,
                        "missing_samples": report.missing_samples.iter().map(|e| e.to_string()).collect::<Vec<_>>(),
                        "extra_samples": report.extra_samples.iter().map(|e| e.to_string()).collect::<Vec<_>>(),
                        "complete": report.is_complete(),
                    })
                );
            } else {
                println!(
                    "packs compared: {} ({} absent), pack records: {}, extract files: {}",
                    report.packs_checked,
                    report.packs_absent.len(),
                    report.pack_records,
                    report.extract_files
                );
                for pack in report.packs_absent.iter().take(10) {
                    println!("  ABSENT {pack}");
                }
                println!("missing from Extract: {}", report.missing);
                for entry in report.missing_samples.iter().take(10) {
                    println!("  MISSING {entry}");
                }
                println!("extra in Extract: {}", report.extra);
                for entry in report.extra_samples.iter().take(10) {
                    println!("  EXTRA {entry}");
                }
                println!(
                    "{}",
                    if report.is_complete() {
                        "[+] Extract is complete"
                    } else {
                        "[!] Extract differs from the packs; run mass-unpack to repair it"
                    }
                );
            }
        }
        Commands::Pack {
            project_dir,
            out_archive,
            compression,
        } => {
            let size = pack_archive(&project_dir, &out_archive, compression)?;
            println!(
                "[+] Archive packed successfully ({} bytes, compression level: {}).",
                size, compression
            );
        }
        Commands::Sync { project_dir } => {
            let count = sync_assets_to_chunks(&project_dir)?;
            println!(
                "[+] Synced {} modified assets into chunks using pristine baseline.",
                count
            );
        }
        Commands::CleanRebuild { project_dir } => {
            let count = clean_rebuild_project(&project_dir)?;
            println!("[+] Clean rebuild completed: {} assets re-synced.", count);
        }
        Commands::Revert { project_dir, chunk } => {
            revert_single_asset(&project_dir, &chunk)?;
            println!("[+] Reverted {:?} to pristine baseline.", chunk);
        }
        Commands::ExportAssets { project_dir } => {
            let count = export_smart_assets(&project_dir)?;
            println!("[+] Exported {} smart assets into 'edit/' folder.", count);
        }
        Commands::ExportGlb { mesh, output } => {
            let stats = service::export_mesh(&mesh, &output, true)?;
            println!(
                "[+] glTF 2.0 Binary (.glb) exported ({} vertices, {} triangles, skinned: {}).",
                stats.vertex_count, stats.triangle_count, stats.is_skinned
            );
        }
        Commands::ImportGlb { mesh, input } => {
            service::import_mesh(&mesh, &input, true)?;
            println!("[+] Mesh chunk successfully updated from .glb (skinning preserved).");
        }
        Commands::ExportObj { mesh, output } => {
            let stats = service::export_mesh(&mesh, &output, false)?;
            println!(
                "[+] OBJ exported ({} vertices, {} triangles, stride: {} bytes).",
                stats.vertex_count, stats.triangle_count, stats.stride
            );
        }
        Commands::ImportObj { mesh, input } => {
            service::import_mesh(&mesh, &input, false)?;
            println!("[+] Mesh chunk successfully updated from OBJ.");
        }
        Commands::ExportTerrainGlb { terrain, output } => {
            let (v_count, tri_count) = service::export_terrain(&terrain, &output, true)?;
            println!(
                "[+] Terrain exported to .glb with Vertex Colors ({} vertices, {} triangles).",
                v_count, tri_count
            );
        }
        Commands::ImportTerrainGlb { terrain, input } => {
            service::import_terrain_from_glb_file(&terrain, &input)?;
            println!("[+] Terrain chunk successfully updated with heights from .glb!");
        }
        Commands::ExportCollisionGlb { collision, output } => {
            let size = service::export_collision_glb(&collision, &output)?;
            println!(
                "[+] 3D Collision boxes exported to glTF (.glb) successfully ({} bytes).",
                size
            );
        }
        Commands::ImportCollisionGlb { collision, input } => {
            service::import_collision_glb(&collision, &input)?;
            println!("[+] Collision chunk successfully updated from 3D .glb boxes.");
        }
        Commands::ExportLevelGlb { level, output } => {
            let data = fs::read(&level)?;
            let glb = export_level_to_glb(&data)?;
            fs::write(&output, glb)?;
            println!("[+] Complete level scene exported to .glb with terrain and entity locators.");
        }
        Commands::AssembleLevel {
            level,
            assets_dir,
            output,
        } => {
            let data = fs::read(&level).with_context(|| format!("Failed to read {:?}", level))?;
            let glb = assemble_level_scene_glb(&data, &assets_dir)?;
            fs::write(&output, glb)?;
            println!(
                "[+] Full level scene assembled with textured meshes into: {:?}",
                output
            );
        }
        Commands::ExportAnim { anim, output } => {
            service::export_anim_glb(&anim, &output)?;
            println!("[+] Animation exported to glTF 2.0 (.glb) with timeline channels.");
        }
        Commands::ExportAnimJson { anim, output } => {
            service::export_anim_json(&anim, &output)?;
            println!("[+] Animation keyframes exported to JSON.");
        }
        Commands::InspectAnim { anim } => {
            let data = fs::read(&anim)?;
            let clip = parse_animation_clip(&data)?;
            println!("--- ANIMATION CLIP INFO ---");
            println!("Clip Name:    {}", clip.name);
            println!("Target Rig:   {}", clip.target_rig);
            println!("Frame Rate:   {:.1} FPS", clip.frame_rate);
            println!("Duration:     {:.3} seconds", clip.duration_seconds);
            println!("Bone Tracks:  {} animated bones", clip.bone_tracks.len());
            for track in clip.bone_tracks.iter().take(10) {
                println!(
                    "  - {:<22} (pos keys: {}, rot keys: {})",
                    track.bone_name,
                    track.translations.len(),
                    track.rotations.len()
                );
            }
        }
        Commands::PackOmp {
            input,
            output,
            positions,
        } => {
            let data = fs::read(&input)?;
            let mut edits = std::collections::HashMap::new();
            if let Some(path) = positions {
                let json: serde_json::Value = serde_json::from_str(&fs::read_to_string(path)?)?;
                let object = json
                    .as_object()
                    .context("positions must be a JSON object")?;
                for (key, value) in object {
                    let id: u32 = key
                        .parse()
                        .context("position key must be an entity index")?;
                    let array = value
                        .as_array()
                        .context("each position must be [x, y, z]")?;
                    let get = |index: usize| -> Result<f32> {
                        array
                            .get(index)
                            .and_then(|v| v.as_f64())
                            .map(|v| v as f32)
                            .context("position needs three numbers")
                    };
                    edits.insert(id, [get(0)?, get(1)?, get(2)?]);
                }
            }
            let packed =
                treovl_core::engine::assets::world::map::pack_omp_with_positions(&data, &edits)?;
            fs::write(&output, &packed)?;
            println!(
                "[+] OMP written: {} bytes, {} position edits",
                packed.len(),
                edits.len()
            );
        }
        Commands::InspectMap { level } => {
            let data = fs::read(&level)?;
            let info = parse_omp_map(&data)?;
            println!("--- OVERLORD MAP INFO ---");
            println!("Map Title:    {}", info.map_name);
            println!("Entity Count: {} objects placed", info.entity_count);
            if let Some(pos) = info.player_spawn {
                println!(
                    "Player Start: X={:.2}, Y={:.2}, Z={:.2}",
                    pos.x, pos.y, pos.z
                );
            }
        }
        Commands::InspectVoice { voice } => cli_inspect_voice(&voice)?,
        Commands::ExtractVoiceSamples { voice, out_dir } => cli_extract_voice(&voice, &out_dir)?,
        Commands::ExportVoice { voice, output } => {
            use treovl_core::engine::assets::vpk::export_vpk_to_json;
            let data = fs::read(&voice).with_context(|| format!("Failed to read {:?}", voice))?;
            let json = export_vpk_to_json(&data)?;
            fs::write(&output, json.as_bytes())?;
            println!("[+] Voice package exported to JSON: {:?}", output);
        }
        Commands::ExportLocalization { resources, output } => {
            cli_export_localization(&resources, &output)?
        }
        Commands::InspectLibrary { resources } => {
            let lib = AssetLibrary::scan(&resources)?;
            println!("--- ASSET LIBRARY ---");
            println!("Root:     {}", resources.display());
            println!("Assets:   {}", lib.assets.len());
            println!("Quests:   {}", lib.quests.len());
            println!("Voice:    {} packages", lib.voice_packages.len());
            for (language, path, _) in lib.voice_packages.iter().take(12) {
                println!(
                    "  {:<8} {}",
                    language,
                    path.file_name().unwrap_or_default().to_string_lossy()
                );
            }
            println!("L10n:     {} lines", lib.localization.len());
            println!("Actors:   {} characters", lib.characters.len());
            for kind in [
                treovl_core::engine::project::LibraryKind::Mesh,
                treovl_core::engine::project::LibraryKind::Animation,
                treovl_core::engine::project::LibraryKind::Texture,
                treovl_core::engine::project::LibraryKind::Shader,
                treovl_core::engine::project::LibraryKind::Script,
                treovl_core::engine::project::LibraryKind::Vfx,
                treovl_core::engine::project::LibraryKind::Font,
                treovl_core::engine::project::LibraryKind::Voice,
                treovl_core::engine::project::LibraryKind::Localization,
                treovl_core::engine::project::LibraryKind::Quest,
                treovl_core::engine::project::LibraryKind::Level,
                treovl_core::engine::project::LibraryKind::System,
                treovl_core::engine::project::LibraryKind::Other,
            ] {
                println!("  {:<10} {}", kind.label(), lib.of_kind(kind).count());
            }
        }
        Commands::InspectSpf { spf } => {
            let data = fs::read(&spf).with_context(|| format!("Failed to read {:?}", spf))?;
            let archive = parse_spf(&data)?;
            println!("--- QUEST ARCHIVE (.SPF) ---");
            println!("Indexed entries: {}", archive.index_len());
            println!("Quest records:   {}", archive.quests.len());
            for quest in &archive.quests {
                let scripts: Vec<String> = quest
                    .scripts
                    .iter()
                    .map(|(id, script)| {
                        format!(
                            "e{id}:{}b/{}lines",
                            script.bytecode.len(),
                            script.source_lines.len()
                        )
                    })
                    .collect();
                let script_list = if scripts.is_empty() {
                    "-".to_string()
                } else {
                    scripts.join(", ")
                };
                println!(
                    "{:>3} | stage {} | cat {:>2} | {:<24} | scripts: {}",
                    quest.id, quest.stage, quest.category, quest.name, script_list
                );
            }
        }
        Commands::ExportSpf { spf, output } => {
            let data = fs::read(&spf).with_context(|| format!("Failed to read {:?}", spf))?;
            let json = export_spf_to_json(&data)?;
            fs::write(&output, json.as_bytes())?;
            println!("[+] Quest archive (.spf) exported to JSON: {:?}", output);
        }
        Commands::ImportSpf {
            json,
            baseline,
            output,
        } => {
            let json_str =
                fs::read_to_string(&json).with_context(|| format!("Failed to read {:?}", json))?;
            let base =
                fs::read(&baseline).with_context(|| format!("Failed to read {:?}", baseline))?;
            let bytes = import_spf_from_json(&json_str, &base)?;
            fs::write(&output, bytes)?;
            println!("[+] Quest archive (.spf) compiled: {:?}", output);
        }
        Commands::ExportDta { input, output } => {
            let data = fs::read(&input).with_context(|| format!("Failed to read {:?}", input))?;
            let stem = input.file_stem().unwrap_or_default().to_string_lossy();
            let json_str = export_dta_to_json(&data, &stem)?;
            fs::write(&output, json_str.as_bytes())?;
            println!("[+] Lighting set (.dta) exported to JSON: {:?}", output);
        }
        Commands::ImportDta {
            input,
            baseline,
            output,
        } => {
            let json_str = fs::read_to_string(&input)
                .with_context(|| format!("Failed to read {:?}", input))?;
            let base_data = fs::read(&baseline)
                .with_context(|| format!("Failed to read baseline {:?}", baseline))?;
            let bin = import_dta_from_json(&json_str, &base_data)?;
            fs::write(&output, bin)?;
            println!(
                "[+] Successfully compiled Lighting Set (.dta): {:?}",
                output
            );
        }
        Commands::InspectDta { dta } => {
            let data = fs::read(&dta).with_context(|| format!("Failed to read {:?}", dta))?;
            let (decompressed, hdr, meta) = decompress_dta_payload(&data)?;
            println!("--- DTA LIGHTING SET PACKAGE INFO ---");
            println!("File Type:           {}", meta.file_type);
            println!("Decompressed Size:   {} bytes", meta.uncompressed_size);
            println!("Compressed Size:     {} bytes", meta.compressed_size);
            println!("Block Count:         {} blocks", meta.block_count);
            println!("Max Chunk Size:      {} bytes", hdr.max_block_size);
            println!("Checksum:            {}", meta.checksum_hex);
            println!("Footer CRC:          {}", meta.footer_crc_hex);
            println!("Footer Hash2:        {}", meta.footer_hash2_hex);
            if decompressed.len() >= 32 {
                println!(
                    "Point Light Records: ~{} potential candidates",
                    decompressed.len() / 32
                );
            }
        }
        Commands::InspectLua { script } => {
            let data = fs::read(&script)?;
            let info = inspect_lua_bytecode(&data)?;
            println!("--- LUA 5.0.2 BYTECODE INFO ---");
            println!("VM Status:    Valid PUC-Rio 5.0.2 (32-bit LE)");
            println!(
                "Script Name:  {}",
                info.script_name.unwrap_or_else(|| "N/A".into())
            );
            println!("Bytecode Len: {} bytes", info.bytecode_len);
            println!("Strings ({} found):", info.string_constants.len());
            for s in info.string_constants.iter().take(20) {
                println!("  - \"{}\"", s);
            }
        }
        Commands::DisasmLua { script, out } => {
            let data = fs::read(&script)?;
            let disasm = disassemble_lua_bytecode(&data)?;
            if let Some(out_path) = out {
                fs::write(&out_path, &disasm)?;
                println!("[+] Lua disassembly written to: {:?}", out_path);
            } else {
                println!("{}", disasm);
            }
        }
        Commands::CompileLua {
            source,
            output,
            double,
        } => {
            let text = fs::read_to_string(&source)?;
            let mode = if double {
                treovl_lua::Numerals::Double
            } else {
                treovl_lua::Numerals::Game
            };
            let bytes = treovl_lua::compile(&text, mode)
                .map_err(|error| anyhow::anyhow!("Lua compile failed: {error}"))?;
            fs::write(&output, &bytes)?;
            println!("[+] Lua bytecode written: {} bytes", bytes.len());
        }
        Commands::AddTableField {
            chunk,
            field,
            value,
            output,
            float,
        } => {
            let bytes = fs::read(&chunk)?;
            let new_bytes = parse_field_value(&value, float)?;
            let rebuilt = rebuild_typed_field(&bytes, field, Some(&new_bytes))?;
            fs::write(&output, &rebuilt)?;
            println!(
                "[+] Added field {field} ({} bytes), wrote {}",
                new_bytes.len(),
                output.display()
            );
        }
        Commands::RemoveTableField {
            chunk,
            field,
            output,
        } => {
            let bytes = fs::read(&chunk)?;
            let rebuilt = rebuild_typed_field(&bytes, field, None)?;
            fs::write(&output, &rebuilt)?;
            println!("[+] Removed field {field}, wrote {}", output.display());
        }
        Commands::EditTableField {
            chunk,
            field,
            value,
            output,
            float,
        } => {
            let bytes = fs::read(&chunk)?;
            let new_bytes = parse_field_value(&value, float)?;
            let patched = patch_typed_field(&bytes, field, &new_bytes)?;
            fs::write(&output, &patched)?;
            println!(
                "[+] Field {field} patched ({} bytes), wrote {}",
                new_bytes.len(),
                output.display()
            );
        }
        Commands::InspectSystemTables {
            project,
            item,
            limit,
        } => {
            let root = project.join("data/0");
            let mut dirs: Vec<_> = match item {
                Some(id) => vec![root.join(id.to_string())],
                None => (60u32..=91)
                    .map(|id| root.join(id.to_string()))
                    .filter(|dir| dir.is_dir())
                    .collect(),
            };
            dirs.retain(|dir| dir.is_dir());
            let mut files = Vec::new();
            for dir in dirs {
                let mut local: Vec<_> = walkdir::WalkDir::new(dir)
                    .into_iter()
                    .flatten()
                    .filter(|entry| entry.file_type().is_file())
                    .map(|entry| entry.into_path())
                    .collect();
                local.sort();
                files.extend(local);
            }
            println!("--- SYSTEM TABLES ---");
            println!("Records: {} (showing up to {limit})", files.len());
            for path in files.iter().take(limit) {
                let Ok(bytes) = fs::read(path) else { continue };
                let Ok((type_id, fields)) =
                    treovl_core::engine::assets::parse_typed_container(&bytes)
                else {
                    continue;
                };
                let item_id = path
                    .parent()
                    .and_then(std::path::Path::parent)
                    .and_then(std::path::Path::file_name)
                    .and_then(|name| name.to_str())
                    .and_then(|name| name.parse::<u32>().ok());
                let table_name = item_id
                    .and_then(|id| {
                        treovl_core::engine::assets::field_schema::towerheart_meaning(
                            "systemTables",
                            id,
                        )
                    })
                    .map(|meaning| meaning.name)
                    .unwrap_or("");
                println!(
                    "{} item={:?} {} type=0x{:08X} fields={}",
                    path.strip_prefix(&project)
                        .unwrap_or(path.as_path())
                        .display(),
                    item_id,
                    table_name,
                    type_id,
                    fields.len()
                );
                for (id, data) in fields.iter().take(16) {
                    let preview = data
                        .iter()
                        .take(8)
                        .map(|b| format!("{b:02X}"))
                        .collect::<Vec<_>>()
                        .join(" ");
                    println!("  field {:>4} [{}] {}", id, data.len(), preview);
                }
            }
        }
        Commands::InspectUiLayout { chunk, limit } => {
            let bytes = fs::read(&chunk)?;
            let layout = treovl_core::engine::assets::ui::layout::parse_layout(&bytes)?;
            println!("--- OVERLORD UI LAYOUT ---");
            println!(
                "Window: {}  roots={}  controls={}  depth={}",
                layout.name,
                layout.roots.len(),
                layout.control_count(),
                layout.depth()
            );
            fn print_control(control: &UiControl, indent: usize, limit: &mut usize) {
                if *limit == 0 {
                    return;
                }
                *limit -= 1;
                println!(
                    "{}{} {} [{} {} {} {}]",
                    "  ".repeat(indent),
                    control.kind,
                    control.name,
                    control.left,
                    control.top,
                    control.width,
                    control.height
                );
                for child in &control.children {
                    print_control(child, indent + 1, limit);
                }
            }
            let mut printed = limit;
            for root in &layout.roots {
                print_control(root, 0, &mut printed);
            }
        }
        Commands::InspectSave { slot, limit } => {
            let saved = treovl_core::engine::assets::save::read_slot_file(&slot)?;
            println!("--- OVERLORD SAVE SLOT ---");
            println!("Meta values: {}", saved.meta.len());
            for entry in saved.meta.iter().take(limit) {
                println!("  {} = {}", entry.name, entry.value);
            }
            if saved.meta.len() > limit {
                println!("  ... {} more", saved.meta.len() - limit);
            }
        }
        Commands::LuaCalls { script, reach } => {
            use treovl_core::engine::assets::logic::lua::{
                CallArgument, Reach, call_flow, call_sites, call_text, parse_lua_chunk, reach_of,
            };
            let bytes = fs::read(&script)?;
            let chunk = parse_lua_chunk(&bytes)?;
            if reach {
                let flow = call_flow(&chunk.main);
                let pcs: Vec<u32> = flow.calls.iter().map(|call| call.pc).collect();
                let reaches = reach_of(&chunk.main, &flow.branches, &pcs, &|_: &CallArgument| None);
                println!(
                    "{} call(s) in the main function, {} test(s)",
                    flow.calls.len(),
                    flow.branches.len()
                );
                for (call, reach) in flow.calls.iter().zip(&reaches) {
                    let tag = match *reach {
                        Reach::Never => "never",
                        Reach::Maybe => "maybe",
                        Reach::Always => "always",
                    };
                    println!("  {tag:6} {:5}  {}", call.line, call_text(call));
                }
                return Ok(());
            }
            let calls = call_sites(&chunk);
            println!("{} call(s)", calls.len());
            for call in &calls {
                println!("  {:5}  {}", call.line, call_text(call));
            }
        }
        Commands::RewriteCell {
            file,
            row,
            column,
            text,
            out,
        } => {
            let xml = fs::read_to_string(&file)?;
            let rewritten = treovl_core::engine::assets::logic::spreadsheet_edit::rewrite_cell(
                &xml,
                treovl_core::engine::assets::logic::spreadsheet_edit::CellPosition { row, column },
                &text,
            )?;
            if let Some(path) = out {
                fs::write(path, &rewritten.xml)?;
            } else {
                println!("{}", rewritten.xml);
            }
        }
        Commands::ParseSheet { file } => {
            let xml = fs::read_to_string(&file)?;
            let sheet = treovl_core::engine::assets::logic::spreadsheet_edit::parse_sheet(&xml)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "name": sheet.name,
                    "rows": sheet.rows,
                }))?
            );
        }
        Commands::DecompileLua { script, out } => {
            let bytes = fs::read(&script)?;
            let code = decompile_lua_bytecode(&bytes)?;
            if let Some(path) = out {
                fs::write(path, &code)?;
            } else {
                println!("{code}");
            }
        }
        Commands::ProbeAudio { file } => {
            let data = fs::read(&file)?;
            let name = file
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_string();
            let info = treovl_core::engine::assets::media::audio::probe(&data, &name)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "name": info.name,
                    "container": treovl_core::engine::assets::media::audio::container_name(info.container),
                    "codec": treovl_core::engine::assets::media::audio::codec_name(info.codec),
                    "format_tag": info.format_tag,
                    "sample_rate": info.sample_rate,
                    "channels": info.channels,
                    "bits_per_sample": info.bits_per_sample,
                    "block_align": info.block_align,
                    "byte_size": info.byte_size,
                    "has_loop": info.has_loop,
                }))?
            );
        }
        Commands::ListVoicePack { file } => {
            let data = fs::read(&file)?;
            let lines = treovl_core::engine::assets::media::audio::list_voice_pack(&data)?;
            let json: Vec<_> = lines.iter().map(|sound| serde_json::json!({
                "chunk": sound.chunk,
                "name": sound.name,
                "source_name": sound.source_name,
                "format": sound.format,
                "extra": sound.extra,
                "container": treovl_core::engine::assets::media::audio::container_name(sound.container),
                "data_len": sound.data.len(),
            })).collect();
            println!("{}", serde_json::to_string_pretty(&json)?);
        }
        Commands::InspectVideo { video } => {
            let mut head = [0u8; 44];
            use std::io::Read;
            let mut file = fs::File::open(&video)?;
            file.read_exact(&mut head)?;
            let info = treovl_core::engine::assets::video::probe_bink(&head)?;
            println!("--- BINK VIDEO ---");
            println!("Codec:     {}", info.codec);
            println!("Size:      {}x{}", info.width, info.height);
            println!("FPS:       {:.3}", info.fps);
            println!("Frames:    {}", info.frame_count);
            println!("Duration:  {:.1}s", info.duration_seconds);
            println!("Audio:     {} track(s)", info.audio_tracks);
            let decodable = treovl_core::engine::assets::video_decode::is_bink1(&head);
            if decodable {
                let sidecar = treovl_core::engine::assets::video_decode::FfmpegSidecar::locate()
                    .map(|sidecar| sidecar.program().display().to_string())
                    .unwrap_or_else(|| {
                        "not found (set TREOVL_FFMPEG or put ffmpeg.exe next to the app)".into()
                    });
                println!("Decoding:  Bink 1, ffmpeg sidecar: {sidecar}");
            } else {
                println!("Decoding:  not Bink 1; only Bink 1 is decoded");
            }
        }
        Commands::EncodeVideo {
            video,
            output,
            start,
            duration,
            crf,
            preset,
        } => {
            use treovl_core::engine::assets::video_decode::FfmpegSidecar;
            let sidecar = FfmpegSidecar::locate().ok_or_else(|| {
                anyhow::anyhow!(
                    "ffmpeg sidecar not found: set TREOVL_FFMPEG or put ffmpeg.exe next to the app"
                )
            })?;
            sidecar.encode_mp4(&video, &output, start, duration, crf, &preset)?;
            let size = fs::metadata(&output).map(|meta| meta.len()).unwrap_or(0);
            println!("[+] MP4 written: {} ({size} bytes)", output.display());
        }
        Commands::InspectEffect {
            file,
            json,
            limit,
            links,
            slots,
        } => {
            use treovl_core::engine::assets::logic::effect::{
                ACTION_CLASS, Action, EFFECT_CLASS, Effect, UnparsedRecord,
                actions_of_pack_with_unparsed, effects_of_pack_with_unparsed, parse_action,
                parse_action_slots, parse_effect, priority_links_of, priority_links_of_pack,
            };
            use treovl_core::engine::assets::logic::text_tables::pack_items;
            let data = fs::read(&file).with_context(|| format!("read {}", file.display()))?;
            let pack = pack_items(&data).ok();
            let mut effects: Vec<Effect> = Vec::new();
            let mut actions: Vec<Action> = Vec::new();
            let mut unparsed_effects: Vec<UnparsedRecord> = Vec::new();
            let mut unparsed_actions: Vec<UnparsedRecord> = Vec::new();
            if pack.is_some() {
                (effects, unparsed_effects) = effects_of_pack_with_unparsed(&data)?;
                (actions, unparsed_actions) = actions_of_pack_with_unparsed(&data)?;
            } else {
                let class = data
                    .get(..4)
                    .and_then(|head| head.try_into().ok())
                    .map(u32::from_le_bytes)
                    .unwrap_or(0);
                // The single-file path tracks parsed and unparsed records, like the pack walk.
                if class == EFFECT_CLASS {
                    match parse_effect(&data, "") {
                        Ok(effect) => effects.push(effect),
                        Err(_) => unparsed_effects.push(UnparsedRecord {
                            name: String::new(),
                        }),
                    }
                } else if class == ACTION_CLASS {
                    match parse_action(&data, "") {
                        Ok(action) => actions.push(action),
                        Err(_) => unparsed_actions.push(UnparsedRecord {
                            name: String::new(),
                        }),
                    }
                }
            }
            let template_links = if links {
                if pack.is_some() {
                    priority_links_of_pack(&data)?
                } else {
                    priority_links_of(&data)
                }
            } else {
                Vec::new()
            };
            let action_slots = if slots {
                let items = pack.as_ref().ok_or_else(|| {
                    anyhow::anyhow!("{} is not a pack, so it carries no item 78", file.display())
                })?;
                let payload = items
                    .iter()
                    .find(|(id, _)| *id == 78)
                    .map(|(_, payload)| payload)
                    .ok_or_else(|| anyhow::anyhow!("the pack keeps no item 78"))?;
                Some(parse_action_slots(payload)?)
            } else {
                None
            };
            let without_emitters = effects
                .iter()
                .filter(|effect| effect.emitters.is_empty())
                .count();
            let inactive = effects.iter().filter(|effect| effect.flag != 1).count();
            let without_events = actions
                .iter()
                .filter(|action| action.events.is_empty())
                .count();
            if json {
                let value = serde_json::json!({
                    "effects": effects,
                    "actions": actions,
                    "links": template_links,
                    "slots": action_slots,
                    "effect_stats": {
                        "without_emitters": without_emitters,
                        "inactive": inactive,
                        "unparsed": unparsed_effects.len(),
                    },
                    "action_stats": {
                        "without_events": without_events,
                        "unparsed": unparsed_actions.len(),
                    },
                });
                println!("{}", serde_json::to_string_pretty(&value)?);
            } else {
                println!("Effects: {}", effects.len());
                println!("Actions: {}", actions.len());
                if without_emitters > 0 || inactive > 0 || !unparsed_effects.is_empty() {
                    println!(
                        "Effects without emitters: {without_emitters} (inactive {inactive}, unparsed {})",
                        unparsed_effects.len()
                    );
                }
                if without_events > 0 || !unparsed_actions.is_empty() {
                    println!(
                        "Actions without events: {without_events} (unparsed {})",
                        unparsed_actions.len()
                    );
                }
                for effect in effects.iter().take(limit) {
                    println!(
                        "  effect id={} flag={} emitters={} events={}",
                        effect.global_id,
                        effect.flag,
                        effect.emitters.len(),
                        effect.event_count()
                    );
                    for emitter in &effect.emitters {
                        println!(
                            "    particle {:3} {:24} events={}",
                            emitter.id,
                            emitter.name,
                            emitter.events.len()
                        );
                    }
                }
                for action in actions.iter().take(limit) {
                    println!(
                        "  action id={} events={} max={:?} delay={:?}",
                        action.global_id,
                        action.events.len(),
                        action.max_simultaneous,
                        action.next_delay
                    );
                }
                if links {
                    println!("Priority links: {}", template_links.len());
                    for link in template_links.iter().take(limit) {
                        println!(
                            "  behaviour class=0x{:08X} {:24} set={}",
                            link.behaviour_class, link.behaviour_name, link.set_id
                        );
                    }
                }
                if let Some(slots) = &action_slots {
                    println!(
                        "Action slots: {} (version {})",
                        slots.entries.len(),
                        slots.version
                    );
                    for slot in slots.entries.iter().take(limit) {
                        println!(
                            "  slot {:3} target={:5} {}",
                            slot.slot, slot.target_id, slot.name
                        );
                    }
                }
            }
        }
        Commands::EffectEdit {
            pack,
            id,
            name,
            flag,
            output,
        } => {
            use treovl_core::engine::assets::logic::effect::{
                ACTION_CLASS, EFFECT_CLASS, record_of_pack, replace_record_in_pack,
                set_record_field, set_record_name,
            };
            let data = fs::read(&pack).with_context(|| format!("read {}", pack.display()))?;
            let class = [EFFECT_CLASS, ACTION_CLASS]
                .into_iter()
                .find(|class| record_of_pack(&data, *class, id).is_ok())
                .ok_or_else(|| {
                    anyhow::anyhow!(
                        "{} has no effect or action with the global id {id}",
                        pack.display()
                    )
                })?;
            let mut record = record_of_pack(&data, class, id)?;
            if let Some(name) = &name {
                record = set_record_name(&record, name)?;
            }
            if let Some(flag) = flag {
                record = set_record_field(&record, 23, Some(&[flag]))?;
            }
            let edited = replace_record_in_pack(&data, class, id, &record)?;
            fs::write(&output, &edited)?;
            println!(
                "[+] record 0x{class:08X} id={id} name={:?} flag={:?} -> {}",
                name,
                flag,
                output.display()
            );
        }
        Commands::EffectSetField {
            pack,
            effect,
            emitter,
            event,
            field,
            int,
            float,
            text,
            output,
        } => {
            use treovl_core::engine::assets::logic::effect::{
                EFFECT_CLASS, record_of_pack, replace_record_in_pack, set_emitter_field,
                set_event_field,
            };
            let payload = match (int, float, text) {
                (Some(value), None, None) => value.to_le_bytes().to_vec(),
                (None, Some(value), None) => value.to_le_bytes().to_vec(),
                (None, None, Some(value)) => {
                    treovl_core::engine::format::write_length_prefixed_string(&value)
                }
                _ => anyhow::bail!("give exactly one of --int, --float or --text"),
            };
            let data = fs::read(&pack).with_context(|| format!("read {}", pack.display()))?;
            let record = record_of_pack(&data, EFFECT_CLASS, effect)?;
            let edited = match event {
                Some(event) => set_event_field(&record, emitter, event, field, Some(&payload))?,
                None => set_emitter_field(&record, emitter, field, Some(&payload))?,
            };
            let pack_bytes = replace_record_in_pack(&data, EFFECT_CLASS, effect, &edited)?;
            fs::write(&output, &pack_bytes)?;
            println!(
                "[+] effect {effect} particle {emitter}{} field {field} -> {}",
                event
                    .map(|event| format!(" event {event}"))
                    .unwrap_or_default(),
                output.display()
            );
        }
        Commands::SetL10nString {
            file,
            key,
            text,
            language,
            output,
        } => {
            use treovl_core::engine::assets::logic::text_tables::{
                Language, decrypt_8ld, encrypt_8ld, language_of, seed_of_8ld, set_string,
            };
            let bytes = fs::read(&file).with_context(|| format!("read {}", file.display()))?;
            let seed = seed_of_8ld(&bytes)?;
            let xml = String::from_utf8_lossy(&decrypt_8ld(&bytes)?).into_owned();
            let chosen = match language {
                Some(name) => Language::from_name(&name).ok_or_else(|| {
                    anyhow::anyhow!(
                        "unknown language {name}: ENGLISH, FRENCH, GERMAN, SPANISH or ITALIAN"
                    )
                })?,
                None => file
                    .parent()
                    .and_then(std::path::Path::parent)
                    .and_then(|root| language_of(&root.join("Language.dat")).ok())
                    .unwrap_or(Language::English),
            };
            let change = set_string(&xml, &key, chosen, &text)?;
            fs::write(&output, encrypt_8ld(change.xml.as_bytes(), seed))?;
            println!(
                "[+] {} ({}): {:?} -> {:?}",
                change.key,
                chosen.name(),
                change.old_text,
                change.new_text
            );
        }
        Commands::InspectL10n {
            path,
            key,
            language,
            limit,
        } => {
            use treovl_core::engine::assets::logic::text_tables::{
                Language, LocalizationIndex, read_string_tables,
            };
            let wanted = match language {
                Some(name) => Some(Language::from_name(&name).ok_or_else(|| {
                    anyhow::anyhow!(
                        "unknown language {name}: ENGLISH, FRENCH, GERMAN, SPANISH or ITALIAN"
                    )
                })?),
                None => None,
            };
            let index = if path.is_dir() {
                LocalizationIndex::build(&path, wanted)?
            } else {
                let tables = read_string_tables(&path)?;
                LocalizationIndex::from_tables(tables, wanted.unwrap_or(Language::English))
            };
            if let Some(key) = key {
                let Some((table, row)) = index.find(&key) else {
                    anyhow::bail!("no string for {key}");
                };
                println!("Table:    {} ({})", table.tag, table.source);
                println!("Key:      {}@{}@{}", table.tag, row.scene, row.id);
                if !row.actor.is_empty() {
                    println!("Actor:    {}", row.actor);
                }
                for language in Language::ALL {
                    println!("{:9} {}", language.name(), row.in_language(language));
                }
            } else {
                println!("Tables:   {}", index.tables().len());
                println!("Lines:    {}", index.line_count());
                println!("Language: {}", index.language().name());
                for table in index.tables().iter().take(limit) {
                    println!(
                        "  {:28} {:5} rows  {}",
                        table.tag,
                        table.rows.len(),
                        table.source
                    );
                }
            }
        }
        Commands::DecodeVideoFrame {
            video,
            frame,
            output,
        } => {
            use treovl_core::engine::assets::video_decode::FfmpegSidecar;
            let sidecar = FfmpegSidecar::locate().ok_or_else(|| {
                anyhow::anyhow!(
                    "ffmpeg sidecar not found: set TREOVL_FFMPEG or put ffmpeg.exe next to the app"
                )
            })?;
            let picture = sidecar.frame(&video, frame)?;
            let ppm = picture.to_ppm();
            fs::write(&output, &ppm)?;
            println!(
                "[+] {}x{} frame {frame} written to {} ({} bytes)",
                picture.width,
                picture.height,
                output.display(),
                ppm.len()
            );
        }
        Commands::DecodeAudio { input, output } => {
            let bytes = fs::read(&input)?;
            let pcm = treovl_core::engine::assets::audio_decode::decode_audio(&bytes)?;
            fs::write(&output, &pcm)?;
            println!("[+] PCM16 WAV written: {} bytes", pcm.len());
        }
        Commands::CutsceneAddEvent {
            map,
            body,
            track,
            time,
            order,
            output,
        } => {
            cutscene_edit_omp(&map, &output, |bodies| {
                use treovl_core::engine::assets::world::map as m;
                let mut raw = m::RawEvent::end_point(time);
                if let Some(order) = order {
                    raw = raw.with_order(order)?;
                }
                edit_track(bodies, body, track, |track_bytes| {
                    m::add_raw_event(track_bytes, &raw)
                })
            })?;
        }
        Commands::CutsceneSetEventOrder {
            map,
            body,
            track,
            event,
            order,
            output,
        } => {
            cutscene_edit_omp(&map, &output, |bodies| {
                use treovl_core::engine::assets::world::map as m;
                edit_track(bodies, body, track, |track_bytes| {
                    m::set_event_order(track_bytes, event, order)
                })
            })?;
        }
        Commands::CutsceneRemoveEvent {
            map,
            body,
            track,
            event,
            output,
        } => {
            cutscene_edit_omp(&map, &output, |bodies| {
                use treovl_core::engine::assets::world::map as m;
                edit_track(bodies, body, track, |track_bytes| {
                    m::remove_raw_event(track_bytes, event)
                })
            })?;
        }
        Commands::CutsceneAddTrack {
            map,
            body,
            title,
            output,
        } => {
            cutscene_edit_omp(&map, &output, |bodies| {
                use treovl_core::engine::assets::world::map as m;
                let title_bytes = treovl_core::engine::format::write_length_prefixed_string(&title);
                let track = treovl_core::engine::assets::build_typed_container(
                    0x0046_0654,
                    &[(20, title_bytes)],
                );
                let target = bodies
                    .get_mut(body)
                    .ok_or_else(|| anyhow::anyhow!("no body at index {body}"))?;
                *target = m::add_track(target, &track)?;
                Ok(())
            })?;
        }
        Commands::CutsceneRemoveTrack {
            map,
            body,
            track,
            output,
        } => {
            cutscene_edit_omp(&map, &output, |bodies| {
                use treovl_core::engine::assets::world::map as m;
                let target = bodies
                    .get_mut(body)
                    .ok_or_else(|| anyhow::anyhow!("no body at index {body}"))?;
                *target = m::remove_track(target, track)?;
                Ok(())
            })?;
        }
        Commands::CutsceneAddBody { map, name, output } => {
            cutscene_edit_omp(&map, &output, |bodies| {
                use treovl_core::engine::assets::world::map as m;
                let name_bytes = treovl_core::engine::format::write_length_prefixed_string(&name);
                let new_body = treovl_core::engine::assets::build_typed_container(
                    0x0046_0653,
                    &[(12, name_bytes)],
                );
                *bodies = m::add_body(bodies, &new_body);
                Ok(())
            })?;
        }
        Commands::CutsceneRemoveBody { map, body, output } => {
            cutscene_edit_omp(&map, &output, |bodies| {
                use treovl_core::engine::assets::world::map as m;
                *bodies = m::remove_body(bodies, body)?;
                Ok(())
            })?;
        }
        Commands::CutsceneRenameBody {
            map,
            body,
            name,
            output,
        } => {
            cutscene_edit_omp(&map, &output, |bodies| {
                use treovl_core::engine::assets::world::map as m;
                let target = bodies
                    .get_mut(body)
                    .ok_or_else(|| anyhow::anyhow!("no body at index {body}"))?;
                *target = m::rename_body(target, &name)?;
                Ok(())
            })?;
        }
        Commands::CutsceneSetCamera {
            map,
            body,
            camera_id,
            output,
        } => {
            cutscene_edit_omp(&map, &output, |bodies| {
                use treovl_core::engine::assets::world::map as m;
                let target = bodies
                    .get_mut(body)
                    .ok_or_else(|| anyhow::anyhow!("no body at index {body}"))?;
                *target = m::set_body_camera(target, camera_id)?;
                Ok(())
            })?;
        }
        Commands::CutsceneSetScript {
            map,
            body,
            track,
            event,
            source,
            source_file,
            output,
        } => {
            // `--source-file`, when given, replaces the inline source; the chosen source is compiled.
            let source = match source_file {
                Some(path) => fs::read_to_string(&path).map_err(|error| {
                    anyhow::anyhow!("read script source {}: {error}", path.display())
                })?,
                None => source,
            };
            // Recompile Lua 5.0.3 source to bytecode with the built-in compiler.
            let bytecode = treovl_lua::compile(&source, treovl_lua::Numerals::Game)
                .map_err(|error| anyhow::anyhow!("Lua compile failed: {error}"))?;
            cutscene_edit_omp(&map, &output, |bodies| {
                use treovl_core::engine::assets::world::map as m;
                edit_track(bodies, body, track, |track_bytes| {
                    m::set_cutscene_script(track_bytes, event, &source, &bytecode)
                })
            })?;
        }
        Commands::SetCutsceneEventTime {
            map,
            event_name,
            seconds,
            output,
            match_index,
        } => {
            let bytes = fs::read(&map)?;
            let patched = treovl_core::engine::assets::world::map::set_cutscene_event_time(
                &bytes,
                &event_name,
                seconds,
                match_index,
            )?;
            fs::write(&output, &patched)?;
            println!(
                "[+] Set cutscene event {event_name:?} time={seconds}, wrote {}",
                output.display()
            );
        }
        Commands::CaptureModRecipe {
            original,
            edited,
            file,
            out,
        } => {
            let original = fs::read(&original)?;
            let edited_bytes = fs::read(&edited)?;
            let recipe = mod_recipes::capture(&original, &edited_bytes, &file)?;
            mod_recipes::write_recipe(&out, &edited_bytes, &recipe)?;
            println!(
                "[+] Recipe captured: {} patch(es), wrote {}",
                recipe.patches.len(),
                out.display()
            );
        }
        Commands::ApplyModRecipe {
            recipe,
            game_root,
            out,
        } => {
            if mod_recipes::overlaps(&out, &game_root) {
                anyhow::bail!("output folder must not overlap the game root");
            }
            let recipe = mod_recipes::read_recipe(&recipe)?;
            let source = mod_recipes::source_path(&game_root, &recipe.file);
            if source.as_os_str().is_empty() {
                anyhow::bail!("recipe names a file outside the game root");
            }
            let original = fs::read(&source)?;
            let patched = mod_recipes::apply(&original, &recipe)?;
            let target = out.join(&recipe.file);
            fs::create_dir_all(
                target
                    .parent()
                    .ok_or_else(|| anyhow::anyhow!("bad output path"))?,
            )?;
            fs::write(&target, &patched)?;
            println!("[+] Applied recipe to {}", target.display());
        }
        Commands::Serve { game_root, read } => {
            let server = mcp::Server::new(&game_root, None, &read)?;
            server.serve()?;
        }
        Commands::LuaApi { name, all } => {
            let hits = lua_api::search(&name, all);
            if hits.is_empty() {
                println!("No function matching {name:?} in the imported catalogue.");
            }
            for (page, section) in hits {
                println!("--- {page} ---");
                println!("{section}\n");
            }
        }
        Commands::ExportDds { texture, output } => {
            service::export_texture(&texture, &output)?;
            println!("[+] Image exported to {:?}", output);
        }
        Commands::ImportDds { texture, input } => {
            service::import_texture(&texture, &input)?;
            println!("[+] Texture chunk successfully updated from DDS.");
        }
        Commands::ExportShader { shader, out_dir } => {
            let data = fs::read(&shader)?;
            let (payload, s_type, name) = export_shader(&data)?;
            let ext = match s_type {
                ShaderType::InternalHLSL => "hlsl",
                _ => "dxbc",
            };
            let out_file = out_dir.join(format!("{}.{}", name, ext));
            fs::write(&out_file, payload)?;
            println!("[+] Shader successfully exported to: {:?}", out_file);
        }
        Commands::CreatePatch {
            base,
            mod_dir,
            patch,
        } => {
            let count = create_diff(&base, &mod_dir, &patch)?;
            println!("[+] Patch created: {} items tracked.", count);
        }
        Commands::ApplyPatch { target_dir, patch } => {
            let count = apply_patch(&target_dir, &patch)?;
            println!("[+] Patch applied: {} files updated.", count);
        }
        Commands::Validate { path } => {
            let mut files = Vec::new();
            if path.is_dir() {
                for entry in walkdir::WalkDir::new(&path) {
                    let entry = entry?;
                    if entry.path().extension().is_some_and(|e| e == "bin") {
                        files.push(entry.path().to_path_buf());
                    }
                }
            } else {
                files.push(path.clone());
            }
            files.sort();
            let mut failures = 0usize;
            for file in files {
                let Ok(data) = fs::read(&file) else {
                    continue;
                };
                if let Some(report) = validate_container(&data) {
                    println!("{}", format_report(&report, &file.to_string_lossy()));
                    if !report.roundtrip_ok || report.trailing_len > 0 {
                        failures += 1;
                    }
                }
            }
            if failures > 0 {
                anyhow::bail!("{} chunk(s) failed structural validation", failures);
            }
            println!("[+] All validated chunks passed structural checks.");
        }
        c @ Commands::Coverage { .. } => commands::coverage(c)?,
        Commands::DumpTagTree { chunk, out, full } => {
            let data = fs::read(&chunk)?;
            let tree = build_tag_tree(&data).context("Failed to build tag tree")?;
            let dump = tag_tree_dump(&tree, if full { None } else { Some(4) });
            if let Some(out_path) = out {
                fs::write(&out_path, &dump)?;
                println!("[+] Tag tree written to {:?}", out_path);
            } else {
                print!("{}", dump);
            }
        }
        c @ Commands::CrossValidate { .. } => commands::cross_validate_cmd(c)?,
        Commands::DumpSchema { chunk, out } => {
            let data = fs::read(&chunk)?;
            let type_id = if data.len() >= 4 {
                u32::from_le_bytes(data[0..4].try_into().unwrap_or_default())
            } else {
                0
            };
            let tree = parse_with_schema(type_id, &data)
                .or_else(|| parse_chunk_elements_as_values(&data))
                .context("Failed to parse chunk with schema")?;
            let json = serde_json::to_string_pretty(&tree)?;
            if let Some(out_path) = out {
                fs::write(&out_path, &json)?;
                println!("[+] Schema tree written to {:?}", out_path);
            } else {
                println!("{}", json);
            }
        }
    }

    Ok(())
}

/// Replace the payload of one field of a typed container. The value must have
/// exactly the same length, so the container table and every other byte stay
/// untouched. Used for scalar fields of unpacked System.psp records.
fn patch_typed_field(data: &[u8], field_id: u32, value: &[u8]) -> Result<Vec<u8>> {
    if data.len() < 5 {
        anyhow::bail!("chunk is too short to be a typed container");
    }
    let table = parse_raw_container_table(data, 4, false)?;
    let mut found = None;
    for (index, entry) in table.entries.iter().enumerate() {
        if entry.id != field_id {
            continue;
        }
        let start = table.data_start + entry.offset;
        let end = table
            .entries
            .get(index + 1)
            .map(|next| table.data_start + next.offset)
            .unwrap_or(data.len());
        found = Some((start, end));
        break;
    }
    let (start, end) = found.with_context(|| format!("field {field_id} not found"))?;
    if end - start != value.len() {
        anyhow::bail!(
            "field {field_id} holds {} bytes, the new value has {}",
            end - start,
            value.len()
        );
    }
    let mut out = data.to_vec();
    out[start..end].copy_from_slice(value);
    Ok(out)
}

fn parse_field_value(value: &str, float: bool) -> Result<Vec<u8>> {
    if float {
        let number: f32 = value
            .parse()
            .with_context(|| format!("invalid f32: {value}"))?;
        Ok(number.to_le_bytes().to_vec())
    } else if let Some(hex) = value.strip_prefix("0x") {
        Ok(hex::decode(hex).with_context(|| format!("invalid hex bytes: {value}"))?)
    } else {
        let number: i32 = value
            .parse()
            .with_context(|| format!("invalid i32: {value}"))?;
        Ok(number.to_le_bytes().to_vec())
    }
}

/// Add or remove a field by rebuilding the container table. Field payloads are
/// preserved, but the table itself is re-encoded (entry order and small/large
/// flags follow the writer's rules), so byte-for-byte equality is not promised.
fn rebuild_typed_field(data: &[u8], field_id: u32, value: Option<&[u8]>) -> Result<Vec<u8>> {
    if data.len() < 5 {
        anyhow::bail!("chunk is too short to be a typed container");
    }
    let table = parse_raw_container_table(data, 4, false)?;
    let mut entries: Vec<(u32, bool, Vec<u8>)> = extract_slices_from_table(data, &table)
        .into_iter()
        .map(|(id, is_large, payload)| (id, is_large, payload.to_vec()))
        .collect();
    match value {
        Some(bytes) => {
            if entries.iter().any(|(id, _, _)| *id == field_id) {
                anyhow::bail!("field {field_id} already exists; use edit-table-field");
            }
            entries.push((field_id, field_id > 255, bytes.to_vec()));
        }
        None => {
            let before = entries.len();
            entries.retain(|(id, _, _)| *id != field_id);
            if entries.len() == before {
                anyhow::bail!("field {field_id} not found");
            }
        }
    }

    // Compute offsets; a small entry whose payload starts past 255 must be
    // written as a large entry, exactly like the game's container writer.
    let mut offsets = Vec::with_capacity(entries.len());
    let mut offset = 0usize;
    for (id, is_large, payload) in &entries {
        let large = *is_large || *id > 255 || offset > 255;
        offsets.push((*id, large, offset, payload));
        offset += payload.len();
    }

    let small_count = offsets.iter().filter(|(_, large, _, _)| !large).count();
    let large_count = offsets.len() - small_count;
    let mut out = Vec::with_capacity(data.len() + value.map_or(0, <[u8]>::len));
    out.extend_from_slice(&data[..4]); // record flag / typed container id
    out.push((small_count as u8 & 0x7F) | if large_count > 0 { 0x80 } else { 0 });
    if large_count > 0 {
        out.extend_from_slice(&(large_count as u32).to_le_bytes());
    }
    for (id, large, off, _) in &offsets {
        if !large {
            out.push(*id as u8);
            out.push(*off as u8);
        }
    }
    for (id, large, off, _) in &offsets {
        if *large {
            out.extend_from_slice(&id.to_le_bytes());
            out.extend_from_slice(&(*off as u32).to_le_bytes());
        }
    }
    for (_, _, _, payload) in &offsets {
        out.extend_from_slice(payload);
    }
    Ok(out)
}

#[allow(clippy::ptr_arg)] // callers replace the whole body list (add/remove body)
fn cutscene_edit_omp(
    map: &std::path::Path,
    output: &std::path::Path,
    edit: impl FnOnce(&mut Vec<Vec<u8>>) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    use treovl_core::engine::assets::world::map as m;
    let data = fs::read(map)?;
    let original120 = m::extract_master_item(&data, 120)?;
    let mut bodies = m::raw_bodies_in_item120(&original120);
    edit(&mut bodies)?;
    let item120 = m::rebuild_item120_preserving(&original120, &bodies);
    let patched = m::pack_omp_with_item120(&data, &item120)?;
    fs::write(output, &patched)?;
    Ok(())
}

#[allow(clippy::ptr_arg)] // edit in place inside the owned list
fn edit_track(
    bodies: &mut Vec<Vec<u8>>,
    body: usize,
    track: usize,
    edit_track_fn: impl FnOnce(&[u8]) -> anyhow::Result<Vec<u8>>,
) -> anyhow::Result<()> {
    use treovl_core::engine::assets::world::map as m;
    let body_ref = bodies
        .get_mut(body)
        .ok_or_else(|| anyhow::anyhow!("no body at index {body}"))?;
    let body_bytes = body_ref.clone();
    let mut tracks = m::raw_tracks_in_body(&body_bytes);
    let track_ref = tracks
        .get_mut(track)
        .ok_or_else(|| anyhow::anyhow!("no track at index {track}"))?;
    *track_ref = edit_track_fn(track_ref)?;
    *body_ref = m::rebuild_body_tracks(&body_bytes, &tracks)?;
    Ok(())
}
#[cfg(test)]
mod table_edit_tests {
    use super::*;
    use treovl_core::engine::assets::build_typed_container;

    #[test]
    fn patches_one_field_without_touching_the_rest() {
        let original = build_typed_container(
            0x0041004B,
            &[
                (20, b"\x03\0\0\0old".to_vec()),
                (21, 42i32.to_le_bytes().to_vec()),
                (22, vec![1, 2, 3, 4]),
            ],
        );
        let patched = patch_typed_field(&original, 21, &99i32.to_le_bytes()).unwrap();
        assert_eq!(patched.len(), original.len());
        assert_ne!(patched, original);
        let (_, fields) = treovl_core::engine::assets::parse_typed_container(&patched).unwrap();
        assert_eq!(fields[1], (21, 99i32.to_le_bytes().to_vec()));
        assert_eq!(fields[2], (22, vec![1, 2, 3, 4]));
    }

    #[test]
    fn refuses_a_size_change() {
        let original = build_typed_container(0x0041004B, &[(21, vec![1, 2, 3, 4])]);
        assert!(patch_typed_field(&original, 21, &[1, 2]).is_err());
    }

    #[test]
    fn add_and_remove_a_field_keeps_the_rest() {
        let original = build_typed_container(0x0041004B, &[(20, vec![1, 2]), (21, vec![3, 4, 5])]);
        let added = rebuild_typed_field(&original, 30, Some(&[9, 9])).unwrap();
        let (_, fields) = treovl_core::engine::assets::parse_typed_container(&added).unwrap();
        assert_eq!(fields.len(), 3);
        assert_eq!(fields[2], (30, vec![9, 9]));
        let removed = rebuild_typed_field(&added, 30, None).unwrap();
        assert_eq!(removed, original);
    }

    #[test]
    #[ignore = "set TREOVL_TEST_CHUNK to a typed container"]
    fn shipped_chunk_fields_survive_rebuild() {
        let path = std::env::var_os("TREOVL_TEST_CHUNK").expect("TREOVL_TEST_CHUNK is not set");
        let bytes = std::fs::read(std::path::Path::new(&path)).unwrap();
        let (type_id, fields) = treovl_core::engine::assets::parse_typed_container(&bytes).unwrap();
        let rebuilt = build_typed_container(type_id, &fields);
        // The table encoding may be normalised; the decoded fields must match.
        assert_eq!(
            treovl_core::engine::assets::parse_typed_container(&rebuilt).unwrap(),
            (type_id, fields)
        );
    }
}
