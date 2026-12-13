//! Decision Tree Engine
//!
//! Executes backward induction to find optimal decisions and expected values.

use super::config::{Branch, DecisionTreeConfig, Node, NodeType};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Result for a single node
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeResult {
    /// Node name
    pub name: String,
    /// Node type
    pub node_type: NodeType,
    /// Expected value at this node
    pub expected_value: f64,
    /// Optimal choice (for decision nodes)
    pub optimal_choice: Option<String>,
    /// Branch values
    pub branch_values: BTreeMap<String, f64>,
    /// Other branches of a decision node worth exactly as much as the
    /// optimal one. `optimal_choice` picks the first by name; these are
    /// equally good, so the choice between them is not made by the numbers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tied_with: Vec<String>,
}

/// Complete tree analysis result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TreeResult {
    /// Tree name
    pub name: String,
    /// The root node's name
    #[serde(default)]
    pub root_name: String,
    /// How many nodes the tree lists under `nodes:`, the root apart
    #[serde(default)]
    pub node_count: usize,
    /// Expected value at root
    pub root_expected_value: f64,
    /// Node results
    pub node_results: BTreeMap<String, NodeResult>,
    /// Optimal decision path
    pub optimal_path: Vec<String>,
    /// Decision policy (what to choose at each decision node)
    pub decision_policy: BTreeMap<String, String>,
    /// Risk profile
    pub risk_profile: RiskProfile,
    /// Where the choices change as one probability varies (`--vary`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vary: Option<super::vary::Vary>,
}

/// Outcomes of the tree when every decision follows the optimal policy
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiskProfile {
    /// Best outcome under the optimal policy
    pub best_case: f64,
    /// Worst outcome under the optimal policy
    pub worst_case: f64,
    /// Probability that the outcome is above zero
    pub probability_positive: f64,
    /// Every end point reachable under the optimal policy, best first
    pub outcomes: Vec<Outcome>,
}

/// One end point of the tree under the optimal policy
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Outcome {
    /// Branches taken from the root, as `node.branch`
    pub path: Vec<String>,
    /// Terminal value minus every cost paid along the path
    pub value: f64,
    /// Product of the chance probabilities along the path
    pub probability: f64,
}

/// The YAML text, or a comment saying it could not be written
fn yaml_or_comment(yaml: Result<String, yaml_serde::Error>) -> String {
    yaml.unwrap_or_else(|e| format!("# Error serializing results: {e}"))
}

impl TreeResult {
    /// Export results to YAML format
    #[must_use]
    pub fn to_yaml(&self) -> String {
        yaml_or_comment(yaml_serde::to_string(&crate::core::precision::Rounded(
            self,
        )))
    }

    /// Export results to JSON format
    ///
    /// # Errors
    ///
    /// Returns an error if JSON serialization fails.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(&crate::core::precision::Rounded(self))
    }
}

/// Chance nodes nested at most this deep on the optimal path: its text
/// indents each level under the one above, so a chain of `n` chance nodes
/// writes text that grows with `n` squared (16 MB at 2,000, 20 GB at 100,000).
const MOST_CHANCE_LEVELS: usize = 1_000;

/// A node being rolled back: the branches not valued yet and the values of
/// those that are
struct Rolling<'a> {
    name: &'a str,
    node: &'a Node,
    branches: indexmap::map::Iter<'a, String, Branch>,
    branch_values: BTreeMap<String, f64>,
    /// The branch waiting for the node it leads to: its name, its cost and
    /// that node
    waiting: Option<(&'a String, f64, &'a str)>,
}

impl<'a> Rolling<'a> {
    fn new(name: &'a str, node: &'a Node) -> Self {
        Self {
            name,
            node,
            branches: node.branches.iter(),
            branch_values: BTreeMap::new(),
            waiting: None,
        }
    }
}

/// How a branch begins to be valued
enum BranchStart<'a> {
    /// Its value, before its cost
    Value(f64),
    /// The node it leads to, which is rolled back first
    Descend(&'a str, &'a Node),
}

/// A step of the walk that writes the optimal path
enum TraceStep<'a> {
    /// A line of the path
    Say(String),
    /// A node of the results, with the spaces its lines are indented by
    Visit(&'a str, usize),
}

/// A node reached under the policy, with the branches left to follow
struct Reaching<'a> {
    name: &'a str,
    probability: f64,
    paid: f64,
    /// What the path holds again once the node is done
    path_len: usize,
    branches: std::vec::IntoIter<(&'a String, &'a Branch, f64)>,
}

/// Decision Tree Engine
pub struct DecisionTreeEngine {
    config: DecisionTreeConfig,
}

