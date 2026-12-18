//! T103e `tests/intent_recipes.rs`: the `create` operation, every C5 recipe
//! (B-K1–B-K10, K3, R4(f), R10). The valid fixture with `fresh(100)` unless a
//! case names `combat_basic`.

mod support;

use std::collections::BTreeMap;

use crpg_core::{Fx16_16, Ulid};
use crpg_data::{
    canonical_json, parse_json, Area, Bounds, Creature, DataValue, DiagnosticCode, Dialogue,
    DialogueBody, DialogueNode, Document, Effect, EffectAimWire, EffectModifierWire, EffectOpWire,
    EffectTargetWire, Faction, Item, JsonValue, OutcomeBandWire, OutcomeTable, OutcomeWire,
    PlacementsDocument, PolicyWire, Prop, Quest, QuestState, QuestTransition, SourcePath,
    ValueType, VarDecl, VariableScope, VariablesDocument, World,
};
use crpg_edit::{
    apply_ops, compile, CampaignDocument, CreateOp, DeleteOp, EditCommand, EditTarget, Op, OpCode,
    OpError, OpReceipt, PlaceOp, Ref,
};
use support::*;

/// `fresh(100)`.
fn fresh_ids() -> impl Iterator<Item = Ulid> {
    (100_u128..).map(id)
}

fn r(text: &str) -> Ref {
    Ref::parse(text).expect("a reference")
}

fn quoted(text: &str) -> Vec<u8> {
    format!(
        "\"{text}\"
"
    )
    .into_bytes()
}

fn json_bytes(text: &str) -> Vec<u8> {
    canonical_json(&parse_json(text.as_bytes()).expect("json")).expect("canonical")
}

fn create(kind: &str) -> CreateOp {
    CreateOp {
        kind: kind.to_owned(),
        handle: None,
        slug: None,
        name: None,
        parent: None,
        set: BTreeMap::new(),
        rules: None,
        from: None,
        with: Vec::new(),
        speaker: None,
        text: None,
        after: None,
        next: None,
        style: None,
        terminal: None,
        value_type: None,
        value: None,
    }
}

/// `create <kind> [as handle] [slug slug]`.
fn made(kind: &str, handle: Option<&str>, slug: Option<&str>) -> CreateOp {
    let mut op = create(kind);
    op.handle = handle.map(str::to_owned);
    op.slug = slug.map(str::to_owned);
    op
}

fn compiled(doc: &CampaignDocument, ops: &[Op]) -> crpg_edit::Compiled {
    let before = snapshot(doc);
    let mut fresh = fresh_ids();
    let out = compile(doc, ops, &mut fresh).expect("compiles");
    assert_unchanged(&before, doc);
    out
}

fn commands(doc: &CampaignDocument, ops: &[Op]) -> Vec<EditCommand> {
    compiled(doc, ops).commands
}

/// Applies `ops`; the document changes.
fn applied(doc: &mut CampaignDocument, ops: &[Op]) -> OpReceipt {
    let mut fresh = fresh_ids();
    apply_ops(doc, ops, &mut fresh).expect("applies")
}

/// The `OpError` of an apply that must refuse; the document is unchanged.
fn refused(doc: &CampaignDocument, ops: &[Op]) -> OpError {
    let mut copy = doc.clone();
    let before = snapshot(&copy);
    let mut fresh = fresh_ids();
    let error = apply_ops(&mut copy, ops, &mut fresh).expect_err("must refuse");
    assert_unchanged(&before, &copy);
    error
}

fn document(doc: &CampaignDocument, path: &str) -> Document {
    doc.campaign().documents[&sp(path)].clone()
}

fn locale_set(key: &str, text: &str) -> EditCommand {
    EditCommand::SetValue {
        target: EditTarget::Document(sp("locale/en.json")),
        pointer: format!("/strings/{key}"),
        value: quoted(text),
    }
}

fn fx(n: i32) -> Fx16_16 {
    Fx16_16::from_raw(n)
}

/// The fourteen combat_basic documents, embedded read-only.
fn combat_basic_files() -> BTreeMap<SourcePath, Vec<u8>> {
    const FILES: [(&str, &[u8]); 14] = [
        (
            "abilities/strike.json",
            include_bytes!("../../../campaigns/fixtures/combat_basic/abilities/strike.json"),
        ),
        (
            "areas/start/area.json",
            include_bytes!("../../../campaigns/fixtures/combat_basic/areas/start/area.json"),
        ),
        (
            "areas/start/placements.json",
            include_bytes!("../../../campaigns/fixtures/combat_basic/areas/start/placements.json"),
        ),
        (
            "assets/assets.lock",
            include_bytes!("../../../campaigns/fixtures/combat_basic/assets/assets.lock"),
        ),
        (
            "campaign.json",
            include_bytes!("../../../campaigns/fixtures/combat_basic/campaign.json"),
        ),
        (
            "campaign.lock",
            include_bytes!("../../../campaigns/fixtures/combat_basic/campaign.lock"),
        ),
        (
            "creatures/goblin.json",
            include_bytes!("../../../campaigns/fixtures/combat_basic/creatures/goblin.json"),
        ),
        (
            "creatures/hero.json",
            include_bytes!("../../../campaigns/fixtures/combat_basic/creatures/hero.json"),
        ),
        (
            "encounters/first-blood.json",
            include_bytes!("../../../campaigns/fixtures/combat_basic/encounters/first-blood.json"),
        ),
        (
            "locale/en.json",
            include_bytes!("../../../campaigns/fixtures/combat_basic/locale/en.json"),
        ),
        (
            "outcome_tables/roll-under.json",
            include_bytes!(
                "../../../campaigns/fixtures/combat_basic/outcome_tables/roll-under.json"
            ),
        ),
        (
            "rulesets/minimal-d6.json",
            include_bytes!("../../../campaigns/fixtures/combat_basic/rulesets/minimal-d6.json"),
        ),
        (
            "variables/campaign_state.json",
            include_bytes!(
                "../../../campaigns/fixtures/combat_basic/variables/campaign_state.json"
            ),
        ),
        (
            "worlds/world.json",
            include_bytes!("../../../campaigns/fixtures/combat_basic/worlds/world.json"),
        ),
    ];
    FILES
        .iter()
        .map(|(path, bytes)| (sp(path), bytes.to_vec()))
        .collect()
}

