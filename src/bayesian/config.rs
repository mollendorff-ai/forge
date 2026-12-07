//! Bayesian Network Configuration
//!
//! Handles parsing and validation of Bayesian network definitions.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Type of node in the Bayesian network
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum NodeType {
    /// Discrete node with finite states
    #[default]
    Discrete,
    /// Continuous node (Gaussian)
    Continuous,
}

/// A node in the Bayesian network. `P` is how a probability is written: a
/// number (`f64`, what inference reads), or in a model a number or a formula
/// over its scalars ([`super::Probability`], ADR-074)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, bound(deserialize = "P: Deserialize<'de>"))]
pub struct BayesianNode<P = f64> {
    /// Node type
    #[serde(default, rename = "type")]
    pub node_type: NodeType,
    /// Possible states (for discrete nodes)
    #[serde(default)]
    pub states: Vec<String>,
    /// Prior probabilities (for root nodes)
    #[serde(default)]
    pub prior: Vec<P>,
    /// Parent node names
    #[serde(default)]
    pub parents: Vec<String>,
    /// Conditional probability table (CPT).
    /// One entry per combination of parent states; the values are the
    /// probabilities of this node's states. With one parent the key is a state
    /// of that parent (`good`). With several parents it lists one state of each
    /// parent, in the order of `parents`, separated by commas (`yes, off`).
    #[serde(default)]
    pub cpt: BTreeMap<String, Vec<P>>,
    /// For continuous nodes: mean
    #[serde(default)]
    pub mean: f64,
    /// For continuous nodes: standard deviation
    #[serde(default)]
    pub std: f64,
}

impl BayesianNode {
    /// Create a new discrete node with states
    pub fn discrete(states: Vec<&str>) -> Self {
        Self {
            node_type: NodeType::Discrete,
            states: states
                .into_iter()
                .map(std::string::ToString::to_string)
                .collect(),
            prior: Vec::new(),
            parents: Vec::new(),
            cpt: BTreeMap::new(),
            mean: 0.0,
            std: 1.0,
        }
    }

    /// Create a new continuous node
    #[must_use]
    pub const fn continuous(mean: f64, std: f64) -> Self {
        Self {
            node_type: NodeType::Continuous,
            states: Vec::new(),
            prior: Vec::new(),
            parents: Vec::new(),
            cpt: BTreeMap::new(),
            mean,
            std,
        }
    }

    /// Set prior probabilities (for root nodes)
    #[must_use]
    pub fn with_prior(mut self, prior: Vec<f64>) -> Self {
        self.prior = prior;
        self
    }

    /// Set parent nodes
    #[must_use]
    pub fn with_parents(mut self, parents: Vec<&str>) -> Self {
        self.parents = parents
            .into_iter()
            .map(std::string::ToString::to_string)
            .collect();
        self
    }

    /// Add CPT entry
    #[must_use]
    pub fn with_cpt_entry(mut self, parent_state: &str, probs: Vec<f64>) -> Self {
        self.cpt.insert(parent_state.to_string(), probs);
        self
    }

    /// Validate the node
    ///
    /// # Errors
    ///
    /// Returns an error if the node configuration is invalid (e.g., missing
    /// states, incorrect prior/CPT dimensions, or probabilities not summing to 1).
    pub fn validate(&self, name: &str) -> Result<(), String> {
        self.validate_shape(name)?;
        self.validate_probabilities(name)
    }

    /// Each probability is from 0 to 1, and each row adds up to 1: checked
    /// once the probabilities are numbers (in a model, after their formulas
    /// are worked out).
    fn validate_probabilities(&self, name: &str) -> Result<(), String> {
        let rows: Vec<(String, &Vec<f64>)> = if self.is_root() {
            vec![("prior probabilities".to_string(), &self.prior)]
        } else {
            self.cpt
                .iter()
                .map(|(key, row)| (format!("CPT entry '{key}'"), row))
                .collect()
        };
        for (what, row) in rows {
            for (state, p) in self.states.iter().zip(row) {
                if !(0.0..=1.0).contains(p) {
                    return Err(format!(
                        "Node '{name}': in its {what}, state '{state}' has {p}; a probability \
                         is from 0 to 1"
                    ));
                }
            }
            let sum: f64 = row.iter().sum();
            if (sum - 1.0).abs() > 0.001 {
                return Err(format!("Node '{name}': {what} must sum to 1.0, got {sum}"));
            }
        }
        Ok(())
    }
}

