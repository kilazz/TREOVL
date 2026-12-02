//! Cutscene bodies of the shipped maps, parsed by field instead of scanned for
//! marker bytes. Skipped when the game is not installed.

use std::path::Path;

use treovl_core::engine::assets::world::map::parse_cutscene_bodies;

fn map_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            map_files(&path, out);
        } else if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("omp"))
        {
            out.push(path);
        }
    }
}

#[test]
fn shipped_maps_parse_their_cutscene_bodies() {
    let maps = treovl_base::data::test_game_root().join("Maps");
    let mut files = Vec::new();
    map_files(&maps, &mut files);
    if files.is_empty() {
        return;
    }

    let mut bodies = 0usize;
    let mut tracks = 0usize;
    let mut events = 0usize;
    let mut maps_with_bodies = 0usize;

    for file in &files {
        let Ok(data) = std::fs::read(file) else {
            continue;
        };
        let parsed = parse_cutscene_bodies(&data);
        if parsed.is_empty() {
            continue;
        }
        maps_with_bodies += 1;
        bodies += parsed.len();
        for body in &parsed {
            tracks += body.tracks.len();
            events += body.event_count();
            for track in &body.tracks {
                for event in &track.events {
                    assert!(
                        event.time.is_finite(),
                        "{}: event time is not finite",
                        file.display()
                    );
                }
            }
        }
    }

    println!(
        "{} bodies, {tracks} tracks, {events} events on {maps_with_bodies} maps",
        bodies
    );
    assert!(bodies >= 240, "only {bodies} bodies");
    assert!(tracks >= 380, "only {tracks} tracks");
    assert!(events >= 5_800, "only {events} events");
}
