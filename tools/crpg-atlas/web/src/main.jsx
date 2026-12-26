import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { createRoot } from 'react-dom/client';
import {
  ReactFlow,
  ReactFlowProvider,
  Background,
  Controls,
  Handle,
  Position,
  MarkerType,
  useReactFlow,
} from '@xyflow/react';
import '@xyflow/react/dist/style.css';
import './atlas.css';
import ELKModule from 'elkjs/lib/elk.bundled.js';
import {
  buildIndex,
  overview,
  crateView,
  search,
  why,
  testsOf,
  edgesOf,
  labelStyleFor,
  EDGE_KIND_ORDER,
} from './graph.js';

const ELKClass = ELKModule && ELKModule.default ? ELKModule.default : ELKModule;
const elk = typeof ELKClass === 'function' ? new ELKClass() : ELKClass;

const EVIDENCE_STYLE = {
  observed_exact: { color: '#0969da', dash: null, border: 'solid', label: 'observed_exact (solid)' },
  observed_structural: { color: '#57606a', dash: null, border: 'solid', label: 'observed_structural (solid)' },
  documented: { color: '#8250df', dash: '2 4', border: 'dotted', label: 'documented (dotted)' },
  reviewed_manual: { color: '#1a7f37', dash: '10 4', border: 'dashed', label: 'reviewed_manual (long dash)' },
  inferred: { color: '#bf8700', dash: '6 4', border: 'dashed', label: 'inferred (dashed)' },
  unknown_or_unresolved: { color: '#cf222e', dash: '3 3', border: 'dashed', label: 'unknown_or_unresolved (dashed)' },
};

const NODE_STYLE = {
  crate: { background: '#dbeafe', border: '2px solid #1d4ed8', color: '#0b2a66' },
  package: { background: '#f3f4f6', border: '2px dashed #4b5563', color: '#374151' },
  module: { background: '#dcfce7', border: '1px solid #15803d', color: '#14532d' },
  file: { background: '#fef9c3', border: '1px solid #a16207', color: '#713f12' },
  symbol: { background: '#ede9fe', border: '1px solid #6d28d9', color: '#3b0764' },
  test: { background: '#ffedd5', border: '1px solid #c2410c', color: '#7c2d12' },
  document: { background: '#f1f5f9', border: '1px solid #475569', color: '#1e293b' },
  adr: { background: '#f1f5f9', border: '1px solid #475569', color: '#1e293b' },
  task: { background: '#f1f5f9', border: '1px solid #475569', color: '#1e293b' },
  feature: { background: '#fce7f3', border: '1px solid #be185d', color: '#831843' },
};

const FALLBACK_NODE_STYLE = { background: '#ffffff', border: '1px solid #57606a', color: '#111' };

function boxStyleFor(kind) {
  const style = NODE_STYLE[kind] || FALLBACK_NODE_STYLE;
  return { background: style.background, border: style.border, color: style.color };
}

function expandPathTo(index, nodeId) {
  const out = new Set();
  const seen = new Set([nodeId]);
  const queue = [nodeId];
  while (queue.length) {
    const current = queue.shift();
    for (const parent of index.containsParents.get(current) || []) {
      if (seen.has(parent)) continue;
      seen.add(parent);
      const node = index.nodeById.get(parent);
      if (node && node.kind === 'module') out.add(parent);
      queue.push(parent);
    }
  }
  return out;
}

function groupEdgesByKind(edges) {
  const grouped = new Map();
  for (const edge of edges) {
    if (!grouped.has(edge.kind)) grouped.set(edge.kind, []);
    grouped.get(edge.kind).push(edge);
  }
  const kinds = EDGE_KIND_ORDER.filter((kind) => grouped.has(kind));
  for (const kind of [...grouped.keys()].sort()) {
    if (!kinds.includes(kind)) kinds.push(kind);
  }
  return kinds.map((kind) => [kind, grouped.get(kind)]);
}

function AtlasNode({ data }) {
  return (
    <div className="atlas-node-box" style={data.boxStyle} title={data.title}>
      <Handle type="target" position={Position.Top} />
      <span>{data.label}</span>
      <Handle type="source" position={Position.Bottom} />
    </div>
  );
}

const nodeTypes = { atlas: AtlasNode };

