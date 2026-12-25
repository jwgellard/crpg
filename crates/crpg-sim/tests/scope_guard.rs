//! T184e: the A2.6 scope destructures and the source guard that keeps them
//! wildcard-free (ADR-0039 A2.6, AT11; tasks/T184.md E-1, E-3).

use std::fs;
use std::path::Path;

fn source(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(name);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
}

/// Where `needle` opens a statement: only whitespace before it on its line, so
/// a commented-out destructure counts as one that disappeared (E-3).
fn occurrences(text: &str, needle: &str) -> Vec<usize> {
    text.match_indices(needle)
        .map(|(index, _)| index)
        .filter(|&index| {
            let line = text[..index].rfind('\n').map_or(0, |newline| newline + 1);
            text[line..index].chars().all(char::is_whitespace)
        })
        .collect()
}

/// Whether `line` declares `fn name`: not a comment, and not a longer name.
fn declares(line: &str, name: &str) -> bool {
    let needle = format!("fn {name}");
    !line.trim_start().starts_with("//")
        && line
            .split_once(&needle)
            .is_some_and(|(_, rest)| rest.starts_with(['(', '<']))
}

fn struct_fields(text: &str, name: &str) -> Vec<String> {
    let header = format!("pub struct {name} {{");
    let mut fields = Vec::new();
    let mut started = false;
    for line in text.lines() {
        if !started {
            if line == header {
                started = true;
            }
            continue;
        }
        if line == "}" {
            break;
        }
        let trimmed = line.trim();
        if trimmed.starts_with("//") || trimmed.starts_with("#[") {
            continue;
        }
        let Some((ident, rest)) = trimmed.split_once(": ") else {
            continue;
        };
        if ident.is_empty()
            || !ident.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            || !rest.ends_with(',')
            || rest.len() == 1
        {
            continue;
        }
        fields.push(ident.to_owned());
    }
    fields
}

fn world_destructures(text: &str, fields: &[String]) {
    let starts = occurrences(text, "let World {");
    assert_eq!(
        starts.len(),
        3,
        "src/world.rs must hold exactly three `let World {{` destructures"
    );
    for start in starts {
        let rest = &text[start..];
        let end = rest
            .find("} = self;")
            .expect("a World destructure ends with `} = self;`");
        let destructure = &rest[..end];
        assert!(
            !destructure.contains(".."),
            "a World destructure must not contain `..`: {destructure}"
        );
        for field in fields {
            assert!(
                destructure.contains(&format!("{field},"))
                    || destructure.contains(&format!("{field}: _,")),
                "a World destructure does not name `{field}`: {destructure}"
            );
        }
    }
}

fn names_field(text: &str, field: &str) -> bool {
    let mut rest = text;
    while let Some(index) = rest.find(field) {
        let before_ok = rest[..index]
            .chars()
            .next_back()
            .is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_'));
        let after = &rest[index + field.len()..];
        let after_ok = after
            .chars()
            .next()
            .is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_'));
        if before_ok && after_ok {
            return true;
        }
        rest = after;
    }
    false
}

fn campaign_destructures(text: &str, fields: &[String]) {
    let starts = occurrences(text, "let CampaignState {");
    assert_eq!(
        starts.len(),
        4,
        "src/campaign.rs must hold exactly four `let CampaignState {{` destructures"
    );
    for start in starts {
        let rest = &text[start..];
        let end = rest
            .find("} =")
            .expect("a CampaignState destructure ends with `} =`");
        let destructure = &rest[..end];
        assert!(
            !destructure.contains(".."),
            "a CampaignState destructure must not contain `..`: {destructure}"
        );
        for field in fields {
            assert!(
                names_field(destructure, field) || destructure.contains(&format!("{field}: _")),
                "a CampaignState destructure does not name `{field}`: {destructure}"
            );
        }
    }
}

fn function_body(text: &str, name: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let needle = format!("fn {name}");
    let start = lines
        .iter()
        .position(|line| declares(line, name))
        .unwrap_or_else(|| panic!("no `{needle}` line"));
    let end = lines[start..]
        .iter()
        .position(|line| *line == "    }")
        .map(|offset| start + offset)
        .unwrap_or_else(|| panic!("`{needle}` has no closing `    }}` line"));
    lines[start..=end].join("\n")
}

fn top_level_function(text: &str, name: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let needle = format!("fn {name}");
    let start = lines
        .iter()
        .position(|line| declares(line, name))
        .unwrap_or_else(|| panic!("no `{needle}` line"));
    let end = lines[start..]
        .iter()
        .position(|line| *line == "}")
        .map(|offset| start + offset)
        .unwrap_or_else(|| panic!("`{needle}` has no closing `}}` line"));
    lines[start..=end].join("\n")
}

#[test]
fn at11_every_field_is_named_with_no_wildcard() {
    let world = source("world.rs");
    let campaign = source("campaign.rs");
    let area = source("area.rs");

    let world_fields = struct_fields(&world, "World");
    assert_eq!(world_fields.len(), 16, "World declares 16 fields");
    assert_eq!(world_fields.first().map(String::as_str), Some("entities"));
    assert_eq!(world_fields.last().map(String::as_str), Some("quests"));

    let state_fields = struct_fields(&campaign, "CampaignState");
    assert_eq!(state_fields, ["variables"]);

    world_destructures(&world, &world_fields);
    campaign_destructures(&campaign, &state_fields);

    for name in ["is_empty", "store_differs", "script_only_change", "travel"] {
        let body = function_body(&campaign, name);
        assert_eq!(
            occurrences(&body, "let CampaignState {").len(),
            1,
            "fn {name} must destructure CampaignState exactly once"
        );
    }

    let batch = function_body(&campaign, "run_script");
    assert_eq!(
        batch.matches(".script_only_change(").count(),
        1,
        "Campaign::run_script must judge the staged campaign state exactly once"
    );

    let preflight = top_level_function(&area, "preflight");
    assert_eq!(
        preflight.matches("source.transfer_holds(entity)").count(),
        1,
        "fn preflight must call `source.transfer_holds(entity)` exactly once"
    );
}
