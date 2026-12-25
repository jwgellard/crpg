//! T194c contract tests: the operation table and compile's stage-4 page
//! checks (O1–O14).

mod support;

use std::collections::BTreeMap;
use std::str::FromStr;

use crpg_core::Ulid;
use crpg_data::{
    ActionCall, ActionParameter, ActionSignature, ActionsDocument, Area, DataValue, Diagnostic,
    DiagnosticCode, Document, NodeBody, OperationSignature, OperationTarget, PlayerSlot, Severity,
    SignatureErrorCode, SourcePath, ValueType, VarDecl, VariableScope,
};
use crpg_game::{
    compile, CampaignPagesError, CompileError, OperationSource, OperationTable, ENGINE_VERSION,
};
use crpg_script::{ProblemCode, PAGES_CALL_OPERATIONS};
use crpg_sim::OperationRegistry;
use support::{edit, fixture, ok, put, start_bounds, u};

const T: &str = "areas/start/triggers.json";

type Files = BTreeMap<SourcePath, Vec<u8>>;

fn path(text: &str) -> SourcePath {
    SourcePath::from_str(text).expect("source path")
}

fn ulid(text: &str) -> Ulid {
    Ulid::from_str(text).expect("ulid")
}

fn text(value: &str) -> DataValue {
    DataValue::Text(value.to_owned())
}

fn list(items: Vec<DataValue>) -> DataValue {
    DataValue::List(items)
}

fn map(entries: Vec<(&str, DataValue)>) -> DataValue {
    DataValue::Map(
        entries
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect(),
    )
}

fn action(id: &str, args: Vec<(&str, DataValue)>) -> NodeBody {
    NodeBody::Action {
        call: ActionCall {
            action_id: id.to_owned(),
            args: args
                .into_iter()
                .map(|(key, value)| (key.to_owned(), value))
                .collect(),
        },
    }
}

fn check(id: &str, args: Vec<(&str, DataValue)>) -> NodeBody {
    NodeBody::Check {
        call: ActionCall {
            action_id: id.to_owned(),
            args: args
                .into_iter()
                .map(|(key, value)| (key.to_owned(), value))
                .collect(),
        },
    }
}

fn var(name: &str, scope: VariableScope) -> VarDecl {
    VarDecl {
        name: name.to_owned(),
        value_type: ValueType::Text,
        default: text(""),
        scope,
        replicated: None,
    }
}

fn parameters(ps: &[(&str, ValueType, bool)]) -> Vec<ActionParameter> {
    ps.iter()
        .map(|(name, value_type, required)| ActionParameter {
            name: (*name).to_owned(),
            value_type: value_type.clone(),
            required: *required,
        })
        .collect()
}

fn sig(id: &str, ps: &[(&str, ValueType, bool)]) -> ActionSignature {
    ActionSignature {
        action_id: id.to_owned(),
        parameters: parameters(ps),
    }
}

fn op(id: &str, target: OperationTarget, ps: &[(&str, ValueType, bool)]) -> OperationSignature {
    OperationSignature {
        action_id: id.to_owned(),
        target,
        parameters: parameters(ps),
    }
}

fn package_a() -> Document {
    Document::Actions(ActionsDocument {
        note: None,
        namespace: "mygame".to_owned(),
        actions: vec![sig(
            "mygame.say",
            &[
                ("a", ValueType::Text, false),
                ("text", ValueType::Text, true),
            ],
        )],
        checks: vec![sig("mygame.is_rich", &[])],
        operations: vec![
            op("mygame.open", OperationTarget::Required, &[]),
            op(
                "mygame.teleport",
                OperationTarget::None,
                &[("destination", ValueType::Text, true)],
            ),
        ],
        triggers: vec![],
    })
}

fn package_b() -> Document {
    Document::Actions(ActionsDocument {
        note: None,
        namespace: "other".to_owned(),
        actions: vec![],
        checks: vec![],
        operations: vec![op("other.wave", OperationTarget::Optional, &[])],
        triggers: vec![],
    })
}

fn add_a(files: &mut Files) {
    put(files, "actions/mygame.json", &package_a());
}

fn add_b(files: &mut Files) {
    put(files, "actions/other.json", &package_b());
}

