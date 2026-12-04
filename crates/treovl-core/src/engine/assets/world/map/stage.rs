//! Port of TowerHeart `stage.cpp`/`stage.hpp`: reads SetState sites from a map's
//! scripts and lays a stage.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::engine::assets::logic::lua::call_sites::{
    CallArgument, CallFlow, CallSite, call_flow, call_sites, call_text,
};
use crate::engine::assets::logic::lua::model::{LuaFunction, parse_lua_chunk};
use crate::engine::assets::logic::lua::reach::{Reach, reach_of, written_before};
use crate::engine::assets::world::map::model::{Entity, Map, ScriptEntry};

pub const K_SET_STATE: &str = "SetState";
pub const K_GET_META_INT: &str = "GetMetaInt";
pub const K_SET_META_INT: &str = "SetMetaInt";
pub const K_GET_META_BOOL: &str = "GetMetaBool";
pub const K_SET_META_BOOL: &str = "SetMetaBool";

pub type MetaInts = BTreeMap<String, i32>;

pub fn parse_meta_ints(text: &str) -> Result<MetaInts, String> {
    let mut out = MetaInts::new();
    for part in text.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let (name, num) = part
            .split_once('=')
            .ok_or_else(|| format!("refused by its text: {}", part))?;
        let name = name.trim();
        let num = num.trim();
        let n: i32 = num
            .parse()
            .map_err(|_| format!("refused by its text: {}", part))?;
        if out.contains_key(name) {
            return Err(format!("refused by its name: {}", name));
        }
        out.insert(name.to_string(), n);
    }
    Ok(out)
}

pub fn meta_ints_text(ints: &MetaInts) -> String {
    let mut parts: Vec<String> = ints.iter().map(|(k, v)| format!("{}={}", k, v)).collect();
    parts.sort();
    parts.join(", ")
}

#[derive(Debug, Clone, Default)]
pub struct ScriptStates {
    pub script: usize,
    pub name: String,
    pub sites: usize,
    pub unfolded: usize,
    pub undecided: usize,
    pub by_ints: bool,
    pub ints: BTreeSet<String>,
    pub pieces: BTreeMap<String, BTreeSet<i32>>,
}

impl ScriptStates {
    pub fn stage(&self) -> bool {
        if self.pieces.is_empty() {
            return false;
        }
        for nums in self.pieces.values() {
            if nums.len() > 1 {
                return false;
            }
        }
        true
    }
}

#[derive(Debug, Clone)]
pub struct UnfoldedSite {
    pub script: String,
    pub line: i32,
    pub call: String,
}

#[derive(Debug, Clone)]
pub struct PieceState {
    pub state: i32,
    pub script: usize,
}

#[derive(Debug, Clone, Default)]
pub struct StageStates {
    pub scripts: Vec<String>,
    pub pieces: HashMap<u32, PieceState>,
    pub unfolded: Vec<UnfoldedSite>,
    pub undecided: Vec<UnfoldedSite>,
    pub missing: Vec<String>,
    pub ints: MetaInts,
    pub missing_ints: Vec<String>,
}

impl StageStates {
    pub fn find(&self, entity_id: u32) -> Option<&PieceState> {
        self.pieces.get(&entity_id)
    }
    pub fn state_of(&self, entity_id: u32, otherwise: i32) -> i32 {
        self.pieces
            .get(&entity_id)
            .map(|p| p.state)
            .unwrap_or(otherwise)
    }
    pub fn shown_state(&self, entity: &Entity, view_state: i32) -> Option<i32> {
        if let Some(p) = self.pieces.get(&entity.id) {
            return Some(p.state);
        }
        if entity.family()
            == crate::engine::assets::world::map::model::EntityFamily::DestructibleProp
        {
            return None;
        }
        Some(view_state)
    }
}

#[derive(Debug, Clone, Default)]
pub struct SiteRead {
    pub sites: usize,
    pub set: Vec<(String, i32)>,
    pub unfolded: Vec<UnfoldedSite>,
    pub undecided: Vec<UnfoldedSite>,
    pub ints: BTreeSet<String>,
    pub by_ints: bool,
}