impl<P> BayesianNode<P> {
    /// The node's shape, whatever its probabilities are: states, a prior or
    /// a table, rows as long as the states.
    ///
    /// # Errors
    ///
    /// Returns an error naming the node when it is continuous, has no
    /// states, or has a prior or table rows of the wrong length.
    pub fn validate_shape(&self, name: &str) -> Result<(), String> {
        if self.node_type == NodeType::Continuous {
            return Err(continuous_refused(name));
        }
        if self.states.is_empty() {
            return Err(format!("Node '{name}': discrete node must have states"));
        }
        if self.is_root() {
            if self.prior.is_empty() {
                return Err(format!(
                    "Node '{name}': root node must have prior probabilities"
                ));
            }
            if self.prior.len() != self.states.len() {
                return Err(format!(
                    "Node '{}': prior length ({}) must match states ({})",
                    name,
                    self.prior.len(),
                    self.states.len()
                ));
            }
            return Ok(());
        }
        if self.cpt.is_empty() {
            return Err(format!("Node '{name}': child node must have CPT"));
        }
        for (key, probs) in &self.cpt {
            if probs.len() != self.states.len() {
                return Err(format!(
                    "Node '{}': CPT entry '{}' length ({}) must match states ({})",
                    name,
                    key,
                    probs.len(),
                    self.states.len()
                ));
            }
        }
        Ok(())
    }

    /// Check if this is a root node
    #[must_use]
    pub const fn is_root(&self) -> bool {
        self.parents.is_empty()
    }
}

/// A continuous node is refused: inference works on discrete states only
/// (ADR-023 lists continuous nodes as future work), and before this a
/// network with one failed inside the engine with "No factors remaining".
fn continuous_refused(name: &str) -> String {
    format!(
        "Node '{name}': continuous nodes are not supported yet; Bayesian networks in Forge \
         are discrete. Give the node states and probabilities instead, such as \
         states: [low, medium, high]"
    )
}

impl BayesianNode {
    /// The CPT row for one combination of parent states, given in the order
    /// of `parents`. Spaces around the commas in a key do not matter.
    #[must_use]
    pub fn cpt_row(&self, parent_states: &[&str]) -> Option<&Vec<f64>> {
        self.cpt
            .iter()
            .find(|(key, _)| split_cpt_key(key) == parent_states)
            .map(|(_, row)| row)
    }

    /// Get probability for a state given parent state
    #[must_use]
    pub fn get_probability(&self, state_idx: usize, parent_state: Option<&str>) -> f64 {
        if self.is_root() {
            self.prior.get(state_idx).copied().unwrap_or(0.0)
        } else if let Some(ps) = parent_state {
            let states: Vec<&str> = split_cpt_key(ps);
            self.cpt_row(&states)
                .and_then(|probs| probs.get(state_idx))
                .copied()
                .unwrap_or(0.0)
        } else {
            0.0
        }
    }
}

/// Configuration for Bayesian network. `P` is how a probability is written,
/// as in [`BayesianNode`]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, bound(deserialize = "P: Deserialize<'de>"))]
pub struct BayesianConfig<P = f64> {
    /// Network name
    #[serde(default)]
    pub name: String,
    /// Nodes by name, in name order: the factors are multiplied in this
    /// order, so a map in an order of its own (a `HashMap`'s is random) moved
    /// the last digit of a probability from one run to the next
    #[serde(default)]
    pub nodes: BTreeMap<String, BayesianNode<P>>,
    /// Named queries, whose posteriors are scalars of the model
    /// (`bayesian_network.<query>.<state>`, ADR-074)
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub queries: BTreeMap<String, Query>,
}

/// A named query: the posterior of `node` given `evidence`, a state of each
/// node named (ADR-074).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Query {
    /// The node whose posterior the query gives
    pub node: String,
    /// The state each node is known to be in
    #[serde(default)]
    pub evidence: BTreeMap<String, String>,
}

impl BayesianConfig {
    /// Create a new configuration
    #[must_use]
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            nodes: BTreeMap::new(),
            queries: BTreeMap::new(),
        }
    }

    /// Add a node
    #[must_use]
    pub fn with_node(mut self, name: &str, node: BayesianNode) -> Self {
        self.nodes.insert(name.to_string(), node);
        self
    }

    /// Validate the configuration
    ///
    /// # Errors
    ///
    /// Returns an error if the network is empty, any node is invalid,
    /// parent references are missing, or the graph contains cycles.
    pub fn validate(&self) -> Result<(), String> {
        self.validate_shape()?;
        for (name, node) in &self.nodes {
            node.validate_probabilities(name)?;
        }
        Ok(())
    }
}