function FreshnessBadge({ status }) {
  if (!status) return <span className="badge unknown">freshness unknown</span>;
  if (status.fresh) return <span className="badge fresh">FRESH</span>;
  return <span className="badge stale">STALE: {status.stale_reason || 'unknown'}</span>;
}

function SourceBlock({ source }) {
  const [state, setState] = useState({ loading: false, data: null, error: null });
  const showSource = async () => {
    setState({ loading: true, data: null, error: null });
    try {
      const url = `/source?path=${encodeURIComponent(source.path)}&start=${source.start_line}&end=${source.end_line}`;
      const response = await fetch(url);
      if (!response.ok) {
        const text = await response.text();
        throw new Error(`HTTP ${response.status}${text ? ': ' + text.trim() : ''}`);
      }
      const data = await response.json();
      setState({ loading: false, data, error: null });
    } catch (err) {
      setState({ loading: false, data: null, error: String(err && err.message ? err.message : err) });
    }
  };
  const changedText = (value) => {
    if (value === true) return 'changed since graph commit';
    if (value === false) return 'unchanged since graph commit';
    return 'change status unknown';
  };
  return (
    <div className="source-block">
      <div className="mono">
        {source.path}:{source.start_line}-{source.end_line}
        {source.text ? <span className="muted"> — {source.text}</span> : null}{' '}
        <button className="link" onClick={showSource} disabled={state.loading}>
          {state.loading ? 'loading…' : 'show source'}
        </button>
      </div>
      {state.error ? <div className="banner error small">{state.error}</div> : null}
      {state.data ? (
        <div className="source-lines">
          <div className="muted small">{changedText(state.data.changed_since_graph)}</div>
          <pre className="json">
            {(state.data.lines || [])
              .map((line, index) => `${String(state.data.start + index).padStart(4)} | ${line}`)
              .join('\n')}
          </pre>
        </div>
      ) : null}
    </div>
  );
}

function EdgePanel({ refIds, idx, onSelectNode }) {
  const edges = refIds.map((id) => idx.edgeById.get(id)).filter(Boolean);
  return (
    <div>
      <h3>Edge evidence{edges.length > 1 ? ` (${edges.length} edges)` : ''}</h3>
      {edges.map((edge) => {
        const from = idx.nodeById.get(edge.from);
        const to = edge.to ? idx.nodeById.get(edge.to) : null;
        return (
          <div key={edge.id} className="edge-card">
            <div className="mono small">{edge.id}</div>
            <table className="fields">
              <tbody>
                <tr><th>kind</th><td>{edge.kind}</td></tr>
                <tr>
                  <th>from</th>
                  <td>
                    <button className="link" onClick={() => onSelectNode(edge.from)}>
                      {from ? `${from.kind}:${from.name}` : edge.from}
                    </button>
                  </td>
                </tr>
                <tr>
                  <th>to</th>
                  <td>
                    {edge.to ? (
                      <button className="link" onClick={() => onSelectNode(edge.to)}>
                        {to ? `${to.kind}:${to.name}` : edge.to}
                      </button>
                    ) : (
                      <span className="muted">null (unresolved, no target)</span>
                    )}
                  </td>
                </tr>
                <tr><th>evidence_class</th><td>{edge.evidence_class}</td></tr>
                <tr>
                  <th>extractor</th>
                  <td>
                    {edge.extractor ? `${edge.extractor.name} ${edge.extractor.version}` : '(none)'}
                    {edge.extractor && edge.extractor.method ? (
                      <div className="muted">{edge.extractor.method}</div>
                    ) : null}
                  </td>
                </tr>
                {edge.sources ? (
                  <tr>
                    <th>sources</th>
                    <td>
                      {edge.sources.map((source, index) => (
                        <SourceBlock key={index} source={source} />
                      ))}
                    </td>
                  </tr>
                ) : null}
                {edge.no_source_reason ? (
                  <tr><th>no_source_reason</th><td>{edge.no_source_reason}</td></tr>
                ) : null}
                {edge.unresolved ? (
                  <tr>
                    <th>unresolved</th>
                    <td>
                      {edge.unresolved.reason}
                      {edge.unresolved.candidates && edge.unresolved.candidates.length ? (
                        <ul>
                          {edge.unresolved.candidates.map((candidate, index) => (
                            <li key={index} className="mono">
                              {candidate.display} — {candidate.path}:{candidate.start_line}
                              {candidate.node_id ? ` (${candidate.node_id})` : ''}
                            </li>
                          ))}
                        </ul>
                      ) : null}
                    </td>
                  </tr>
                ) : null}
                {edge.attrs ? (
                  <tr><th>attrs</th><td><pre className="json">{JSON.stringify(edge.attrs, null, 2)}</pre></td></tr>
                ) : null}
              </tbody>
            </table>
          </div>
        );
      })}
    </div>
  );
}

