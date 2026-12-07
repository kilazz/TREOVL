//! Commands queued from UI panels and executed on the next frame.
use std::path::PathBuf;

use crate::state::NlaBlend;

/// Editable text/numeric fields of a quest in the library browser.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum QuestField {
    Name,
    Description,
    Done,
    DoneEvent,
    Stage,
}

/// A structural edit of an OMP cutscene.
#[derive(Clone, Debug)]
#[allow(dead_code)] // every variant is handled by `apply_cutscene_op`
pub(crate) enum CutsceneOp {
    AddBody {
        name: String,
    },
    RemoveBody {
        body: usize,
    },
    RenameBody {
        body: usize,
        name: String,
    },
    SetCamera {
        body: usize,
        camera_id: u32,
    },
    AddTrack {
        body: usize,
        title: String,
    },
    RemoveTrack {
        body: usize,
        track: usize,
    },
    AddEvent {
        body: usize,
        track: usize,
        time: f32,
        /// Field 22 override; `None` uses `2 * index`, the shipped majority.
        order: Option<i32>,
    },
    RemoveEvent {
        body: usize,
        track: usize,
        event: usize,
    },
    SetEventTime {
        body: usize,
        track: usize,
        event: usize,
        time: f32,
    },
    SetEventOrder {
        body: usize,
        track: usize,
        event: usize,
        order: i32,
    },
    SetScript {
        body: usize,
        track: usize,
        event: usize,
        source: String,
    },
}

/// Real commands queued from menus/toolbox and executed at frame start.
/// Every variant performs actual work (or opens a native file dialog), unlike
/// the old log-only placeholders.
/// A structural edit of one effect record.
#[derive(Clone, Debug)]
pub(crate) enum EffectOp {
    SetEmitterField {
        emitter: i32,
        field: u32,
        payload: Vec<u8>,
    },
    SetEventField {
        emitter: i32,
        event: i32,
        field: u32,
        payload: Vec<u8>,
    },
    RemoveEmitter {
        emitter: i32,
    },
    DuplicateEmitter {
        emitter: i32,
    },
    RemoveEvent {
        emitter: i32,
        event: i32,
    },
    DuplicateEvent {
        emitter: i32,
        event: i32,
    },
}

/// A structural edit of one sound action record.
#[derive(Clone, Debug)]
pub(crate) enum ActionOp {
    /// Replace (Some) or drop (None) one field of the action record itself.
    SetField {
        field: u32,
        payload: Option<Vec<u8>>,
    },
    /// Replace or drop one field of the action's event-list holder.
    SetProperty {
        field: u32,
        payload: Option<Vec<u8>>,
    },
    /// Replace one field of one of the action's events.
    SetEventField {
        event: i32,
        field: u32,
        payload: Vec<u8>,
    },
    RemoveEvent {
        event: i32,
    },
    DuplicateEvent {
        event: i32,
    },
}

