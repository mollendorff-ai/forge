//! Decision Tree Configuration
//!
//! Handles parsing and validation of decision tree structures from YAML.

use serde::{Deserialize, Serialize};

/// Type of node in the decision tree
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NodeType {
    /// Choice point (we control)
    Decision,
    /// Uncertainty (we don't control)
    Chance,
    /// End state with value
    Terminal,
}

/// A branch from a node
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Branch {
    /// Cost incurred when taking this branch (for decision nodes)
    #[serde(default)]
    pub cost: f64,
    /// Probability of this outcome (for chance nodes, must sum to 1.0)
    #[serde(default)]
    pub probability: f64,
    /// Terminal value if this is an endpoint
    pub value: Option<f64>,
    /// Next node reference if not terminal
    pub next: Option<String>,
}

impl Branch {
    /// Create a terminal branch with a value
    #[must_use]
    pub const fn terminal(value: f64) -> Self {
        Self {
            cost: 0.0,
            probability: 0.0,
            value: Some(value),
            next: None,
        }
    }

    /// Create a continuation branch
    #[must_use]
    pub fn continuation(next: &str) -> Self {
        Self {
            cost: 0.0,
            probability: 0.0,
            value: None,
            next: Some(next.to_string()),
        }
    }

    /// Add a cost to this branch
    #[must_use]
    pub const fn with_cost(mut self, cost: f64) -> Self {
        self.cost = cost;
        self
    }

    /// Add a probability to this branch
    #[must_use]
    pub const fn with_probability(mut self, probability: f64) -> Self {
        self.probability = probability;
        self
    }

    /// Check if this branch is terminal
    #[must_use]
    pub const fn is_terminal(&self) -> bool {
        self.value.is_some() && self.next.is_none()
    }
}

/// A node in the decision tree
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    /// Type of node
    #[serde(rename = "type")]
    pub node_type: NodeType,
    /// Human-readable name
    #[serde(default)]
    pub name: String,
    /// Branches from this node
    pub branches: indexmap::IndexMap<String, Branch>,
}

impl Node {
    /// Create a new decision node
    #[must_use]
    pub fn decision(name: &str) -> Self {
        Self {
            node_type: NodeType::Decision,
            name: name.to_string(),
            branches: indexmap::IndexMap::new(),
        }
    }

    /// Create a new chance node
    #[must_use]
    pub fn chance(name: &str) -> Self {
        Self {
            node_type: NodeType::Chance,
            name: name.to_string(),
            branches: indexmap::IndexMap::new(),
        }
    }

    /// Add a branch to this node
    #[must_use]
    pub fn with_branch(mut self, name: &str, branch: Branch) -> Self {
        self.branches.insert(name.to_string(), branch);
        self
    }

    /// Validate node structure
    ///
    /// # Errors
    ///
    /// Returns an error if the node has no branches or chance node probabilities
    /// do not sum to 1.0.
    pub fn validate(&self, id: &str) -> Result<(), String> {
        const TOLERANCE: f64 = 0.001;
        let name = self.label(id);

        if self.branches.is_empty() {
            return Err(format!("Node '{name}' has no branches"));
        }

        if self.node_type == NodeType::Chance {
            let total_prob: f64 = self.branches.values().map(|b| b.probability).sum();
            if (total_prob - 1.0).abs() > TOLERANCE {
                return Err(format!(
                    "Chance node '{name}' probabilities must sum to 1.0, got {total_prob:.4}"
                ));
            }
        }

        Ok(())
    }
}

impl Node {
    /// The node's name, or its id when it has none
    #[must_use]
    pub fn label<'a>(&'a self, id: &'a str) -> &'a str {
        if self.name.is_empty() {
            id
        } else {
            &self.name
        }
    }

    /// Each branch is an end (`value:`) or a way on (`next:`), not both, and
    /// a chance node's probabilities are probabilities. Messages name a
    /// branch as `--vary` does, `id.branch`.
    fn check_branches(&self, id: &str) -> Result<(), String> {
        for (branch_name, branch) in &self.branches {
            if branch.value.is_some() && branch.next.is_some() {
                return Err(format!(
                    "{id}.{branch_name}: give value: for an end or next: for a node, not both"
                ));
            }
            if self.node_type == NodeType::Chance && !(0.0..=1.0).contains(&branch.probability) {
                return Err(format!(
                    "{id}.{branch_name}: a probability is between 0 and 1, not {}",
                    branch.probability
                ));
            }
        }
        Ok(())
    }
}