fn rename(files: &mut Files, g: usize, j: usize, id: &str) {
    edit(files, T, |document| {
        let Document::Triggers(triggers) = document else {
            panic!("expected triggers document");
        };
        match &mut triggers.graphs[g].nodes[j].body {
            NodeBody::Action { call } => call.action_id = id.to_owned(),
            other => panic!("expected action node, got {other:?}"),
        }
    });
}

fn body(files: &mut Files, g: usize, j: usize, node_body: NodeBody) {
    edit(files, T, |document| {
        let Document::Triggers(triggers) = document else {
            panic!("expected triggers document");
        };
        triggers.graphs[g].nodes[j].body = node_body;
    });
}

fn set_world_variables(files: &mut Files, declarations: Vec<VarDecl>) {
    edit(files, "worlds/world.json", |document| {
        let Document::World(world) = document else {
            panic!("expected world document");
        };
        world.variables = declarations;
    });
}

fn set_campaign_variables(files: &mut Files, declarations: Vec<VarDecl>) {
    edit(files, "variables/campaign_state.json", |document| {
        let Document::Variables(variables) = document else {
            panic!("expected variables document");
        };
        variables.variables = declarations;
    });
}

fn set_graph_locals(files: &mut Files, g: usize, locals: Vec<VarDecl>) {
    edit(files, T, |document| {
        let Document::Triggers(triggers) = document else {
            panic!("expected triggers document");
        };
        triggers.graphs[g].locals = locals;
    });
}

fn second_area() -> Document {
    Document::Area(Area {
        id: u(101),
        slug: "second".to_owned(),
        name: "fixture.second".to_owned(),
        note: None,
        bounds: start_bounds(),
        neighbours: Vec::new(),
        ambience: None,
    })
}

fn add_second_area(files: &mut Files) {
    put(files, "areas/second/area.json", &second_area());
    edit(files, "locale/en.json", |document| {
        if let Document::Locale(locale) = document {
            locale
                .strings
                .insert("fixture.second".to_owned(), "Second".to_owned());
        } else {
            panic!("expected locale document");
        }
    });
}

fn errors(findings: &[Diagnostic]) -> Vec<Diagnostic> {
    findings
        .iter()
        .filter(|finding| finding.severity == Severity::Error)
        .cloned()
        .collect()
}

fn use_finding(
    pointer: &str,
    gid: &str,
    node: &str,
    key: &str,
    word: &str,
    name: &str,
) -> Diagnostic {
    Diagnostic {
        file: Some(path(T)),
        pointer: pointer.to_owned(),
        severity: Severity::Error,
        code: DiagnosticCode::UnsupportedVariableScope,
        message: format!(
            "page {} node {} argument {key} names {word} variable {name:?}, which has no store",
            ulid(gid),
            ulid(node)
        ),
        suggested_fix: Some(
            "declare the variable with campaign or area scope, or remove the argument that names it"
                .to_owned(),
        ),
    }
}

fn unknown_call(gid: &str, node: &str, id: &str, pointer: &str) -> Diagnostic {
    Diagnostic {
        file: Some(path(T)),
        pointer: pointer.to_owned(),
        severity: Severity::Error,
        code: DiagnosticCode::UnknownAction,
        message: format!(
            "page {} node {} calls {id:?}, which no engine operation or page action provides",
            ulid(gid),
            ulid(node)
        ),
        suggested_fix: Some(
            "call an engine operation such as rest.take, or a page action such as quest.set"
                .to_owned(),
        ),
    }
}

fn not_allowed_call(gid: &str, node: &str, id: &str, pointer: &str) -> Diagnostic {
    Diagnostic {
        file: Some(path(T)),
        pointer: pointer.to_owned(),
        severity: Severity::Error,
        code: DiagnosticCode::UnknownAction,
        message: format!(
            "page {} node {} calls operation {id:?}; pages cannot call operations in this engine build",
            ulid(gid),
            ulid(node)
        ),
        suggested_fix: Some(
            "remove the call, or call a page action such as quest.set".to_owned(),
        ),
    }
}

