//! Where a decision tree's choices change as one probability varies
//! (ADR-084, `forge decision-tree --vary node.branch`).

use super::config::{DecisionTreeConfig, Node, NodeType};
use super::engine::DecisionTreeEngine;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// How many equal steps of the probability are tried between 0 and 1
const STEPS: u32 = 1_000;

/// Halvings of a step that has a change in it: far below the 15 digits kept
const HALVINGS: u32 = 60;

/// One decision whose best choice changes as the probability rises
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Switch {
    /// The decision node (`root`, or its name under `nodes:`)
    pub decision: String,
    /// The probability of the varied branch at which the choice changes
    pub at: f64,
    /// The best choice below it
    pub below: String,
    /// The best choice above it
    pub above: String,
}

/// Where each decision's choice changes as one chance branch's probability
/// goes from 0 to 1
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Vary {
    /// The chance node, as `node.branch` was given
    pub varied: String,
    /// The branch's probability in the tree as written
    pub probability: f64,
    /// Every change of choice, by rising probability
    pub switches: Vec<Switch>,
}

/// The node with the branch at probability `p`: the other branches keep
/// their proportions among themselves and share what `p` leaves.
fn rescaled(node: &Node, branch: &str, p: f64) -> Node {
    let others: f64 = node
        .branches
        .iter()
        .filter(|(name, _)| name.as_str() != branch)
        .map(|(_, b)| b.probability)
        .sum();
    let mut node = node.clone();
    for (name, b) in &mut node.branches {
        b.probability = if name == branch {
            p
        } else {
            b.probability * (1.0 - p) / others
        };
    }
    node
}

/// The tree with `node` (named as `--vary` names it) in place of the one it has
fn with_node(config: &DecisionTreeConfig, name: &str, node: Node) -> DecisionTreeConfig {
    let mut tree = config.clone();
    if name == "root" {
        tree.root = Some(node);
    } else {
        tree.nodes.insert(name.to_string(), node);
    }
    tree
}

/// The best choice at each decision with the branch at probability `p`
fn policy(
    config: &DecisionTreeConfig,
    (node, chance): (&str, &Node),
    branch: &str,
    p: f64,
) -> Result<BTreeMap<String, String>, String> {
    let engine = DecisionTreeEngine::new(with_node(config, node, rescaled(chance, branch, p)))?;
    Ok(engine.analyze()?.decision_policy)
}