function NodePanel({ node, idx, onSelectNode, onSelectEdge }) {
  const edgeGroups = edgesOf(idx, node.id);
  const whyEntries = why(idx, node.id);
  const tests = testsOf(idx, node.id);

  const renderEdgeRow = (edge, direction) => {
    const otherId = direction === 'out' ? edge.to : edge.from;
    const other = otherId ? idx.nodeById.get(otherId) : null;
    return (
      <li key={edge.id}>
        {otherId ? (
          <button className="link" onClick={() => onSelectNode(otherId)}>
            {other ? `${other.kind}:${other.name}` : otherId}
          </button>
        ) : (
          <span className="muted">(unresolved target)</span>
        )}{' '}
        <span className="muted">[{edge.evidence_class}]</span>{' '}
        <button className="link small" onClick={() => onSelectEdge(edge.id)}>evidence</button>
      </li>
    );
  };

  const renderEdgeGroups = (groups, direction) => {
    if (!groups.length) return <p className="muted">none</p>;
    return groups.map(([kind, edges]) => (
      <div key={kind}>
        <div className="group-title">{kind} ({edges.length})</div>
        <ul className="edge-list">
          {edges.map((edge) => renderEdgeRow(edge, direction))}
        </ul>
      </div>
    ));
  };

  return (
    <div>
      <h3>Node</h3>
      <table className="fields">
        <tbody>
          <tr><th>kind</th><td>{node.kind}</td></tr>
          <tr><th>name</th><td>{node.name}</td></tr>
          <tr><th>id</th><td className="mono">{node.id}</td></tr>
          {node.qualified_name ? (
            <tr><th>qualified_name</th><td className="mono">{node.qualified_name}</td></tr>
          ) : null}
          {node.path ? (
            <tr><th>path</th><td className="mono">{node.path}</td></tr>
          ) : (
            <tr><th>path</th><td className="muted">(none; external package)</td></tr>
          )}
          {node.span ? (
            <tr>
              <th>span</th>
              <td className="mono">{node.span.path}:{node.span.start_line}-{node.span.end_line}</td>
            </tr>
          ) : (
            <tr>
              <th>span</th>
              <td className="muted">
                {node.provenance && node.provenance.no_span_reason
                  ? node.provenance.no_span_reason
                  : '(none)'}
              </td>
            </tr>
          )}
          <tr>
            <th>extractor</th>
            <td>
              {node.provenance && node.provenance.extractor
                ? `${node.provenance.extractor.name} ${node.provenance.extractor.version}`
                : '(none)'}
              {node.provenance && node.provenance.extractor && node.provenance.extractor.method ? (
                <div className="muted">{node.provenance.extractor.method}</div>
              ) : null}
            </td>
          </tr>
          {node.attrs ? (
            <tr><th>attrs</th><td><pre className="json">{JSON.stringify(node.attrs, null, 2)}</pre></td></tr>
          ) : null}
        </tbody>
      </table>

      <h4>Depends on ({edgeGroups.out.length})</h4>
      {renderEdgeGroups(groupEdgesByKind(edgeGroups.out), 'out')}

      <h4>Used by ({edgeGroups.in.length})</h4>
      {renderEdgeGroups(groupEdgesByKind(edgeGroups.in), 'in')}

      <h4>Why ({whyEntries.length})</h4>
      {whyEntries.length ? (
        <ul className="edge-list">
          {whyEntries.map(({ edge, inherited_from: inheritedFrom }) => {
            const target = edge.to ? idx.nodeById.get(edge.to) : null;
            const ancestor = inheritedFrom ? idx.nodeById.get(inheritedFrom) : null;
            return (
              <li key={`${inheritedFrom || 'direct'}:${edge.id}`}>
                <span className="muted">{edge.kind}</span>{' '}
                {edge.to ? (
                  <button className="link" onClick={() => onSelectNode(edge.to)}>
                    {target ? `${target.kind}:${target.name}` : edge.to}
                  </button>
                ) : (
                  <span className="muted">(unresolved target)</span>
                )}{' '}
                <span className="muted">[{edge.evidence_class}]</span>{' '}
                <span className="muted">
                  {inheritedFrom
                    ? `inherited from ${ancestor ? ancestor.name : inheritedFrom} (${inheritedFrom})`
                    : 'direct'}
                </span>{' '}
                <button className="link small" onClick={() => onSelectEdge(edge.id)}>evidence</button>
              </li>
            );
          })}
        </ul>
      ) : (
        <p className="muted">no decided_by or documented_by edges</p>
      )}

      <h4>Tests ({tests.count})</h4>
      <p className="muted small">{tests.caveat}</p>
      {tests.count === 0 ? (
        <p className="muted">no tested_by edges</p>
      ) : (
        <>
          {tests.count > tests.edges.length ? (
            <p className="muted small">showing first {tests.edges.length} of {tests.count}</p>
          ) : null}
          <ul className="edge-list">
            {tests.edges.map((edge) => {
              const testNode = edge.to ? idx.nodeById.get(edge.to) : null;
              const location = testNode && testNode.span
                ? `${testNode.span.path}:${testNode.span.start_line}`
                : (testNode && testNode.path) || '';
              return (
                <li key={edge.id}>
                  {edge.to ? (
                    <button className="link" onClick={() => onSelectNode(edge.to)}>
                      {testNode ? testNode.name : edge.to}
                    </button>
                  ) : (
                    <span className="muted">(unresolved test)</span>
                  )}{' '}
                  <span className="muted mono">{location}</span>{' '}
                  <span className="muted">[{edge.evidence_class}]</span>{' '}
                  <button className="link small" onClick={() => onSelectEdge(edge.id)}>evidence</button>
                </li>
              );
            })}
          </ul>
        </>
      )}
    </div>
  );
}

