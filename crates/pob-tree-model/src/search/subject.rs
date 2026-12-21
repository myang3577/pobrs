//! The searchable lines and the state of one node.

use pob_format::search::{LineTest, Subject};

use super::SearchContext;
use crate::layout::{GraphNode, NodeStyle};

/// The nodes of mounted cluster jewels have ids from this one up.
pub(super) const CLUSTER_NODE_ID_MIN: u32 = 65_536;

/// Lines in lower case. The search of each node writes over the lines of the node before, so
/// that the search of a tree allocates only for its first nodes.
#[derive(Debug, Default)]
pub(super) struct Lines {
    lines: Vec<String>,
    len: usize,
}

impl Lines {
    fn clear(&mut self) {
        self.len = 0;
    }

    /// The next line, empty.
    fn next_line(&mut self) -> &mut String {
        if self.len == self.lines.len() {
            self.lines.push(String::new());
        }
        self.len += 1;
        let line = &mut self.lines[self.len - 1];
        line.clear();
        line
    }

    fn push(&mut self, text: &str) {
        let line = self.next_line();
        line.extend(text.chars().flat_map(char::to_lowercase));
    }

    /// Adds a recipe name, such as `GoldenOil`, as it is and with a space between its words.
    fn push_recipe(&mut self, name: &str) {
        self.push(name);
        let line = self.next_line();
        let mut previous = None;
        for c in name.chars() {
            if c.is_ascii_uppercase() && previous.is_some_and(|p: char| p.is_ascii_lowercase()) {
                line.push(' ');
            }
            line.extend(c.to_lowercase());
            previous = Some(c);
        }
    }

    /// Whether a line passes `test`.
    fn any(&self, test: &LineTest) -> bool {
        self.lines
            .iter()
            .take(self.len)
            .any(|line| test.matches(line))
    }
}

/// The searchable lines and the state of one node.
#[derive(Debug)]
pub(super) struct NodeSubject {
    id: String,
    kind: NodeStyle,
    allocated: bool,
    /// Whether the node is a cluster jewel node or a mounted cluster jewel socket.
    cluster: bool,
    /// The name, and the name that a timeless jewel gives.
    names: Lines,
    /// The stat lines, the mastery effect lines, and the lines that a timeless jewel gives.
    stats: Lines,
    /// The recipe names.
    recipes: Lines,
}

impl Subject for NodeSubject {
    fn any_line(&self, field: Option<&'static str>, test: &LineTest) -> bool {
        match field {
            None => self.names.any(test) || self.stats.any(test) || test.matches_exact(&self.id),
            Some("name") => self.names.any(test),
            Some("stat") => self.stats.any(test),
            Some(_) => self.recipes.any(test),
        }
    }

    fn has_flag(&self, flag: &'static str) -> bool {
        match flag {
            "allocated" => self.allocated,
            "unallocated" => !self.allocated,
            "cluster" => self.cluster,
            "keystone" => self.kind == NodeStyle::Keystone,
            "mastery" => self.kind == NodeStyle::Mastery,
            "notable" => self.kind == NodeStyle::Notable,
            "small" => self.kind == NodeStyle::Normal,
            "socket" => self.kind == NodeStyle::Socket,
            _ => false,
        }
    }
}

impl Default for NodeSubject {
    fn default() -> Self {
        Self {
            id: String::new(),
            kind: NodeStyle::Normal,
            allocated: false,
            cluster: false,
            names: Lines::default(),
            stats: Lines::default(),
            recipes: Lines::default(),
        }
    }
}

impl NodeSubject {
    /// Writes the lines and the state of `node`.
    pub(super) fn fill(&mut self, node: &GraphNode, context: &SearchContext<'_>) {
        use std::fmt::Write as _;

        let timeless = context.timeless.get(&node.id);
        self.id.clear();
        let _ = write!(self.id, "{}", node.id);
        self.kind = node.kind;
        self.allocated = context.allocated.contains(&node.id);
        self.cluster = node.id >= CLUSTER_NODE_ID_MIN || context.cluster_sockets.contains(&node.id);
        self.names.clear();
        self.names.push(&node.name);
        self.stats.clear();
        if let Some(timeless) = timeless {
            self.names.push(&timeless.display_name);
        }
        if !timeless.is_some_and(|timeless| timeless.replaced) {
            node.stats.iter().for_each(|line| self.stats.push(line));
        }
        for effect in &node.mastery_effects {
            effect.stats.iter().for_each(|line| self.stats.push(line));
        }
        for variant in &node.variants {
            self.stats.push(&variant.name);
            variant.stats.iter().for_each(|line| self.stats.push(line));
        }
        for line in timeless.into_iter().flat_map(|timeless| &timeless.stats) {
            self.stats.push(line);
        }
        self.recipes.clear();
        node.recipe
            .iter()
            .for_each(|name| self.recipes.push_recipe(name));
    }
}