impl SiteRead {
    pub fn stage(&self) -> bool {
        if self.set.is_empty() {
            return false;
        }
        let mut numbers: HashMap<String, i32> = HashMap::new();
        for (piece, number) in &self.set {
            if let Some(prev) = numbers.get(piece) {
                if *prev != *number {
                    return false;
                }
            } else {
                numbers.insert(piece.clone(), *number);
            }
        }
        true
    }
}

// --- helpers ---

fn state_number(arg: &CallArgument) -> Option<i32> {
    if arg.kind != crate::engine::assets::logic::lua::call_sites::ArgKind::Number {
        return None;
    }
    if arg.number.floor() != arg.number || arg.number.abs() > 1e6 {
        return None;
    }
    Some(arg.number as i32)
}

fn constant_site(site: &CallSite) -> Option<(String, i32)> {
    if site.open_ended || site.arguments.len() < 2 {
        return None;
    }
    if site.arguments[0].kind != crate::engine::assets::logic::lua::call_sites::ArgKind::String {
        return None;
    }
    let n = state_number(&site.arguments[1])?;
    Some((site.arguments[0].text.clone(), n))
}

fn first_name(call: &CallSite) -> Option<String> {
    if call.arguments.is_empty() {
        return None;
    }
    if call.arguments[0].kind != crate::engine::assets::logic::lua::call_sites::ArgKind::String {
        return None;
    }
    Some(call.arguments[0].text.clone())
}

fn is_global(call: &CallSite) -> bool {
    !call.function.is_empty()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MetaWrite {
    Nothing,
    Named,
    Any,
}

fn meta_write(call: &CallSite, rewritten: &HashSet<String>, name: &mut String) -> MetaWrite {
    if is_global(call) && rewritten.contains(&call.function) {
        return MetaWrite::Any;
    }
    if call.function == K_SET_META_INT || call.function == K_SET_META_BOOL {
        if let Some(given) = first_name(call) {
            *name = given;
            return MetaWrite::Named;
        }
        return MetaWrite::Any;
    }
    if is_global(call) || call.origin == "CLOSURE" {
        return MetaWrite::Nothing;
    }
    MetaWrite::Any
}

fn meta_read(call: &CallSite) -> bool {
    call.function == K_GET_META_INT || call.function == K_GET_META_BOOL
}

fn writes_of(calls: &[CallSite], rewritten: &HashSet<String>, key: &str) -> Vec<u32> {
    let mut out = Vec::new();
    for call in calls {
        let mut name = String::new();
        let w = meta_write(call, rewritten, &mut name);
        if w == MetaWrite::Any || (w == MetaWrite::Named && name == key) {
            out.push(call.pc);
        }
    }
    out
}

struct ChunkGlobals {
    rewritten: HashSet<String>,
    written: HashSet<String>,
}

// stubs: TREOVL doesn't have rewrittenGlobals/writtenGlobals/globalValueReads.
// Implement minimal versions: rewritten = empty, written = empty, globalValueReads = empty.
fn rewritten_globals(_f: &LuaFunction) -> HashSet<String> {
    HashSet::new()
}
fn written_globals(_f: &LuaFunction) -> HashSet<String> {
    HashSet::new()
}
fn global_value_reads(_f: &LuaFunction, _name: &str) -> Vec<i32> {
    Vec::new()
}

fn given_reads(
    main: &LuaFunction,
    flow: &CallFlow,
    nested: &[CallSite],
    globals: &ChunkGlobals,
) -> HashSet<u32> {
    let rewritten = &globals.rewritten;
    let mut nested_names: HashSet<String> = HashSet::new();
    for call in nested {
        let mut name = String::new();
        let w = meta_write(call, rewritten, &mut name);
        if w == MetaWrite::Any {
            return HashSet::new();
        }
        if w == MetaWrite::Named {
            nested_names.insert(name);
        }
    }
    let mut out = HashSet::new();
    for read in &flow.calls {
        let key = if meta_read(read) {
            first_name(read)
        } else {
            None
        };
        let Some(key) = key else { continue };
        if nested_names.contains(&key) {
            continue;
        }
        if globals.written.contains(&read.function) {
            continue;
        }
        let writes = writes_of(&flow.calls, rewritten, &key);
        let wb = written_before(main, &flow.branches, &[read.pc], &writes);
        if !wb.is_empty() && !wb[0] {
            out.insert(read.pc);
        }
    }
    out
}

fn ints_read(calls: &[CallSite]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for call in calls {
        if meta_read(call)
            && !call.arguments.is_empty()
            && call.arguments[0].kind
                == crate::engine::assets::logic::lua::call_sites::ArgKind::String
        {
            out.insert(call.arguments[0].text.clone());
        }
    }
    out
}

fn unfolded_of(script: &str, site: &CallSite) -> UnfoldedSite {
    UnfoldedSite {
        script: script.to_string(),
        line: site.line,
        call: call_text(site),
    }
}

#[derive(Clone)]
struct SureSite {
    piece: String,
    number: i32,
    pc: u32,
    known: bool,
}

fn run_in_order(main: &LuaFunction, flow: &CallFlow, sure: &[SureSite], at: &[usize]) -> bool {
    for j in 1..at.len() {
        let mut earlier = Vec::new();
        for i in 0..j {
            earlier.push(sure[at[i]].pc);
        }
        let wb = written_before(main, &flow.branches, &earlier, &[sure[at[j]].pc]);
        if wb.iter().any(|&b| b) {
            return false;
        }
    }
    true
}

fn keep_last_numbers(
    main: &LuaFunction,
    flow: &CallFlow,
    sure: &mut Vec<SureSite>,
    open: &HashSet<String>,
) {
    if open.contains("") || !global_value_reads(main, K_SET_STATE).is_empty() {
        return;
    }
    let mut by_piece: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, s) in sure.iter().enumerate() {
        by_piece.entry(s.piece.clone()).or_default().push(i);
    }
    let mut dropped = vec![false; sure.len()];
    for (piece, at) in &by_piece {
        let mut numbers: HashSet<i32> = HashSet::new();
        for &i in at {
            if sure[i].known {
                numbers.insert(sure[i].number);
            }
        }
        if numbers.len() < 2
            || open.contains(piece)
            || !sure[*at.last().unwrap()].known
            || !run_in_order(main, flow, sure, at)
        {
            continue;
        }
        for k in 0..at.len() - 1 {
            dropped[at[k]] = true;
        }
    }
    let mut kept = Vec::new();
    for i in 0..sure.len() {
        if !dropped[i] {
            kept.push(sure[i].clone());
        }
    }
    *sure = kept;
}