#[derive(Clone, Debug)]
pub(crate) enum GuiAction {
    OpenAssetsFolder,
    CleanRebuild,
    MassUnpack,
    AddLeaf {
        parent: String,
        id: Option<u32>,
    },
    AddContainer {
        parent: String,
        id: Option<u32>,
    },
    GenerateFaceFxDumps,
    CreatePatch,
    ApplyPatch,
    ApplyMod {
        id: String,
    },
    ApplyProfile,
    RevertMod {
        id: String,
    },
    PackageMod,
    InstallModPackage,
    /// Toolbox button: (tab index, button index).
    Convert {
        tab: usize,
        idx: usize,
    },
    ExportImage,
    ReplaceImage,
    ValidateChunk,
    DumpTagTree,
    ResetVanilla,
    LoadAnim(PathBuf),
    /// Disassemble a D3D9 token-stream shader to assembly text.
    DisassembleShader {
        file: PathBuf,
    },
    /// Rewrite one cell of a SpreadsheetML workbook, byte-exact for the rest.
    RewriteCell {
        file: PathBuf,
        row: usize,
        column: usize,
        text: String,
    },
    LoadFaceFx {
        index: usize,
        name: String,
        json: String,
    },
    UpdateTransform,
    LoadHdri(PathBuf),
    LoadCubemap(PathBuf),
    LoadDemoHdri,
    ClearHdri,
    SelectEntity(usize),
    CutsceneOp(CutsceneOp),
    SetFontScale(f32),
    NlaLoadClip {
        track: usize,
    },
    NlaSetWeight {
        track: usize,
        weight: f32,
    },
    NlaSetBlend {
        track: usize,
        blend: NlaBlend,
    },
    NlaToggleMute(usize),
    NlaToggleSolo(usize),
    NlaToggleLoop(usize),
    NlaSetOffset {
        track: usize,
        offset: f32,
    },
    NlaSetScale {
        track: usize,
        scale: f32,
    },
    NlaSetFade {
        track: usize,
        fade_in: f32,
        fade_out: f32,
    },
    NlaAddTrack,
    NlaRemoveTrack(usize),
    TogglePlay,
    SetTime(f32),
    NlaSetInfluenceKey {
        track: usize,
        index: usize,
        time: f32,
        value: f32,
    },
    NlaAddInfluenceKey {
        track: usize,
        time: f32,
        value: f32,
    },
    NlaRemoveInfluenceKey {
        track: usize,
        index: usize,
    },
    NlaClearInfluenceKeys(usize),
    CharacterAddPart,
    CharacterRemovePart(usize),
    CharacterMovePart {
        index: usize,
        up: bool,
    },
    CharacterSetPartEnabled {
        index: usize,
        enabled: bool,
    },
    CharacterSetPartRig {
        index: usize,
        /// `None` means the character's default rig.
        rig_index: Option<usize>,
    },
    CharacterAutoAssemble,
    CharacterClear,
    CharacterSavePreset {
        name: String,
    },
    CharacterLoadPreset {
        path: PathBuf,
    },
    LoadLevel {
        path: PathBuf,
    },
    UnpackLevelDependencies {
        omp_path: PathBuf,
    },
    ClearLevel,
    /// Switch the layer visibility to a map state: (group name, state number).
    ApplyMapState {
        layers: Vec<(String, i32)>,
    },
    /// Switch the shown structure states live (no level reload).
    SetStagePieces {
        pieces: std::collections::HashMap<u32, i32>,
    },
    /// Stand the viewport camera in a cutscene camera.
    LookThroughCamera {
        position: [f32; 3],
        forward: [f32; 3],
    },
    /// Move one placed entity (every part of it) by a world-space delta.
    MoveLevelPart {
        entity_id: u32,
        delta: [f32; 3],
    },
    /// Turn one placed entity around a world axis (0 x, 1 y, 2 z).
    RotateLevelPart {
        entity_id: u32,
        axis: u8,
        angle: f32,
    },
    ScanAssetLibrary {
        root: std::path::PathBuf,
    },
    /// Index the game's pack archives instead of an unpacked folder.
    ScanAssetPacks {
        root: std::path::PathBuf,
    },
    /// Compare the unpacked Extract tree with the game's packs.
    VerifyExtract {
        root: std::path::PathBuf,
    },
    /// Scan an explicitly chosen folder of unpacked projects.
    ScanUnpackedFolder {
        root: std::path::PathBuf,
    },
    /// List the packs of a game's `Resources` folder.
    ScanEffects {
        root: PathBuf,
    },
    /// Read one pack's effects and actions into the effects editor.
    LoadEffects {
        pack: PathBuf,
    },
    /// Write a renamed / reflagged effect record back into its pack.
    SaveEffect {
        pack: PathBuf,
        id: u32,
        name: String,
        flag: u8,
    },
    /// One structural edit inside an effect record.
    EditEffect {
        pack: PathBuf,
        id: u32,
        op: EffectOp,
    },
    /// Write one field of a sound action event back into its pack.
    EditAction {
        pack: PathBuf,
        id: u32,
        event: i32,
        field: u32,
        payload: Vec<u8>,
    },
    /// One structural edit inside a sound action record.
    EditActionOp {
        pack: PathBuf,
        id: u32,
        op: ActionOp,
    },
    /// Restore the pack to its state before the last write.
    UndoEffects,
    /// Re-apply the last undone pack write.
    RedoEffects,
    /// Undo the last cutscene edit in the loaded .omp.
    UndoCutscene,
    /// Redo the last undone cutscene edit.
    RedoCutscene,
    SetQuestField {
        index: usize,
        field: QuestField,
        value: String,
    },
    SaveQuestSpf {
        source: std::path::PathBuf,
    },
    ExtractVoiceSamples {
        source: std::path::PathBuf,
    },
    SelectRig(usize),
    LoadCollision {
        path: PathBuf,
    },
    ToggleCollision,
    ClearCollision,
}