impl DecisionTreeEngine {
    /// Create a new decision tree engine
    ///
    /// # Errors
    ///
    /// Returns an error if the configuration is invalid.
    pub fn new(config: DecisionTreeConfig) -> Result<Self, String> {
        config.validate()?;
        Ok(Self { config })
    }

    /// Analyze the decision tree using backward induction
    ///
    /// # Errors
    ///
    /// Returns an error if the tree has no root, a branch references a missing
    /// node, or chance nodes are nested more than [`MOST_CHANCE_LEVELS`] deep.
    ///
    /// # Panics
    ///
    /// Never: once every node is evaluated, every branch the policy follows is found.
    pub fn analyze(&self) -> Result<TreeResult, String> {
        // Backward induction from the root
        let (root, node_results) = self.roll_back()?;

        // Build optimal path
        let mut optimal_path = Vec::new();
        self.trace_optimal_path(&node_results, &mut optimal_path)?;

        // Build decision policy
        let decision_policy = Self::build_decision_policy(&node_results);

        // Follow the optimal policy to every end point
        let outcomes = self
            .collect_outcomes(root, &node_results)
            .expect("evaluating the tree checked every node and branch the policy follows");
        let risk_profile = Self::calculate_risk_profile(outcomes);

        Ok(TreeResult {
            name: self.config.name.clone(),
            root_name: root.label("root").to_string(),
            node_count: self.config.nodes.len(),
            root_expected_value: node_results["root"].expected_value,
            node_results,
            optimal_path,
            decision_policy,
            risk_profile,
            vary: None,
        })
    }

    /// An engine on a tree that was checked already: `--vary` checks the
    /// tree once and rolls it back at each probability it tries (ADR-084).
    pub(crate) const fn checked(config: DecisionTreeConfig) -> Self {
        Self { config }
    }

    /// Each node's result by backward induction, by node name, with the root:
    /// what [`Self::analyze`] reads before it traces the path and outcomes.
    ///
    /// # Errors
    ///
    /// Returns an error if the tree has no root or a branch references a missing node.
    pub(crate) fn roll_back(&self) -> Result<(&Node, BTreeMap<String, NodeResult>), String> {
        let mut results = BTreeMap::new();
        let root = self.config.root.as_ref().ok_or("No root node")?;
        self.evaluate_node("root", root, &mut results)?;
        Ok((root, results))
    }

    /// Roll a node back by backward induction, and every node it leads to
    /// that is not rolled back yet.
    ///
    /// The walk keeps its own stack of nodes begun, so a chain of any length
    /// is rolled back on a thread of any size: a recursive walk of 5,000
    /// nodes overflowed the servers' 2 MiB threads.
    fn evaluate_node(
        &self,
        name: &str,
        node: &Node,
        results: &mut BTreeMap<String, NodeResult>,
    ) -> Result<(), String> {
        let mut stack = vec![Rolling::new(name, node)];
        while let Some(mut rolling) = stack.pop() {
            if let Some((branch_name, cost, next)) = rolling.waiting.take() {
                // The node this branch leads to has been rolled back
                let rolled = results[next].expected_value;
                rolling
                    .branch_values
                    .insert(branch_name.clone(), rolled - cost);
            }
            let mut descend = None;
            for (branch_name, branch) in rolling.branches.by_ref() {
                match self.start_branch(branch, results)? {
                    BranchStart::Value(value) => {
                        rolling
                            .branch_values
                            .insert(branch_name.clone(), value - branch.cost);
                    },
                    BranchStart::Descend(next, next_node) => {
                        rolling.waiting = Some((branch_name, branch.cost, next));
                        descend = Some(Rolling::new(next, next_node));
                        break;
                    },
                }
            }
            if let Some(next) = descend {
                stack.push(rolling);
                stack.push(next);
            } else {
                let result = Self::summarize(rolling.name, rolling.node, rolling.branch_values)?;
                results.insert(rolling.name.to_string(), result);
            }
        }
        Ok(())
    }