impl<P> BayesianConfig<P> {
    /// The network's shape, whatever its probabilities are: each node's,
    /// the parents and table entries named, no cycle, and each query's node,
    /// evidence and states.
    ///
    /// # Errors
    ///
    /// Returns an error if the network is empty, a node's shape is wrong, a
    /// parent or table entry names nothing, the graph has a cycle, or a
    /// query names a node or state the network does not have.
    pub fn validate_shape(&self) -> Result<(), String> {
        if self.nodes.is_empty() {
            return Err("Network must have at least one node".to_string());
        }

        // Validate each node
        for (name, node) in &self.nodes {
            node.validate_shape(name)?;

            // Check parent references
            for parent in &node.parents {
                if !self.nodes.contains_key(parent) {
                    return Err(format!(
                        "Node '{name}' references non-existent parent '{parent}'"
                    ));
                }
            }

            self.check_cpt_matches_parents(name, node)?;
        }

        // Check for cycles
        self.check_cycles()?;

        for (name, query) in &self.queries {
            self.check_query(name, query)?;
        }
        Ok(())
    }

    /// Each CPT row must name a state of every parent, and every combination
    /// of parent states must have exactly one row; otherwise inference would
    /// use a probability of 0 for the missing rows without saying so.
    fn check_cpt_matches_parents(&self, name: &str, node: &BayesianNode<P>) -> Result<(), String> {
        if node.node_type != NodeType::Discrete || node.parents.is_empty() {
            return Ok(());
        }
        let mut parent_states: Vec<&[String]> = Vec::new();
        for parent in &node.parents {
            let Some(parent_node) = self.nodes.get(parent) else {
                return Ok(());
            };
            parent_states.push(&parent_node.states);
        }
        if let [parent] = node.parents.as_slice() {
            let states = parent_states[0];
            for state in states {
                if !node.cpt.contains_key(state) {
                    return Err(format!(
                        "Node '{name}': CPT has no entry for state '{state}' of parent '{parent}'"
                    ));
                }
            }
            for key in node.cpt.keys() {
                if !states.contains(key) {
                    return Err(format!(
                        "Node '{name}': CPT entry '{key}' is not a state of parent '{parent}'"
                    ));
                }
            }
            return Ok(());
        }

        let parents = node.parents.join(", ");
        for (parent, states) in node.parents.iter().zip(&parent_states) {
            if let Some(state) = states.iter().find(|s| s.contains(CPT_KEY_SEPARATOR)) {
                return Err(format!(
                    "Node '{name}': state '{state}' of parent '{parent}' contains a comma, which separates parent states in CPT entries"
                ));
            }
        }
        let mut seen = std::collections::HashSet::new();
        for key in node.cpt.keys() {
            let parts = split_cpt_key(key);
            let valid = parts.len() == node.parents.len()
                && parts
                    .iter()
                    .zip(&parent_states)
                    .all(|(part, states)| states.iter().any(|s| s == part));
            if !valid {
                return Err(format!(
                    "Node '{name}': CPT entry '{key}' must name one state of each parent ({parents}), in that order, separated by commas"
                ));
            }
            if !seen.insert(parts.join(",")) {
                return Err(format!(
                    "Node '{name}': CPT has two entries for '{}'",
                    parts.join(", ")
                ));
            }
        }
        let combinations: usize = parent_states.iter().map(|s| s.len()).product();
        if seen.len() < combinations {
            let missing = combinations_of(&parent_states)
                .into_iter()
                .find(|c| !seen.contains(&c.join(",")))
                .map(|c| c.join(", "))
                .unwrap_or_default();
            return Err(format!(
                "Node '{name}': CPT has no entry for '{missing}' (parents: {parents}); every combination of parent states needs one"
            ));
        }
        Ok(())
    }

    /// Check for cycles (must be a DAG)
    fn check_cycles(&self) -> Result<(), String> {
        self.walk_parents().1.map_or(Ok(()), |name| {
            Err(format!("Cycle detected involving node '{name}'"))
        })
    }

    /// Get topological order of nodes
    #[must_use]
    pub fn topological_order(&self) -> Vec<String> {
        self.walk_parents().0
    }