#[test]
fn ids_and_handles() {
    // U-T103-3: ids are drawn in operation order, then B-ID's order.
    let doc = open();
    let place = PlaceOp {
        what: r("@goblin"),
        area: r("area:start"),
        at: ["1".to_owned(), "0".to_owned(), "0".to_owned()],
        rotation: None,
        scale: None,
        handle: Some("spot".to_owned()),
        slug: None,
        name: None,
        tags: Vec::new(),
    };
    let ops = vec![
        Op::Create(made("creature", Some("goblin"), Some("goblin"))),
        Op::Create(made("item", Some("sword"), Some("sword"))),
        Op::Place(place),
        Op::Create(made("quest", Some("main"), Some("main"))),
    ];
    let out = compiled(&doc, &ops);
    let expected: BTreeMap<String, Ulid> = [
        ("goblin", 100),
        ("main", 103),
        ("main.completed", 105),
        ("main.started", 104),
        ("spot", 102),
        ("sword", 101),
    ]
    .iter()
    .map(|(name, n)| ((*name).to_owned(), id(*n)))
    .collect();
    assert_eq!(out.handles, expected);
    assert_eq!(
        compiled(&doc, &ops),
        out,
        "compile is a function of its inputs"
    );

    // Five ids run out at the quest, the fourth operation.
    let mut short = (100_u128..105).map(id);
    let error = compile(&doc, &ops, &mut short).expect_err("ids run out");
    assert_eq!(error.code, OpCode::IdsExhausted);
    assert_eq!(error.op, 3);
    assert_eq!(error.pointer, "/ops/3");
    assert_eq!(error.message, "the caller supplied no more new ids");
    assert_eq!(
        error.hint.as_deref(),
        Some("pass more new ids: each created object takes one")
    );
    // No ids at all.
    let mut none = std::iter::empty::<Ulid>();
    let error = compile(&doc, &ops[..1], &mut none).expect_err("no ids");
    assert_eq!((error.op, error.pointer.as_str()), (0, "/ops/0"));

    // A handle is bound once per list.
    let error = refused(
        &doc,
        &[
            Op::Create(made("creature", Some("g"), None)),
            Op::Create(made("item", Some("g"), None)),
        ],
    );
    assert_eq!(error.code, OpCode::HandleReused);
    assert_eq!(error.op, 1);
    assert_eq!(error.pointer, "/ops/1/as");
    assert_eq!(error.message, "@g is already bound in this list");
    assert_eq!(error.hint.as_deref(), Some("create with another as name"));

    // A handle is a short name.
    let error = refused(
        &doc,
        &[Op::Create(made("creature", Some("Bad Name"), None))],
    );
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/0/as");
    assert_eq!(
        error.message,
        "as is not a short name: lowercase letters, digits and single hyphens"
    );
    assert_eq!(
        error.hint.as_deref(),
        Some("create with an as name of lowercase letters, digits and single hyphens")
    );

    // The other B-ID orders.
    let mut quest = made("quest", Some("o"), Some("o"));
    quest.style = Some("offered".to_owned());
    let out = compiled(&doc, &[Op::Create(quest)]);
    let expected: BTreeMap<String, Ulid> = [
        ("o", 100),
        ("o.offered", 101),
        ("o.accepted", 102),
        ("o.ready", 103),
        ("o.completed", 104),
        ("o.declined", 105),
    ]
    .iter()
    .map(|(name, n)| ((*name).to_owned(), id(*n)))
    .collect();
    assert_eq!(out.handles, expected);

    let mut copy = open();
    let receipt = applied(
        &mut copy,
        &[Op::Create(made("effect", Some("e"), Some("e")))],
    );
    assert_eq!(receipt.handles.get("e"), Some(&id(100)));
    let Document::Effect(effect) = document(&copy, "effects/e.json") else {
        panic!("an effect");
    };
    assert_eq!(effect.modifiers[0].id, id(101));
}

