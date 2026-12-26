// Pure graph-query logic for CRPG Atlas. No React or React Flow imports.

export const NODE_KIND_ORDER = [
  'crate',
  'module',
  'file',
  'symbol',
  'test',
  'adr',
  'document',
  'task',
  'feature',
  'package',
];

export const EDGE_KIND_ORDER = [
  'contains',
  'depends_on',
  'imports',
  'references',
  'documented_by',
  'decided_by',
  'tested_by',
];

export const SEARCH_LIMIT = 20;
export const TESTS_LIMIT = 50;
export const CAVEAT_FALLBACK =
  'tested_by means a test directly names the symbol; it is not coverage.';

const NODE_KIND_RANK = new Map(NODE_KIND_ORDER.map((kind, index) => [kind, index]));
const EDGE_KIND_RANK = new Map(EDGE_KIND_ORDER.map((kind, index) => [kind, index]));

const EVIDENCE_ORDER = [
  'unknown_or_unresolved',
  'inferred',
  'reviewed_manual',
  'documented',
  'observed_structural',
  'observed_exact',
];

function kindRank(kind) {
  return NODE_KIND_RANK.has(kind) ? NODE_KIND_RANK.get(kind) : NODE_KIND_ORDER.length;
}

function edgeKindRank(kind) {
  return EDGE_KIND_RANK.has(kind) ? EDGE_KIND_RANK.get(kind) : EDGE_KIND_ORDER.length;
}

function byId(a, b) {
  return String(a.id).localeCompare(String(b.id));
}

function descendantsOf(index, id) {
  const out = new Set();
  const stack = [id];
  while (stack.length) {
    const current = stack.pop();
    for (const child of index.containsChildren.get(current) || []) {
      if (!out.has(child)) {
        out.add(child);
        stack.push(child);
      }
    }
  }
  return out;
}

export function buildIndex(graph) {
  if (!graph || !Array.isArray(graph.nodes) || !Array.isArray(graph.edges)) {
    throw new TypeError('buildIndex expects a graph with nodes and edges arrays');
  }
  const nodeById = new Map();
  const edgeById = new Map();
  const containsChildren = new Map();
  const containsParents = new Map();
  const edgesByFrom = new Map();
  const edgesByTo = new Map();

  for (const node of graph.nodes) {
    nodeById.set(node.id, node);
  }
  for (const edge of graph.edges) {
    edgeById.set(edge.id, edge);
    if (typeof edge.from === 'string') {
      if (!edgesByFrom.has(edge.from)) edgesByFrom.set(edge.from, []);
      edgesByFrom.get(edge.from).push(edge);
    }
    if (typeof edge.to === 'string') {
      if (!edgesByTo.has(edge.to)) edgesByTo.set(edge.to, []);
      edgesByTo.get(edge.to).push(edge);
    }
    if (edge.kind === 'contains' && typeof edge.to === 'string') {
      if (!containsChildren.has(edge.from)) containsChildren.set(edge.from, []);
      containsChildren.get(edge.from).push(edge.to);
      if (!containsParents.has(edge.to)) containsParents.set(edge.to, []);
      containsParents.get(edge.to).push(edge.from);
    }
  }

  const crates = graph.nodes.filter((node) => node.kind === 'crate');
  const descByCrate = new Map();
  const nodeToCrate = new Map();
  for (const crate of crates) {
    const desc = descendantsOf({ containsChildren }, crate.id);
    descByCrate.set(crate.id, desc);
    nodeToCrate.set(crate.id, crate.id);
    for (const id of desc) {
      if (!nodeToCrate.has(id)) nodeToCrate.set(id, crate.id);
    }
  }

  return {
    graph,
    nodeById,
    edgeById,
    containsChildren,
    containsParents,
    edgesByFrom,
    edgesByTo,
    crates,
    descByCrate,
    nodeToCrate,
  };
}

export function dimensionsFor(node) {
  if (node.kind === 'crate' || node.kind === 'package') return { width: 240, height: 56 };
  if (node.kind === 'module') return { width: 220, height: 46 };
  if (node.kind === 'file' || node.kind === 'symbol') return { width: 220, height: 42 };
  return { width: 220, height: 42 };
}

export function labelStyleFor(kind) {
  if (kind === 'crate' || kind === 'package') return { fontSize: 22, fontWeight: 600 };
  if (kind === 'module') return { fontSize: 17, fontWeight: 500 };
  return { fontSize: 15, fontWeight: 400 };
}

function labelFor(node) {
  if (node.kind === 'package') return node.qualified_name || node.name;
  return node.name;
}

function makeViewNode(node) {
  const dims = dimensionsFor(node);
  return {
    id: node.id,
    kind: node.kind,
    name: node.name,
    label: labelFor(node),
    width: dims.width,
    height: dims.height,
  };
}

function pickEvidenceClass(edgeById, refs) {
  for (const cls of EVIDENCE_ORDER) {
    for (const id of refs) {
      const edge = edgeById.get(id);
      if (edge && edge.evidence_class === cls) return cls;
    }
  }
  return 'observed_structural';
}

