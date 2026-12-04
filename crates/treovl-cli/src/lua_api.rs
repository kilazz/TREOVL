//! Search the imported TowerHeart catalogue of Overlord I script functions.
//! The pages are embedded so `thcli lua-api` works without the docs folder.

static PAGES: &[(&str, &str)] = &[
    (
        "functions.md",
        include_str!("../../../docs/towerheart/guide/functions.md"),
    ),
    (
        "functions-trigger.md",
        include_str!("../../../docs/towerheart/guide/functions-trigger.md"),
    ),
    (
        "functions-entities.md",
        include_str!("../../../docs/towerheart/guide/functions-entities.md"),
    ),
    (
        "functions-characters.md",
        include_str!("../../../docs/towerheart/guide/functions-characters.md"),
    ),
    (
        "functions-movement.md",
        include_str!("../../../docs/towerheart/guide/functions-movement.md"),
    ),
    (
        "functions-spawn.md",
        include_str!("../../../docs/towerheart/guide/functions-spawn.md"),
    ),
    (
        "functions-world.md",
        include_str!("../../../docs/towerheart/guide/functions-world.md"),
    ),
    (
        "functions-quests.md",
        include_str!("../../../docs/towerheart/guide/functions-quests.md"),
    ),
    (
        "functions-variables.md",
        include_str!("../../../docs/towerheart/guide/functions-variables.md"),
    ),
    (
        "functions-cutscenes.md",
        include_str!("../../../docs/towerheart/guide/functions-cutscenes.md"),
    ),
    (
        "functions-messages.md",
        include_str!("../../../docs/towerheart/guide/functions-messages.md"),
    ),
    (
        "functions-player.md",
        include_str!("../../../docs/towerheart/guide/functions-player.md"),
    ),
    (
        "functions-minions.md",
        include_str!("../../../docs/towerheart/guide/functions-minions.md"),
    ),
    (
        "functions-tower.md",
        include_str!("../../../docs/towerheart/guide/functions-tower.md"),
    ),
    (
        "functions-sound.md",
        include_str!("../../../docs/towerheart/guide/functions-sound.md"),
    ),
    (
        "functions-time.md",
        include_str!("../../../docs/towerheart/guide/functions-time.md"),
    ),
    (
        "functions-debug.md",
        include_str!("../../../docs/towerheart/guide/functions-debug.md"),
    ),
    (
        "functions-lua.md",
        include_str!("../../../docs/towerheart/guide/functions-lua.md"),
    ),
    (
        "functions-missing.md",
        include_str!("../../../docs/towerheart/guide/functions-missing.md"),
    ),
    (
        "functions-running.md",
        include_str!("../../../docs/towerheart/guide/functions-running.md"),
    ),
    (
        "functions-language.md",
        include_str!("../../../docs/towerheart/guide/functions-language.md"),
    ),
    (
        "functions-uncalled.md",
        include_str!("../../../docs/towerheart/guide/functions-uncalled.md"),
    ),
];

/// Return the matching `### Function` sections, with their source page name.
pub fn search(query: &str, all: bool) -> Vec<(String, String)> {
    let needle = query.to_ascii_lowercase();
    let mut matches = Vec::new();
    let mut limit = if all { usize::MAX } else { 8 };
    for (page, text) in PAGES {
        let lines: Vec<&str> = text.lines().collect();
        let mut i = 0;
        while i < lines.len() && limit > 0 {
            let line = lines[i];
            if !line.starts_with("### ") {
                i += 1;
                continue;
            }
            let heading = line[4..].trim();
            if !heading.to_ascii_lowercase().contains(&needle) {
                i += 1;
                continue;
            }
            let start = i;
            i += 1;
            while i < lines.len() && !lines[i].starts_with("### ") && !lines[i].starts_with("## ") {
                i += 1;
            }
            let section = lines[start..i].join("\n");
            matches.push(((*page).to_string(), section));
            limit -= 1;
        }
    }
    matches
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_known_function() {
        let hits = search("Enable", true);
        assert!(!hits.is_empty());
        assert!(
            hits.iter()
                .any(|(_, section)| section.contains("Enable(name)"))
        );
    }

    #[test]
    fn unknown_name_returns_no_sections() {
        assert!(search("NoSuchOverlordFunction_12345", true).is_empty());
    }
}