#[test]
fn creature() {
    let doc = open();
    let mut op = made("creature", None, Some("goblin"));
    op.name = Some("Goblin".to_owned());
    op.set
        .insert("/stats/health".to_owned(), JsonValue::Integer(6));
    op.set
        .insert("/stats/might".to_owned(), JsonValue::Integer(4));
    let ops = [Op::Create(op)];
    assert_eq!(
        commands(&doc, &ops),
        vec![
            EditCommand::CreateDocument {
                path: sp("creatures/goblin.json"),
                document: Document::Creature(Creature {
                    id: id(100),
                    slug: "goblin".to_owned(),
                    name: "creature.goblin".to_owned(),
                    note: None,
                    stats: BTreeMap::new(),
                    tags: Vec::new(),
                    faction: None,
                    inventory: Vec::new(),
                    model: None,
                }),
            },
            locale_set("creature.goblin", "Goblin"),
            EditCommand::SetValue {
                target: EditTarget::Object(id(100)),
                pointer: "/stats/health".to_owned(),
                value: b"393216\n".to_vec(),
            },
            EditCommand::SetValue {
                target: EditTarget::Object(id(100)),
                pointer: "/stats/might".to_owned(),
                value: b"262144\n".to_vec(),
            },
        ]
    );
    let mut copy = open();
    assert_eq!(applied(&mut copy, &ops).receipt.diagnostics, vec![]);

    // With a ruleset the placeholders are the required stats (Reading 15).
    let rules = CampaignDocument::open(load(&combat_basic_files())).expect("combat_basic opens");
    let mut copy = rules.clone();
    applied(
        &mut copy,
        &[Op::Create(made("creature", None, Some("elder")))],
    );
    let Document::Creature(elder) = document(&copy, "creatures/elder.json") else {
        panic!("a creature");
    };
    let expected: BTreeMap<String, Fx16_16> = ["guile", "health", "might", "resolve"]
        .iter()
        .map(|name| ((*name).to_owned(), fx(65_536)))
        .collect();
    assert_eq!(elder.stats, expected);

    // An unknown kind.
    let error = refused(&doc, &[Op::Create(create("dragon"))]);
    assert_eq!(error.code, OpCode::UnknownKind);
    assert_eq!(error.pointer, "/ops/0/kind");
    assert_eq!(error.message, "unknown kind dragon");
    assert_eq!(
        error.hint.as_deref(),
        Some("create with kind one of: ability, area, creature, dialogue, dialogue-choice, dialogue-end, dialogue-line, effect, encounter, faction, item, outcome-table, prop, quest, quest-state, ruleset, variable, world")
    );

    // A failing `set` entry is reported at its own pointer (Reading 8).
    let mut bad = made("creature", None, Some("goblin"));
    bad.set.insert("/stat".to_owned(), JsonValue::Integer(1));
    let error = refused(&doc, &[Op::Create(bad)]);
    assert_eq!(error.code, OpCode::UnknownField);
    assert_eq!(error.pointer, "/ops/0/set/~1stat");

    let mut bad = made("creature", None, Some("goblin"));
    bad.set.insert(
        "/stats/health".to_owned(),
        JsonValue::Text("0.1".to_owned()),
    );
    let error = refused(&doc, &[Op::Create(bad)]);
    assert_eq!(error.code, OpCode::BadUnit);
    assert_eq!(error.pointer, "/ops/0/set/~1stats~1health");

    let mut bad = made("area", None, Some("cave"));
    bad.set.insert(
        "/bounds".to_owned(),
        parse_json(br#"{"min":[0,0,0],"max":[1,1,1],"extra":1}"#).expect("json"),
    );
    let error = refused(&doc, &[Op::Create(bad)]);
    assert_eq!(error.code, OpCode::UnknownField);
    assert_eq!(error.pointer, "/ops/0/set/~1bounds/extra");

    // A member the kind does not take.
    let mut extra = made("creature", None, Some("goblin"));
    extra.parent = Some(r("world:world"));
    let error = refused(&doc, &[Op::Create(extra)]);
    assert_eq!(error.code, OpCode::UnknownField);
    assert_eq!(error.pointer, "/ops/0/parent");
    assert_eq!(error.message, "create has no member parent");
    assert_eq!(
        error.hint.as_deref(),
        Some("create with one of its members: kind, as, slug, name, rules or set")
    );

    // An explicit slug is never a duplicate; an invalid one is refused.
    let error = refused(
        &doc,
        &[Op::Create(made("creature", None, Some("creature")))],
    );
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/0/slug");
    let error = refused(&doc, &[Op::Create(made("creature", None, Some("Not Ok")))]);
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/0/slug");

    // A name key already in a locale gets `-2`.
    let mut taken = open();
    taken
        .apply(locale_set("creature.goblin", "Old"))
        .expect("the key is taken");
    let all = commands(
        &taken,
        &[Op::Create(made("creature", None, Some("goblin")))],
    );
    let EditCommand::CreateDocument {
        document: Document::Creature(creature),
        ..
    } = &all[0]
    else {
        panic!("a creature");
    };
    assert_eq!(creature.name, "creature.goblin-2");
    assert_eq!(all[1], locale_set("creature.goblin-2", "goblin"));
}

#[test]
fn plain_kinds() {
    // B-K1, B-K8: one document each, no new diagnostic.
    let mut doc = open();
    let ops = [
        Op::Create(made("world", None, Some("w2"))),
        Op::Create(made("item", None, Some("sword"))),
        Op::Create(made("prop", None, Some("barrel"))),
        Op::Create(made("faction", None, Some("goblins"))),
        Op::Create(made("outcome-table", None, Some("coin"))),
        Op::Create(made("effect", None, Some("focus2"))),
    ];
    let receipt = applied(&mut doc, &ops);
    assert_eq!(receipt.receipt.diagnostics, vec![]);
    assert_eq!(
        document(&doc, "worlds/w2.json"),
        Document::World(World {
            id: id(100),
            slug: "w2".to_owned(),
            name: "world.w2".to_owned(),
            note: None,
            areas: Vec::new(),
            variables: Vec::new(),
        })
    );
    assert_eq!(
        document(&doc, "items/sword.json"),
        Document::Item(Item {
            id: id(101),
            slug: "sword".to_owned(),
            name: "item.sword".to_owned(),
            note: None,
            stats: BTreeMap::new(),
            tags: Vec::new(),
            model: None,
        })
    );
    assert_eq!(
        document(&doc, "props/barrel.json"),
        Document::Prop(Prop {
            id: id(102),
            slug: "barrel".to_owned(),
            name: "prop.barrel".to_owned(),
            note: None,
            tags: Vec::new(),
            model: None,
        })
    );
    assert_eq!(
        document(&doc, "factions/goblins.json"),
        Document::Faction(Faction {
            id: id(103),
            slug: "goblins".to_owned(),
            name: "faction.goblins".to_owned(),
            note: None,
            relations: Vec::new(),
        })
    );
    assert_eq!(
        document(&doc, "outcome_tables/coin.json"),
        Document::OutcomeTable(OutcomeTable {
            id: id(104),
            slug: "coin".to_owned(),
            name: "outcome_table.coin".to_owned(),
            note: None,
            bands: vec![
                OutcomeBandWire {
                    min_margin: i64::MIN,
                    outcome: OutcomeWire::Success,
                },
                OutcomeBandWire {
                    min_margin: 1,
                    outcome: OutcomeWire::Failure,
                },
            ],
            natural_rules: Vec::new(),
        })
    );
    assert_eq!(
        document(&doc, "effects/focus2.json"),
        Document::Effect(Effect {
            id: id(105),
            slug: "focus2".to_owned(),
            name: "effect.focus2".to_owned(),
            note: None,
            aim: EffectAimWire::Slf,
            mod_type: "focus2".to_owned(),
            policy: PolicyWire::StackAll,
            modifiers: vec![EffectModifierWire {
                id: id(106),
                target: EffectTargetWire::Roll,
                op: EffectOpWire::Add,
                value: 0,
                priority: 0,
                name: None,
            }],
            duration_rounds: 1,
            grants: None,
        })
    );
    // The text is the slug when no name is given.
    let Document::Locale(locale) = document(&doc, "locale/en.json") else {
        panic!("a locale");
    };
    assert_eq!(locale.strings["item.sword"], "sword");
}

#[test]
fn area() {
    let doc = open();
    let ops = [Op::Create(made("area", None, Some("cave")))];
    assert_eq!(
        commands(&doc, &ops),
        vec![
            EditCommand::CreateDocument {
                path: sp("areas/cave/area.json"),
                document: Document::Area(Area {
                    id: id(100),
                    slug: "cave".to_owned(),
                    name: "area.cave".to_owned(),
                    note: None,
                    bounds: Bounds {
                        min: [fx(0), fx(0), fx(0)],
                        max: [fx(1_048_576), fx(262_144), fx(1_048_576)],
                    },
                    neighbours: Vec::new(),
                    ambience: None,
                }),
            },
            EditCommand::CreateDocument {
                path: sp("areas/cave/placements.json"),
                document: Document::Placements(PlacementsDocument {
                    area: id(100),
                    placements: Vec::new(),
                    note: None,
                }),
            },
            EditCommand::InsertValue {
                target: EditTarget::Object(id(2)),
                pointer: "/areas/-".to_owned(),
                value: quoted(&id(100).to_string()),
            },
            locale_set("area.cave", "cave"),
        ]
    );
    let mut copy = open();
    assert_eq!(applied(&mut copy, &ops).receipt.diagnostics, vec![]);

    // Explicit slug `start` is taken; an omitted slug is the kind word, then
    // `area-2`.
    let error = refused(&doc, &[Op::Create(made("area", None, Some("start")))]);
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/0/slug");
    let mut copy = open();
    applied(
        &mut copy,
        &[
            Op::Create(made("area", None, None)),
            Op::Create(made("area", None, None)),
        ],
    );
    assert!(copy
        .canonical_files()
        .contains_key(&sp("areas/area/area.json")));
    assert!(copy
        .canonical_files()
        .contains_key(&sp("areas/area-2/area.json")));

    // A second world makes the parent ambiguous; an explicit parent fixes it.
    let mut two = open();
    applied(
        &mut two,
        &[Op::Create(made("world", Some("w2"), Some("w2")))],
    );
    let error = refused(&two, &[Op::Create(made("area", None, Some("cave")))]);
    assert_eq!(error.code, OpCode::AmbiguousRef);
    assert_eq!(error.pointer, "/ops/0/parent");
    assert_eq!(error.message, "the campaign has 2 worlds");
    let mut cave = made("area", None, Some("cave"));
    cave.parent = Some(r("world:w2"));
    let mut later = (200_u128..).map(id);
    apply_ops(&mut two, &[Op::Create(cave)], &mut later).expect("applies");
    let Document::World(world) = document(&two, "worlds/w2.json") else {
        panic!("a world");
    };
    assert_eq!(world.areas.len(), 1);
    // A parent of the wrong kind.
    let mut wrong = made("area", None, Some("cave"));
    wrong.parent = Some(r("creature:creature"));
    let error = refused(&doc, &[Op::Create(wrong)]);
    assert_eq!(error.code, OpCode::WrongRefKind);
    assert_eq!(error.pointer, "/ops/0/parent");
    assert_eq!(
        error.message,
        "creature:creature is of kind creature; expected world"
    );
}

#[test]
fn dialogue_and_quest() {
    let doc = open();
    let mut dialogue = made("dialogue", Some("d"), Some("d"));
    dialogue.speaker = Some(r("placement:spawn"));
    let first = [Op::Create(dialogue.clone())];
    let all = commands(&doc, &first);
    assert_eq!(
        all[0],
        EditCommand::CreateDocument {
            path: sp("dialogue/d.json"),
            document: Document::Dialogue(Dialogue {
                id: id(100),
                slug: "d".to_owned(),
                name: "dialogue.d".to_owned(),
                note: None,
                entry: id(101),
                nodes: vec![
                    DialogueNode {
                        id: id(101),
                        body: DialogueBody::NpcLine {
                            speaker: id(5),
                            text_key: "dialogue_node.d.1".to_owned(),
                            conditions: Vec::new(),
                            on_enter: Vec::new(),
                            next: Some(id(102)),
                        },
                    },
                    DialogueNode {
                        id: id(102),
                        body: DialogueBody::End,
                    },
                ],
            }),
        }
    );
    assert_eq!(all[1], locale_set("dialogue.d", "d"));
    assert_eq!(all[2], locale_set("dialogue_node.d.1", "..."));
    let out = compiled(&doc, &first);
    let names: Vec<&str> = out.handles.keys().map(String::as_str).collect();
    assert_eq!(names, ["d", "d.end", "d.line"]);

    // A choice wired in after the line.
    let mut choice = made("dialogue-choice", Some("c"), None);
    choice.parent = Some(r("@d"));
    choice.after = Some(r("@d.line"));
    let ops = [Op::Create(dialogue.clone()), Op::Create(choice)];
    let all = commands(&doc, &ops);
    let node = DialogueNode {
        id: id(103),
        body: DialogueBody::PlayerChoice {
            text_key: "dialogue_node.d.2".to_owned(),
            conditions: Vec::new(),
            on_select: Vec::new(),
            next: id(102),
        },
    };
    assert_eq!(
        all[3..],
        [
            EditCommand::InsertValue {
                target: EditTarget::Object(id(100)),
                pointer: "/nodes/-".to_owned(),
                value: canonical_json(&node).expect("a node"),
            },
            EditCommand::SetValue {
                target: EditTarget::Object(id(101)),
                pointer: "/body/next".to_owned(),
                value: quoted(&id(103).to_string()),
            },
            locale_set("dialogue_node.d.2", "..."),
        ]
    );
    let mut copy = open();
    assert_eq!(applied(&mut copy, &ops).receipt.diagnostics, vec![]);

    // A line wired in after the line keeps the old continuation.
    let mut line = made("dialogue-line", None, None);
    line.parent = Some(r("@d"));
    line.after = Some(r("@d.line"));
    line.speaker = Some(r("placement:spawn"));
    line.text = Some("Hello".to_owned());
    let mut copy = open();
    let receipt = applied(&mut copy, &[Op::Create(dialogue.clone()), Op::Create(line)]);
    assert_eq!(receipt.receipt.diagnostics, vec![]);
    let Document::Dialogue(stored) = document(&copy, "dialogue/d.json") else {
        panic!("a dialogue");
    };
    assert!(matches!(
        &stored.nodes[2].body,
        DialogueBody::NpcLine { next: Some(next), .. } if *next == id(102)
    ));
    assert!(matches!(
        &stored.nodes[0].body,
        DialogueBody::NpcLine { next: Some(next), .. } if *next == id(103)
    ));
    let Document::Locale(locale) = document(&copy, "locale/en.json") else {
        panic!("a locale");
    };
    assert_eq!(locale.strings["dialogue_node.d.2"], "Hello");

    // An end wired in after the line, once the old end is deleted.
    let mut end = made("dialogue-end", None, None);
    end.parent = Some(r("@d"));
    end.after = Some(r("@d.line"));
    let mut copy = open();
    let receipt = applied(
        &mut copy,
        &[
            Op::Create(dialogue.clone()),
            Op::Delete(DeleteOp {
                what: Some(r("@d.end")),
                asset: None,
                detach: true,
            }),
            Op::Create(end),
        ],
    );
    assert_eq!(receipt.receipt.diagnostics, vec![]);

    // Without `after` a line is a free box: exactly one `unreachable_node`.
    let mut free = made("dialogue-line", None, None);
    free.parent = Some(r("@d"));
    free.speaker = Some(r("placement:spawn"));
    let mut copy = open();
    let receipt = applied(&mut copy, &[Op::Create(dialogue), Op::Create(free)]);
    let codes: Vec<DiagnosticCode> = receipt.receipt.diagnostics.iter().map(|d| d.code).collect();
    assert_eq!(codes, vec![DiagnosticCode::UnreachableNode]);

    // Refusals.
    let error = refused(&doc, &[Op::Create(made("dialogue", None, Some("d")))]);
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/0/speaker");
    assert_eq!(error.message, "create needs speaker");
    let mut wrong_speaker = made("dialogue", None, Some("d"));
    wrong_speaker.speaker = Some(r("area:start"));
    let error = refused(&doc, &[Op::Create(wrong_speaker)]);
    assert_eq!(error.code, OpCode::WrongRefKind);
    assert_eq!(error.pointer, "/ops/0/speaker");
    assert_eq!(
        error.message,
        "area:start is of kind area; expected creature or placement"
    );
    let error = refused(&doc, &[Op::Create(made("dialogue-end", None, None))]);
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.message, "create needs parent or after");

    // A quest of style `offered`.
    let mut quest = made("quest", None, Some("o"));
    quest.style = Some("offered".to_owned());
    let mut copy = open();
    let receipt = applied(&mut copy, &[Op::Create(quest)]);
    assert_eq!(receipt.receipt.diagnostics, vec![]);
    let state = |n: u128, role: &str, terminal: bool, to: &[u128]| QuestState {
        id: id(n),
        name: format!("quest_state.o.{role}"),
        terminal,
        on_enter: Vec::new(),
        transitions: to
            .iter()
            .map(|target| QuestTransition {
                target: id(*target),
                note: None,
            })
            .collect(),
    };
    assert_eq!(
        document(&copy, "quests/o.json"),
        Document::Quest(Quest {
            id: id(100),
            slug: "o".to_owned(),
            name: "quest.o".to_owned(),
            note: None,
            entry: id(101),
            states: vec![
                state(101, "offered", false, &[102, 105]),
                state(102, "accepted", false, &[103]),
                state(103, "ready", false, &[104]),
                state(104, "completed", true, &[]),
                state(105, "declined", true, &[]),
            ],
        })
    );
    let Document::Locale(locale) = document(&copy, "locale/en.json") else {
        panic!("a locale");
    };
    assert_eq!(locale.strings["quest_state.o.ready"], "Ready to hand in");
    assert_eq!(locale.strings["quest_state.o.offered"], "Offered");

    // A simple quest: Started -> Completed (terminal).
    let mut copy = open();
    let receipt = applied(&mut copy, &[Op::Create(made("quest", None, Some("main")))]);
    assert_eq!(receipt.receipt.diagnostics, vec![]);
    let Document::Quest(simple) = document(&copy, "quests/main.json") else {
        panic!("a quest");
    };
    assert_eq!(simple.entry, id(101));
    assert_eq!(simple.states.len(), 2);
    assert!(!simple.states[0].terminal && simple.states[1].terminal);
    assert_eq!(simple.states[0].transitions[0].target, id(102));

    // A quest state, with its default text, and a style that does not exist.
    let mut state = made("quest-state", Some("s"), None);
    state.parent = Some(r("@q"));
    let mut copy = open();
    let receipt = applied(
        &mut copy,
        &[
            Op::Create(made("quest", Some("q"), Some("q"))),
            Op::Create(state),
        ],
    );
    assert_eq!(receipt.receipt.diagnostics, vec![]);
    let Document::Locale(locale) = document(&copy, "locale/en.json") else {
        panic!("a locale");
    };
    assert_eq!(locale.strings["quest_state.q.1"], "State 1");
    let mut grand = made("quest", None, Some("g"));
    grand.style = Some("grand".to_owned());
    let error = refused(&doc, &[Op::Create(grand)]);
    assert_eq!(error.code, OpCode::UnknownKind);
    assert_eq!(error.pointer, "/ops/0/style");
    assert_eq!(error.message, "unknown quest style grand");
    assert_eq!(
        error.hint.as_deref(),
        Some("create with style simple or offered")
    );
    let error = refused(&doc, &[Op::Create(made("quest-state", None, None))]);
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/0/parent");
}

