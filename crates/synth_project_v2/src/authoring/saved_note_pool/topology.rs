use super::*;
use std::collections::BTreeSet;
/// V1 drawn-edge validation and effective terminal; native non-edge dependencies
/// and source compilation belong to subsequent original-owner preparation.
pub(super) fn output(
    graph: &LegacyPooledNoteGraph,
    path: &str,
) -> PoolResult<Option<LegacyNoteNodeKey>> {
    let mut incoming = BTreeMap::new();
    let mut successors = BTreeSet::new();
    let mut inputs = BTreeSet::new();
    let mut indegree: BTreeMap<_, usize> = graph.nodes.keys().map(|key| (*key, 0)).collect();
    let mut outgoing: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for edge in &graph.connections {
        if !inputs.insert((edge.to, &edge.input)) {
            return Err(invalid(path, "multiple writers to one source input"));
        }
        if edge.signal == NoteSignal::Notes {
            if !successors.insert(edge.from) {
                return Err(invalid(path, "source stream fan-out"));
            }
            let _previous = incoming.insert(edge.to, edge.from);
        }
        let degree = indegree
            .get_mut(&edge.to)
            .ok_or_else(|| invalid(path, "missing destination node"))?;
        *degree += 1;
        outgoing.entry(edge.from).or_default().push(edge.to);
    }
    let mut ready: BTreeSet<_> = indegree
        .iter()
        .filter_map(|(id, d)| (*d == 0).then_some(*id))
        .collect();
    let mut visited = 0usize;
    while let Some(node) = ready.pop_first() {
        visited += 1;
        if let Some(next) = outgoing.get(&node) {
            for node in next {
                let degree = indegree
                    .get_mut(node)
                    .ok_or_else(|| invalid(path, "missing destination node"))?;
                *degree -= 1;
                if *degree == 0 {
                    let _inserted = ready.insert(*node);
                }
            }
        }
    }
    if visited != graph.nodes.len() {
        return Err(invalid(path, "cycle in source drawn edges"));
    }
    let mut best = None;
    let mut best_len = 0usize;
    // Sorted SOURCE terminal IDs implement V1's tie rule independently of any
    // future native allocation order. All authored nodes stay in the capture.
    for (terminal, node) in &graph.nodes {
        if !node.config.stream_output() || successors.contains(terminal) {
            continue;
        }
        let mut length = 1usize;
        let mut current = terminal;
        while let Some(previous) = incoming.get(current) {
            length += 1;
            current = previous;
        }
        if length > best_len {
            best = Some(*terminal);
            best_len = length;
        }
    }
    Ok(best)
}