/// Configuration for a decision tree
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DecisionTreeConfig {
    /// Name of the decision tree
    #[serde(default)]
    pub name: String,
    /// Root node definition
    pub root: Option<Node>,
    /// Additional nodes by name
    #[serde(default)]
    pub nodes: indexmap::IndexMap<String, Node>,
}

impl DecisionTreeConfig {
    /// Create a new empty configuration
    #[must_use]
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            root: None,
            nodes: indexmap::IndexMap::new(),
        }
    }

    /// Set the root node
    #[must_use]
    pub fn with_root(mut self, root: Node) -> Self {
        self.root = Some(root);
        self
    }

    /// Add a named node
    #[must_use]
    pub fn with_node(mut self, name: &str, node: Node) -> Self {
        self.nodes.insert(name.to_string(), node);
        self
    }

    /// Validate the configuration
    ///
    /// # Errors
    ///
    /// Returns an error if the tree has no root, any node is invalid,
    /// references are broken, or the graph contains cycles.
    pub fn validate(&self) -> Result<(), String> {
        let root = self.root.as_ref().ok_or("No root node defined")?;
        root.check_branches("root")?;
        root.validate("root")?;

        // Validate all referenced nodes exist
        self.validate_references(root)?;

        // Validate all nodes
        for (name, node) in &self.nodes {
            node.check_branches(name)?;
            node.validate(name)
                .map_err(|e| format!("Node '{name}': {e}"))?;
            self.validate_references(node)?;
        }

        // Check for cycles
        self.check_cycles(root)?;

        Ok(())
    }

    /// Validate that all referenced nodes exist
    fn validate_references(&self, node: &Node) -> Result<(), String> {
        for (branch_name, branch) in &node.branches {
            if let Some(ref next) = branch.next {
                if !self.nodes.contains_key(next) {
                    return Err(format!(
                        "Branch '{branch_name}' references non-existent node '{next}'"
                    ));
                }
            }
        }
        Ok(())
    }

    /// Check for cycles in the tree (must be a DAG)
    ///
    /// Walked with a stack of its own: a chain of any length is checked on a
    /// thread of any size.
    fn check_cycles(&self, root: &Node) -> Result<(), String> {
        let mut visited = std::collections::HashSet::from(["root"]);
        let mut active = std::collections::HashSet::from(["root"]);
        let mut stack = vec![("root", self.successors(root))];
        while let Some((name, successors)) = stack.last_mut() {
            let Some((next, next_node)) = successors.next() else {
                active.remove(*name);
                stack.pop();
                continue;
            };
            if active.contains(next.as_str()) {
                return Err(format!("Cycle detected involving node '{next}'"));
            }
            if visited.insert(next.as_str()) {
                active.insert(next.as_str());
                stack.push((next.as_str(), self.successors(next_node)));
            }
        }
        Ok(())
    }

    /// The nodes a node's branches lead to. Every reference was checked to
    /// exist before this runs.
    fn successors<'a>(
        &'a self,
        node: &'a Node,
    ) -> impl Iterator<Item = (&'a String, &'a Node)> + 'a {
        node.branches
            .values()
            .filter_map(|branch| branch.next.as_ref())
            .filter_map(|next| self.nodes.get_key_value(next))
    }

    /// Get a node by name
    #[must_use]
    pub fn get_node(&self, name: &str) -> Option<&Node> {
        self.nodes.get(name)
    }
}

#[cfg(test)]
mod config_tests {
    use super::*;

    /// A named node that points at a node that is not there is refused like
    /// the root is.
    #[test]
    fn a_named_node_with_a_broken_reference_is_refused() {
        let config = DecisionTreeConfig::new("t")
            .with_root(Node::decision("A").with_branch("go", Branch::continuation("B")))
            .with_node(
                "B",
                Node::decision("B").with_branch("x", Branch::continuation("ghost")),
            );
        assert_eq!(
            config.validate().unwrap_err(),
            "Branch 'x' references non-existent node 'ghost'"
        );
    }