    /// Walk every node's parents before the node: the nodes in that order,
    /// and the first node found on its own chain of parents, if any.
    ///
    /// The walk keeps a stack of its own, so a chain of any length is walked
    /// on a thread of any size: a recursive walk of 5,000 nodes overflowed
    /// the servers' 2 MiB threads.
    fn walk_parents(&self) -> (Vec<String>, Option<&str>) {
        let parents_of = |name: &str| {
            self.nodes
                .get(name)
                .map_or(&[][..], |node| node.parents.as_slice())
                .iter()
        };
        let mut order = Vec::new();
        let mut cycle = None;
        let mut visited = std::collections::HashSet::new();
        let mut active = std::collections::HashSet::new();
        let mut stack = Vec::new();
        for start in self.nodes.keys() {
            if !visited.insert(start.as_str()) {
                continue;
            }
            active.insert(start.as_str());
            stack.push((start.as_str(), parents_of(start)));
            while let Some((name, parents)) = stack.last_mut() {
                let Some(parent) = parents.next() else {
                    active.remove(*name);
                    order.push((*name).to_string());
                    stack.pop();
                    continue;
                };
                if active.contains(parent.as_str()) {
                    cycle.get_or_insert(parent.as_str());
                } else if visited.insert(parent.as_str()) {
                    active.insert(parent.as_str());
                    stack.push((parent.as_str(), parents_of(parent)));
                }
            }
        }
        (order, cycle)
    }

    /// Get root nodes
    #[must_use]
    pub fn root_nodes(&self) -> Vec<&str> {
        self.nodes
            .iter()
            .filter(|(_, node)| node.is_root())
            .map(|(name, _)| name.as_str())
            .collect()
    }
}

/// Separates parent states in a CPT entry of a node with several parents.
pub const CPT_KEY_SEPARATOR: char = ',';

/// Splits a CPT entry such as `yes, off` into parent states.
#[must_use]
pub fn split_cpt_key(key: &str) -> Vec<&str> {
    key.split(CPT_KEY_SEPARATOR).map(str::trim).collect()
}

/// Every combination of parent states, the first parent varying slowest.
fn combinations_of<'a>(parent_states: &[&'a [String]]) -> Vec<Vec<&'a str>> {
    let mut out: Vec<Vec<&str>> = vec![Vec::new()];
    for states in parent_states {
        out = out
            .into_iter()
            .flat_map(|prefix| {
                states.iter().map(move |s| {
                    let mut c = prefix.clone();
                    c.push(s.as_str());
                    c
                })
            })
            .collect();
    }
    out
}

#[cfg(test)]
mod config_tests {
    use super::*;

    fn create_credit_risk_network() -> BayesianConfig {
        BayesianConfig::new("Credit Risk")
            .with_node(
                "economic_conditions",
                BayesianNode::discrete(vec!["good", "neutral", "bad"])
                    .with_prior(vec![0.3, 0.5, 0.2]),
            )
            .with_node(
                "company_revenue",
                BayesianNode::discrete(vec!["high", "medium", "low"])
                    .with_parents(vec!["economic_conditions"])
                    .with_cpt_entry("good", vec![0.6, 0.3, 0.1])
                    .with_cpt_entry("neutral", vec![0.3, 0.5, 0.2])
                    .with_cpt_entry("bad", vec![0.1, 0.3, 0.6]),
            )
            .with_node(
                "default_probability",
                BayesianNode::discrete(vec!["low", "medium", "high"])
                    .with_parents(vec!["company_revenue"])
                    .with_cpt_entry("high", vec![0.8, 0.15, 0.05])
                    .with_cpt_entry("medium", vec![0.4, 0.4, 0.2])
                    .with_cpt_entry("low", vec![0.1, 0.3, 0.6]),
            )
    }

    #[test]
    fn test_config_validation() {
        let config = create_credit_risk_network();
        assert!(config.validate().is_ok());
    }

    #[test]
    fn test_empty_network_rejected() {
        let config = BayesianConfig::new("Empty");
        assert!(config.validate().is_err());
    }

    #[test]
    fn test_missing_parent_rejected() {
        let config = BayesianConfig::new("Bad Ref").with_node(
            "child",
            BayesianNode::discrete(vec!["a", "b"])
                .with_parents(vec!["nonexistent"])
                .with_cpt_entry("x", vec![0.5, 0.5]),
        );

        assert!(config.validate().is_err());
    }

    #[test]
    fn test_invalid_prior_sum_rejected() {
        let config = BayesianConfig::new("Bad Prior").with_node(
            "node",
            BayesianNode::discrete(vec!["a", "b"]).with_prior(vec![0.3, 0.3]),
        );

        assert!(config.validate().is_err());
    }