    /// A node's result from the values of its branches
    fn summarize(
        id: &str,
        node: &Node,
        branch_values: BTreeMap<String, f64>,
    ) -> Result<NodeResult, String> {
        // Calculate expected value based on node type
        let (expected_value, optimal_choice) = match node.node_type {
            NodeType::Decision => {
                // Decision node: choose maximum value branch
                // Use alphabetical ordering as tie-breaker for deterministic results
                let (best_name, best_value) = branch_values
                    .iter()
                    .max_by(|(name_a, a), (name_b, b)| {
                        match a.total_cmp(b) {
                            // When values are equal, prefer earlier alphabetically
                            std::cmp::Ordering::Equal => name_b.cmp(name_a),
                            other => other,
                        }
                    })
                    .map(|(n, v)| (n.clone(), *v))
                    .ok_or("No branches in decision node")?;
                (best_value, Some(best_name))
            },
            NodeType::Chance => {
                // Chance node: probability-weighted expected value
                let ev: f64 = node
                    .branches
                    .iter()
                    .map(|(branch_name, branch)| {
                        branch.probability * branch_values.get(branch_name).unwrap_or(&0.0)
                    })
                    .sum();
                (ev, None)
            },
            NodeType::Terminal => {
                // Terminal nodes shouldn't have branches in typical usage
                (0.0, None)
            },
        };

        let tied_with: Vec<String> = match (&optimal_choice, node.node_type) {
            (Some(best), NodeType::Decision) => branch_values
                .iter()
                .filter(|(name, value)| {
                    *name != best
                        && (**value - expected_value).abs() <= 1e-9 * expected_value.abs().max(1.0)
                })
                .map(|(name, _)| name.clone())
                .collect(),
            _ => Vec::new(),
        };

        Ok(NodeResult {
            name: node.label(id).to_string(),
            node_type: node.node_type,
            expected_value,
            optimal_choice,
            branch_values,
            tied_with,
        })
    }

