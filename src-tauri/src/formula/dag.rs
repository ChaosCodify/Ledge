use std::collections::HashMap;
use petgraph::graph::{DiGraph, NodeIndex};
use petgraph::algo::toposort;
use petgraph::visit::EdgeRef;


pub struct DependencyGraph {
    graph: DiGraph<(u32, u32), ()>,
    node_map: HashMap<(u32, u32), NodeIndex>,
}

impl DependencyGraph {
    pub fn new() -> Self {
        Self {
            graph: DiGraph::new(),
            node_map: HashMap::new(),
        }
    }

    fn get_or_create_node(&mut self, row: u32, col: u32) -> NodeIndex {
        if let Some(&idx) = self.node_map.get(&(row, col)) {
            idx
        } else {
            let idx = self.graph.add_node((row, col));
            self.node_map.insert((row, col), idx);
            idx
        }
    }

    pub fn update_cell_dependencies(&mut self, cell: (u32, u32), dependencies: &[ (u32, u32) ]) {
        let cell_idx = self.get_or_create_node(cell.0, cell.1);

        // Remove incoming edges to cell (clear previous dependencies)
        let incoming: Vec<_> = self.graph.edges_directed(cell_idx, petgraph::Direction::Incoming).map(|e| e.id()).collect();
        for edge_id in incoming {
            self.graph.remove_edge(edge_id);
        }

        // Add edge: Dependency -> Cell (Dependency must be evaluated before Cell)
        for dep in dependencies {
            let dep_idx = self.get_or_create_node(dep.0, dep.1);
            self.graph.add_edge(dep_idx, cell_idx, ());
        }
    }

    pub fn get_eval_order(&self) -> Result<Vec<(u32, u32)>, (u32, u32)> {
        match toposort(&self.graph, None) {
            Ok(nodes) => {
                let order = nodes.into_iter().filter_map(|n| self.graph.node_weight(n).copied()).collect();
                Ok(order)
            }
            Err(cycle) => {
                let node_coord = self.graph.node_weight(cycle.node_id()).copied().unwrap_or((1, 1));
                Err(node_coord)
            }
        }
    }
}
