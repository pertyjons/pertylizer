use super::*;
use std::collections::BTreeSet;
/// Only the descriptor-free V1 graph invariants; port resolution is separate.
pub(super) fn check(graph: &LegacyPooledModGraph, path: &str) -> PoolResult<()> {
    let mut inputs = BTreeSet::new();
    let mut indegree: BTreeMap<_, usize> = graph.nodes.keys().map(|key| (*key, 0)).collect();
    let mut outgoing: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for edge in &graph.connections {
        let from = graph
            .nodes
            .get(&edge.from)
            .ok_or_else(|| invalid(path, "missing source node"))?;
        if matches!(from.config, LegacyModConfig::Target { .. }) {
            return Err(invalid(path, "source is a Target sink"));
        }
        let degree = indegree
            .get_mut(&edge.to)
            .ok_or_else(|| invalid(path, "missing destination node"))?;
        if !inputs.insert((edge.to, &edge.to_port)) {
            return Err(invalid(
                path,
                "duplicate cable or multiple writers to one source input",
            ));
        }
        *degree += 1;
        outgoing.entry(edge.from).or_default().push(edge.to);
    }
    let mut ready: BTreeSet<_> = indegree
        .iter()
        .filter_map(|(key, degree)| (*degree == 0).then_some(*key))
        .collect();
    let mut visited = 0usize;
    while let Some(node) = ready.pop_first() {
        visited += 1;
        if let Some(next) = outgoing.get(&node) {
            for node in next {
                let degree = indegree
                    .get_mut(node)
                    .ok_or_else(|| invalid(path, "missing destination node"))?;
                *degree = degree
                    .checked_sub(1)
                    .ok_or_else(|| invalid(path, "inconsistent source indegree"))?;
                if *degree == 0 && !ready.insert(*node) {
                    return Err(invalid(path, "source node was already ready"));
                }
            }
        }
    }
    if visited != graph.nodes.len() {
        return Err(invalid(path, "cycle in source cables"));
    }
    Ok(())
}