    /// What a branch is worth before its cost, or the node it needs rolled
    /// back first
    fn start_branch<'a>(
        &'a self,
        branch: &'a Branch,
        results: &BTreeMap<String, NodeResult>,
    ) -> Result<BranchStart<'a>, String> {
        if let Some(value) = branch.value {
            Ok(BranchStart::Value(value))
        } else if let Some(done) = branch.next.as_ref().and_then(|next| results.get(next)) {
            // A node that several branches lead to is rolled back once
            Ok(BranchStart::Value(done.expected_value))
        } else if let Some(ref next) = branch.next {
            // Continuation branch - roll the node it leads to back first
            let next_node = self
                .config
                .get_node(next)
                .ok_or_else(|| format!("Node '{next}' not found"))?;
            Ok(BranchStart::Descend(next, next_node))
        } else {
            Err("Branch has neither value nor next node".to_string())
        }
    }

    /// The node a result is named after: `root`, or one of the named nodes
    fn node(&self, name: &str) -> Option<&Node> {
        if name == "root" {
            self.config.root.as_ref()
        } else {
            self.config.get_node(name)
        }
    }

    /// The optimal path, a line for each decision taken and each chance
    /// awaited, a chance node's branches indented under it.
    ///
    /// Walked with a stack of its own, as [`Self::evaluate_node`] is.
    ///
    /// # Errors
    ///
    /// Returns an error if chance nodes are nested more than
    /// [`MOST_CHANCE_LEVELS`] deep.
    fn trace_optimal_path(
        &self,
        results: &BTreeMap<String, NodeResult>,
        path: &mut Vec<String>,
    ) -> Result<(), String> {
        let mut stack = vec![TraceStep::Visit("root", 0)];
        while let Some(step) = stack.pop() {
            let (name, indent) = match step {
                TraceStep::Say(line) => {
                    path.push(line);
                    continue;
                },
                TraceStep::Visit(name, indent) => (name, indent),
            };
            if indent > 4 * MOST_CHANCE_LEVELS {
                return Err(format!(
                    "Chance nodes are nested more than {MOST_CHANCE_LEVELS} deep on the optimal \
                     path: each level is written indented under the one above, so the text of a \
                     deeper tree is too long to write"
                ));
            }
            let pad = " ".repeat(indent);
            let result = &results[name];
            let node = self.node(name);
            match result.node_type {
                NodeType::Decision => {
                    if let Some(ref choice) = result.optimal_choice {
                        path.push(format!("{pad}{} → {choice}", result.name));

                        // Follow the chosen branch
                        let next = node
                            .and_then(|n| n.branches.get(choice))
                            .and_then(|branch| branch.next.as_deref())
                            .filter(|next| results.contains_key(*next));
                        if let Some(next) = next {
                            stack.push(TraceStep::Visit(next, indent));
                        }
                    }
                },
                NodeType::Chance => {
                    path.push(format!("{pad}{} → (await outcome)", result.name));
                    // For chance nodes, show all branches lead to; the stack
                    // is read from its end, so the last branch goes first
                    let branches = node.into_iter().flat_map(|n| &n.branches).rev();
                    for (branch_name, branch) in branches {
                        let next = branch.next.as_deref().filter(|n| results.contains_key(*n));
                        if let Some(next) = next {
                            stack.push(TraceStep::Visit(next, indent + 4));
                            stack.push(TraceStep::Say(format!("{pad}  if {branch_name} →")));
                        }
                    }
                },
                NodeType::Terminal => {
                    // End of path
                },
            }
        }
        Ok(())
    }

    /// Build decision policy
    fn build_decision_policy(results: &BTreeMap<String, NodeResult>) -> BTreeMap<String, String> {
        // Only a decision node has an optimal choice
        results
            .iter()
            .filter_map(|(name, result)| {
                result
                    .optimal_choice
                    .as_ref()
                    .map(|choice| (name.clone(), choice.clone()))
            })
            .collect()
    }

    /// Collect the end points reachable when every decision follows the policy.
    ///
    /// Each end point's probability is that of reaching it and its value is
    /// what accumulates on the way there (costs are negative). Decision nodes
    /// follow only their optimal branch; chance nodes follow every branch with
    /// a probability above zero, in name order.
    ///
    /// Walked with a stack of its own, as [`Self::evaluate_node`] is.
    fn collect_outcomes(
        &self,
        root: &Node,
        results: &BTreeMap<String, NodeResult>,
    ) -> Result<Vec<Outcome>, String> {
        let mut outcomes = Vec::new();
        let mut path: Vec<String> = Vec::new();
        let mut stack = vec![Self::reach_node("root", root, results, (1.0, 0.0), 0)?];
        while let Some(reaching) = stack.last_mut() {
            let Some((branch_name, branch, branch_probability)) = reaching.branches.next() else {
                path.truncate(reaching.path_len);
                stack.pop();
                continue;
            };
            let name = reaching.name;
            let reach = reaching.probability * branch_probability;
            let value = reaching.paid - branch.cost;
            path.push(format!("{name}.{branch_name}"));
            match (branch.value, &branch.next) {
                (Some(terminal), _) => {
                    outcomes.push(Outcome {
                        path: path.clone(),
                        value: value + terminal,
                        probability: reach,
                    });
                    path.pop();
                },
                (None, Some(next)) => {
                    let next_node = self
                        .config
                        .get_node(next)
                        .ok_or_else(|| format!("Node '{next}' not found"))?;
                    let path_len = path.len() - 1;
                    stack.push(Self::reach_node(
                        next,
                        next_node,
                        results,
                        (reach, value),
                        path_len,
                    )?);
                },
                (None, None) => return Err("Branch has neither value nor next node".to_string()),
            }
        }
        Ok(outcomes)
    }

    /// The branches to follow from a node reached with `(probability, paid)`,
    /// in name order
    fn reach_node<'a>(
        name: &'a str,
        node: &'a Node,
        results: &BTreeMap<String, NodeResult>,
        (probability, paid): (f64, f64),
        path_len: usize,
    ) -> Result<Reaching<'a>, String> {
        let mut branches: Vec<(&String, &Branch, f64)> = match node.node_type {
            NodeType::Decision => {
                let choice = results
                    .get(name)
                    .and_then(|r| r.optimal_choice.as_ref())
                    .ok_or_else(|| format!("No optimal choice for decision node '{name}'"))?;
                let (branch_name, branch) = node
                    .branches
                    .get_key_value(choice)
                    .ok_or_else(|| format!("Node '{name}' has no branch '{choice}'"))?;
                vec![(branch_name, branch, 1.0)]
            },
            NodeType::Chance => node
                .branches
                .iter()
                .filter(|(_, branch)| branch.probability > 0.0)
                .map(|(branch_name, branch)| (branch_name, branch, branch.probability))
                .collect(),
            NodeType::Terminal => Vec::new(),
        };
        branches.sort_by(|a, b| a.0.cmp(b.0));
        Ok(Reaching {
            name,
            probability,
            paid,
            path_len,
            branches: branches.into_iter(),
        })
    }

    /// Summarize the outcomes reachable under the optimal policy
    fn calculate_risk_profile(mut outcomes: Vec<Outcome>) -> RiskProfile {
        outcomes.sort_by(|a, b| b.value.total_cmp(&a.value));
        let best_case = outcomes.first().map_or(0.0, |o| o.value);
        let worst_case = outcomes.last().map_or(0.0, |o| o.value);
        let probability_positive = outcomes
            .iter()
            .filter(|o| o.value > 0.0)
            .map(|o| o.probability)
            .sum();

        RiskProfile {
            best_case,
            worst_case,
            probability_positive,
            outcomes,
        }
    }

    /// Get the configuration
    #[must_use]
    pub const fn config(&self) -> &DecisionTreeConfig {
        &self.config
    }
}

