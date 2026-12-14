use clap::Subcommand;
use std::path::PathBuf;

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
        /// x264 preset (ultrafast Ã¢â‚¬Â¦ veryslow)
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
