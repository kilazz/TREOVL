use std::path::PathBuf;
use treovl_core::engine::assets::sniffer::AssetKind;

pub enum ArchiveCmd {
    NewProject {
        dir: PathBuf,
        name: String,
    },
    AddLeaf {
        proj_dir: PathBuf,
        bin_file: PathBuf,
        parent: String,
    },
    AddContainer {
        proj_dir: PathBuf,
        parent: String,
    },
    Unpack {
        src: PathBuf,
        dst: PathBuf,
    },
    UnpackAll {
        src_dir: PathBuf,
        dst_dir: PathBuf,
    },
    Pack {
        proj_dir: PathBuf,
    },
    Load {
        proj_dir: PathBuf,
    },
    CleanRebuild {
        proj_dir: PathBuf,
    },
    RevertAsset {
        proj_dir: PathBuf,
        chunk_path: String,
    },
    CreatePatch {
        base_dir: PathBuf,
        mod_dir: PathBuf,
        out_file: PathBuf,
    },
    ApplyPatch {
        target_dir: PathBuf,
        patch_file: PathBuf,
    },
    GenerateFaceFxDumps {
        project_dir: PathBuf,
    },
}

pub enum ModCmd {
    ApplyMod {
        mods_dir: PathBuf,
        project_dir: PathBuf,
        mod_id: String,
    },
    RevertMod {
        mods_dir: PathBuf,
        project_dir: PathBuf,
        mod_id: String,
    },
    PackageMod {
        mod_dir: PathBuf,
        out_file: PathBuf,
    },
    InstallModPackage {
        project_dir: PathBuf,
        archive: PathBuf,
    },
    ApplyModProfile {
        mods_dir: PathBuf,
        project_dir: PathBuf,
        profile_file: PathBuf,
    },
}

pub enum ViewportCmd {
    RotateMesh { delta_yaw: f32, delta_pitch: f32 },
    ZoomMesh { delta_zoom: f32 },
    SetFov { fov_degrees: f32 },
    SetLighting { mode: u32 },
    SetUpAxis { mode: u32 },
    SetInteracting { is_active: bool },
    ResetCamera,
    ToggleCompositeView,
    ToggleSkinning,
    ToggleRootMotion,
    ToggleMeshVis,
    ToggleSkeletonVis,
    ToggleXRay,
    ToggleBoneNames,
    ToggleWireframe,
    ToggleGrid,
    ToggleSkinDebug,
    ToggleSmoothWeights,
    ToggleDeformClusters,
    SetSkinDebugBone { slot: i32 },
    ToggleSurfaceWire,
    SetWireOpacity { value: f32 },
    SelectRig { rig_index: i32 },
    SelectAnimation { clip_index: i32 },
    SelectFaceFxAnimation { clip_index: i32 },
    ToggleFaceFxWithBody,
    GenerateFaceFxDumps,
    SetAnimationTime { time_seconds: f32 },
    TickAnimationPlayback { delta_seconds: f32 },
}

pub enum AssetCmd {
    SelectAsset {
        filtered_index: i32,
        path: PathBuf,
        kind: AssetKind,
    },
    ValidateChunk {
        chunk_path: PathBuf,
    },
    DumpTagTree {
        chunk_path: PathBuf,
        out_path: PathBuf,
    },
    ExportDds {
        chunk_path: PathBuf,
        out_path: PathBuf,
    },
    ImportDds {
        chunk_path: PathBuf,
        in_path: PathBuf,
    },
    ExportWav {
        chunk_path: PathBuf,
        out_path: PathBuf,
    },
    ImportWav {
        chunk_path: PathBuf,
        in_path: PathBuf,
    },
    ExportMesh {
        chunk_path: PathBuf,
        out_path: PathBuf,
        is_glb: bool,
    },
    ImportMesh {
        chunk_path: PathBuf,
        in_path: PathBuf,
        is_glb: bool,
    },
    ExportTerrain {
        chunk_path: PathBuf,
        out_path: PathBuf,
        is_glb: bool,
    },
    ExportCollisionGlb {
        chunk_path: PathBuf,
        out_path: PathBuf,
    },
    ImportCollisionGlb {
        chunk_path: PathBuf,
        in_path: PathBuf,
    },
    ExportLua {
        chunk_path: PathBuf,
        out_path: PathBuf,
    },
    ImportLua {
        chunk_path: PathBuf,
        in_path: PathBuf,
    },
    ExportAnimGlb {
        chunk_path: PathBuf,
        out_path: PathBuf,
    },
    ExportAnimJson {
        chunk_path: PathBuf,
        out_path: PathBuf,
    },
    SaveMaterial {
        chunk_path: PathBuf,
        json_data: String,
    },
    SaveUI {
        chunk_path: PathBuf,
        json_data: String,
    },
    SaveObject {
        chunk_path: PathBuf,
        json_data: String,
    },
    SaveCharacter {
        chunk_path: PathBuf,
        json_data: String,
    },
    SaveAttachment {
        chunk_path: PathBuf,
        json_data: String,
    },
    SaveCharacterFromForm,
    SaveAttachmentFromForm,
    SaveTerrainPalette {
        chunk_path: PathBuf,
        json_data: String,
    },
    SaveEnvironment {
        chunk_path: PathBuf,
        json_data: String,
    },
    SaveM8ld {
        chunk_path: PathBuf,
        json_data: String,
    },
    SaveUiSprite {
        chunk_path: PathBuf,
        json_data: String,
    },
    SaveDta {
        chunk_path: PathBuf,
        json_data: String,
    },
    SaveVpk {
        chunk_path: PathBuf,
        json_data: String,
    },
}