function AtlasApp() {
  const rf = useReactFlow();
  const [graph, setGraph] = useState(null);
  const [loadError, setLoadError] = useState(null);
  const [status, setStatus] = useState(null);
  const [view, setView] = useState('overview');
  const [selectedCrate, setSelectedCrate] = useState(null);
  const [expanded, setExpanded] = useState(() => new Set());
  const [showPackages, setShowPackages] = useState(false);
  const [showSymbols, setShowSymbols] = useState(false);
  const [selection, setSelection] = useState(null);
  const [baseNodes, setBaseNodes] = useState([]);
  const [baseEdges, setBaseEdges] = useState([]);
  const [layoutMs, setLayoutMs] = useState(null);
  const [layoutInfo, setLayoutInfo] = useState(null);
  const [loading, setLoading] = useState(false);
  const [viewError, setViewError] = useState(null);
  const [layoutSeq, setLayoutSeq] = useState(0);
  const [query, setQuery] = useState('');
  const [showResults, setShowResults] = useState(false);
  const seqRef = useRef(0);
  const pendingFocusRef = useRef(null);

  const idx = useMemo(() => (graph ? buildIndex(graph) : null), [graph]);

  const acceptGraph = useCallback((json) => {
    if (!json || !Array.isArray(json.nodes) || !Array.isArray(json.edges) || !json.snapshot) {
      setLoadError('The selected file is not a crpg-atlas-graph JSON snapshot (missing nodes, edges or snapshot).');
      return false;
    }
    setLoadError(null);
    setGraph(json);
    setStatus(null);
    setView('overview');
    setSelectedCrate(null);
    setExpanded(new Set());
    setShowPackages(false);
    setShowSymbols(false);
    setSelection(null);
    setQuery('');
    setShowResults(false);
    setBaseNodes([]);
    setBaseEdges([]);
    setLayoutMs(null);
    setLayoutInfo(null);
    pendingFocusRef.current = null;
    return true;
  }, []);

  useEffect(() => {
    let cancelled = false;
    fetch('/graph.json')
      .then((response) => {
        if (!response.ok) throw new Error('HTTP ' + response.status);
        return response.json();
      })
      .then((json) => {
        if (cancelled) return;
        if (!acceptGraph(json)) return;
        fetch('/status.json')
          .then((response) => {
            if (!response.ok) throw new Error('HTTP ' + response.status);
            return response.json();
          })
          .then((data) => {
            if (!cancelled) setStatus(data);
          })
          .catch(() => {
            if (!cancelled) setStatus(null);
          });
      })
      .catch((err) => {
        if (cancelled) return;
        setLoadError(
          'Could not fetch /graph.json (' + err.message + '). Choose a graph JSON file below to load it in memory.'
        );
        setStatus(null);
      });
    return () => {
      cancelled = true;
    };
  }, [acceptGraph]);

  const onFileChange = async (event) => {
    const file = event.target.files && event.target.files[0];
    if (!file) return;
    try {
      const text = await file.text();
      acceptGraph(JSON.parse(text));
    } catch (err) {
      setLoadError('Could not read the chosen JSON file: ' + err.message);
    }
    event.target.value = '';
  };

  useEffect(() => {
    if (!graph || !idx) return undefined;
    let cancelled = false;
    const seq = seqRef.current + 1;
    seqRef.current = seq;
    setLoading(true);
    setViewError(null);

    (async () => {
      try {
        let built;
        if (view === 'overview') {
          built = overview(idx, { packages: showPackages });
        } else if (view === 'crate' && selectedCrate) {
          built = crateView(idx, selectedCrate, { expanded, symbols: showSymbols });
        } else {
          built = { nodes: [], edges: [], nullTargetIds: [] };
        }

        let laid = { children: [] };
        let ms = 0;
        if (built.nodes.length > 0) {
          const spacing = view === 'overview'
            ? { nodeNode: '20', betweenLayers: '40', edgeNodeBetweenLayers: '15' }
            : { nodeNode: '30', betweenLayers: '55', edgeNodeBetweenLayers: '25' };
          const elkGraph = {
            id: 'root',
            layoutOptions: {
              'elk.algorithm': 'layered',
              'elk.direction': 'DOWN',
              'elk.spacing.nodeNode': spacing.nodeNode,
              'elk.layered.spacing.nodeNodeBetweenLayers': spacing.betweenLayers,
              'elk.layered.spacing.edgeNodeBetweenLayers': spacing.edgeNodeBetweenLayers,
              'elk.padding': '[top=15,left=15,bottom=15,right=15]',
            },
            children: built.nodes.map((n) => ({ id: n.id, width: n.width, height: n.height })),
            edges: built.edges.map((e) => ({ id: e.id, sources: [e.source], targets: [e.target] })),
          };
          const t0 = performance.now();
          laid = await elk.layout(elkGraph);
          ms = performance.now() - t0;
        }
        if (cancelled || seq !== seqRef.current) return;
        const positionById = new Map();
        for (const child of laid.children || []) {
          positionById.set(child.id, { x: child.x || 0, y: child.y || 0 });
        }
        const nodesWithPositions = built.nodes.map((n) => {
          const p = positionById.get(n.id) || { x: 0, y: 0 };
          return { ...n, x: p.x, y: p.y };
        });
        setBaseNodes(nodesWithPositions);
        setBaseEdges(built.edges);
        setLayoutMs(ms);
        setLayoutInfo({
          view,
          nodeCount: built.nodes.length,
          edgeCount: built.edges.length,
          refEdgeCount: built.edges.reduce((sum, e) => sum + e.refs.length, 0),
          nullTargetIds: built.nullTargetIds || [],
          crateName: view === 'crate' && selectedCrate
            ? (idx.nodeById.get(selectedCrate) || {}).name || null
            : null,
        });
        setLayoutSeq((s) => s + 1);
        setLoading(false);
      } catch (err) {
        if (!cancelled && seq === seqRef.current) {
          setViewError(String(err && err.message ? err.message : err));
          setLoading(false);
        }
      }
    })();

    return () => {
      cancelled = true;
    };
  }, [graph, idx, view, selectedCrate, expanded, showPackages, showSymbols]);

  useEffect(() => {
    if (!layoutSeq || !baseNodes.length) return undefined;
    const timer = setTimeout(() => {
      const focusId = pendingFocusRef.current;
      if (focusId) {
        const hit = baseNodes.find((n) => n.id === focusId);
        if (hit) {
          pendingFocusRef.current = null;
          rf.setCenter(hit.x + hit.width / 2, hit.y + hit.height / 2, { zoom: 1.15, duration: 250 });
          return;
        }
      }
      rf.fitView({ padding: 0.12, duration: 150, maxZoom: 1.25 });
    }, 80);
    return () => clearTimeout(timer);
  }, [layoutSeq, baseNodes, rf]);

  const highlightedIds = useMemo(() => {
    if (!selection || selection.type !== 'node') return null;
    if (!baseNodes.some((n) => n.id === selection.id)) return null;
    const ids = new Set([selection.id]);
    for (const edge of baseEdges) {
      if (edge.source === selection.id) ids.add(edge.target);
      if (edge.target === selection.id) ids.add(edge.source);
    }
    return ids;
  }, [selection, baseNodes, baseEdges]);

  const displayNodes = useMemo(() => baseNodes.map((n) => {
    const isSelected = selection && selection.type === 'node' && selection.id === n.id;
    const isNeighbor = highlightedIds ? highlightedIds.has(n.id) : false;
    const dim = highlightedIds ? !isNeighbor : false;
    const boxStyle = {
      ...boxStyleFor(n.kind),
      ...labelStyleFor(n.kind),
      boxShadow: isSelected
        ? '0 0 0 3px rgba(9,105,218,0.55)'
        : (highlightedIds && isNeighbor ? '0 0 0 2px rgba(9,105,218,0.25)' : 'none'),
    };
    return {
      id: n.id,
      type: 'atlas',
      position: { x: n.x, y: n.y },
      width: n.width,
      height: n.height,
      style: { width: n.width, height: n.height, opacity: dim ? 0.18 : 1 },
      data: { label: n.label, title: n.id, boxStyle, kind: n.kind },
    };
  }), [baseNodes, selection, highlightedIds]);

  const displayEdges = useMemo(() => baseEdges.map((e) => {
    const st = EVIDENCE_STYLE[e.evidenceClass] || EVIDENCE_STYLE.observed_structural;
    const isSelected = selection && selection.type === 'edge' && selection.id === e.id;
    let opacity = 1;
    if (selection && selection.type === 'node' && highlightedIds) {
      opacity = (e.source === selection.id || e.target === selection.id) ? 1 : 0.15;
    } else if (selection && selection.type === 'edge') {
      opacity = isSelected ? 1 : 0.45;
    }
    const style = {
      stroke: st.color,
      strokeWidth: isSelected ? 3 : 1.7,
      opacity,
      ...(st.dash ? { strokeDasharray: st.dash } : {}),
    };
    return {
      id: e.id,
      source: e.source,
      target: e.target,
      style,
      markerEnd: { type: MarkerType.ArrowClosed, color: st.color, width: 12, height: 12 },
      interactionWidth: 14,
      data: { refs: e.refs, kind: e.kind, evidenceClass: e.evidenceClass },
      zIndex: isSelected ? 1000 : 0,
    };
  }), [baseEdges, selection, highlightedIds]);

  const searchResults = useMemo(() => {
    if (!graph || !idx) return [];
    const q = query.trim();
    if (!q) return [];
    return search(idx, q);
  }, [graph, idx, query]);

  const centerOnNode = useCallback((nodeId) => {
    const hit = baseNodes.find((n) => n.id === nodeId);
    if (!hit) return false;
    rf.setCenter(hit.x + hit.width / 2, hit.y + hit.height / 2, { zoom: 1.15, duration: 250 });
    return true;
  }, [baseNodes, rf]);

  const selectSearchResult = useCallback((node) => {
    if (!idx) return;
    setShowResults(false);
    setSelection({ type: 'node', id: node.id });
    pendingFocusRef.current = node.id;

    if (node.kind === 'crate') {
      if (view !== 'overview') {
        setView('overview');
        return;
      }
      if (centerOnNode(node.id)) pendingFocusRef.current = null;
      return;
    }

    if (node.kind === 'package') {
      if (view !== 'overview' || !showPackages) {
        setView('overview');
        setShowPackages(true);
        return;
      }
      if (centerOnNode(node.id)) pendingFocusRef.current = null;
      return;
    }

    if (node.kind === 'module' || node.kind === 'file' || node.kind === 'symbol') {
      const crateId = idx.nodeToCrate.get(node.id);
      if (crateId) {
        const wantSymbols = node.kind === 'symbol' ? true : showSymbols;
        const ancestors = expandPathTo(idx, node.id);
        const missing = [...ancestors].some((id) => !expanded.has(id));
        if (view !== 'crate' || selectedCrate !== crateId || showSymbols !== wantSymbols || missing) {
          const nextExpanded = selectedCrate === crateId ? new Set(expanded) : new Set();
          for (const id of ancestors) nextExpanded.add(id);
          setView('crate');
          setSelectedCrate(crateId);
          setShowSymbols(wantSymbols);
          setExpanded(nextExpanded);
          return;
        }
        if (centerOnNode(node.id)) pendingFocusRef.current = null;
        return;
      }
    }

    pendingFocusRef.current = null;
  }, [idx, view, showPackages, showSymbols, expanded, selectedCrate, centerOnNode]);

  const openCrate = useCallback((crateId) => {
    setSelectedCrate(crateId);
    setExpanded(new Set());
    setShowSymbols(false);
    setView('crate');
    setSelection(null);
    pendingFocusRef.current = null;
  }, []);

  const handleNodeClick = useCallback((_event, rfNode) => {
    const orig = idx && idx.nodeById.get(rfNode.id);
    if (view === 'overview' && orig && orig.kind === 'crate') {
      openCrate(orig.id);
      return;
    }
    if (view === 'crate' && orig && orig.kind === 'module') {
      setExpanded((prev) => {
        const next = new Set(prev);
        if (next.has(orig.id)) next.delete(orig.id);
        else next.add(orig.id);
        return next;
      });
      setSelection({ type: 'node', id: rfNode.id });
      return;
    }
    setSelection({ type: 'node', id: rfNode.id });
  }, [view, idx, openCrate]);

  const handleEdgeClick = useCallback((_event, rfEdge) => {
    setSelection({ type: 'edge', id: rfEdge.id });
  }, []);

  let sidePanel = null;
  if (idx && selection && selection.type === 'node') {
    const node = idx.nodeById.get(selection.id);
    if (node) {
      sidePanel = (
        <NodePanel
          node={node}
          idx={idx}
          onSelectNode={(id) => setSelection({ type: 'node', id })}
          onSelectEdge={(id) => setSelection({ type: 'edge', id })}
        />
      );
    }
  }
  if (!sidePanel && idx && selection && selection.type === 'edge') {
    const base = baseEdges.find((e) => e.id === selection.id);
    const refIds = base ? base.refs : [selection.id];
    sidePanel = (
      <EdgePanel
        refIds={refIds}
        idx={idx}
        onSelectNode={(id) => setSelection({ type: 'node', id })}
      />
    );
  }
  if (!sidePanel) {
    sidePanel = (
      <p className="muted">
        Click a node to highlight its direct dependencies and dependants and show its fields.
        Click an edge to see its evidence. Click a crate in the overview to drill down.
        Click a module in a crate view to expand or collapse its children.
        Search matches name, qualified_name or path.
      </p>
    );
  }

  const crates = idx ? [...idx.crates].sort((a, b) => a.name.localeCompare(b.name)) : [];

  return (
    <div className="app">
      <header>
        <div className="title-row">
          <strong>CRPG Atlas</strong>
          {graph ? (
            <span className="commit-marker">
              schema <b>{graph.schema_version}</b> · commit{' '}
              <b title={graph.snapshot.commit}>{String(graph.snapshot.commit).slice(0, 8)}</b> · indexed_at{' '}
              <b>{graph.snapshot.indexed_at}</b> · <FreshnessBadge status={status} />
            </span>
          ) : (
            <span className="muted">loading graph…</span>
          )}
        </div>
        <div className="controls">
          <button
            className={view === 'overview' ? 'active' : ''}
            onClick={() => { setView('overview'); setSelection(null); }}
          >
            Overview
          </button>
          <label>
            crate{' '}
            <select
              value={selectedCrate || ''}
              onChange={(e) => {
                const id = e.target.value;
                if (id) openCrate(id);
              }}
            >
              <option value="">choose crate…</option>
              {crates.map((c) => (
                <option key={c.id} value={c.id}>{c.name}</option>
              ))}
            </select>
          </label>
          <button
            disabled={view !== 'crate'}
            onClick={() => {
              setView('overview');
              setSelectedCrate(null);
              setExpanded(new Set());
              setShowSymbols(false);
              setSelection(null);
            }}
          >
            Back to overview
          </button>
          <label className={view === 'overview' ? '' : 'muted'}>
            <input
              type="checkbox"
              checked={showPackages}
              disabled={view !== 'overview'}
              onChange={(e) => setShowPackages(e.target.checked)}
            /> packages
          </label>
          <label className={view === 'crate' ? '' : 'muted'}>
            <input
              type="checkbox"
              checked={showSymbols}
              disabled={view !== 'crate'}
              onChange={(e) => setShowSymbols(e.target.checked)}
            /> symbols
          </label>
          <form
            className="search"
            onSubmit={(e) => {
              e.preventDefault();
              if (searchResults[0]) selectSearchResult(searchResults[0]);
            }}
          >
            <input
              type="search"
              placeholder="search name/qualified_name/path"
              value={query}
              onChange={(e) => { setQuery(e.target.value); setShowResults(true); }}
              onFocus={() => setShowResults(true)}
            />
            <button type="submit">find</button>
          </form>
          <label>
            load JSON <input type="file" accept=".json,application/json" onChange={onFileChange} />
          </label>
        </div>
        {showResults && query.trim() ? (
          <div className="search-results">
            {searchResults.length ? (
              searchResults.map((n) => (
                <button key={n.id} className="search-hit" onClick={() => selectSearchResult(n)}>
                  <span className="tag">{n.kind}</span> {n.name}{' '}
                  <span className="muted mono"> {n.path || n.qualified_name || n.id}</span>
                </button>
              ))
            ) : (
              <div className="muted" style={{ padding: '4px 6px' }}>no match</div>
            )}
          </div>
        ) : null}
        <div className="status">
          <span>
            <b>
              {view === 'overview'
                ? 'Overview'
                : `Crate${layoutInfo && layoutInfo.crateName ? ' · ' + layoutInfo.crateName : ''}`}
            </b>
          </span>
          {loading ? (
            <span>laying out with ELK…</span>
          ) : layoutInfo ? (
            <>
              <span>nodes: <b>{layoutInfo.nodeCount}</b></span>
              <span>
                edges: <b>{layoutInfo.edgeCount}</b>
                {layoutInfo.refEdgeCount !== layoutInfo.edgeCount
                  ? ` (from ${layoutInfo.refEdgeCount} graph edges)`
                  : ''}
              </span>
              <span>ELK layout: <b>{layoutMs != null ? layoutMs.toFixed(1) + ' ms' : 'n/a'}</b></span>
              {layoutInfo.nullTargetIds.length ? (
                <span>
                  null-target edges: <b>{layoutInfo.nullTargetIds.length}</b>{' '}
                  {layoutInfo.nullTargetIds.map((id) => (
                    <button key={id} className="link" onClick={() => setSelection({ type: 'edge', id })}>
                      inspect
                    </button>
                  ))}
                </span>
              ) : null}
            </>
          ) : null}
        </div>
        <div className="legend">
          {Object.entries(EVIDENCE_STYLE).map(([cls, st]) => (
            <span key={cls}>
              <i className="swatch" style={{ borderTopColor: st.color, borderTopStyle: st.border }}></i>
              {st.label}
            </span>
          ))}
          <span><i className="swatch box crate"></i>workspace crate</span>
          <span><i className="swatch box package"></i>external package</span>
          <span><i className="swatch box module"></i>module</span>
          <span><i className="swatch box file"></i>file</span>
          <span><i className="swatch box symbol"></i>symbol</span>
        </div>
      </header>
      <div className="main">
        <div className="canvas">
          {loadError ? (
            <div className="banner error">
              {loadError}{' '}
              <label>
                choose graph JSON <input type="file" accept=".json,application/json" onChange={onFileChange} />
              </label>
            </div>
          ) : null}
          {viewError ? <div className="banner error">ELK layout error: {viewError}</div> : null}
          {graph ? (
            <ReactFlow
              nodes={displayNodes}
              edges={displayEdges}
              nodeTypes={nodeTypes}
              onNodeClick={handleNodeClick}
              onEdgeClick={handleEdgeClick}
              onPaneClick={() => setSelection(null)}
              fitView={false}
              minZoom={0.02}
              maxZoom={2.5}
              nodesDraggable={false}
              nodesConnectable={false}
              elementsSelectable={true}
            >
              <Background />
              <Controls />
            </ReactFlow>
          ) : (
            <div className="banner">Waiting for graph data…</div>
          )}
        </div>
        <aside className="side">{sidePanel}</aside>
      </div>
    </div>
  );
}

createRoot(document.getElementById('root')).render(
  <ReactFlowProvider>
    <AtlasApp />
  </ReactFlowProvider>
);
