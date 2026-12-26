import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, existsSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  buildIndex,
  overview,
  crateView,
  neighbours,
  search,
  why,
  testsOf,
  edgesOf,
  dimensionsFor,
  labelStyleFor,
} from '../src/graph.js';

const here = dirname(fileURLToPath(import.meta.url));
const fixturePath = join(here, 'fixture-0.2.json');
const samplePath = join(here, '..', '..', '..', '..', 'docs', 'architecture-explorer', 'sample-graph.json');

const fixtureGraph = JSON.parse(readFileSync(fixturePath, 'utf8'));
const sampleBytes = readFileSync(samplePath);
const sampleGraph = JSON.parse(sampleBytes.toString('utf8'));

const fixture = buildIndex(fixtureGraph);
const sample = buildIndex(sampleGraph);

const ALPHA = 'crate:crates/alpha/Cargo.toml#alpha';
const BETA = 'crate:crates/beta/Cargo.toml#beta';
const SERDE = 'package:crates.io/serde#serde@1.0.0';
const ROOT = 'module:crates/alpha/src/lib.rs#alpha';
const SUB = 'module:crates/alpha/src/sub.rs#alpha::sub';
const DEEP = 'module:crates/alpha/src/sub.rs#alpha::sub::deep';
const FOO = 'symbol:crates/alpha/src/lib.rs#alpha::foo';
const BAR = 'symbol:crates/alpha/src/sub.rs#alpha::sub::bar';
const BAZ = 'symbol:crates/alpha/src/sub.rs#alpha::sub::deep::baz';
const NULL_REF = 'references:symbol:crates/alpha/src/lib.rs#alpha::foo>unresolved@crates/alpha/src/lib.rs:2';
const NULL_DEP = 'depends_on:crate:crates/beta/Cargo.toml#beta>unresolved@crates/beta/Cargo.toml:10';

test('buildIndex indexes nodes, edges, crates and contains ancestry', () => {
  assert.equal(sample.nodeById.size, 214);
  assert.equal(sample.edgeById.size, 428);
  assert.equal(sample.crates.length, 17);
  assert.ok(
    sample.descByCrate
      .get('crate:crates/crpg-rules/Cargo.toml#crpg-rules')
      .has('symbol:crates/crpg-rules/src/hooks.rs#crpg_rules::hooks::HookHandler')
  );
  assert.equal(
    sample.nodeToCrate.get('symbol:crates/crpg-rules/src/hooks.rs#crpg_rules::hooks::HookHandler'),
    'crate:crates/crpg-rules/Cargo.toml#crpg-rules'
  );

  assert.equal(fixture.nodeById.size, fixtureGraph.nodes.length);
  assert.equal(fixture.edgeById.size, fixtureGraph.edges.length);
  assert.equal(fixture.crates.length, 2);
  assert.ok(fixture.descByCrate.get(ALPHA).has(DEEP));
  assert.ok(fixture.descByCrate.get(ALPHA).has(BAZ));
  assert.equal(fixture.nodeToCrate.get(FOO), ALPHA);
  assert.equal(fixture.nodeToCrate.get(BAR), ALPHA);
  assert.equal(fixture.nodeToCrate.get(SERDE), undefined);
});

test('overview shows crates and depends_on, with packages optional', () => {
  const sampleCrates = overview(sample, { packages: false });
  assert.equal(sampleCrates.nodes.length, 17);
  assert.equal(sampleCrates.edges.length, 54);
  assert.ok(sampleCrates.nodes.every((node) => node.kind === 'crate'));
  assert.ok(sampleCrates.edges.every((edge) => edge.kind === 'depends_on'));

  const sampleAll = overview(sample, { packages: true });
  assert.equal(sampleAll.nodes.length, 22);
  assert.equal(sampleAll.edges.length, 63);
  assert.ok(sampleAll.nodes.some((node) => node.kind === 'package'));
  assert.ok(sampleAll.edges.some((edge) => edge.target.startsWith('package:')));

  const fixtureCrates = overview(fixture, { packages: false });
  assert.deepEqual(fixtureCrates.nodes.map((node) => node.id).sort(), [ALPHA, BETA].sort());
  assert.equal(fixtureCrates.edges.length, 2);
  assert.deepEqual(fixtureCrates.nullTargetIds, [NULL_DEP]);
  assert.ok(!fixtureCrates.edges.some((edge) => edge.id === NULL_DEP));

  const fixtureAll = overview(fixture, { packages: true });
  assert.equal(fixtureAll.nodes.length, 3);
  assert.equal(fixtureAll.edges.length, 3);
  assert.ok(fixtureAll.nodes.some((node) => node.id === SERDE));
  assert.ok(fixtureAll.edges.some((edge) => edge.target === SERDE));
  assert.deepEqual(fixtureAll.nullTargetIds, [NULL_DEP]);
});