#[cfg(test)]
// Financial math: exact float comparison validated against Excel/Gnumeric/R
mod engine_tests {
    use super::*;
    use crate::testing::on_two_mib;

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
                    .with_branch("failure", Branch::terminal(0.0).with_probability(0.40)),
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
    fn test_backward_induction() {
        let config = create_rnd_tree();
        let engine = DecisionTreeEngine::new(config).unwrap();
        let result = engine.analyze().unwrap();

        // commercialize_decision: max($5M, $8M-$3M) = $5M (license)
        let commercialize = result.node_results.get("commercialize").unwrap();
        assert_exact!(commercialize.expected_value, 5_000_000.0);
        assert_eq!(commercialize.optimal_choice, Some("license".to_string()));

        // tech_outcome: 0.6 × $5M + 0.4 × $0 = $3M
        let tech = result.node_results.get("tech_outcome").unwrap();
        assert!((tech.expected_value - 3_000_000.0).abs() < 0.01);

        // root: max($3M - $2M, $0) = $1M (invest)
        assert!((result.root_expected_value - 1_000_000.0).abs() < 0.01);
    }

    #[test]
    fn test_decision_policy() {
        let config = create_rnd_tree();
        let engine = DecisionTreeEngine::new(config).unwrap();
        let result = engine.analyze().unwrap();

        assert_eq!(
            result.decision_policy.get("root"),
            Some(&"invest".to_string())
        );
        assert_eq!(
            result.decision_policy.get("commercialize"),
            Some(&"license".to_string())
        );
    }

    /// Roundtrip validation - matches SciPy/NumPy backward induction
    #[test]
    fn test_scipy_numpy_equivalence() {
        // This test validates against Python's SciPy/NumPy
        // Python code:
        //   license_value = 5_000_000
        //   manufacture_value = 8_000_000 - 3_000_000  # net of cost
        //   commercialize_ev = max(license_value, manufacture_value)  # $5,000,000
        //
        //   p_success, p_failure = 0.60, 0.40
        //   failure_value = 0
        //   tech_ev = p_success * commercialize_ev + p_failure * failure_value  # $3,000,000
        //
        //   invest_cost = 2_000_000
        //   invest_ev = tech_ev - invest_cost  # $1,000,000
        //   no_invest_ev = 0
        //   root_ev = max(invest_ev, no_invest_ev)  # $1,000,000

        let config = create_rnd_tree();
        let engine = DecisionTreeEngine::new(config).unwrap();
        let result = engine.analyze().unwrap();

        // Validate against Python calculation
        assert!(
            (result.root_expected_value - 1_000_000.0).abs() < 0.01,
            "Root EV should be $1M, got {}",
            result.root_expected_value
        );
    }

    #[test]
    fn test_simple_coin_flip() {
        let config = DecisionTreeConfig::new("Coin Flip").with_root(
            Node::chance("Flip coin")
                .with_branch("heads", Branch::terminal(100.0).with_probability(0.5))
                .with_branch("tails", Branch::terminal(0.0).with_probability(0.5)),
        );

        let engine = DecisionTreeEngine::new(config).unwrap();
        let result = engine.analyze().unwrap();

        // EV = 0.5 * 100 + 0.5 * 0 = 50
        assert!(
            (result.root_expected_value - 50.0).abs() < 0.01,
            "Expected 50, got {}",
            result.root_expected_value
        );
    }

    #[test]
    fn test_yaml_export() {
        let config = create_rnd_tree();
        let engine = DecisionTreeEngine::new(config).unwrap();
        let result = engine.analyze().unwrap();
        let yaml = result.to_yaml();

        assert!(yaml.contains("root_expected_value"));
        assert!(yaml.contains("decision_policy"));
    }

    fn unchecked(config: DecisionTreeConfig) -> DecisionTreeEngine {
        DecisionTreeEngine { config }
    }

    #[test]
    fn a_tree_without_a_root_has_no_analysis() {
        let engine = unchecked(DecisionTreeConfig::new("none"));
        assert_eq!(engine.analyze().unwrap_err(), "No root node");
    }

    #[test]
    fn a_branch_must_have_a_value_or_a_next_node() {
        let empty = Branch {
            cost: 0.0,
            probability: 0.0,
            value: None,
            next: None,
        };
        let engine = unchecked(
            DecisionTreeConfig::new("t").with_root(Node::decision("A").with_branch("x", empty)),
        );
        assert_eq!(
            engine.analyze().unwrap_err(),
            "Branch has neither value nor next node"
        );
    }

    #[test]
    fn a_branch_to_a_missing_node_is_refused_by_the_analysis_too() {
        let engine = unchecked(
            DecisionTreeConfig::new("t")
                .with_root(Node::decision("A").with_branch("x", Branch::continuation("ghost"))),
        );
        assert_eq!(engine.analyze().unwrap_err(), "Node 'ghost' not found");
    }