function makeViewEdge(edge, source, target, refs, id) {
  return {
    id: id || edge.id,
    source,
    target,
    kind: edge.kind,
    evidenceClass: edge.evidence_class,
    refs,
  };
}

export function overview(index, options = {}) {
  const includePackages = Boolean(options.packages);
  const allowed = new Set();
  for (const node of index.graph.nodes) {
    if (node.kind === 'crate' || (includePackages && node.kind === 'package')) {
      allowed.add(node.id);
    }
  }
  const nodes = index.graph.nodes
    .filter((node) => allowed.has(node.id))
    .map(makeViewNode);
  const edges = [];
  for (const edge of index.graph.edges) {
    if (edge.kind !== 'depends_on' || !edge.to) continue;
    if (!allowed.has(edge.from) || !allowed.has(edge.to)) continue;
    edges.push(makeViewEdge(edge, edge.from, edge.to, [edge.id]));
  }
  const nullTargetIds = index.graph.edges
    .filter((edge) => edge.to === null && allowed.has(edge.from))
    .map((edge) => edge.id);
  return { nodes, edges, nullTargetIds };
}

function isExpanded(expanded, id) {
  if (expanded instanceof Set) return expanded.has(id);
  if (Array.isArray(expanded)) return expanded.includes(id);
  return false;
}

export function crateView(index, crateId, options = {}) {
  const crate = index.nodeById.get(crateId);
  if (!crate || crate.kind !== 'crate') {
    return { nodes: [], edges: [], nullTargetIds: [], crateId };
  }
  const expanded = options.expanded || new Set();
  const includeSymbols = Boolean(options.symbols);
  const desc = index.descByCrate.get(crateId) || new Set();
  const shown = new Set([crateId]);
  const processed = new Set();

  function considerChild(childId, parentExpanded) {
    if (!parentExpanded) return;
    const child = index.nodeById.get(childId);
    if (!child) return;
    if (child.kind === 'test') return;
    if (child.kind === 'module' || child.kind === 'file') {
      shown.add(childId);
      if (child.kind === 'module' && !processed.has(childId)) {
        processed.add(childId);
        for (const grand of index.containsChildren.get(childId) || []) {
          considerChild(grand, isExpanded(expanded, childId));
        }
      }
    } else if (child.kind === 'symbol' && includeSymbols) {
      shown.add(childId);
    }
  }

  for (const childId of index.containsChildren.get(crateId) || []) {
    considerChild(childId, true);
  }

  const kindOrder = { crate: 0, module: 1, file: 2, symbol: 3 };
  const nodes = [...shown]
    .map((id) => index.nodeById.get(id))
    .filter((node) => node && node.kind !== 'test' && kindOrder[node.kind] !== undefined)
    .sort(
      (a, b) =>
        (kindOrder[a.kind] ?? 9) - (kindOrder[b.kind] ?? 9) ||
        String(a.name).localeCompare(String(b.name)) ||
        String(a.id).localeCompare(String(b.id))
    )
    .map(makeViewNode);

  const edges = [];
  for (const edge of index.graph.edges) {
    if (edge.kind === 'contains' && edge.to && shown.has(edge.from) && shown.has(edge.to)) {
      edges.push(makeViewEdge(edge, edge.from, edge.to, [edge.id]));
    }
  }

  function anchorFor(nodeId) {
    const seen = new Set();
    let frontier = [nodeId];
    while (frontier.length) {
      const next = [];
      for (const id of frontier) {
        if (seen.has(id)) continue;
        seen.add(id);
        if (shown.has(id)) return id;
        for (const parent of index.containsParents.get(id) || []) next.push(parent);
      }
      frontier = next;
    }
    return null;
  }

  const groups = new Map();
  for (const edge of index.graph.edges) {
    if (edge.kind !== 'imports' || !edge.to) continue;
    const source = anchorFor(edge.from);
    if (!source) continue;
    const target = anchorFor(edge.to);
    if (!target) continue;
    const key = `${source} => ${target}`;
    let group = groups.get(key);
    if (!group) {
      group = { source, target, refs: [] };
      groups.set(key, group);
    }
    group.refs.push(edge.id);
  }
  for (const [key, group] of groups) {
    edges.push({
      id: `view:imports:${key}`,
      source: group.source,
      target: group.target,
      kind: 'imports',
      evidenceClass: pickEvidenceClass(index.edgeById, group.refs),
      refs: group.refs,
    });
  }

  const nullTargetIds = index.graph.edges
    .filter(
      (edge) =>
        edge.to === null &&
        (edge.from === crateId || desc.has(edge.from) || shown.has(edge.from))
    )
    .map((edge) => edge.id);

  return { nodes, edges, nullTargetIds, crateId };
}