fn w_files() -> Files {
    let mut files = fixture("pages");
    add_a(&mut files);
    set_world_variables(
        &mut files,
        vec![
            var("fixture.kept", VariableScope::Campaign),
            var("fixture.flag", VariableScope::World),
        ],
    );
    body(
        &mut files,
        0,
        1,
        action("mygame.say", vec![("text", text("hello"))]),
    );
    files
}

// O1
#[test]
fn the_table_is_the_sims_builtins_plus_declared_operations() {
    let mut files = fixture("pages");
    add_a(&mut files);
    add_b(&mut files);
    let compiled = ok(&files);
    let table: &OperationTable = compiled.definition.operations();
    let builtins = OperationRegistry::builtins();

    let mut expected_ids: Vec<String> = builtins.ids().map(str::to_owned).collect();
    expected_ids.extend(["mygame.open", "mygame.teleport", "other.wave"].map(str::to_owned));
    expected_ids.sort();
    let actual_ids: Vec<String> = table.ids().map(str::to_owned).collect();
    assert_eq!(actual_ids, expected_ids);
    assert!(table.ids().any(|id| id == "rest.take"));

    for id in builtins.ids() {
        let entry = table.get(id).expect("built-in row");
        assert_eq!(entry.signature(), builtins.signature(id).unwrap());
        assert_eq!(entry.source(), &OperationSource::Builtin);
    }

    let open = op("mygame.open", OperationTarget::Required, &[]);
    let open_entry = table.get("mygame.open").expect("mygame.open row");
    assert_eq!(open_entry.signature(), &open.action_signature());
    assert_eq!(
        open_entry.source(),
        &OperationSource::Declared {
            file: path("actions/mygame.json"),
            target: OperationTarget::Required,
        }
    );

    let teleport = op(
        "mygame.teleport",
        OperationTarget::None,
        &[("destination", ValueType::Text, true)],
    );
    let teleport_entry = table.get("mygame.teleport").expect("mygame.teleport row");
    assert_eq!(teleport_entry.signature(), &teleport.action_signature());
    assert_eq!(
        teleport_entry.source(),
        &OperationSource::Declared {
            file: path("actions/mygame.json"),
            target: OperationTarget::None,
        }
    );

    let wave = op("other.wave", OperationTarget::Optional, &[]);
    let wave_entry = table.get("other.wave").expect("other.wave row");
    assert_eq!(wave_entry.signature(), &wave.action_signature());
    assert_eq!(
        wave_entry.source(),
        &OperationSource::Declared {
            file: path("actions/other.json"),
            target: OperationTarget::Optional,
        }
    );

    assert!(table.get("mygame.say").is_none());
    assert!(table.get("mygame.is_rich").is_none());
    assert!(table.get("quest.set").is_none());
    assert_eq!(
        table.declared_signatures(),
        vec![
            open.action_signature(),
            teleport.action_signature(),
            wave.action_signature(),
        ]
    );

    let basic = fixture("basic");
    let basic_compiled = ok(&basic);
    let basic_table = basic_compiled.definition.operations();
    let basic_ids: Vec<&str> = basic_table.ids().collect();
    let builtin_ids: Vec<&str> = builtins.ids().collect();
    assert_eq!(basic_ids, builtin_ids);
    assert!(basic_table.declared_signatures().is_empty());
}

// O2
#[test]
fn unknown_operation_ids_are_refused_at_their_positions() {
    let mut files = fixture("pages");
    rename(&mut files, 0, 1, "combat.no_such_operation");
    body(&mut files, 1, 0, check("item.no_such_operation", vec![]));
    let Err(CompileError::Invalid(findings)) = compile(&files, ENGINE_VERSION) else {
        panic!("unknown operation ids refuse");
    };
    assert_eq!(
        errors(&findings),
        vec![
            unknown_call(
                "0000000000000000000000P000",
                "0000000000000000000000P002",
                "combat.no_such_operation",
                "/graphs/0/nodes/1/body/call/action_id",
            ),
            unknown_call(
                "0000000000000000000000P100",
                "0000000000000000000000P101",
                "item.no_such_operation",
                "/graphs/1/nodes/0/body/call/action_id",
            ),
        ]
    );

    let mut with_a = fixture("pages");
    add_a(&mut with_a);
    rename(&mut with_a, 0, 1, "mygame.no_such_action");
    let Err(CompileError::Invalid(findings)) = compile(&with_a, ENGINE_VERSION) else {
        panic!("stage 3 refuses the unknown package action");
    };
    let expected = Diagnostic {
        file: Some(path(T)),
        pointer: "/graphs/0/nodes/1/body/call/action_id".to_owned(),
        severity: Severity::Error,
        code: DiagnosticCode::UnknownAction,
        message: format!(
            "page {} node {} calls {:?}, which no engine namespace or declared package provides",
            ulid("0000000000000000000000P000"),
            ulid("0000000000000000000000P002"),
            "mygame.no_such_action"
        ),
        suggested_fix: Some(
            "call an engine action such as quest.set, or a declared package's".to_owned(),
        ),
    };
    assert_eq!(errors(&findings), vec![expected]);
}

