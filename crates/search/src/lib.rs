//! ⌘K palette aggregation (nucleo fuzzy matching). Issue 1 provides the Actions
//! and Projects providers; Issue 3 adds Papers/Highlights/Notes/Manuscript via
//! the `PaletteProvider` trait.

pub mod model;
pub mod palette;
pub mod providers;

pub use model::*;
pub use palette::{
    Candidate, PaletteProvider, SectionResults, StaticProvider, merge, search, search_limited, section_rank,
};
pub use providers::{ACTION_PREFIX, ACTIONS, PROJECT_PREFIX, actions_provider, projects_provider};

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn finds_actions_with_indices() {
        let actions = actions_provider();
        let r = search("new proj", &[&actions]);
        assert_eq!(r.items[0].id, "action:project.new");
        assert_eq!(r.items[0].shortcut, None, "shortcut hints come from the UI map");
        assert!(!r.items[0].matches.is_empty());
        // Indices point at matched characters of the title.
        let title: Vec<char> = r.items[0].title.chars().collect();
        assert!(r.items[0].matches.iter().all(|&i| (i as usize) < title.len()));
        assert_eq!(title[r.items[0].matches[0] as usize].to_ascii_lowercase(), 'n');

        let r = search("settings", &[&actions]);
        assert_eq!(r.items[0].id, "action:settings.open");
        // Keyword match ("preferences" → Settings) without highlight.
        let r = search("preferences", &[&actions]);
        assert_eq!(r.items[0].id, "action:settings.open");
        assert!(r.items[0].matches.is_empty());
    }

    #[test]
    fn action_ids_match_menu_ids() {
        // Must stay in sync with crates/app/src/menu.rs (go.templates is palette-only).
        for id in [
            "project.new",
            "go.all-projects",
            "settings.open",
            "project.settings",
            "go.library",
            "go.export",
            "version.save",
            "history.compare-last",
            "history.restore",
            "backup.now",
            "help.shortcuts",
            "help.typst-basics",
            "help.latex-basics",
            "help.report-bug",
            "help.discussions",
            "app.about",
            "block.insert",
            "block.save",
        ] {
            assert!(ACTIONS.iter().any(|a| a.0 == id), "{id}");
        }
    }

    #[test]
    fn keyboard_shortcuts_sheet_is_searchable() {
        let actions = actions_provider();
        // Typing "short" or "keys" must find Help › Keyboard Shortcuts (owner review).
        for q in ["short", "keys", "keyboard"] {
            let r = search(q, &[&actions]);
            assert!(r.items.iter().any(|i| i.id == "action:help.shortcuts"), "{q}");
        }
        let item = search("short", &[&actions])
            .items
            .into_iter()
            .find(|i| i.id == "action:help.shortcuts")
            .expect("shortcuts item");
        assert_eq!(item.shortcut, None, "shortcut hints come from the UI map");
    }

    #[test]
    fn document_settings_is_found_by_old_and_new_names() {
        let actions = actions_provider();
        for q in ["document settings", "document parts", "front matter"] {
            let r = search(q, &[&actions]);
            assert_eq!(r.items[0].id, "action:go.frontmatter", "{q}");
            assert_eq!(r.items[0].title, "Go to Document Settings…");
        }
        assert!(!ACTIONS.iter().any(|a| a.1.contains("Front Matter")));
    }

    #[test]
    fn empty_query_lists_sections() {
        let actions = actions_provider();
        let r = search("", &[&actions]);
        assert_eq!(r.items.len(), palette::EMPTY_QUERY_PER_SECTION);
        assert_eq!(r.total as usize, ACTIONS.len());
        assert_eq!(r.items[0].id, "action:project.new");
    }

    #[test]
    fn merge_orders_sections_and_counts_all() {
        let item = |id: &str, section| PaletteItem {
            id: id.into(),
            section,
            title: id.into(),
            subtitle: None,
            icon: None,
            shortcut: None,
            matches: vec![],
            score: 0,
            extra: None,
        };
        let sec = |section, ids: &[&str], total| SectionResults {
            section,
            items: ids.iter().map(|i| item(i, section)).collect(),
            total,
        };
        let sections = vec![
            sec(PaletteSection::Actions, &["action:a"], 1),
            sec(PaletteSection::Manuscript, &["m1", "m2", "m3", "m4"], 6),
            sec(PaletteSection::Papers, &["paper:p/x"], 2),
        ];
        let r = merge("q", None, sections.clone(), 3, None);
        let ids: Vec<_> = r.items.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, ["paper:p/x", "m1", "m2", "m3", "action:a"]);
        assert_eq!(r.total, 9);
        // The exact cite-key hit's section goes first.
        let sections = vec![
            sec(PaletteSection::Projects, &["project:1"], 1),
            sec(PaletteSection::Highlights, &["h1"], 1),
            sec(PaletteSection::Papers, &["paper:p/x"], 1),
        ];
        let r = merge("x", None, sections.clone(), 3, Some("h1"));
        assert_eq!(r.items[0].id, "h1");
    }

    #[test]
    fn limited_search_counts_everything() {
        let actions = actions_provider();
        let r = search_limited("go", &[&actions], 3);
        assert_eq!(r.items.len(), 3);
        assert!(r.total > 3);
        assert!(search_limited("go", &[&actions], 0).items.is_empty());
    }

    #[test]
    fn keystroke_under_one_frame_for_10k_items() {
        let words = ["retrieval", "dense", "sparse", "neural", "ranking", "legal", "survey", "thesis", "notes", "rag"];
        let items: Vec<Candidate> = (0..10_000)
            .map(|i| {
                let t = format!("{} {} {} #{i}", words[i % 10], words[(i / 10) % 10], words[(i / 100) % 10]);
                Candidate::new(format!("x:{i}"), PaletteSection::Projects, t).keywords("extra keyword text")
            })
            .collect();
        let big = StaticProvider::new(PaletteSection::Projects, items);
        let actions = actions_provider();
        let providers: [&dyn PaletteProvider; 2] = [&big, &actions];
        // Warm up, then take the worst of several keystrokes.
        search("r", &providers);
        let mut worst = Duration::ZERO;
        for q in ["r", "re", "ret", "retr", "dense rank", "neural legal", "zzzz", "s"] {
            // The best of three: a pause of a busy machine is not the search's time.
            let best = (0..3)
                .map(|_| {
                    let t = Instant::now();
                    let r = search(q, &providers);
                    let took = t.elapsed();
                    assert!(r.items.len() <= palette::MAX_RESULTS);
                    took
                })
                .min()
                .unwrap();
            worst = worst.max(best);
        }
        eprintln!("palette: worst keystroke over 10k items = {worst:?}");
        assert!(worst < Duration::from_millis(16), "palette search took {worst:?}");
    }
}