export function neighbours(index, nodeId) {
  const out = index.edgesByFrom.get(nodeId) || [];
  const inEdges = index.edgesByTo.get(nodeId) || [];
  const seen = new Set();
  const edges = [];
  for (const edge of [...out, ...inEdges]) {
    if (seen.has(edge.id)) continue;
    seen.add(edge.id);
    edges.push(edge);
  }
  const nodeIds = new Set([nodeId]);
  for (const edge of edges) {
    if (typeof edge.from === 'string') nodeIds.add(edge.from);
    if (typeof edge.to === 'string') nodeIds.add(edge.to);
  }
  return { id: nodeId, nodeIds: [...nodeIds], out, in: inEdges, edges };
}

function isSubsequence(needle, haystack) {
  const q = String(needle || '').toLowerCase();
  const s = String(haystack || '').toLowerCase();
  if (!q) return false;
  let position = 0;
  for (const char of s) {
    if (char === q[position]) {
      position += 1;
      if (position === q.length) return true;
    }
  }
  return false;
}

export function matchTier(node, query) {
  if (!query) return null;
  let best = null;
  for (const field of ['name', 'qualified_name', 'path']) {
    const value = node[field];
    if (typeof value !== 'string' || !value) continue;
    let tier = null;
    if (value === query) tier = 0;
    else if (value.startsWith(query)) tier = 1;
    else if (value.includes(query)) tier = 2;
    else if (isSubsequence(query, value)) tier = 3;
    if (tier === null) continue;
    if (best === null || tier < best) best = tier;
    if (best === 0) break;
  }
  return best;
}

export function search(index, text) {
  const query = String(text ?? '');
  if (!query) return [];
  const matches = [];
  for (const node of index.graph.nodes) {
    const tier = matchTier(node, query);
    if (tier !== null) matches.push({ tier, node });
  }
  matches.sort(
    (a, b) =>
      a.tier - b.tier ||
      kindRank(a.node.kind) - kindRank(b.node.kind) ||
      String(a.node.id).localeCompare(String(b.node.id))
  );
  return matches.slice(0, SEARCH_LIMIT).map((item) => item.node);
}

export function why(index, nodeId) {
  const node = index.nodeById.get(nodeId);
  if (!node) return [];
  const whyKinds = ['decided_by', 'documented_by'];
  const ancestors = [];
  const queue = [nodeId];
  const visited = new Set([nodeId]);
  while (queue.length) {
    const current = queue.shift();
    for (const edge of index.edgesByTo.get(current) || []) {
      if (edge.kind !== 'contains') continue;
      const parent = edge.from;
      if (typeof parent === 'string' && !visited.has(parent)) {
        visited.add(parent);
        ancestors.push(parent);
        queue.push(parent);
      }
    }
  }

  const entries = [];
  function collect(owner, inheritedFrom) {
    const edges = (index.edgesByFrom.get(owner) || [])
      .filter((edge) => whyKinds.includes(edge.kind))
      .slice()
      .sort(
        (a, b) =>
          whyKinds.indexOf(a.kind) - whyKinds.indexOf(b.kind) ||
          String(a.id).localeCompare(String(b.id))
      );
    for (const edge of edges) {
      entries.push({ edge, inherited_from: inheritedFrom });
    }
  }
  collect(nodeId, null);
  for (const ancestor of ancestors) collect(ancestor, ancestor);
  return entries;
}

export function graphCaveat(graph) {
  const snapshot = graph && graph.snapshot;
  if (snapshot && Array.isArray(snapshot.known_gaps)) {
    for (const gap of snapshot.known_gaps) {
      if (typeof gap === 'string' && gap.includes('tested_by')) return gap;
    }
  }
  return CAVEAT_FALLBACK;
}

export function testsOf(index, nodeId) {
  const node = index.nodeById.get(nodeId);
  if (!node) return { count: 0, edges: [], caveat: graphCaveat(index.graph) };
  const seenIds = new Set();
  const queue = [nodeId];
  while (queue.length) {
    const current = queue.shift();
    if (seenIds.has(current)) continue;
    seenIds.add(current);
    for (const edge of index.edgesByFrom.get(current) || []) {
      if (edge.kind === 'contains' && typeof edge.to === 'string') queue.push(edge.to);
    }
  }
  const found = [];
  const seenEdges = new Set();
  for (const current of [...seenIds].sort()) {
    for (const edge of index.edgesByFrom.get(current) || []) {
      if (edge.kind !== 'tested_by') continue;
      if (seenEdges.has(edge.id)) continue;
      seenEdges.add(edge.id);
      found.push(edge);
    }
  }
  found.sort(byId);
  return {
    count: found.length,
    edges: found.slice(0, TESTS_LIMIT),
    caveat: graphCaveat(index.graph),
  };
}

export function edgesOf(index, nodeId) {
  const sortEdges = (edges) =>
    edges
      .slice()
      .sort(
        (a, b) =>
          edgeKindRank(a.kind) - edgeKindRank(b.kind) ||
          String(a.id).localeCompare(String(b.id))
      );
  return {
    out: sortEdges(index.edgesByFrom.get(nodeId) || []),
    in: sortEdges(index.edgesByTo.get(nodeId) || []),
  };
}