// O3
#[test]
fn page_calls_to_operations_wait_for_the_page_bridge() {
    let mut files = fixture("pages");
    add_a(&mut files);
    rename(&mut files, 0, 1, "rest.take");
    rename(&mut files, 1, 0, "mygame.open");
    let flag = std::hint::black_box(PAGES_CALL_OPERATIONS);
    let result = compile(&files, ENGINE_VERSION);
    if !flag {
        let Err(error) = result else {
            panic!("page calls to operations refuse while the gate is shut");
        };
        let CompileError::Invalid(findings) = &error else {
            panic!("expected Invalid, got {error:?}");
        };
        let expected = vec![
            not_allowed_call(
                "0000000000000000000000P000",
                "0000000000000000000000P002",
                "rest.take",
                "/graphs/0/nodes/1/body/call/action_id",
            ),
            not_allowed_call(
                "0000000000000000000000P100",
                "0000000000000000000000P101",
                "mygame.open",
                "/graphs/1/nodes/0/body/call/action_id",
            ),
        ];
        assert_eq!(errors(findings), expected);
        assert_eq!(
            error.to_string(),
            format!("campaign refused: 2 error(s); first: {}", expected[0])
        );
    } else {
        let message = "pages cannot call operations in this engine build";
        match &result {
            Ok(compiled) => assert!(compiled
                .findings
                .iter()
                .all(|finding| !finding.message.contains(message))),
            Err(CompileError::Invalid(findings)) => assert!(findings
                .iter()
                .all(|finding| !finding.message.contains(message))),
            Err(_) => {}
        }
    }
}

// O4
#[test]
fn world_variable_uses_are_refused() {
    let expected = vec![
        use_finding(
            "/graphs/0/nodes/1/body/call/args/text",
            "0000000000000000000000P000",
            "0000000000000000000000P002",
            "text",
            "world",
            "fixture.flag",
        ),
        use_finding(
            "/graphs/1/nodes/0/body/call/args/text",
            "0000000000000000000000P100",
            "0000000000000000000000P101",
            "text",
            "world",
            "fixture.flag",
        ),
    ];

    let mut files = fixture("pages");
    add_a(&mut files);
    set_world_variables(
        &mut files,
        vec![
            var("fixture.kept", VariableScope::Campaign),
            var("fixture.flag", VariableScope::World),
        ],
    );
    body(
        &mut files,
        0,
        1,
        action(
            "mygame.say",
            vec![("a", text("hello")), ("text", text("fixture.flag"))],
        ),
    );
    body(
        &mut files,
        1,
        0,
        action(
            "mygame.say",
            vec![(
                "text",
                list(vec![text("x"), map(vec![("k", text("fixture.flag"))])]),
            )],
        ),
    );
    let Err(CompileError::Invalid(findings)) = compile(&files, ENGINE_VERSION) else {
        panic!("world variable uses refuse");
    };
    assert_eq!(errors(&findings), expected);

    let mut from_campaign = fixture("pages");
    add_a(&mut from_campaign);
    set_world_variables(&mut from_campaign, vec![]);
    set_campaign_variables(
        &mut from_campaign,
        vec![
            var("fixture.kept", VariableScope::Campaign),
            var("fixture.flag", VariableScope::World),
        ],
    );
    body(
        &mut from_campaign,
        0,
        1,
        action(
            "mygame.say",
            vec![("a", text("hello")), ("text", text("fixture.flag"))],
        ),
    );
    body(
        &mut from_campaign,
        1,
        0,
        action(
            "mygame.say",
            vec![(
                "text",
                list(vec![text("x"), map(vec![("k", text("fixture.flag"))])]),
            )],
        ),
    );
    let Err(CompileError::Invalid(findings)) = compile(&from_campaign, ENGINE_VERSION) else {
        panic!("world variable uses refuse");
    };
    assert_eq!(errors(&findings), expected);
}