#[test]
fn rules_recipes() {
    let rules = CampaignDocument::open(load(&combat_basic_files())).expect("combat_basic opens");

    // B-K7: the encounter takes the campaign's one ruleset.
    let mut encounter = made("encounter", None, Some("f"));
    encounter.with = vec![r("placement:hero-spawn")];
    let mut copy = rules.clone();
    let receipt = applied(&mut copy, &[Op::Create(encounter)]);
    assert_eq!(receipt.receipt.diagnostics, vec![]);
    let Document::Encounter(stored) = document(&copy, "encounters/f.json") else {
        panic!("an encounter");
    };
    assert_eq!(stored.ruleset, id(18));
    assert_eq!(stored.participants.len(), 1);
    assert_eq!(stored.participants[0].placement, id(14));
    assert_eq!(stored.participants[0].initiative, 0);
    assert_eq!(stored.name, "encounter.f");

    // The same placement twice is refused.
    let mut dup = made("encounter", None, Some("f"));
    dup.with = vec![r("placement:hero-spawn"), r("placement:hero-spawn")];
    let error = refused(&rules, &[Op::Create(dup)]);
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/0/with/1");
    // No participants.
    let error = refused(&rules, &[Op::Create(made("encounter", None, Some("f")))]);
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/0/with");
    // A participant of the wrong kind.
    let mut wrong = made("encounter", None, Some("f"));
    wrong.with = vec![r("creature:hero")];
    let error = refused(&rules, &[Op::Create(wrong)]);
    assert_eq!(error.code, OpCode::WrongRefKind);
    assert_eq!(error.pointer, "/ops/0/with/0");

    // B-K8: an ability is a copy of the first one, listed in the ruleset.
    let mut copy = rules.clone();
    let all = commands(&copy, &[Op::Create(made("ability", None, Some("jab")))]);
    let Document::Ability(mut expected) = document(&copy, "abilities/strike.json") else {
        panic!("an ability");
    };
    expected.id = id(100);
    expected.slug = "jab".to_owned();
    expected.name = "ability.jab".to_owned();
    assert_eq!(
        all[..2],
        [
            EditCommand::CreateDocument {
                path: sp("abilities/jab.json"),
                document: Document::Ability(expected),
            },
            EditCommand::InsertValue {
                target: EditTarget::Object(id(18)),
                pointer: "/abilities/-".to_owned(),
                value: quoted(&id(100).to_string()),
            },
        ]
    );
    let receipt = applied(&mut copy, &[Op::Create(made("ability", None, Some("jab")))]);
    assert_eq!(receipt.receipt.diagnostics, vec![]);

    // K3: a ruleset is a copy of one in the campaign (Reading 16).
    let mut from = made("ruleset", Some("r"), Some("my-rules"));
    from.from = Some(r("ruleset:minimal-d6"));
    let mut copy = rules.clone();
    let before_files: Vec<SourcePath> = copy.canonical_files().keys().cloned().collect();
    let receipt = applied(&mut copy, &[Op::Create(from)]);
    assert_eq!(receipt.receipt.diagnostics, vec![]);
    let created: Vec<String> = copy
        .canonical_files()
        .keys()
        .filter(|path| !before_files.contains(path))
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        created,
        [
            "abilities/my-rules-strike.json",
            "outcome_tables/my-rules-roll-under.json",
            "rulesets/my-rules.json",
        ]
    );
    // B-ID's copy order: ruleset, ability, then table.
    assert_eq!(receipt.handles["r"], id(100));
    let Document::Ruleset(copied) = document(&copy, "rulesets/my-rules.json") else {
        panic!("a ruleset");
    };
    assert_eq!(copied.id, id(100));
    assert_eq!(copied.package.as_str(), "my-rules");
    assert_eq!(copied.abilities, vec![id(101)]);
    let Document::Ability(ability) = document(&copy, "abilities/my-rules-strike.json") else {
        panic!("an ability");
    };
    assert_eq!(ability.id, id(101));
    assert_eq!(ability.outcome_table, id(102));
    assert_eq!(ability.name, "ability.my-rules-strike");
    let Document::OutcomeTable(table) = document(&copy, "outcome_tables/my-rules-roll-under.json")
    else {
        panic!("an outcome table");
    };
    assert_eq!(table.id, id(102));
    // The text is copied from the default locale.
    let Document::Locale(locale) = document(&copy, "locale/en.json") else {
        panic!("a locale");
    };
    assert_eq!(locale.strings["ability.my-rules-strike"], "Strike");
    assert_eq!(
        locale.strings["outcome_table.my-rules-roll-under"],
        "Roll Under"
    );

    // `from` is required and must be a ruleset.
    let error = refused(&rules, &[Op::Create(made("ruleset", None, Some("x")))]);
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/0/from");
    assert_eq!(error.message, "create needs from");
    let mut wrong = made("ruleset", None, Some("x"));
    wrong.from = Some(r("creature:hero"));
    let error = refused(&rules, &[Op::Create(wrong)]);
    assert_eq!(error.code, OpCode::WrongRefKind);
    assert_eq!(error.pointer, "/ops/0/from");

    // On the valid fixture there is no ruleset to use.
    let doc = open();
    let mut encounter = made("encounter", None, Some("f"));
    encounter.with = vec![r("placement:spawn")];
    let error = refused(&doc, &[Op::Create(encounter)]);
    assert_eq!(error.code, OpCode::UnknownRef);
    assert_eq!(error.pointer, "/ops/0/rules");
    assert_eq!(error.message, "the campaign has no ruleset");
    let error = refused(&doc, &[Op::Create(made("ability", None, Some("jab")))]);
    assert_eq!(error.code, OpCode::UnknownRef);
    assert_eq!(error.pointer, "/ops/0/rules");
}

