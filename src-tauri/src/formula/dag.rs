use std::collections::HashMap;
use petgraph::graph::{DiGraph, NodeIndex};
use petgraph::algo::toposort;
use petgraph::visit::EdgeRef;

/// A cell in the workbook: sheet index, row, column.
pub type CellKey = (usize, u32, u32);

/// Which cells must be evaluated before which, across the whole workbook.
pub struct DependencyGraph {
    graph: DiGraph<CellKey, ()>,
    node_map: HashMap<CellKey, NodeIndex>,
}

impl DependencyGraph {
    pub fn new() -> Self {
        Self {
            graph: DiGraph::new(),
            node_map: HashMap::new(),
        }
    }

    fn get_or_create_node(&mut self, key: CellKey) -> NodeIndex {
        if let Some(&idx) = self.node_map.get(&key) {
            idx
        } else {
            let idx = self.graph.add_node(key);
            self.node_map.insert(key, idx);
            idx
        }
    }

    pub fn update_cell_dependencies(&mut self, cell: CellKey, dependencies: &[CellKey]) {
        let cell_idx = self.get_or_create_node(cell);

        // Remove incoming edges to cell (clear previous dependencies)
        let incoming: Vec<_> = self
            .graph
            .edges_directed(cell_idx, petgraph::Direction::Incoming)
            .map(|e| e.id())
            .collect();
        for edge_id in incoming {
            self.graph.remove_edge(edge_id);
        }

        // Add edge: Dependency -> Cell (Dependency must be evaluated before Cell)
        for dep in dependencies {
            let dep_idx = self.get_or_create_node(*dep);
            self.graph.add_edge(dep_idx, cell_idx, ());
        }
    }

    /// Drop one node, so the rest of the workbook can still be sorted after
    /// the node was marked as part of a circular reference.
    pub fn remove_node(&mut self, key: CellKey) {
        if let Some(idx) = self.node_map.remove(&key) {
            self.graph.remove_node(idx);
        }
    }

    pub fn get_eval_order(&self) -> Result<Vec<CellKey>, CellKey> {
        match toposort(&self.graph, None) {
            Ok(nodes) => {
                let order = nodes
                    .into_iter()
                    .filter_map(|n| self.graph.node_weight(n).copied())
                    .collect();
                Ok(order)
            }
            Err(cycle) => {
                let key = self.graph.node_weight(cycle.node_id()).copied().unwrap_or((0, 1, 1));
                Err(key)
            }
        }
    }
}