// O5
#[test]
fn graph_variable_uses_are_refused() {
    let mut files = fixture("pages");
    add_a(&mut files);
    set_graph_locals(
        &mut files,
        1,
        vec![
            var("fixture.other", VariableScope::Campaign),
            var("fixture.local", VariableScope::Graph),
        ],
    );
    body(
        &mut files,
        0,
        1,
        action("mygame.say", vec![("text", text("fixture.local"))]),
    );
    let Err(CompileError::Invalid(findings)) = compile(&files, ENGINE_VERSION) else {
        panic!("graph variable uses refuse");
    };
    assert_eq!(
        errors(&findings),
        vec![use_finding(
            "/graphs/0/nodes/1/body/call/args/text",
            "0000000000000000000000P000",
            "0000000000000000000000P002",
            "text",
            "graph",
            "fixture.local",
        )]
    );
}

// O6
#[test]
fn an_unknown_call_naming_a_variable_gives_both_findings() {
    let mut files = fixture("pages");
    add_a(&mut files);
    set_graph_locals(
        &mut files,
        1,
        vec![
            var("fixture.other", VariableScope::Campaign),
            var("fixture.local", VariableScope::Graph),
        ],
    );
    body(
        &mut files,
        0,
        1,
        action("mygame.say", vec![("text", text("fixture.local"))]),
    );
    body(
        &mut files,
        1,
        0,
        action(
            "var.no_such_operation",
            vec![
                ("name", text("fixture.local")),
                ("value", DataValue::Bool(true)),
            ],
        ),
    );
    let Err(CompileError::Invalid(findings)) = compile(&files, ENGINE_VERSION) else {
        panic!("unknown call with a variable use refuses");
    };
    assert_eq!(
        errors(&findings),
        vec![
            use_finding(
                "/graphs/0/nodes/1/body/call/args/text",
                "0000000000000000000000P000",
                "0000000000000000000000P002",
                "text",
                "graph",
                "fixture.local",
            ),
            unknown_call(
                "0000000000000000000000P100",
                "0000000000000000000000P101",
                "var.no_such_operation",
                "/graphs/1/nodes/0/body/call/action_id",
            ),
            use_finding(
                "/graphs/1/nodes/0/body/call/args/name",
                "0000000000000000000000P100",
                "0000000000000000000000P101",
                "name",
                "graph",
                "fixture.local",
            ),
        ]
    );
}

// O7
#[test]
fn campaign_and_area_variable_names_are_not_refused() {
    let mut files = fixture("pages");
    add_a(&mut files);
    set_campaign_variables(&mut files, vec![var("fixture.c", VariableScope::Campaign)]);
    set_world_variables(&mut files, vec![var("fixture.a", VariableScope::Area)]);
    body(
        &mut files,
        0,
        1,
        action("mygame.say", vec![("text", text("fixture.c"))]),
    );
    body(
        &mut files,
        1,
        0,
        action("mygame.say", vec![("text", text("fixture.a"))]),
    );
    let result = compile(&files, ENGINE_VERSION);
    let Err(CompileError::Pages(CampaignPagesError::Pages(problems))) = result else {
        panic!("stage 5 refuses the unbound page action, not stage 4");
    };
    assert!(!problems.is_empty());
    assert!(problems.iter().all(|problem| matches!(
        &problem.code,
        ProblemCode::Call(error) if error.code == SignatureErrorCode::UnknownAction
    )));
}