pub enum DirectToolCmd {
    Decompile8ldDirect {
        src: PathBuf,
        dst: PathBuf,
    },
    Compile8ldDirect {
        src: PathBuf,
        dst: PathBuf,
    },
    Decompile8ldBatch {
        src_dir: PathBuf,
        dst_dir: PathBuf,
    },
    Compile8ldBatch {
        src_dir: PathBuf,
        dst_dir: PathBuf,
    },
    DirectVpkToJson {
        src: PathBuf,
        dst: PathBuf,
    },
    DirectJsonToVpk {
        src_json: PathBuf,
        baseline_vpk: PathBuf,
        dst: PathBuf,
    },
    DirectDtaToJson {
        src: PathBuf,
        dst: PathBuf,
    },
    DirectJsonToDta {
        src_json: PathBuf,
        baseline_dta: PathBuf,
        dst: PathBuf,
    },
    DirectEnvToJson {
        src: PathBuf,
        dst: PathBuf,
    },
    DirectJsonToEnv {
        src_json: PathBuf,
        baseline_env: PathBuf,
        dst: PathBuf,
    },
    DirectMeshExport {
        src: PathBuf,
        dst: PathBuf,
        is_glb: bool,
    },
    DirectMeshImport {
        chunk_target: PathBuf,
        model_src: PathBuf,
        is_glb: bool,
    },
    DirectAssembleLevel {
        omp_path: PathBuf,
        assets_dir: PathBuf,
        dst: PathBuf,
    },
    DirectTerrainExport {
        src: PathBuf,
        dst: PathBuf,
        is_glb: bool,
    },
    DirectCollisionExport {
        src: PathBuf,
        dst: PathBuf,
    },
    DirectCollisionImport {
        chunk_target: PathBuf,
        glb_src: PathBuf,
    },
    DirectFontToJson {
        src: PathBuf,
        dst: PathBuf,
    },
    DirectJsonToFont {
        src_json: PathBuf,
        dst: PathBuf,
    },
    DirectTextureExport {
        src: PathBuf,
        dst: PathBuf,
    },
    DirectTextureImport {
        chunk_target: PathBuf,
        img_src: PathBuf,
    },
    DirectAudioExport {
        src: PathBuf,
        dst: PathBuf,
    },
    DirectAudioImport {
        chunk_target: PathBuf,
        wav_src: PathBuf,
    },
}

pub enum SystemCmd {
    FilterAssets { query: String, generation: u64 },
}

/// Commands for the native container/byte editor tab.
pub enum NativeCmd {
    RefreshTree,
    FilterTree { query: String },
    SelectTreeRow { index: usize },
    SelectElement { index: usize },
    ApplyElement { hex: String },
    RestoreElement,
    ApplyLeaf { hex: String },
}

pub enum WorkerCommand {
    Archive(ArchiveCmd),
    Mod(ModCmd),
    Viewport(ViewportCmd),
    Asset(AssetCmd),
    DirectTool(DirectToolCmd),
    System(SystemCmd),
    Native(NativeCmd),
}
