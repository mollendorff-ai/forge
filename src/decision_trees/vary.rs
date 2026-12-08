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
    /// The node's other branches, as `node.branch`, which share what the
    /// varied one leaves in the proportions they are written with
    pub others: Vec<String>,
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

/// The best choice at each decision, by decision, with the choices tied with
/// it (the engine's tolerance)
type Choices = BTreeMap<String, (String, Vec<String>)>;

/// The tree, the varied chance node's name, the node as written and the branch
struct Varied<'a> {
    config: &'a DecisionTreeConfig,
    node: &'a str,
    chance: &'a Node,
    branch: &'a str,
}

impl Varied<'_> {
    /// The best choice at each decision with the branch at probability `p`
    fn roll(&self, p: f64) -> Result<Choices, String> {
        let tree = with_node(
            self.config,
            self.node,
            rescaled(self.chance, self.branch, p),
        );
        let (_, results) = DecisionTreeEngine::checked(tree).roll_back()?;
        Ok(results
            .into_iter()
            .filter_map(|(name, r)| r.optimal_choice.map(|best| (name, (best, r.tied_with))))
            .collect())
    }

    /// [`Self::roll`] at a probability after the tree rolled back once: the
    /// tree's errors are of its shape, the same at every probability.
    fn rolled(&self, p: f64) -> Choices {
        self.roll(p)
            .expect("a tree that rolled back at one probability rolls back at every one")
    }

    /// The probability, between `lo` and `hi`, past which `chose` is no
    /// longer `decision`'s best, and the end of the last half that holds it.
    /// A tie decides only whether a step changed; the point is where the best
    /// changes, exactly.
    fn bisect(&self, decision: &str, (mut lo, mut hi): (f64, f64), chose: &str) -> (f64, f64) {
        for _ in 0..HALVINGS {
            let mid = f64::midpoint(lo, hi);
            if self.rolled(mid)[decision].0 == chose {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        (f64::midpoint(lo, hi), hi)
    }
}

/// Whether `decision` still takes `chose`: its best choice, or tied with it
fn takes(choices: &Choices, decision: &str, chose: &str) -> bool {
    let (best, tied) = &choices[decision];
    best == chose || tied.iter().any(|t| t == chose)
}

/// The chance node `varied` names, split at the dot after which its branch
/// begins: the first split whose left names a node of the tree, so a node's
/// name may itself hold a dot
fn split<'a>(
    config: &'a DecisionTreeConfig,
    varied: &'a str,
) -> Result<(&'a str, &'a str, Option<&'a Node>), String> {
    let node_named = |name: &str| {
        if name == "root" {
            config.root.as_ref()
        } else {
            config.get_node(name)
        }
    };
    let splits: Vec<(&str, &str)> = varied
        .match_indices('.')
        .map(|(i, _)| (&varied[..i], &varied[i + 1..]))
        .collect();
    let (node, branch) = splits
        .iter()
        .copied()
        .find(|(node, _)| node_named(node).is_some())
        .or_else(|| splits.first().copied())
        .ok_or_else(|| format!("--vary takes node.branch, not '{varied}'"))?;
    Ok((node, branch, node_named(node)))
}