test('crateView starts collapsed to top-level modules and files, never drawing tests', () => {
  const view = crateView(fixture, ALPHA, { expanded: new Set(), symbols: false });
  assert.deepEqual(
    view.nodes.map((node) => node.id).sort(),
    [ALPHA, ROOT, 'file:crates/alpha/src/lib.rs', 'file:crates/alpha/src/sub.rs'].sort()
  );
  assert.ok(view.nodes.every((node) => node.kind !== 'test' && node.kind !== 'symbol'));
  assert.ok(!view.nodes.some((node) => node.id === 'feature:crates/alpha/Cargo.toml#engine'));
  const contains = view.edges.filter((edge) => edge.kind === 'contains');
  assert.equal(contains.length, 3);
  const imports = view.edges.filter((edge) => edge.kind === 'imports');
  assert.equal(imports.length, 1);
  assert.equal(imports[0].source, ROOT);
  assert.equal(imports[0].target, ROOT);
  assert.equal(imports[0].refs.length, 4);
  assert.equal(imports[0].evidenceClass, 'observed_structural');
  assert.ok(view.nullTargetIds.includes(NULL_REF));
  assert.ok(!view.nullTargetIds.includes(NULL_DEP));
});

test('crateView expands one module and folds/group imports onto shown endpoints', () => {
  const view = crateView(fixture, ALPHA, { expanded: new Set([ROOT]), symbols: false });
  assert.deepEqual(
    view.nodes.map((node) => node.id).sort(),
    [ALPHA, ROOT, SUB, 'file:crates/alpha/src/lib.rs', 'file:crates/alpha/src/sub.rs'].sort()
  );
  assert.ok(!view.nodes.some((node) => node.id === DEEP));
  const contains = view.edges.filter((edge) => edge.kind === 'contains');
  assert.equal(contains.length, 4);
  const imports = view.edges.filter((edge) => edge.kind === 'imports');
  assert.equal(imports.length, 3);
  const byPair = new Map(imports.map((edge) => [`${edge.source} => ${edge.target}`, edge]));
  const subToRoot = byPair.get(`${SUB} => ${ROOT}`);
  assert.ok(subToRoot);
  assert.equal(subToRoot.refs.length, 2);
  assert.equal(subToRoot.evidenceClass, 'observed_structural');
  const subToSub = byPair.get(`${SUB} => ${SUB}`);
  assert.ok(subToSub);
  assert.equal(subToSub.refs.length, 1);
  const rootToSub = byPair.get(`${ROOT} => ${SUB}`);
  assert.ok(rootToSub);
  assert.equal(rootToSub.refs.length, 1);
});

test('crateView symbols checkbox adds symbols of expanded modules only', () => {
  const view = crateView(fixture, ALPHA, { expanded: new Set([ROOT]), symbols: true });
  const ids = view.nodes.map((node) => node.id);
  assert.equal(ids.length, 9);
  assert.ok(ids.includes(FOO));
  assert.ok(ids.includes('symbol:crates/alpha/src/lib.rs#alpha::foobar'));
  assert.ok(ids.includes('symbol:crates/alpha/src/lib.rs#alpha::my_foo_thing'));
  assert.ok(ids.includes('symbol:crates/alpha/src/lib.rs#alpha::f_o_o_x'));
  assert.ok(!ids.includes(BAR));
  assert.ok(!ids.includes(BAZ));
  const imports = view.edges.filter((edge) => edge.kind === 'imports');
  assert.equal(imports.length, 3);
  const subToFoo = imports.find((edge) => edge.source === SUB && edge.target === FOO);
  assert.ok(subToFoo);
  assert.equal(subToFoo.refs.length, 2);

  const deeper = crateView(fixture, ALPHA, { expanded: new Set([ROOT, SUB]), symbols: true });
  const deeperIds = deeper.nodes.map((node) => node.id);
  assert.ok(deeperIds.includes(BAR));
  assert.ok(deeperIds.includes(DEEP));
  assert.ok(!deeperIds.includes(BAZ));
});