#[test]
fn variable() {
    let doc = open();
    let mut gold = made("variable", None, Some("gold"));
    gold.value_type = Some("integer".to_owned());
    gold.value = Some(JsonValue::Integer(0));
    let ops = [Op::Create(gold.clone())];
    assert_eq!(
        commands(&doc, &ops),
        vec![EditCommand::InsertValue {
            target: EditTarget::Document(sp("variables/campaign_state.json")),
            pointer: "/variables/-".to_owned(),
            value: json_bytes(
                r#"{"default":{"type":"integer","value":0},"name":"gold","scope":"campaign","value_type":"integer"}"#
            ),
        }]
    );
    let mut copy = open();
    let receipt = applied(&mut copy, &ops);
    assert_eq!(receipt.receipt.diagnostics, vec![]);
    assert!(receipt.handles.is_empty(), "variables have no id");

    // Again: a name is unique in the document.
    let error = refused(&copy, &ops);
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/0/slug");

    // A fixed value goes through C6; a bool is plain.
    let mut fixed = made("variable", None, Some("speed"));
    fixed.value_type = Some("fixed".to_owned());
    fixed.value = Some(JsonValue::Text("1.5".to_owned()));
    let mut flag = made("variable", None, Some("met"));
    flag.value_type = Some("bool".to_owned());
    flag.value = Some(JsonValue::Bool(true));
    let mut copy = open();
    let receipt = applied(&mut copy, &[Op::Create(fixed), Op::Create(flag)]);
    assert_eq!(receipt.receipt.diagnostics, vec![]);
    let Document::Variables(variables) = document(&copy, "variables/campaign_state.json") else {
        panic!("variables");
    };
    assert_eq!(
        variables.variables,
        vec![
            VarDecl {
                name: "speed".to_owned(),
                value_type: ValueType::Fixed,
                default: DataValue::Fixed(fx(98_304)),
                scope: VariableScope::Campaign,
                replicated: None,
            },
            VarDecl {
                name: "met".to_owned(),
                value_type: ValueType::Bool,
                default: DataValue::Bool(true),
                scope: VariableScope::Campaign,
                replicated: None,
            },
        ]
    );

    // A type that does not exist, a missing value, an inexact fixed value.
    let mut bad = made("variable", None, Some("x"));
    bad.value_type = Some("list".to_owned());
    bad.value = Some(JsonValue::Integer(1));
    let error = refused(&doc, &[Op::Create(bad)]);
    assert_eq!(error.code, OpCode::UnknownKind);
    assert_eq!(error.pointer, "/ops/0/type");
    assert_eq!(error.message, "unknown variable type list");
    assert_eq!(
        error.hint.as_deref(),
        Some("create with type one of: bool, fixed, integer, object_ref, text, unsigned")
    );
    let mut bad = made("variable", None, Some("x"));
    bad.value_type = Some("integer".to_owned());
    let error = refused(&doc, &[Op::Create(bad)]);
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/0/value");
    assert_eq!(error.message, "create needs value");
    let mut bad = made("variable", None, Some("x"));
    bad.value_type = Some("fixed".to_owned());
    bad.value = Some(JsonValue::Text("0.1".to_owned()));
    let error = refused(&doc, &[Op::Create(bad)]);
    assert_eq!(error.code, OpCode::BadUnit);
    assert_eq!(error.pointer, "/ops/0/value");
    // A variable has no handle.
    let mut named = gold;
    named.handle = Some("g".to_owned());
    let error = refused(&doc, &[Op::Create(named)]);
    assert_eq!(error.code, OpCode::UnknownField);
    assert_eq!(error.pointer, "/ops/0/as");
}