// O8
#[test]
fn bare_world_and_graph_declarations_still_compile() {
    let mut files = fixture("pages");
    set_world_variables(&mut files, vec![var("fixture.flag", VariableScope::World)]);
    set_graph_locals(
        &mut files,
        0,
        vec![var("fixture.local", VariableScope::Graph)],
    );
    let compiled = ok(&files);
    assert!(compiled.findings.iter().any(|finding| {
        finding.severity == Severity::Warning
            && finding.code == DiagnosticCode::NotExecuted
            && finding.file.as_ref() == Some(&path("worlds/world.json"))
            && finding.pointer == "/variables/0/scope"
    }));
    assert!(compiled.findings.iter().any(|finding| {
        finding.severity == Severity::Warning
            && finding.code == DiagnosticCode::NotExecuted
            && finding.file.as_ref() == Some(&path(T))
            && finding.pointer == "/graphs/0/locals/0/scope"
    }));
}

/// The ids of the definition's declared operations.
fn declared_ids(compiled: &crpg_game::Compiled) -> Vec<String> {
    compiled
        .definition
        .operations()
        .declared_signatures()
        .into_iter()
        .map(|signature| signature.action_id)
        .collect()
}

// O9
#[test]
fn declared_operations_without_page_calls_compile() {
    let mut pages = fixture("pages");
    add_a(&mut pages);
    add_b(&mut pages);
    assert_eq!(
        declared_ids(&ok(&pages)),
        ["mygame.open", "mygame.teleport", "other.wave"]
    );

    let mut basic = fixture("basic");
    add_a(&mut basic);
    assert_eq!(
        declared_ids(&ok(&basic)),
        ["mygame.open", "mygame.teleport"]
    );
}

// O10
#[test]
fn page_findings_follow_the_entry_findings() {
    let mut files = fixture("pages");
    rename(&mut files, 0, 1, "rest.take");
    add_second_area(&mut files);
    edit(&mut files, "campaign.json", |document| {
        let Document::Campaign(campaign) = document else {
            panic!("expected campaign document");
        };
        campaign.entry.area = u(101);
        campaign.players = Some(vec![PlayerSlot {
            slot: "one".to_owned(),
            controls: vec![u(14)],
        }]);
    });
    let Err(CompileError::Invalid(findings)) = compile(&files, ENGINE_VERSION) else {
        panic!("entry and page findings refuse");
    };
    if !std::hint::black_box(PAGES_CALL_OPERATIONS) {
        let found = errors(&findings);
        let rest_take = not_allowed_call(
            "0000000000000000000000P000",
            "0000000000000000000000P002",
            "rest.take",
            "/graphs/0/nodes/1/body/call/action_id",
        );
        assert_eq!(found.last(), Some(&rest_take));
        let earlier = &found[..found.len() - 1];
        assert!(!earlier.is_empty());
        assert!(earlier
            .iter()
            .all(|finding| finding.pointer.starts_with("/entry/")));
    }
}

// O11
#[test]
fn argument_values_are_walked_to_every_depth() {
    let expected = vec![use_finding(
        "/graphs/1/nodes/0/body/call/args/text",
        "0000000000000000000000P100",
        "0000000000000000000000P101",
        "text",
        "world",
        "fixture.flag",
    )];
    let cases = [
        map(vec![("k", text("fixture.flag"))]),
        list(vec![text("x"), list(vec![text("y"), text("fixture.flag")])]),
        list(vec![
            text("fixture.flag"),
            map(vec![("k", text("fixture.flag"))]),
        ]),
    ];
    for value in cases {
        let mut files = w_files();
        body(
            &mut files,
            1,
            0,
            action("mygame.say", vec![("text", value)]),
        );
        let Err(CompileError::Invalid(findings)) = compile(&files, ENGINE_VERSION) else {
            panic!("nested variable uses refuse");
        };
        assert_eq!(errors(&findings), expected);
    }
    let mut key_only = w_files();
    body(
        &mut key_only,
        1,
        0,
        action(
            "mygame.say",
            vec![("text", map(vec![("fixture.flag", text("x"))]))],
        ),
    );
    let Err(CompileError::Pages(CampaignPagesError::Pages(_))) = compile(&key_only, ENGINE_VERSION)
    else {
        panic!("a map key is not a value, so stage 4 finds nothing");
    };
}