    fn create_rnd_tree() -> DecisionTreeConfig {
        DecisionTreeConfig::new("R&D Investment")
            .with_root(
                Node::decision("Invest in R&D?")
                    .with_branch(
                        "invest",
                        Branch::continuation("tech_outcome").with_cost(2_000_000.0),
                    )
                    .with_branch("dont_invest", Branch::terminal(0.0)),
            )
            .with_node(
                "tech_outcome",
                Node::chance("Technology works?")
                    .with_branch(
                        "success",
                        Branch::continuation("commercialize").with_probability(0.60),
                    )
                    .with_branch(
                        "failure",
                        Branch::terminal(-2_000_000.0).with_probability(0.40),
                    ),
            )
            .with_node(
                "commercialize",
                Node::decision("How to commercialize?")
                    .with_branch("license", Branch::terminal(5_000_000.0))
                    .with_branch(
                        "manufacture",
                        Branch::terminal(8_000_000.0).with_cost(3_000_000.0),
                    ),
            )
    }

    #[test]
    fn test_tree_config_validation() {
        let tree = create_rnd_tree();
        assert!(tree.validate().is_ok());
    }

    #[test]
    fn test_missing_root_rejected() {
        let tree = DecisionTreeConfig::new("Empty");
        let result = tree.validate();
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("No root node"));
    }

    #[test]
    fn test_invalid_reference_rejected() {
        let tree = DecisionTreeConfig::new("Bad Ref").with_root(
            Node::decision("Start").with_branch("go", Branch::continuation("nonexistent")),
        );

        let result = tree.validate();
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("non-existent node"));
    }

    #[test]
    fn test_chance_probabilities_must_sum_to_one() {
        let tree = DecisionTreeConfig::new("Bad Probs").with_root(
            Node::chance("Coin flip")
                .with_branch("heads", Branch::terminal(100.0).with_probability(0.5))
                .with_branch("tails", Branch::terminal(0.0).with_probability(0.3)),
        );

        let result = tree.validate();
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("sum to 1.0"));
    }

    #[test]
    fn test_cycle_detection() {
        let tree = DecisionTreeConfig::new("Cycle")
            .with_root(Node::decision("A").with_branch("go", Branch::continuation("b")))
            .with_node(
                "b",
                Node::decision("B").with_branch("back", Branch::continuation("b")),
            );

        let result = tree.validate();
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("Cycle"));
    }

    #[test]
    fn a_branch_is_terminal_when_it_has_a_value_and_no_next_node() {
        assert!(Branch::terminal(5.0).is_terminal());
        assert!(!Branch::continuation("b").is_terminal());
        let both = Branch {
            next: Some("b".to_string()),
            ..Branch::terminal(5.0)
        };
        assert!(!both.is_terminal());
        let b = Branch::terminal(1.0).with_cost(2.0).with_probability(0.25);
        assert!((b.cost - 2.0).abs() < f64::EPSILON);
        assert!((b.probability - 0.25).abs() < f64::EPSILON);
    }

    #[test]
    fn a_node_without_branches_is_refused() {
        let error = Node::decision("Empty").validate("e").unwrap_err();
        assert_eq!(error, "Node 'Empty' has no branches");
        let tree = DecisionTreeConfig::new("t")
            .with_root(Node::decision("A").with_branch("go", Branch::continuation("b")))
            .with_node("b", Node::chance("Empty chance"));
        assert_eq!(
            tree.validate().unwrap_err(),
            "Node 'b': Node 'Empty chance' has no branches"
        );
    }

    #[test]
    fn a_valid_tree_with_a_shared_node_validates() {
        // Both branches lead to the same node: a DAG, not a cycle
        let tree = DecisionTreeConfig::new("diamond")
            .with_root(
                Node::decision("A")
                    .with_branch("left", Branch::continuation("end"))
                    .with_branch("right", Branch::continuation("end")),
            )
            .with_node(
                "end",
                Node::chance("Flip")
                    .with_branch("up", Branch::terminal(1.0).with_probability(0.5))
                    .with_branch("down", Branch::terminal(0.0).with_probability(0.5)),
            );
        assert_eq!(tree.validate(), Ok(()));
        assert_eq!(tree.get_node("end").unwrap().name, "Flip");
        assert!(tree.get_node("missing").is_none());
    }
}