test('sample crate view and null-target edge', () => {
  const crateId = 'crate:crates/crpg-rules/Cargo.toml#crpg-rules';
  const view = crateView(sample, crateId, { expanded: new Set(), symbols: false });
  assert.equal(view.nodes.length, 13);
  assert.equal(view.edges.filter((edge) => edge.kind === 'contains').length, 12);
  assert.equal(view.edges.filter((edge) => edge.kind === 'imports').length, 1);
  assert.ok(
    view.nullTargetIds.includes(
      'references:symbol:crates/crpg-rules/src/derived.rs#crpg_rules::derived::eval_expr>unresolved@crates/crpg-rules/src/derived.rs:171'
    )
  );
  assert.ok(view.nodes.every((node) => node.kind !== 'test'));
});

test('neighbours returns direct in/out edges and non-null node ids', () => {
  const result = neighbours(fixture, FOO);
  assert.ok(result.nodeIds.includes(FOO));
  assert.ok(result.nodeIds.includes(ROOT));
  assert.ok(result.nodeIds.includes('test:crates/alpha/tests/a.rs#a::check_foo'));
  assert.ok(!result.nodeIds.includes(null));
  assert.ok(result.out.some((edge) => edge.id === NULL_REF));
  assert.ok(result.out.some((edge) => edge.kind === 'tested_by'));
  assert.ok(result.in.some((edge) => edge.kind === 'contains' && edge.from === ROOT));
  assert.equal(result.edges.length, result.out.length + result.in.length);
});

test('search ranks exact, prefix, substring, then case-insensitive subsequence', () => {
  const names = search(fixture, 'foo').map((node) => node.name);
  assert.deepEqual(names, ['foo', 'foobar', 'my_foo_thing', 'check_foo', 'f_o_o_x']);
  assert.deepEqual(search(fixture, ''), []);
  assert.ok(search(sample, 'a').length <= 20);

  const dice = search(sample, 'dice');
  assert.equal(dice[0].kind, 'module');
  assert.equal(dice[0].name, 'dice');
  assert.equal(dice[1].kind, 'file');
  assert.equal(dice[1].name, 'dice.rs');
});

test('why includes direct and inherited decided_by/documented_by with ancestor labels', () => {
  const direct = why(fixture, ALPHA);
  assert.equal(direct.length, 3);
  assert.ok(direct.every((entry) => entry.inherited_from === null));
  assert.deepEqual(direct.map((entry) => entry.edge.kind), ['decided_by', 'documented_by', 'documented_by']);

  const inherited = why(fixture, SUB);
  assert.equal(inherited.length, 4);
  assert.equal(inherited[0].inherited_from, ROOT);
  assert.equal(inherited[0].edge.kind, 'decided_by');
  assert.ok(inherited.slice(1).every((entry) => entry.inherited_from === ALPHA));
  assert.deepEqual(
    inherited.slice(1).map((entry) => entry.edge.kind),
    ['decided_by', 'documented_by', 'documented_by']
  );

  const sampleCrate = 'crate:crates/crpg-rules/Cargo.toml#crpg-rules';
  const sampleModule = 'module:crates/crpg-rules/src/hooks.rs#crpg_rules::hooks';
  const sampleWhy = why(sample, sampleModule);
  assert.equal(sampleWhy.length, 8);
  assert.ok(sampleWhy.every((entry) => entry.inherited_from === sampleCrate));
});

test('testsOf walks contains transitively, caps at 50 and carries the caveat', () => {
  const crateTests = testsOf(fixture, ALPHA);
  assert.equal(crateTests.count, 2);
  assert.equal(crateTests.edges.length, 2);
  assert.match(crateTests.caveat, /not line or branch coverage/);
  assert.ok(crateTests.edges.every((edge) => edge.kind === 'tested_by'));

  const moduleTests = testsOf(fixture, ROOT);
  assert.equal(moduleTests.count, 2);
  const symbolTests = testsOf(fixture, FOO);
  assert.equal(symbolTests.count, 1);
  assert.equal(testsOf(fixture, SERDE).count, 0);

  const sampleTests = testsOf(sample, 'crate:crates/crpg-rules/Cargo.toml#crpg-rules');
  assert.equal(sampleTests.count, 11);

  const nodes = [
    {
      id: 'symbol:crates/x/src/lib.rs#x::s',
      kind: 'symbol',
      name: 's',
      qualified_name: 'x::s',
      path: 'crates/x/src/lib.rs',
      span: { path: 'crates/x/src/lib.rs', start_line: 1, end_line: 1 },
      provenance: { extractor: { name: 'fixture', version: '1' } },
    },
  ];
  const edges = [];
  for (let index = 0; index < 51; index += 1) {
    const testId = `test:crates/x/tests/a.rs#a::t${String(index).padStart(2, '0')}`;
    nodes.push({
      id: testId,
      kind: 'test',
      name: `t${String(index).padStart(2, '0')}`,
      qualified_name: `a::t${String(index).padStart(2, '0')}`,
      path: 'crates/x/tests/a.rs',
      span: { path: 'crates/x/tests/a.rs', start_line: index + 1, end_line: index + 1 },
      provenance: { extractor: { name: 'fixture', version: '1' } },
    });
    edges.push({
      id: `tested_by:symbol:crates/x/src/lib.rs#x::s>${testId}`,
      kind: 'tested_by',
      from: 'symbol:crates/x/src/lib.rs#x::s',
      to: testId,
      direction: 'from_to',
      evidence_class: 'observed_exact',
      no_source_reason: 'fixture',
      extractor: { name: 'fixture', version: '1' },
      graph_revision: 'sha256:' + '0'.repeat(64),
    });
  }
  const big = buildIndex({ schema_version: 'crpg-atlas-graph/0.2', snapshot: { known_gaps: [] }, nodes, edges });
  const capped = testsOf(big, 'symbol:crates/x/src/lib.rs#x::s');
  assert.equal(capped.count, 51);
  assert.equal(capped.edges.length, 50);
  assert.match(capped.caveat, /tested_by means a test directly names the symbol/);
});