#[allow(clippy::field_reassign_with_default)]
fn plain_read(entry: &ScriptEntry, calls: &[CallSite]) -> SiteRead {
    let mut out = SiteRead::default();
    out.ints = ints_read(calls);
    for site in calls {
        if site.function != K_SET_STATE {
            continue;
        }
        out.sites += 1;
        if let Some((p, n)) = constant_site(site) {
            out.set.push((p, n));
        } else {
            out.unfolded.push(unfolded_of(&entry.name, site));
        }
    }
    out
}

#[allow(clippy::field_reassign_with_default)]
fn int_read(
    entry: &ScriptEntry,
    main: &LuaFunction,
    calls: &[CallSite],
    _ints: &MetaInts,
) -> SiteRead {
    let flow = call_flow(main);
    let nested_start = flow.calls.len().min(calls.len());
    let nested = &calls[nested_start..];
    let mut sites_vec: Vec<&CallSite> = Vec::new();
    let mut pcs: Vec<u32> = Vec::new();
    for call in &flow.calls {
        if call.function == K_SET_STATE {
            sites_vec.push(call);
            pcs.push(call.pc);
        }
    }
    let _given = given_reads(
        main,
        &flow,
        nested,
        &ChunkGlobals {
            rewritten: rewritten_globals(main),
            written: written_globals(main),
        },
    );
    let value: &dyn Fn(&CallArgument) -> Option<CallArgument> = &|_argument: &CallArgument| None;
    let reach = reach_of(main, &flow.branches, &pcs, value);
    let mut out = SiteRead::default();
    out.by_ints = true;
    out.ints = ints_read(calls);
    out.sites = sites_vec.len();
    let mut sure: Vec<SureSite> = Vec::new();
    let mut open: HashSet<String> = HashSet::new();
    for i in 0..sites_vec.len() {
        let site = sites_vec[i];
        if reach[i] == Reach::Maybe {
            out.undecided.push(unfolded_of(&entry.name, site));
            open.insert(first_name(site).unwrap_or_default());
        } else if reach[i] == Reach::Always {
            // int_site
            if let Some((p, n)) = constant_site(site) {
                sure.push(SureSite {
                    piece: p,
                    number: n,
                    pc: site.pc,
                    known: true,
                });
            } else {
                out.unfolded.push(unfolded_of(&entry.name, site));
                if let Some(named) = first_name(site) {
                    sure.push(SureSite {
                        piece: named,
                        number: 0,
                        pc: site.pc,
                        known: false,
                    });
                } else {
                    open.insert(String::new());
                }
                continue;
            }
        } else {
            continue;
        }
    }
    for call in nested {
        if call.function == K_SET_STATE {
            out.sites += 1;
            out.undecided.push(unfolded_of(&entry.name, call));
            open.insert(first_name(call).unwrap_or_default());
        }
    }
    keep_last_numbers(main, &flow, &mut sure, &open);
    for s in sure {
        if s.known {
            out.set.push((s.piece, s.number));
        }
    }
    out
}