/// Where each decision's best choice changes as the probability of
/// `varied` (`node.branch`, a branch of a chance node) goes from 0 to 1.
///
/// The tree is rolled back at 1,000 equal steps of the probability, and each
/// step where a choice differs from the last is halved down to the exact
/// point, again from that point for each further change within the step. A
/// choice tied with the one taken (within the engine's tolerance) is no
/// change. A decision that changes and changes back within one step is not
/// seen.
///
/// # Errors
///
/// Returns an error if `varied` is not `node.branch`, the node is not a
/// chance node of the tree, the branch is not one of its branches, it has no
/// other branch with a probability to give way, or the tree is not valid or
/// cannot be rolled back.
pub fn vary(config: &DecisionTreeConfig, varied: &str) -> Result<Vary, String> {
    config.validate()?;
    let (node, branch, found) = split(config, varied)?;
    let chance = found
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

    let at = Varied {
        config,
        node,
        chance,
        branch,
    };
    let mut taken: BTreeMap<String, String> = at
        .roll(0.0)?
        .into_iter()
        .map(|(decision, (best, _))| (decision, best))
        .collect();
    let mut switches = Vec::new();
    for step in 1..=STEPS {
        let (lo, hi) = (
            f64::from(step - 1) / f64::from(STEPS),
            f64::from(step) / f64::from(STEPS),
        );
        let after = at.rolled(hi);
        for (decision, chose) in &mut taken {
            let mut from = lo;
            while !takes(&after, decision, chose.as_str()) {
                let (point, past) = at.bisect(decision, (from, hi), chose.as_str());
                let above = at.rolled(past)[decision.as_str()].0.clone();
                switches.push(Switch {
                    decision: decision.clone(),
                    at: point,
                    below: std::mem::replace(chose, above.clone()),
                    above,
                });
                from = past;
            }
        }
    }
    switches.sort_by(|a, b| a.at.total_cmp(&b.at));
    Ok(Vary {
        varied: varied.to_string(),
        probability,
        others: chance
            .branches
            .keys()
            .filter(|name| name.as_str() != branch)
            .map(|name| format!("{node}.{name}"))
            .collect(),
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
        assert_eq!(found.others, vec!["verdict.lose".to_string()]);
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
        assert_eq!(found.others, vec!["root.small", "root.none"]);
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

    /// A choice between a sure `a`, and `b` and `c` that ride on `v`'s
    /// branch `win` (worth 1,000, else 0): `b` half of it through `half`, `c`
    /// all of it less 250.3. `a` gives way to `b` at 0.5002 and `b` to `c` at
    /// 0.5006, both inside the step from 0.500 to 0.501.
    #[test]
    fn two_changes_within_one_step_are_both_found() {
        let v = Node::chance("v")
            .with_branch("win", Branch::terminal(1_000.0).with_probability(0.5))
            .with_branch("lose", Branch::terminal(0.0).with_probability(0.5));
        let half = Node::chance("half")
            .with_branch("rides", Branch::continuation("v").with_probability(0.5))
            .with_branch("nothing", Branch::terminal(0.0).with_probability(0.5));
        let choose = Node::decision("choose")
            .with_branch("a", Branch::terminal(250.1))
            .with_branch("b", Branch::continuation("half"))
            .with_branch("c", Branch::continuation("v").with_cost(250.3));
        let tree = DecisionTreeConfig::new("t")
            .with_root(choose)
            .with_node("half", half)
            .with_node("v", v);
        let found = vary(&tree, "v.win").unwrap();
        let got: Vec<(&str, &str, f64)> = found
            .switches
            .iter()
            .map(|s| (s.below.as_str(), s.above.as_str(), s.at))
            .collect();
        assert_eq!(got.len(), 2, "{got:?}");
        assert_eq!((got[0].0, got[0].1), ("a", "b"));
        assert!((got[0].2 - 0.5002).abs() <= 1e-9, "{got:?}");
        assert_eq!((got[1].0, got[1].1), ("b", "c"));
        assert!((got[1].2 - 0.5006).abs() <= 1e-9, "{got:?}");
    }

    /// At exactly one half the gamble and the sure 10 are worth the same, and
    /// the engine names the gamble (first by name): a tie is no change, so the
    /// one switch is found once, at one half.
    #[test]
    fn a_tie_at_a_step_is_not_a_change() {
        let v = Node::chance("v")
            .with_branch("win", Branch::terminal(20.0).with_probability(0.3))
            .with_branch("lose", Branch::terminal(0.0).with_probability(0.7));
        let choose = Node::decision("choose")
            .with_branch("b_sure", Branch::terminal(10.0))
            .with_branch("a_gamble", Branch::continuation("v"));
        let tree = DecisionTreeConfig::new("t")
            .with_root(choose)
            .with_node("v", v);
        let found = vary(&tree, "v.win").unwrap();
        assert_eq!(found.switches.len(), 1, "{:?}", found.switches);
        let s = &found.switches[0];
        assert_eq!((s.below.as_str(), s.above.as_str()), ("b_sure", "a_gamble"));
        assert!((s.at - 0.5).abs() <= 1e-12, "{}", s.at);
    }

    #[test]
    fn a_node_whose_name_has_a_dot_is_varied() {
        let mut tree = settlement();
        let verdict = tree.nodes.shift_remove("verdict").unwrap();
        tree.nodes.insert("the.verdict".to_string(), verdict);
        for name in ["door", "better"] {
            tree.nodes[name].branches["trial"].next = Some("the.verdict".to_string());
        }
        let found = vary(&tree, "the.verdict.win").unwrap();
        let root = found
            .switches
            .iter()
            .find(|s| s.decision == "root")
            .unwrap();
        assert!((root.at - 85.0 / 130.0).abs() <= 1e-12);
    }

    #[test]
    fn a_tree_whose_branch_leads_nowhere_is_refused_at_the_first_roll_back() {
        let mut tree = settlement();
        tree.nodes["door"].branches["drop"].value = None;
        assert_eq!(
            vary(&tree, "verdict.win").unwrap_err(),
            "Branch has neither value nor next node"
        );
    }
}