/// The valid fixture without its variables document.
fn without_variables() -> CampaignDocument {
    let mut doc = open();
    doc.apply(EditCommand::DeleteDocument {
        path: sp("variables/campaign_state.json"),
    })
    .expect("the variables document is deleted");
    doc
}

fn variable_of(value_type: &str, value: JsonValue) -> CreateOp {
    let mut op = made("variable", None, Some("v"));
    op.value_type = Some(value_type.to_owned());
    op.value = Some(value);
    op
}

fn declaration(value_type: ValueType, default: DataValue) -> VarDecl {
    VarDecl {
        name: "v".to_owned(),
        value_type,
        default,
        scope: VariableScope::Campaign,
        replicated: None,
    }
}

/// B-K10: with no variables document the recipe creates it (`CreateDocument`
/// of the campaign's variables, one declaration); the `text`, `unsigned` and
/// `object_ref` defaults convert as the contract says, and with the document
/// present the same declaration is inserted.
#[test]
fn variable_creates_the_document_and_converts_each_type() {
    let cases = [
        (
            "integer",
            JsonValue::Integer(-3),
            declaration(ValueType::Integer, DataValue::Integer(-3)),
        ),
        (
            "text",
            JsonValue::Text("hello".to_owned()),
            declaration(ValueType::Text, DataValue::Text("hello".to_owned())),
        ),
        (
            "unsigned",
            JsonValue::Integer(7),
            declaration(ValueType::Unsigned, DataValue::Unsigned(7)),
        ),
        (
            "object_ref",
            JsonValue::Text("placement:spawn".to_owned()),
            declaration(ValueType::ObjectRef, DataValue::ObjectRef(id(5))),
        ),
    ];
    for (word, value, expected) in cases {
        let ops = [Op::Create(variable_of(word, value))];
        assert_eq!(
            commands(&without_variables(), &ops),
            vec![EditCommand::CreateDocument {
                path: sp("variables/campaign_state.json"),
                document: Document::Variables(VariablesDocument {
                    campaign: id(1),
                    variables: vec![expected.clone()],
                    note: None,
                }),
            }],
            "{word} without the document"
        );
        // The document applies, and a second declaration is then inserted.
        let mut bare = without_variables();
        assert_eq!(applied(&mut bare, &ops).receipt.diagnostics, vec![]);
        let mut more = made("variable", None, Some("w"));
        more.value_type = Some("bool".to_owned());
        more.value = Some(JsonValue::Bool(false));
        let after = commands(&bare, &[Op::Create(more)]);
        assert!(
            matches!(
                after.as_slice(),
                [EditCommand::InsertValue { pointer, .. }] if pointer == "/variables/-"
            ),
            "{after:?}"
        );
        // With the document present: the same declaration, inserted.
        let mut present = open();
        applied(&mut present, &ops);
        let Document::Variables(stored) = document(&present, "variables/campaign_state.json")
        else {
            panic!("variables");
        };
        assert_eq!(stored.variables, vec![expected], "{word} with the document");
    }

    // A negative `unsigned` is refused at the value.
    let error = refused(
        &open(),
        &[Op::Create(variable_of("unsigned", JsonValue::Integer(-1)))],
    );
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/0/value");
    // An `object_ref` of the wrong text is refused as a reference (B-F1).
    let error = refused(
        &open(),
        &[Op::Create(variable_of(
            "object_ref",
            JsonValue::Text("placement:nowhere".to_owned()),
        ))],
    );
    assert_eq!(error.code, OpCode::UnknownRef);
    assert_eq!(error.pointer, "/ops/0/value");
}