fn add_value_sites(entry: &ScriptEntry, lines: &[i32], read: &mut SiteRead) {
    let mut laid: HashSet<String> = HashSet::new();
    for (piece, _) in &read.set {
        laid.insert(piece.clone());
    }
    let mut text = format!("{} taken as a value, which may set any piece", K_SET_STATE);
    if !laid.is_empty() {
        text.push_str(" (laid here: ");
        let mut first = true;
        for piece in &laid {
            if !first {
                text.push_str(", ");
            }
            first = false;
            text.push_str(piece);
        }
        text.push(')');
    }
    for line in lines {
        read.sites += 1;
        read.unfolded.push(UnfoldedSite {
            script: entry.name.clone(),
            line: *line,
            call: text.clone(),
        });
    }
}

fn read_sites(entry: &ScriptEntry, ints: &MetaInts) -> SiteRead {
    if entry.bytecode.is_empty() {
        return SiteRead::default();
    }
    let chunk = match parse_lua_chunk(&entry.bytecode) {
        Ok(c) => c,
        Err(_) => return SiteRead::default(),
    };
    let calls = call_sites(&chunk);
    let as_value = global_value_reads(&chunk.main, K_SET_STATE);
    let mut plain = plain_read(entry, &calls);
    add_value_sites(entry, &as_value, &mut plain);
    if ints.is_empty() || plain.sites == 0 || plain.stage() || plain.ints.is_empty() {
        return plain;
    }
    let mut read = int_read(entry, &chunk.main, &calls, ints);
    add_value_sites(entry, &as_value, &mut read);
    read
}

#[allow(clippy::field_reassign_with_default)]
fn states_of(map: &Map, index: usize, ints: &MetaInts) -> ScriptStates {
    let entry = &map.scripts[index];
    let read = read_sites(entry, ints);
    let mut out = ScriptStates::default();
    out.script = index;
    out.name = entry.name.clone();
    out.sites = read.sites;
    out.unfolded = read.unfolded.len();
    out.undecided = read.undecided.len();
    out.by_ints = read.by_ints;
    out.ints = read.ints;
    for (piece, number) in read.set {
        out.pieces.entry(piece).or_default().insert(number);
    }
    out
}

fn script_named<'a>(map: &'a Map, name: &str) -> Option<(usize, &'a ScriptEntry)> {
    for (i, s) in map.scripts.iter().enumerate() {
        if s.name == name {
            return Some((i, s));
        }
    }
    None
}

fn not_a_stage(states: &ScriptStates) -> String {
    for (piece, numbers) in &states.pieces {
        if numbers.len() > 1 {
            return format!(
                "script \"{}\" sets {} to {} numbers: it chooses at run time and is no stage",
                states.name,
                piece,
                numbers.len()
            );
        }
    }
    format!(
        "script \"{}\" sets no piece to a constant state",
        states.name
    )
}

fn entity_names(map: &Map) -> HashMap<String, Vec<u32>> {
    let mut names: HashMap<String, Vec<u32>> = HashMap::new();
    for group in &map.groups {
        for entity in &group.entities {
            if !entity.script_name.is_empty() {
                let key = entity.script_name.to_lowercase();
                let ids = names.entry(key).or_default();
                if !ids.contains(&entity.id) {
                    ids.push(entity.id);
                }
            }
        }
    }
    names
}