test('edgesOf groups out and in edges, including null-target out edges', () => {
  const result = edgesOf(fixture, FOO);
  assert.deepEqual(result.out.map((edge) => edge.kind), ['references', 'tested_by']);
  assert.ok(result.out.some((edge) => edge.id === NULL_REF));
  assert.deepEqual(result.in.map((edge) => edge.kind), ['contains', 'imports', 'imports']);

  const crateEdges = edgesOf(fixture, ALPHA);
  assert.deepEqual(crateEdges.out.map((edge) => edge.kind), [
    'contains',
    'contains',
    'contains',
    'contains',
    'depends_on',
    'depends_on',
    'documented_by',
    'documented_by',
    'decided_by',
  ]);
  assert.deepEqual(crateEdges.in.map((edge) => edge.kind), ['depends_on']);
});

test('dimensionsFor and labelStyleFor return the contracted sizes and label styles', () => {
  const cases = [
    ['crate', { width: 240, height: 56 }, { fontSize: 22, fontWeight: 600 }],
    ['package', { width: 240, height: 56 }, { fontSize: 22, fontWeight: 600 }],
    ['module', { width: 220, height: 46 }, { fontSize: 17, fontWeight: 500 }],
    ['file', { width: 220, height: 42 }, { fontSize: 15, fontWeight: 400 }],
    ['symbol', { width: 220, height: 42 }, { fontSize: 15, fontWeight: 400 }],
    ['unknown_kind', { width: 220, height: 42 }, { fontSize: 15, fontWeight: 400 }],
  ];
  for (const [kind, dims, style] of cases) {
    assert.deepEqual(dimensionsFor({ kind }), dims, `dimensionsFor(${kind})`);
    assert.deepEqual(labelStyleFor(kind), style, `labelStyleFor(${kind})`);
  }
});

test('overview nodes carry the contracted box sizes', () => {
  const crates = overview(sample, { packages: false });
  assert.ok(crates.nodes.length > 0);
  for (const node of crates.nodes) {
    assert.equal(node.width, 240);
    assert.equal(node.height, 56);
  }
  const all = overview(sample, { packages: true });
  assert.ok(all.nodes.some((node) => node.kind === 'package'));
  for (const node of all.nodes) {
    assert.equal(node.width, 240);
    assert.equal(node.height, 56);
  }
});

test('sample graph is read-only and dist has no CDN URLs', () => {
  assert.deepEqual(readFileSync(samplePath), sampleBytes);

  const dist = join(here, '..', 'dist');
  const jsPath = join(dist, 'atlas.js');
  const htmlPath = join(dist, 'index.html');
  assert.ok(existsSync(jsPath), 'dist/atlas.js is missing; run npm run build first');
  assert.ok(existsSync(htmlPath), 'dist/index.html is missing; run npm run build first');
  const js = readFileSync(jsPath, 'utf8');
  const html = readFileSync(htmlPath, 'utf8');
  for (const forbidden of ['esm.sh', 'jsdelivr', 'unpkg']) {
    assert.ok(!js.includes(forbidden), `dist/atlas.js contains ${forbidden}`);
    assert.ok(!html.includes(forbidden), `dist/index.html contains ${forbidden}`);
  }
  assert.ok(!html.includes('<script src="http'), 'dist/index.html loads a remote script');
});