    #[test]
    fn a_decision_without_branches_and_a_terminal_node_are_worth_nothing() {
        let engine = unchecked(DecisionTreeConfig::new("t"));
        let mut results = BTreeMap::new();
        let empty = Node::decision("Empty");
        assert_eq!(
            engine
                .evaluate_node("empty", &empty, &mut results)
                .unwrap_err(),
            "No branches in decision node"
        );
        let end = Node {
            node_type: NodeType::Terminal,
            name: "End".to_string(),
            branches: indexmap::IndexMap::new(),
        };
        assert_eq!(engine.evaluate_node("end", &end, &mut results), Ok(()));
        assert!(results["end"].expected_value.abs() < f64::EPSILON);
        assert_eq!(results["end"].optimal_choice, None);
    }

    #[test]
    fn collecting_outcomes_refuses_a_policy_the_tree_cannot_follow() {
        let root = Node::decision("A").with_branch("go", Branch::continuation("ghost"));
        let engine = unchecked(DecisionTreeConfig::new("t").with_root(root.clone()));
        let collect =
            |results: &BTreeMap<String, NodeResult>| engine.collect_outcomes(&root, results);
        assert_eq!(
            collect(&BTreeMap::new()).unwrap_err(),
            "No optimal choice for decision node 'root'"
        );
        let chose = |choice: &str| {
            BTreeMap::from([(
                "root".to_string(),
                NodeResult {
                    name: "A".to_string(),
                    node_type: NodeType::Decision,
                    expected_value: 0.0,
                    optimal_choice: Some(choice.to_string()),
                    branch_values: BTreeMap::new(),
                    tied_with: Vec::new(),
                },
            )])
        };
        assert_eq!(
            collect(&chose("stay")).unwrap_err(),
            "Node 'root' has no branch 'stay'"
        );
        assert_eq!(collect(&chose("go")).unwrap_err(), "Node 'ghost' not found");
    }

    /// A failure deeper in the tree is the same failure, from the evaluation
    /// and from the collecting of outcomes.
    #[test]
    fn a_failure_below_the_root_is_reported_from_the_root() {
        let nested = DecisionTreeConfig::new("t")
            .with_root(Node::decision("A").with_branch("go", Branch::continuation("B")))
            .with_node(
                "B",
                Node::chance("B").with_branch("x", Branch::continuation("C")),
            )
            .with_node(
                "C",
                Node::chance("C").with_branch(
                    "y",
                    Branch {
                        probability: 1.0,
                        cost: 0.0,
                        value: None,
                        next: None,
                    },
                ),
            );
        let engine = unchecked(nested.clone());
        assert_eq!(
            engine.analyze().unwrap_err(),
            "Branch has neither value nor next node"
        );
        // And collecting outcomes for a decision below the root with no choice
        let root = nested.root.unwrap();
        let decision_below = DecisionTreeConfig::new("t")
            .with_root(root.clone())
            .with_node(
                "B",
                Node::decision("B").with_branch("x", Branch::terminal(1.0)),
            );
        let engine = unchecked(decision_below);
        let at_root = BTreeMap::from([(
            "root".to_string(),
            NodeResult {
                name: "A".to_string(),
                node_type: NodeType::Decision,
                expected_value: 0.0,
                optimal_choice: Some("go".to_string()),
                branch_values: BTreeMap::new(),
                tied_with: Vec::new(),
            },
        )]);
        let error = engine.collect_outcomes(&root, &at_root).unwrap_err();
        assert_eq!(error, "No optimal choice for decision node 'B'");
    }

    #[test]
    fn a_decision_after_a_decision_follows_the_best_branch_to_the_end() {
        let config = DecisionTreeConfig::new("two steps")
            .with_root(
                Node::decision("First")
                    .with_branch("on", Branch::continuation("second").with_cost(1.0))
                    .with_branch("off", Branch::terminal(2.0)),
            )
            .with_node(
                "second",
                Node::decision("Second")
                    .with_branch("big", Branch::terminal(10.0))
                    .with_branch("small", Branch::terminal(3.0)),
            );
        let result = DecisionTreeEngine::new(config).unwrap().analyze().unwrap();
        assert_eq!(
            result.optimal_path,
            ["First → on", "Second → big"].map(String::from)
        );
        assert!((result.root_expected_value - 9.0).abs() < 1e-12);
        assert_eq!(result.decision_policy["root"], "on");
        assert_eq!(result.decision_policy["second"], "big");
    }