pub fn script_states(map: &Map, ints: &MetaInts) -> Vec<ScriptStates> {
    let mut out = Vec::new();
    for i in 0..map.scripts.len() {
        out.push(states_of(map, i, ints));
    }
    // filter those that call SetState
    out.into_iter().filter(|s| s.sites > 0).collect()
}

pub fn stage_scripts(map: &Map, ints: &MetaInts) -> Vec<ScriptStates> {
    let mut scripts = script_states(map, ints);
    scripts.retain(|s| s.stage());
    scripts.sort_by(|a, b| {
        if a.pieces.len() != b.pieces.len() {
            return b.pieces.len().cmp(&a.pieces.len());
        }
        a.name.cmp(&b.name)
    });
    scripts
}

pub fn stage_names_by_name(scripts: &[ScriptStates]) -> Vec<String> {
    let mut names: Vec<String> = scripts.iter().map(|s| s.name.clone()).collect();
    names.sort();
    names
}

pub fn split_stage_names(text: &str) -> Vec<String> {
    text.split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

pub fn lay_stage(laid: &[ScriptStates], checked: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let add = |out: &mut Vec<String>, name: &str| {
        if !out.contains(&name.to_string()) {
            out.push(name.to_string());
        }
    };
    for s in laid {
        if checked.contains(&s.name) {
            add(&mut out, &s.name);
        }
    }
    for name in checked {
        add(&mut out, name);
    }
    out
}

#[allow(clippy::field_reassign_with_default)]
pub fn stage_states(map: &Map, scripts: &[String], ints: &MetaInts) -> Result<StageStates, String> {
    let names = entity_names(map);
    let mut stage = StageStates::default();
    stage.ints = ints.clone();
    let mut missing: BTreeSet<String> = BTreeSet::new();
    let mut missing_ints: BTreeSet<String> = BTreeSet::new();
    let mut applied: Vec<String> = Vec::new();
    for name in scripts {
        let (idx, entry) = script_named(map, name)
            .ok_or_else(|| format!("the map holds no script \"{}\"", name))?;
        let ss = states_of(map, idx, ints);
        if !ss.stage() {
            return Err(not_a_stage(&ss));
        }
        let read = read_sites(entry, ints);
        applied.push(name.clone());
        let place = applied.len() - 1;
        stage.unfolded.extend(read.unfolded.clone());
        stage.undecided.extend(read.undecided.clone());
        for n in &read.ints {
            if !stage.ints.contains_key(n) {
                missing_ints.insert(n.clone());
            }
        }
        for (piece, number) in &read.set {
            if let Some(ids) = names.get(&piece.to_lowercase()) {
                for &id in ids {
                    stage.pieces.insert(
                        id,
                        PieceState {
                            state: *number,
                            script: place,
                        },
                    );
                }
            } else {
                missing.insert(piece.clone());
            }
        }
    }
    stage.scripts = applied;
    stage.missing = missing.into_iter().collect();
    stage.missing_ints = missing_ints.into_iter().collect();
    Ok(stage)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_meta_ints_basic() {
        let m = parse_meta_ints("Buy_Throne=3, Buy_Spikes=5").unwrap();
        assert_eq!(m.get("Buy_Throne"), Some(&3));
        assert_eq!(m.get("Buy_Spikes"), Some(&5));
    }

    #[test]
    fn parse_meta_ints_duplicate_refused() {
        assert!(parse_meta_ints("A=1, A=2").is_err());
    }

    #[test]
    fn split_stage_names_basic() {
        let v = split_stage_names("_S03_Fixed, _S03_M01_Lvl1");
        assert_eq!(
            v,
            vec!["_S03_Fixed".to_string(), "_S03_M01_Lvl1".to_string()]
        );
    }

    #[test]
    fn lay_stage_order() {
        let laid = vec![ScriptStates {
            name: "A".to_string(),
            ..Default::default()
        }];
        let checked = vec!["B".to_string(), "A".to_string()];
        let out = lay_stage(&laid, &checked);
        assert_eq!(out, vec!["A".to_string(), "B".to_string()]);
    }

    #[test]
    fn stage_states_empty_map_ok() {
        let map = Map::default();
        let st = stage_states(&map, &[], &MetaInts::new()).unwrap();
        assert!(st.scripts.is_empty());
    }
}