/// The preamble: "locale writes (key order)". A quest writes its name and its
/// two state names in key order, not in creation order (started before
/// completed).
#[test]
fn locale_writes_are_in_key_order() {
    let all = commands(&open(), &[Op::Create(made("quest", None, Some("x")))]);
    assert_eq!(all.len(), 4);
    assert!(matches!(all[0], EditCommand::CreateDocument { .. }));
    assert_eq!(
        all[1..],
        [
            locale_set("quest.x", "x"),
            locale_set("quest_state.x.completed", "Completed"),
            locale_set("quest_state.x.started", "Started"),
        ]
    );
}

/// B-K9 and B-ID on a ruleset whose one ability has an effect: the effect is
/// copied after the ability and the table, with a fresh id, and the copied
/// ability's `outcome_table` and `effect` name the copies. The fixture is
/// copied in the test; no committed fixture changes.
#[test]
fn ruleset_copy_carries_the_effect() {
    let mut doc = CampaignDocument::open(load(&combat_basic_files())).expect("combat_basic opens");
    applied(
        &mut doc,
        &[Op::Create(made("effect", Some("e"), Some("focus")))],
    );
    // The ability `strike` (id 19) uses the effect (id 100; its modifier 101).
    doc.apply(EditCommand::SetValue {
        target: EditTarget::Object(id(19)),
        pointer: "/effect".to_owned(),
        value: quoted(&id(100).to_string()),
    })
    .expect("the ability uses the effect");

    let mut from = made("ruleset", Some("r"), Some("my-rules"));
    from.from = Some(r("ruleset:minimal-d6"));
    let ops = [Op::Create(from)];
    let mut later = (200_u128..).map(id);
    let out = compile(&doc, &ops, &mut later).expect("compiles");
    // Ids: ruleset, ability, table, effect.
    assert_eq!(out.handles["r"], id(200));

    let Document::Ability(mut ability) = document(&doc, "abilities/strike.json") else {
        panic!("an ability");
    };
    ability.id = id(201);
    ability.slug = "my-rules-strike".to_owned();
    ability.name = "ability.my-rules-strike".to_owned();
    ability.outcome_table = id(202);
    ability.effect = Some(id(203));
    let created: Vec<(SourcePath, Ulid)> = out
        .commands
        .iter()
        .filter_map(|command| match command {
            EditCommand::CreateDocument { path, document } => Some((
                path.clone(),
                match document {
                    Document::Ruleset(d) => d.id,
                    Document::Ability(d) => d.id,
                    Document::OutcomeTable(d) => d.id,
                    Document::Effect(d) => d.id,
                    _ => panic!("an unexpected document"),
                },
            )),
            _ => None,
        })
        .collect();
    assert_eq!(
        created,
        vec![
            (sp("rulesets/my-rules.json"), id(200)),
            (sp("abilities/my-rules-strike.json"), id(201)),
            (sp("outcome_tables/my-rules-roll-under.json"), id(202)),
            (sp("effects/my-rules-focus.json"), id(203)),
        ]
    );
    assert!(out.commands.contains(&EditCommand::CreateDocument {
        path: sp("abilities/my-rules-strike.json"),
        document: Document::Ability(ability),
    }));
    // The effect is copied whole; its modifier id (scoped to its document)
    // is kept.
    assert!(out.commands.contains(&EditCommand::CreateDocument {
        path: sp("effects/my-rules-focus.json"),
        document: Document::Effect(Effect {
            id: id(203),
            slug: "my-rules-focus".to_owned(),
            name: "effect.my-rules-focus".to_owned(),
            note: None,
            aim: EffectAimWire::Slf,
            mod_type: "focus".to_owned(),
            policy: PolicyWire::StackAll,
            modifiers: vec![EffectModifierWire {
                id: id(101),
                target: EffectTargetWire::Roll,
                op: EffectOpWire::Add,
                value: 0,
                priority: 0,
                name: None,
            }],
            duration_rounds: 1,
            grants: None,
        }),
    }));
    // The copied ruleset lists the copied ability.
    let Some(EditCommand::CreateDocument {
        document: Document::Ruleset(ruleset),
        ..
    }) = out.commands.first()
    else {
        panic!("a ruleset first");
    };
    assert_eq!(ruleset.abilities, vec![id(201)]);
    // Locale writes follow the documents, in key order, texts copied from the
    // default locale (the effect's is its slug).
    let texts: Vec<&EditCommand> = out.commands.iter().skip(4).collect();
    assert_eq!(
        texts,
        vec![
            &locale_set("ability.my-rules-strike", "Strike"),
            &locale_set("effect.my-rules-focus", "focus"),
            &locale_set("outcome_table.my-rules-roll-under", "Roll Under"),
            &locale_set("ruleset.my-rules", "my-rules"),
        ]
    );
    // The batch applies, with no new diagnostic.
    let mut copy = doc.clone();
    let mut later = (200_u128..).map(id);
    let receipt = apply_ops(&mut copy, &ops, &mut later).expect("applies");
    assert_eq!(receipt.receipt.diagnostics, vec![]);
}

/// A dialogue `d` (line 101, end 102) from `fresh(100)`.
fn dialogue_d() -> CreateOp {
    let mut dialogue = made("dialogue", Some("d"), Some("d"));
    dialogue.speaker = Some(r("placement:spawn"));
    dialogue
}

fn node_insert(node: &DialogueNode) -> EditCommand {
    EditCommand::InsertValue {
        target: EditTarget::Object(id(100)),
        pointer: "/nodes/-".to_owned(),
        value: canonical_json(node).expect("a node"),
    }
}