    #[test]
    fn test_topological_order() {
        let config = create_credit_risk_network();
        let order = config.topological_order();

        // economic_conditions should come before company_revenue
        let ec_idx = order
            .iter()
            .position(|n| n == "economic_conditions")
            .unwrap();
        let cr_idx = order.iter().position(|n| n == "company_revenue").unwrap();
        let dp_idx = order
            .iter()
            .position(|n| n == "default_probability")
            .unwrap();

        assert!(ec_idx < cr_idx);
        assert!(cr_idx < dp_idx);
    }

    #[test]
    fn test_root_nodes() {
        let config = create_credit_risk_network();
        let roots = config.root_nodes();

        assert_eq!(roots.len(), 1);
        assert!(roots.contains(&"economic_conditions"));
    }

    #[test]
    fn a_discrete_node_without_states_is_refused() {
        assert_eq!(
            BayesianNode::discrete(vec![]).validate("n"),
            Err("Node 'n': discrete node must have states".to_string())
        );
    }

    #[test]
    fn a_root_node_needs_a_prior_as_long_as_its_states_that_sums_to_one() {
        assert_eq!(
            BayesianNode::discrete(vec!["a", "b"]).validate("n"),
            Err("Node 'n': root node must have prior probabilities".to_string())
        );
        assert_eq!(
            BayesianNode::discrete(vec!["a", "b"])
                .with_prior(vec![1.0])
                .validate("n"),
            Err("Node 'n': prior length (1) must match states (2)".to_string())
        );
        assert_eq!(
            BayesianNode::discrete(vec!["a", "b"])
                .with_prior(vec![0.5, 0.25])
                .validate("n"),
            Err("Node 'n': prior probabilities must sum to 1.0, got 0.75".to_string())
        );
        assert_eq!(
            BayesianNode::discrete(vec!["a", "b"])
                .with_prior(vec![0.25, 0.75])
                .validate("n"),
            Ok(())
        );
    }

    #[test]
    fn a_child_node_needs_cpt_rows_as_long_as_its_states_that_sum_to_one() {
        let child = || BayesianNode::discrete(vec!["a", "b"]).with_parents(vec!["p"]);
        assert_eq!(
            child().validate("n"),
            Err("Node 'n': child node must have CPT".to_string())
        );
        assert_eq!(
            child().with_cpt_entry("x", vec![1.0]).validate("n"),
            Err("Node 'n': CPT entry 'x' length (1) must match states (2)".to_string())
        );
        assert_eq!(
            child().with_cpt_entry("x", vec![0.5, 0.25]).validate("n"),
            Err("Node 'n': CPT entry 'x' must sum to 1.0, got 0.75".to_string())
        );
        assert_eq!(
            child().with_cpt_entry("x", vec![0.25, 0.75]).validate("n"),
            Ok(())
        );
    }

    #[test]
    fn a_continuous_node_is_refused_with_what_to_write_instead() {
        assert_eq!(
            BayesianNode::continuous(0.0, 1.0).validate("c"),
            Err(
                "Node 'c': continuous nodes are not supported yet; Bayesian networks in Forge \
                 are discrete. Give the node states and probabilities instead, such as \
                 states: [low, medium, high]"
                    .to_string()
            )
        );
    }

    #[test]
    fn get_probability_reads_the_prior_of_a_root_and_the_cpt_row_of_a_child() {
        let root = BayesianNode::discrete(vec!["a", "b"]).with_prior(vec![0.25, 0.75]);
        assert!((root.get_probability(1, None) - 0.75).abs() < f64::EPSILON);
        assert!(root.get_probability(2, None).abs() < f64::EPSILON);

        let child = BayesianNode::discrete(vec!["a", "b"])
            .with_parents(vec!["p", "q"])
            .with_cpt_entry("x, y", vec![0.125, 0.875]);
        assert!((child.get_probability(1, Some("x,y")) - 0.875).abs() < f64::EPSILON);
        assert!(child.get_probability(0, Some("x,z")).abs() < f64::EPSILON);
        assert!(child.get_probability(0, None).abs() < f64::EPSILON);
    }

    #[test]
    fn a_parent_that_is_not_a_node_is_left_to_validate_to_name() {
        let child = BayesianNode::discrete(vec!["x"])
            .with_parents(vec!["ghost"])
            .with_cpt_entry("x", vec![1.0]);
        let config = BayesianConfig::new("n").with_node("child", child.clone());
        assert_eq!(config.check_cpt_matches_parents("child", &child), Ok(()));
        assert_eq!(
            config.validate(),
            Err("Node 'child' references non-existent parent 'ghost'".to_string())
        );
        assert_eq!(
            config.topological_order(),
            vec!["ghost".to_string(), "child".to_string()]
        );
        assert_eq!(config.check_cycles(), Ok(()));
    }