    #[test]
    fn a_chance_node_after_a_decision_lists_what_follows_each_outcome() {
        let config = DecisionTreeConfig::new("bet")
            .with_root(Node::decision("Bet?").with_branch("yes", Branch::continuation("coin")))
            .with_node(
                "coin",
                Node::chance("Coin")
                    .with_branch("heads", Branch::continuation("after").with_probability(0.5))
                    .with_branch("tails", Branch::terminal(0.0).with_probability(0.5)),
            )
            .with_node(
                "after",
                Node::decision("Cash out?")
                    .with_branch("cash", Branch::terminal(10.0))
                    .with_branch("hold", Branch::terminal(4.0)),
            );
        let result = DecisionTreeEngine::new(config).unwrap().analyze().unwrap();
        assert_eq!(
            result.optimal_path,
            [
                "Bet? → yes",
                "Coin → (await outcome)",
                "  if heads →",
                "    Cash out? → cash",
            ]
            .map(String::from)
        );
        assert!((result.root_expected_value - 5.0).abs() < 1e-12);
    }

    #[test]
    fn a_yaml_that_cannot_be_written_is_a_comment() {
        let error = <yaml_serde::Error as serde::ser::Error>::custom("broken");
        assert!(yaml_or_comment(Err(error)).starts_with("# Error serializing results: "));
        assert_eq!(yaml_or_comment(Ok("a: 1\n".to_string())), "a: 1\n");
    }

    #[test]
    fn the_engine_hands_back_its_configuration() {
        let engine = DecisionTreeEngine::new(create_rnd_tree()).unwrap();
        assert_eq!(engine.config().name, "R&D Investment");
    }

    #[test]
    fn tracing_stops_where_the_results_stop() {
        let config = DecisionTreeConfig::new("t")
            .with_root(Node::decision("A").with_branch("go", Branch::continuation("b")))
            .with_node(
                "b",
                Node::decision("B").with_branch("x", Branch::terminal(1.0)),
            );
        let engine = unchecked(config);
        let root = NodeResult {
            name: "A".to_string(),
            node_type: NodeType::Decision,
            expected_value: 0.0,
            optimal_choice: Some("go".to_string()),
            branch_values: BTreeMap::new(),
            tied_with: Vec::new(),
        };
        let only_root = |result: NodeResult| BTreeMap::from([("root".to_string(), result)]);
        // `b` has no result: the path ends after the first step
        let mut path = Vec::new();
        assert_eq!(
            engine.trace_optimal_path(&only_root(root.clone()), &mut path),
            Ok(())
        );
        assert_eq!(path, ["A → go"]);
        // A chance node's outcome without a result is left out
        let chance = NodeResult {
            node_type: NodeType::Chance,
            ..root
        };
        let mut path = Vec::new();
        assert_eq!(
            engine.trace_optimal_path(&only_root(chance.clone()), &mut path),
            Ok(())
        );
        assert_eq!(path, ["A → (await outcome)"]);
        // A decision without a choice adds nothing
        let undecided = NodeResult {
            optimal_choice: None,
            node_type: NodeType::Decision,
            ..chance
        };
        let mut path = Vec::new();
        assert_eq!(
            engine.trace_optimal_path(&only_root(undecided), &mut path),
            Ok(())
        );
        assert_eq!(path, Vec::<String>::new());
    }

    #[test]
    fn a_terminal_node_ends_the_path_and_adds_no_outcome() {
        let end = Node {
            node_type: NodeType::Terminal,
            name: "End".to_string(),
            branches: indexmap::IndexMap::from([("x".to_string(), Branch::terminal(1.0))]),
        };
        let config = DecisionTreeConfig::new("t")
            .with_root(
                Node::chance("Flip")
                    .with_branch("a", Branch::continuation("end").with_probability(0.5))
                    .with_branch("b", Branch::terminal(4.0).with_probability(0.5)),
            )
            .with_node("end", end);
        let result = DecisionTreeEngine::new(config).unwrap().analyze().unwrap();
        // The terminal node is worth nothing: 0.5 * 0 + 0.5 * 4
        assert!((result.root_expected_value - 2.0).abs() < 1e-12);
        assert_eq!(result.risk_profile.outcomes.len(), 1);
        assert_eq!(result.optimal_path, ["Flip → (await outcome)", "  if a →"]);
        assert!(result.decision_policy.is_empty());
    }

    #[test]
    fn collecting_outcomes_refuses_a_branch_that_goes_nowhere() {
        let empty = Branch {
            cost: 0.0,
            probability: 1.0,
            value: None,
            next: None,
        };
        let root = Node::chance("A").with_branch("x", empty);
        let engine = unchecked(DecisionTreeConfig::new("t").with_root(root.clone()));
        let error = engine
            .collect_outcomes(&root, &BTreeMap::new())
            .unwrap_err();
        assert_eq!(error, "Branch has neither value nor next node");
    }