/// B-K5: a choice's `next` is `next`, else the old continuation of `after`,
/// else the dialogue's first end; none of them is `bad_value`.
#[test]
fn choice_next_fallbacks() {
    let doc = open();
    let choice_to = |next: u128, key: &str| DialogueNode {
        id: id(103),
        body: DialogueBody::PlayerChoice {
            text_key: key.to_owned(),
            conditions: Vec::new(),
            on_select: Vec::new(),
            next: id(next),
        },
    };

    // No `next`, no `after`: the first end (102).
    let mut bare = made("dialogue-choice", None, None);
    bare.parent = Some(r("@d"));
    let all = commands(&doc, &[Op::Create(dialogue_d()), Op::Create(bare)]);
    assert_eq!(
        all[3..],
        [
            node_insert(&choice_to(102, "dialogue_node.d.2")),
            locale_set("dialogue_node.d.2", "..."),
        ]
    );

    // An explicit `next` wins over the end and over `after`'s old
    // continuation (102).
    let mut explicit = made("dialogue-choice", None, None);
    explicit.parent = Some(r("@d"));
    explicit.after = Some(r("@d.line"));
    explicit.next = Some(r("@d.line"));
    let all = commands(&doc, &[Op::Create(dialogue_d()), Op::Create(explicit)]);
    assert_eq!(
        all[3..],
        [
            node_insert(&choice_to(101, "dialogue_node.d.2")),
            EditCommand::SetValue {
                target: EditTarget::Object(id(101)),
                pointer: "/body/next".to_owned(),
                value: quoted(&id(103).to_string()),
            },
            locale_set("dialogue_node.d.2", "..."),
        ]
    );

    // `after`'s old continuation (a second line whose next is the first line)
    // is used before the end.
    let mut second = made("dialogue-line", Some("l2"), None);
    second.parent = Some(r("@d"));
    second.speaker = Some(r("placement:spawn"));
    second.next = Some(r("@d.line"));
    let mut chained = made("dialogue-choice", None, None);
    chained.parent = Some(r("@d"));
    chained.after = Some(r("@l2"));
    let all = commands(
        &doc,
        &[
            Op::Create(dialogue_d()),
            Op::Create(second),
            Op::Create(chained),
        ],
    );
    let EditCommand::InsertValue { value, .. } = &all[all.len() - 3] else {
        panic!("the choice is inserted");
    };
    let node = DialogueNode {
        id: id(104),
        body: DialogueBody::PlayerChoice {
            text_key: "dialogue_node.d.3".to_owned(),
            conditions: Vec::new(),
            on_select: Vec::new(),
            next: id(101),
        },
    };
    assert_eq!(value, &canonical_json(&node).expect("a node"));

    // No end in the dialogue and nothing else to continue to.
    let mut orphan = made("dialogue-choice", None, None);
    orphan.parent = Some(r("@d"));
    let error = refused(
        &doc,
        &[
            Op::Create(dialogue_d()),
            Op::Delete(DeleteOp {
                what: Some(r("@d.end")),
                asset: None,
                detach: true,
            }),
            Op::Create(orphan),
        ],
    );
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/2/next");
    assert_eq!(
        error.message,
        "the dialogue has no end for the choice to continue to"
    );
    assert_eq!(
        error.hint.as_deref(),
        Some("create with next, a reference to a dialogue node")
    );
}

/// B-K5: `after` must be a line or a choice of the dialogue.
#[test]
fn after_must_be_a_line_or_choice_of_the_dialogue() {
    let doc = open();
    let mut other = made("dialogue", Some("e"), Some("e"));
    other.speaker = Some(r("placement:spawn"));

    // An end is not a line or a choice.
    let mut end = made("dialogue-end", None, None);
    end.parent = Some(r("@d"));
    end.after = Some(r("@d.end"));
    let error = refused(&doc, &[Op::Create(dialogue_d()), Op::Create(end)]);
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/1/after");
    assert_eq!(
        error.message,
        "@d.end is not a line or a choice of that dialogue"
    );
    assert_eq!(
        error.hint.as_deref(),
        Some("create with a line or a choice of the dialogue")
    );

    // A line of another dialogue is not of this one.
    let mut stray = made("dialogue-end", None, None);
    stray.parent = Some(r("@d"));
    stray.after = Some(r("@e.line"));
    let error = refused(
        &doc,
        &[
            Op::Create(dialogue_d()),
            Op::Create(other.clone()),
            Op::Create(stray),
        ],
    );
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/2/after");
    assert_eq!(
        error.message,
        "@e.line is not a line or a choice of that dialogue"
    );

    // A node that is not a node at all.
    let mut wrong = made("dialogue-end", None, None);
    wrong.parent = Some(r("@d"));
    wrong.after = Some(r("creature:creature"));
    let error = refused(&doc, &[Op::Create(dialogue_d()), Op::Create(wrong)]);
    assert_eq!(error.code, OpCode::WrongRefKind);
    assert_eq!(error.pointer, "/ops/1/after");

    // Without `parent`, the dialogue is `after`'s.
    let mut free = made("dialogue-end", None, None);
    free.after = Some(r("@e.line"));
    let all = commands(
        &doc,
        &[
            Op::Create(dialogue_d()),
            Op::Create(other),
            Op::Create(free),
        ],
    );
    // d = 100..102, e = 103..105, the end 106 goes into e.
    let node = DialogueNode {
        id: id(106),
        body: DialogueBody::End,
    };
    assert_eq!(
        all.last(),
        Some(&EditCommand::SetValue {
            target: EditTarget::Object(id(104)),
            pointer: "/body/next".to_owned(),
            value: quoted(&id(106).to_string()),
        })
    );
    assert!(all.contains(&EditCommand::InsertValue {
        target: EditTarget::Object(id(103)),
        pointer: "/nodes/-".to_owned(),
        value: canonical_json(&node).expect("a node"),
    }));
}

/// B-K6: `quest-state` takes `terminal`, default false.
#[test]
fn quest_state_terminal() {
    let state = |terminal: Option<bool>| {
        let mut op = made("quest-state", None, None);
        op.parent = Some(r("@q"));
        op.terminal = terminal;
        op
    };
    for (given, expected) in [(Some(true), true), (Some(false), false), (None, false)] {
        let mut copy = open();
        let receipt = applied(
            &mut copy,
            &[
                Op::Create(made("quest", Some("q"), Some("q"))),
                Op::Create(state(given)),
            ],
        );
        assert_eq!(receipt.receipt.diagnostics, vec![]);
        let Document::Quest(quest) = document(&copy, "quests/q.json") else {
            panic!("a quest");
        };
        assert_eq!(
            quest.states[2],
            QuestState {
                id: id(103),
                name: "quest_state.q.1".to_owned(),
                terminal: expected,
                on_enter: Vec::new(),
                transitions: Vec::new(),
            },
            "terminal {given:?}"
        );
    }
}