    #[test]
    fn a_parent_state_with_a_comma_is_refused_when_a_node_has_several_parents() {
        let config = BayesianConfig::new("n")
            .with_node(
                "p",
                BayesianNode::discrete(vec!["a,b", "c"]).with_prior(vec![0.5, 0.5]),
            )
            .with_node("q", BayesianNode::discrete(vec!["d"]).with_prior(vec![1.0]))
            .with_node(
                "k",
                BayesianNode::discrete(vec!["s"])
                    .with_parents(vec!["p", "q"])
                    .with_cpt_entry("c, d", vec![1.0]),
            );
        assert_eq!(
            config.validate(),
            Err(
                "Node 'k': state 'a,b' of parent 'p' contains a comma, which separates parent \
                 states in CPT entries"
                    .to_string()
            )
        );
    }

    #[test]
    fn a_cycle_is_refused_naming_a_node_on_it() {
        let node = |parent: &str| {
            BayesianNode::discrete(vec!["x"])
                .with_parents(vec![parent])
                .with_cpt_entry("x", vec![1.0])
        };
        let config = BayesianConfig::new("n")
            .with_node("a", node("b"))
            .with_node("b", node("a"));
        assert_eq!(
            config.validate(),
            Err("Cycle detected involving node 'a'".to_string())
        );
    }

    /// Runs `work` on a thread with the 2 MiB stack of the servers' workers:
    /// true if it ended without a panic. A stack that overflows ends the
    /// whole test process instead, which fails every test.
    fn on_two_mib(work: fn()) -> bool {
        std::thread::Builder::new()
            .stack_size(2 * 1024 * 1024)
            .spawn(work)
            .is_ok_and(|thread| thread.join().is_ok())
    }

    /// A chain of `length` nodes, each the child of the next one by name, so
    /// that the walk starts at the end of the chain and goes all the way up.
    /// With `ring`, the first node's parent is the last: a cycle.
    fn chain(length: usize, ring: bool) -> BayesianConfig {
        let key = |i: usize| format!("n{i:06}");
        let child = |parent: String| {
            BayesianNode::discrete(vec!["a", "b"])
                .with_parents(vec![&parent])
                .with_cpt_entry("a", vec![0.5, 0.5])
                .with_cpt_entry("b", vec![0.25, 0.75])
        };
        let mut config = BayesianConfig::new("chain");
        for i in 1..length {
            config = config.with_node(&key(i), child(key(i + 1)));
        }
        if ring {
            config.with_node(&key(length), child(key(1)))
        } else {
            config.with_node(
                &key(length),
                BayesianNode::discrete(vec!["a", "b"]).with_prior(vec![0.5, 0.5]),
            )
        }
    }

    #[test]
    fn a_chain_of_100000_nodes_is_checked_and_ordered_on_a_thread_of_2_mib() {
        assert!(on_two_mib(|| {
            let length = 100_000;
            let config = chain(length, false);
            assert_eq!(config.validate(), Ok(()));
            let order = config.topological_order();
            assert_eq!(order.len(), length);
            assert_eq!(order[0], "n100000");
            assert_eq!(order[length - 1], "n000001");
        }));
    }

    #[test]
    fn a_ring_of_100000_nodes_is_refused_on_a_thread_of_2_mib() {
        assert!(on_two_mib(|| {
            assert_eq!(
                chain(100_000, true).validate(),
                Err("Cycle detected involving node 'n000001'".to_string())
            );
        }));
    }

    #[test]
    fn a_node_that_two_nodes_have_as_parent_is_ordered_once() {
        let node = |parents: Vec<&str>| {
            let entries = parents.len();
            let mut node = BayesianNode::discrete(vec!["x"]).with_parents(parents);
            if entries == 0 {
                node = node.with_prior(vec![1.0]);
            } else {
                node = node.with_cpt_entry("x", vec![1.0]);
            }
            node
        };
        let config = BayesianConfig::new("diamond")
            .with_node("a", node(vec!["d"]))
            .with_node("b", node(vec!["d"]))
            .with_node("d", node(vec![]));
        assert_eq!(config.validate(), Ok(()));
        assert_eq!(config.topological_order(), vec!["d", "a", "b"]);
    }
}