/// The probability, between `lo` and `hi`, at which `decision` stops choosing
/// what it chose at `lo`
fn bisect(
    config: &DecisionTreeConfig,
    target: (&str, &Node),
    branch: &str,
    decision: &str,
    (mut lo, mut hi): (f64, f64),
    chose: &str,
) -> Result<f64, String> {
    for _ in 0..HALVINGS {
        let mid = f64::midpoint(lo, hi);
        if policy(config, target, branch, mid)?[decision] == chose {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Ok(f64::midpoint(lo, hi))
}

/// Where each decision's best choice changes as the probability of
/// `varied` (`node.branch`, a branch of a chance node) goes from 0 to 1.
///
/// The tree is rolled back at 1,000 equal steps of the probability, and each
/// step where a choice differs from the last is halved down to the exact
/// point. Two changes of one decision within a single step are not seen.
///
/// # Errors
///
/// Returns an error if `varied` is not `node.branch`, the node is not a
/// chance node of the tree, the branch is not one of its branches, it has no
/// other branch with a probability to give way, or the tree cannot be rolled
/// back.
pub fn vary(config: &DecisionTreeConfig, varied: &str) -> Result<Vary, String> {
    let (node, branch) = varied
        .split_once('.')
        .ok_or_else(|| format!("--vary takes node.branch, not '{varied}'"))?;
    let chance = if node == "root" {
        config.root.as_ref()
    } else {
        config.get_node(node)
    }
    .filter(|n| n.node_type == NodeType::Chance)
    .ok_or_else(|| format!("--vary: '{node}' is not a chance node of the tree"))?;
    let probability = chance
        .branches
        .get(branch)
        .ok_or_else(|| format!("--vary: '{node}' has no branch '{branch}'"))?
        .probability;
    let others: f64 = chance
        .branches
        .iter()
        .filter(|(name, _)| name.as_str() != branch)
        .map(|(_, b)| b.probability)
        .sum();
    if others <= 0.0 {
        return Err(format!(
            "--vary: '{node}' has no other branch with a probability to give way to '{branch}'"
        ));
    }

    let target = (node, chance);
    let mut switches = Vec::new();
    let mut before = policy(config, target, branch, 0.0)?;
    for step in 1..=STEPS {
        let (lo, hi) = (
            f64::from(step - 1) / f64::from(STEPS),
            f64::from(step) / f64::from(STEPS),
        );
        let after = policy(config, target, branch, hi)?;
        for (decision, chose) in &before {
            if after[decision] != *chose {
                let at = bisect(config, target, branch, decision, (lo, hi), chose)?;
                switches.push(Switch {
                    decision: decision.clone(),
                    at,
                    below: chose.clone(),
                    above: after[decision].clone(),
                });
            }
        }
        before = after;
    }
    switches.sort_by(|a, b| a.at.total_cmp(&b.at));
    Ok(Vary {
        varied: varied.to_string(),
        probability,
        switches,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decision_trees::{Branch, Node};

    /// The settlement question of examples/questions/settlement.yaml
    fn settlement() -> DecisionTreeConfig {
        let verdict = Node::chance("verdict")
            .with_branch("win", Branch::terminal(120_000.0).with_probability(0.6))
            .with_branch("lose", Branch::terminal(-10_000.0).with_probability(0.4));
        let door = Node::decision("door")
            .with_branch("trial", Branch::continuation("verdict").with_cost(20_000.0))
            .with_branch("drop", Branch::terminal(0.0));
        let better = Node::decision("better")
            .with_branch("accept", Branch::terminal(50_000.0))
            .with_branch("trial", Branch::continuation("verdict").with_cost(20_000.0));
        let second = Node::chance("second")
            .with_branch(
                "better_offer",
                Branch::continuation("better").with_probability(0.4),
            )
            .with_branch(
                "no_new_offer",
                Branch::continuation("door").with_probability(0.6),
            );
        let root = Node::decision("offer")
            .with_branch("accept", Branch::terminal(40_000.0))
            .with_branch("refuse", Branch::continuation("second").with_cost(15_000.0));
        DecisionTreeConfig::new("settle")
            .with_root(root)
            .with_node("second", second)
            .with_node("better", better)
            .with_node("door", door)
            .with_node("verdict", verdict)
    }

    #[test]
    fn the_choice_at_each_decision_changes_where_rolling_the_tree_back_says() {
        let found = vary(&settlement(), "verdict.win").unwrap();
        assert_eq!(found.varied, "verdict.win");
        assert!((found.probability - 0.6).abs() <= 1e-12);
        let at: Vec<(&str, f64)> = found
            .switches
            .iter()
            .map(|s| (s.decision.as_str(), s.at))
            .collect();
        // the court door: 130,000 p - 30,000 = 0; the better offer:
        // 130,000 p - 30,000 = 50,000; refusing: 15,000 off the mix of both
        let expected = [
            ("door", 3.0 / 13.0),
            ("better", 8.0 / 13.0),
            ("root", 85.0 / 130.0),
        ];
        assert_eq!(at.len(), 3);
        for ((decision, at), (want, p)) in at.iter().zip(expected) {
            assert_eq!(*decision, want);
            assert!((at - p).abs() <= 1e-12, "{decision}: {at} against {p}");
        }
        let root = &found.switches[2];
        assert_eq!(
            (root.below.as_str(), root.above.as_str()),
            ("accept", "refuse")
        );
    }

    #[test]
    fn a_change_is_found_on_the_root_chance_node_and_between_many_branches() {
        // Three outcomes: the varied one takes from the others in proportion
        let lottery = Node::chance("lottery")
            .with_branch("big", Branch::terminal(100.0).with_probability(0.2))
            .with_branch("small", Branch::terminal(10.0).with_probability(0.2))
            .with_branch("none", Branch::terminal(0.0).with_probability(0.6));
        let tree = DecisionTreeConfig::new("t").with_root(lottery);
        let found = vary(&tree, "root.big").unwrap();
        assert_eq!(found.switches, Vec::<Switch>::new());
        let half = rescaled(tree.root.as_ref().unwrap(), "big", 0.5);
        let probabilities: Vec<f64> = half.branches.values().map(|b| b.probability).collect();
        assert!((probabilities[0] - 0.5).abs() <= 1e-12);
        assert!((probabilities[1] - 0.125).abs() <= 1e-12);
        assert!((probabilities[2] - 0.375).abs() <= 1e-12);
    }

    #[test]
    fn a_vary_that_names_nothing_the_tree_has_is_refused() {
        let tree = settlement();
        let said = |v: &str| vary(&tree, v).unwrap_err();
        assert_eq!(said("verdict"), "--vary takes node.branch, not 'verdict'");
        assert_eq!(
            said("door.trial"),
            "--vary: 'door' is not a chance node of the tree"
        );
        assert_eq!(
            said("nowhere.x"),
            "--vary: 'nowhere' is not a chance node of the tree"
        );
        assert_eq!(
            said("root.x"),
            "--vary: 'root' is not a chance node of the tree"
        );
        assert_eq!(
            said("verdict.draw"),
            "--vary: 'verdict' has no branch 'draw'"
        );
        let alone =
            Node::chance("alone").with_branch("only", Branch::terminal(1.0).with_probability(1.0));
        let single = DecisionTreeConfig::new("t").with_root(alone);
        assert_eq!(
            vary(&single, "root.only").unwrap_err(),
            "--vary: 'root' has no other branch with a probability to give way to 'only'"
        );
    }

    #[test]
    fn a_tree_that_cannot_be_rolled_back_is_refused() {
        let mut tree = settlement();
        tree.nodes["door"].branches["trial"].next = Some("missing".to_string());
        assert_eq!(
            vary(&tree, "verdict.win").unwrap_err(),
            "Branch 'trial' references non-existent node 'missing'"
        );
    }
}