// O12
#[test]
fn every_flagged_key_is_reported_at_its_escaped_pointer() {
    let mut files = w_files();
    body(
        &mut files,
        1,
        0,
        action(
            "mygame.say",
            vec![
                ("a", text("hello")),
                ("a/b~c", text("fixture.flag")),
                ("text", text("fixture.flag")),
                ("z", map(vec![("fixture.flag", text("x"))])),
            ],
        ),
    );
    let Err(CompileError::Invalid(findings)) = compile(&files, ENGINE_VERSION) else {
        panic!("flagged keys refuse");
    };
    assert_eq!(
        errors(&findings),
        vec![
            use_finding(
                "/graphs/1/nodes/0/body/call/args/a~1b~0c",
                "0000000000000000000000P100",
                "0000000000000000000000P101",
                "a/b~c",
                "world",
                "fixture.flag",
            ),
            use_finding(
                "/graphs/1/nodes/0/body/call/args/text",
                "0000000000000000000000P100",
                "0000000000000000000000P101",
                "text",
                "world",
                "fixture.flag",
            ),
        ]
    );
}

// O13
#[test]
fn standalone_graphs_are_neither_walked_nor_counted() {
    let mut files = w_files();
    let document = crpg_data::read_document(&files[&path(T)]).expect("triggers read");
    let Document::Triggers(triggers) = document else {
        panic!("expected triggers document");
    };
    let mut graph = triggers.graphs[1].clone();
    graph.id = u(200);
    graph.start = u(201);
    graph.slug = "standalone".to_owned();
    graph.nodes[0].id = u(201);
    graph.locals = vec![var("fixture.unseen", VariableScope::World)];
    graph.nodes[0].body = action("mygame.say", vec![("text", text("fixture.flag"))]);
    put(
        &mut files,
        "scripts/graphs/standalone.json",
        &Document::Graph(graph),
    );
    body(
        &mut files,
        1,
        0,
        action(
            "mygame.say",
            vec![
                ("a", text("fixture.unseen")),
                ("text", text("fixture.flag")),
            ],
        ),
    );
    let Err(CompileError::Invalid(findings)) = compile(&files, ENGINE_VERSION) else {
        panic!("the flagged use refuses");
    };
    assert_eq!(
        errors(&findings),
        vec![use_finding(
            "/graphs/1/nodes/0/body/call/args/text",
            "0000000000000000000000P100",
            "0000000000000000000000P101",
            "text",
            "world",
            "fixture.flag",
        )]
    );
}

// O14
#[test]
fn any_world_or_graph_declaration_makes_a_name_unusable() {
    let mut first = w_files();
    set_campaign_variables(
        &mut first,
        vec![var("fixture.both", VariableScope::Campaign)],
    );
    edit(&mut first, "worlds/world.json", |document| {
        let Document::World(world) = document else {
            panic!("expected world document");
        };
        world
            .variables
            .push(var("fixture.both", VariableScope::World));
    });
    body(
        &mut first,
        1,
        0,
        action("mygame.say", vec![("text", text("fixture.both"))]),
    );
    let Err(CompileError::Invalid(findings)) = compile(&first, ENGINE_VERSION) else {
        panic!("the world declaration makes the name unusable");
    };
    assert_eq!(
        errors(&findings),
        vec![use_finding(
            "/graphs/1/nodes/0/body/call/args/text",
            "0000000000000000000000P100",
            "0000000000000000000000P101",
            "text",
            "world",
            "fixture.both",
        )]
    );

    let mut second = w_files();
    edit(&mut second, "worlds/world.json", |document| {
        let Document::World(world) = document else {
            panic!("expected world document");
        };
        world
            .variables
            .push(var("fixture.twice", VariableScope::World));
    });
    set_graph_locals(
        &mut second,
        1,
        vec![
            var("fixture.other", VariableScope::Campaign),
            var("fixture.twice", VariableScope::Graph),
        ],
    );
    body(
        &mut second,
        1,
        0,
        action("mygame.say", vec![("text", text("fixture.twice"))]),
    );
    let Err(CompileError::Invalid(findings)) = compile(&second, ENGINE_VERSION) else {
        panic!("the graph declaration comes first by document key");
    };
    assert_eq!(
        errors(&findings),
        vec![use_finding(
            "/graphs/1/nodes/0/body/call/args/text",
            "0000000000000000000000P100",
            "0000000000000000000000P101",
            "text",
            "graph",
            "fixture.twice",
        )]
    );
}