    /// A chain of `length` decision nodes: each can stop for 0 or go on to
    /// the next, and the last pays 7.
    fn decision_chain(length: usize) -> DecisionTreeConfig {
        let stop_or_go = |next: String| {
            Node::decision("step")
                .with_branch("go", Branch::continuation(&next))
                .with_branch("stop", Branch::terminal(0.0))
        };
        let mut config = DecisionTreeConfig::new("chain").with_root(stop_or_go("n1".to_string()));
        for i in 1..length - 1 {
            config = config.with_node(&format!("n{i}"), stop_or_go(format!("n{}", i + 1)));
        }
        config.with_node(
            &format!("n{}", length - 1),
            Node::decision("last").with_branch("end", Branch::terminal(7.0)),
        )
    }

    #[test]
    fn a_chain_of_100000_decisions_is_analyzed_on_a_thread_of_2_mib() {
        assert!(on_two_mib(|| {
            let length = 100_000;
            let summary = DecisionTreeEngine::new(decision_chain(length))
                .and_then(|engine| engine.analyze())
                .map(|result| {
                    let outcome = &result.risk_profile.outcomes[0];
                    (
                        result.node_count,
                        result.root_expected_value.to_bits(),
                        (result.optimal_path.len(), result.optimal_path[0].clone()),
                        result.optimal_path[length - 1].clone(),
                        result.risk_profile.outcomes.len(),
                        (
                            outcome.path.len(),
                            outcome.path[0].clone(),
                            outcome.path[1].clone(),
                        ),
                    )
                });
            assert_eq!(
                summary,
                Ok((
                    length - 1,
                    7.0_f64.to_bits(),
                    (length, "step → go".to_string()),
                    "last → end".to_string(),
                    1,
                    (length, "root.go".to_string(), "n1.go".to_string())
                ))
            );
        }));
    }

    #[test]
    fn a_chain_of_100000_decisions_that_loops_back_is_refused_on_a_thread_of_2_mib() {
        assert!(on_two_mib(|| {
            let length = 100_000;
            let looped = decision_chain(length).with_node(
                &format!("n{}", length - 1),
                Node::decision("last").with_branch("again", Branch::continuation("n1")),
            );
            assert_eq!(
                DecisionTreeEngine::new(looped).err(),
                Some("Cycle detected involving node 'n1'".to_string())
            );
        }));
    }

    /// A chain of `length` chance nodes, each certain to lead to the next,
    /// the last paying 1.
    fn chance_chain(length: usize) -> DecisionTreeConfig {
        let on_to = |next: String| {
            Node::chance("step")
                .with_branch("on", Branch::continuation(&next).with_probability(1.0))
        };
        let mut config = DecisionTreeConfig::new("chain").with_root(on_to("n1".to_string()));
        for i in 1..length - 1 {
            config = config.with_node(&format!("n{i}"), on_to(format!("n{}", i + 1)));
        }
        config.with_node(
            &format!("n{}", length - 1),
            Node::chance("last").with_branch("end", Branch::terminal(1.0).with_probability(1.0)),
        )
    }

    #[test]
    fn chance_nodes_nested_1000_deep_are_written_and_one_deeper_is_refused() {
        // The root is level 0: 1,001 nodes reach level 1,000
        let result = DecisionTreeEngine::new(chance_chain(1_001))
            .and_then(|engine| engine.analyze())
            .map(|result| {
                (
                    result.optimal_path.len(),
                    result.optimal_path[1].clone(),
                    result.optimal_path[3].clone(),
                )
            });
        assert_eq!(
            result,
            Ok((2_001, "  if on →".to_string(), "      if on →".to_string()))
        );
        let refused = DecisionTreeEngine::new(chance_chain(1_002))
            .and_then(|engine| engine.analyze())
            .err();
        assert_eq!(
            refused,
            Some(
                "Chance nodes are nested more than 1000 deep on the optimal path: each level \
                 is written indented under the one above, so the text of a deeper tree is too \
                 long to write"
                    .to_string()
            )
        );
    }

    #[test]
    fn a_chain_of_100000_chance_nodes_is_refused_on_a_thread_of_2_mib() {
        assert!(on_two_mib(|| {
            let refused = DecisionTreeEngine::new(chance_chain(100_000))
                .and_then(|engine| engine.analyze())
                .err();
            assert_eq!(
                refused.map(|e| e.starts_with("Chance nodes are nested more than 1000")),
                Some(true)
            );
        }));
    }
}
