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

/// One step of the probability: the width below which a tie is no region,
/// and how far either side of a switch its options' values are given
const STEP: f64 = 1.0 / 1_000.0;

/// What a switch's two choices are worth at one probability
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Side {
    /// The probability of the varied branch
    pub probability: f64,
    /// What the choice taken below the switch is worth there
    pub below: f64,
    /// What the choice taken above the switch is worth there
    pub above: f64,
}

/// One decision whose best choice changes as the probability rises
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Switch {
    /// The decision node (`root`, or its name under `nodes:`)
    pub decision: String,
    /// The probability of the varied branch at which the choice changes, or
    /// at which the choices of `tied` begin to be worth the same
    pub at: f64,
    /// Where the choices of `tied` stop being worth the same, for a tie
    /// region: `below` is best up to `at`, any of `tied` from `at` to here,
    /// `above` past it
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tied_to: Option<f64>,
    /// The choices worth the same past `at` (to `tied_to` for a tie region),
    /// by name; empty when one choice is best there
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tied: Vec<String>,
    /// The best choice below it
    pub below: String,
    /// The best choice above it
    pub above: String,
    /// What the decision is worth at `at`
    pub value: f64,
    /// The two choices' values a step (0.001) below `at`, or at the
    /// decision's switch before it, or at 0
    pub before: Side,
    /// The two choices' values a step above `tied_to`, or `at`, or at the
    /// decision's next switch, or at 1
    pub after: Side,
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

/// A decision at one probability
#[derive(Debug, Clone)]
struct Choice {
    /// The best choice, as the engine names it (the first by name of a tie)
    best: String,
    /// The best choice and those tied with it (the engine's tolerance), by name
    tied: Vec<String>,
    /// What the decision is worth
    value: f64,
    /// What each of its choices is worth
    options: BTreeMap<String, f64>,
}

/// Each decision at one probability, by decision
type Choices = BTreeMap<String, Choice>;

/// One change of a decision's best choices (the best and those tied with
/// it) between two steps, found to the last halving
#[derive(Debug, Clone)]
struct Change {
    /// The last probability found with the choices before
    lo: f64,
    /// The first probability found with the choices after
    past: f64,
    /// The best choice before
    from: String,
    /// The best choice after
    to: String,
    /// The best choices before, the best and those tied with it, by name
    from_tied: Vec<String>,
    /// The best choices after
    to_tied: Vec<String>,
}

impl Change {
    /// Where the change is: the middle of its last halving
    const fn at(&self) -> f64 {
        f64::midpoint(self.lo, self.past)
    }
}

/// A switch before its values are worked out
#[derive(Debug)]
struct Point {
    at: f64,
    tied_to: Option<f64>,
    below: String,
    above: String,
    tied: Vec<String>,
}

impl Point {
    /// Where the switch ends: the end of its tie region, or its point
    fn end(&self) -> f64 {
        self.tied_to.unwrap_or(self.at)
    }
}

/// The tree, the varied chance node's name, the node as written and the branch
struct Varied<'a> {
    config: &'a DecisionTreeConfig,
    node: &'a str,
    chance: &'a Node,
    branch: &'a str,
}

impl Varied<'_> {
    /// Each decision with the branch at probability `p`
    fn roll(&self, p: f64) -> Result<Choices, String> {
        let tree = with_node(
            self.config,
            self.node,
            rescaled(self.chance, self.branch, p),
        );
        let (_, results) = DecisionTreeEngine::checked(tree).roll_back()?;
        Ok(results
            .into_iter()
            .filter_map(|(name, r)| {
                r.optimal_choice.map(|best| {
                    let mut tied = r.tied_with;
                    tied.push(best.clone());
                    tied.sort();
                    let choice = Choice {
                        best,
                        tied,
                        value: r.expected_value,
                        options: r.branch_values,
                    };
                    (name, choice)
                })
            })
            .collect())
    }

    /// [`Self::roll`] at a probability after the tree rolled back once: the
    /// tree's errors are of its shape, the same at every probability.
    fn rolled(&self, p: f64) -> Choices {
        self.roll(p)
            .expect("a tree that rolled back at one probability rolls back at every one")
    }

    /// `decision` at probability `p`
    fn at(&self, p: f64, decision: &str) -> Choice {
        self.rolled(p)[decision].clone()
    }

    /// The last probability, between `lo` and `hi`, at which `decision`
    /// still `holds`, and the first past it at which it does not, halved
    /// [`HALVINGS`] times
    fn bisect(
        &self,
        decision: &str,
        (mut lo, mut hi): (f64, f64),
        holds: impl Fn(&Choice) -> bool,
    ) -> (f64, f64) {
        for _ in 0..HALVINGS {
            let mid = f64::midpoint(lo, hi);
            if holds(&self.at(mid, decision)) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        (lo, hi)
    }

    /// The switch of `decision` at `point`, with its value and its two
    /// choices' values a step either side, within `(floor, ceiling)`: the
    /// decision's switches before and after it
    fn switch(&self, decision: &str, point: Point, (floor, ceiling): (f64, f64)) -> Switch {
        let side = |p: f64| {
            let options = self.at(p, decision).options;
            Side {
                probability: p,
                below: options[&point.below],
                above: options[&point.above],
            }
        };
        Switch {
            decision: decision.to_string(),
            at: point.at,
            value: self.at(point.at, decision).value,
            before: side((point.at - STEP).max(floor)),
            after: side((point.end() + STEP).min(ceiling)),
            tied_to: point.tied_to,
            tied: point.tied,
            below: point.below,
            above: point.above,
        }
    }

    /// The switch of a change into a tie from one choice, `into`, and out of
    /// it to one, `out`: a tie region, or None when the tie held the choice
    /// it began from and ends on it.
    fn through_a_tie(into: &Change, out: &Change) -> Option<Point> {
        let (below, above) = (&into.from, &out.to);
        (!(into.to_tied.contains(below) && below == above)).then(|| Point {
            at: into.at(),
            tied_to: Some(out.at()),
            below: below.clone(),
            above: above.clone(),
            tied: into.to_tied.clone(),
        })
    }

    /// The changes with each band of the engine's tolerance folded away: a
    /// change into a tie of the choices on its two sides, out of it within a
    /// step, is one change from the first to the last, at the exact point
    /// where the best choice changes. (A tie that ends where it began is no
    /// band: the choices on its two sides are fewer than those tied.)
    fn settled(&self, decision: &str, changes: Vec<Change>) -> Vec<Change> {
        let mut kept: Vec<Change> = Vec::new();
        for change in changes {
            match kept.pop() {
                Some(into) if is_a_band(&into, &change) => {
                    let (lo, past) =
                        self.bisect(decision, (into.lo, change.past), |c| c.best == into.from);
                    kept.push(Change {
                        lo,
                        past,
                        to_tied: change.to_tied,
                        to: change.to,
                        ..into
                    });
                },
                last => {
                    kept.extend(last);
                    kept.push(change);
                },
            }
        }
        kept
    }

    /// The switches of `decision` from its changes, by rising probability.
    /// Each change of its best choices is a switch, naming the choices tied
    /// after it, but a change from one choice into a tie followed by the
    /// change out of it to one is one switch ([`Self::through_a_tie`]).
    fn switches(&self, decision: &str, changes: Vec<Change>) -> Vec<Switch> {
        let changes = self.settled(decision, changes);
        let mut points = Vec::new();
        let mut i = 0;
        while i < changes.len() {
            let change = &changes[i];
            let out = changes.get(i + 1).filter(|out| {
                change.from_tied.len() == 1 && change.to_tied.len() > 1 && out.to_tied.len() == 1
            });
            if let Some(out) = out {
                points.extend(Self::through_a_tie(change, out));
                i += 2;
            } else {
                points.push(Point {
                    at: change.at(),
                    tied_to: None,
                    below: change.from.clone(),
                    above: change.to.clone(),
                    tied: if change.to_tied.len() > 1 {
                        change.to_tied.clone()
                    } else {
                        Vec::new()
                    },
                });
                i += 1;
            }
        }
        let ends: Vec<f64> = points.iter().map(Point::end).collect();
        let ats: Vec<f64> = points.iter().map(|p| p.at).collect();
        points
            .into_iter()
            .enumerate()
            .map(|(k, point)| {
                let floor = if k == 0 { 0.0 } else { ends[k - 1] };
                let ceiling = ats.get(k + 1).copied().unwrap_or(1.0);
                self.switch(decision, point, (floor, ceiling))
            })
            .collect()
    }
}

/// Whether `out` ends, within a step, the tie `into` began, a tie of the
/// choices before and after it alone: the band of the engine's tolerance
/// around a crossing
fn is_a_band(into: &Change, out: &Change) -> bool {
    let mut either: Vec<&String> = into.from_tied.iter().chain(&out.to_tied).collect();
    either.sort();
    either.dedup();
    under_a_step(out.lo - into.past) && either.iter().copied().eq(&into.to_tied)
}

/// Whether a tie `gap` long is a band: under one step of the grid. A tie that
/// spans a step or more is a region (see [`vary`]), so a gap of exactly one
/// step is not a band. The two ends of a gap are found by halving, which lands
/// off the grid, so a tree whose gap is exactly one step cannot be made on
/// purpose, and the boundary is held here.
fn under_a_step(gap: f64) -> bool {
    gap < STEP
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

/// Where each decision's best choice changes as `varied` goes from 0 to 1.
///
/// `varied` is `node.branch`, a branch of a chance node. Each switch carries
/// what the decision is worth there and its two choices a step either side.
///
/// The tree is rolled back at 1,000 equal steps of the probability, and each
/// step where a decision's best choices (the best and those tied with it,
/// within the engine's tolerance) differ from the last is halved down to the
/// point of the change, again from that point for each further change within
/// the step. A change into a tie and out of it again is one switch: a tie
/// region from where the tie begins to where it ends when it spans a step or
/// more, else the exact point where the best choice changes, halved again on
/// the best alone. A decision that changes and changes back within one step
/// is not seen.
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
    let mut now = at.roll(0.0)?;
    let mut changes: BTreeMap<String, Vec<Change>> = BTreeMap::new();
    for step in 1..=STEPS {
        let (lo, hi) = (
            f64::from(step - 1) / f64::from(STEPS),
            f64::from(step) / f64::from(STEPS),
        );
        let after = at.rolled(hi);
        for (decision, choice) in &mut now {
            let mut from = lo;
            // Each choice can come into the best and leave it within a step,
            // so a step holds at most twice as many changes as choices
            for () in (0..choice.options.len()).flat_map(|_| [(); 2]) {
                if choice.tied == after[decision.as_str()].tied {
                    break;
                }
                let held = choice.tied.clone();
                let (last, past) = at.bisect(decision, (from, hi), |c| c.tied == held);
                let next = at.at(past, decision);
                changes.entry(decision.clone()).or_default().push(Change {
                    lo: last,
                    past,
                    from: choice.best.clone(),
                    to: next.best.clone(),
                    from_tied: held,
                    to_tied: next.tied.clone(),
                });
                *choice = next;
                from = past;
            }
        }
    }
    let mut switches: Vec<Switch> = changes
        .into_iter()
        .flat_map(|(decision, changes)| at.switches(&decision, changes))
        .collect();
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

    /// The grid has 1,000 steps of the probability, so a step is 0.001 (hand
    /// figure, not `STEP`): a tie of half a step is a band; one of exactly a
    /// step, or more, spans a step and is a region.
    #[test]
    fn a_tie_is_a_band_only_under_one_step() {
        assert!(under_a_step(0.0005));
        assert!(under_a_step(0.000_999_999));
        assert!(!under_a_step(0.001));
        assert!(!under_a_step(0.0015));
        assert!(!under_a_step(1.0));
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
        // At the court door, trial is worth 130,000 p - 30,000 and dropping
        // it 0: both 0 at 3/13, -130 and 0 a step below, 130 and 0 above
        let door = &found.switches[0];
        assert_eq!(door.tied_to, None);
        assert!(door.value.abs() <= 1e-6, "{}", door.value);
        let (step_below, step_above) = (3.0 / 13.0 - 0.001, 3.0 / 13.0 + 0.001);
        assert!((door.before.probability - step_below).abs() <= 1e-12);
        assert!((door.after.probability - step_above).abs() <= 1e-12);
        assert_eq!(
            (door.below.as_str(), door.above.as_str()),
            ("drop", "trial")
        );
        assert!(door.before.below.abs() <= 1e-9);
        assert!(
            (door.before.above + 130.0).abs() <= 1e-6,
            "{:?}",
            door.before
        );
        assert!(door.after.below.abs() <= 1e-9);
        assert!((door.after.above - 130.0).abs() <= 1e-6, "{:?}", door.after);
        // Refusing at 85/130: accept 40,000, and refusing is 40,000 there
        assert!((root.value - 40_000.0).abs() <= 1e-6, "{}", root.value);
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

    /// `v` wins 40 with the varied probability p, else 0. `half` rides it
    /// half the time, so it is worth 20 p; `full` is `v` less 10, 40 p - 10.
    /// One inner decision is a sure 4 or `half`, max(4, 20 p); the other a
    /// sure 2, `half` or `full`, max(2, 20 p, 40 p - 10). Worked by hand: the
    /// first is worth more up to p = 0.2 (4 against at most 4), both are
    /// worth 20 p from 0.2 to 0.5 (40 p - 10 <= 20 p there), and the second
    /// more past 0.5. The root takes `first` or `second`, named here.
    fn two_ways_tied_from_a_fifth_to_a_half(first: &str, second: &str) -> DecisionTreeConfig {
        let v = Node::chance("v")
            .with_branch("win", Branch::terminal(40.0).with_probability(0.5))
            .with_branch("lose", Branch::terminal(0.0).with_probability(0.5));
        let half = Node::chance("half")
            .with_branch("rides", Branch::continuation("v").with_probability(0.5))
            .with_branch("nothing", Branch::terminal(0.0).with_probability(0.5));
        let early = Node::decision("early")
            .with_branch("sure", Branch::terminal(4.0))
            .with_branch("half", Branch::continuation("half"));
        let late = Node::decision("late")
            .with_branch("sure", Branch::terminal(2.0))
            .with_branch("half", Branch::continuation("half"))
            .with_branch("full", Branch::continuation("v").with_cost(10.0));
        let root = Node::decision("choose")
            .with_branch(first, Branch::continuation("early"))
            .with_branch(second, Branch::continuation("late"));
        DecisionTreeConfig::new("t")
            .with_root(root)
            .with_node("early", early)
            .with_node("late", late)
            .with_node("half", half)
            .with_node("v", v)
    }

    /// The root's switch, by hand: `early` up to 0.2, the two tied to 0.5,
    /// `late` above; worth 4 at 0.2; at 0.199 `early` 4 and `late` 20 p =
    /// 3.98; at 0.501 `early` 20 p = 10.02 and `late` 40 p - 10 = 10.04. The
    /// engine names `a_late` in a tie, first by name, so without the tie the
    /// switch would read early to late at 0.2 and hide the half where either
    /// will do; named the other way round, at 0.5, hiding the fifth.
    #[test]
    fn a_tie_region_is_one_switch_with_its_two_ends() {
        for (first, second) in [("b_early", "a_late"), ("a_early", "b_late")] {
            let found = vary(
                &two_ways_tied_from_a_fifth_to_a_half(first, second),
                "v.win",
            )
            .unwrap();
            let root: Vec<&Switch> = found
                .switches
                .iter()
                .filter(|s| s.decision == "root")
                .collect();
            assert_eq!(root.len(), 1, "{root:?}");
            let s = root[0];
            assert_eq!((s.below.as_str(), s.above.as_str()), (first, second));
            assert!((s.at - 0.2).abs() <= 1e-8, "{}", s.at);
            let to = s.tied_to.unwrap_or_default();
            assert!((to - 0.5).abs() <= 1e-8, "{to}");
            assert!((s.value - 4.0).abs() <= 1e-8, "{}", s.value);
            assert!((s.before.probability - 0.199).abs() <= 1e-8);
            assert!((s.before.below - 4.0).abs() <= 1e-9);
            assert!((s.before.above - 3.98).abs() <= 1e-6, "{:?}", s.before);
            assert!((s.after.probability - 0.501).abs() <= 1e-8);
            assert!((s.after.below - 10.02).abs() <= 1e-6, "{:?}", s.after);
            assert!((s.after.above - 10.04).abs() <= 1e-6, "{:?}", s.after);
        }
    }

    /// The inner decisions of the same tree, by hand: `early` takes `half`
    /// past 20 p = 4, 0.2; `late` takes `half` past 20 p = 2, 0.1, and `full`
    /// past 40 p - 10 = 20 p, 0.5, where the two are tied at the step itself
    /// and nowhere else: a point, not a region
    #[test]
    fn a_tie_at_one_point_is_a_switch_at_that_point() {
        let found = vary(&two_ways_tied_from_a_fifth_to_a_half("b", "a"), "v.win").unwrap();
        let inner: Vec<(&str, &str, &str, f64, Option<f64>)> = found
            .switches
            .iter()
            .filter(|s| s.decision != "root")
            .map(|s| {
                (
                    s.decision.as_str(),
                    s.below.as_str(),
                    s.above.as_str(),
                    s.at,
                    s.tied_to,
                )
            })
            .collect();
        let want = [
            ("late", "sure", "half", 0.1),
            ("early", "sure", "half", 0.2),
            ("late", "half", "full", 0.5),
        ];
        assert_eq!(inner.len(), 3, "{inner:?}");
        for (got, (decision, below, above, at)) in inner.iter().zip(want) {
            assert_eq!((got.0, got.1, got.2, got.4), (decision, below, above, None));
            assert!((got.3 - at).abs() <= 1e-12, "{got:?}");
        }
    }

    /// The same values with `full` moved to the first inner decision: it is
    /// worth more up to 0.2 and past 0.5, and tied between, so its choice
    /// never changes and the root has no switch
    #[test]
    fn a_tie_that_ends_on_the_choice_it_began_from_is_no_switch() {
        let mut tree = two_ways_tied_from_a_fifth_to_a_half("b_early", "a_late");
        let full = tree.nodes["late"].branches.shift_remove("full").unwrap();
        tree.nodes["early"]
            .branches
            .insert("full".to_string(), full);
        let found = vary(&tree, "v.win").unwrap();
        assert!(
            found.switches.iter().all(|s| s.decision != "root"),
            "{:?}",
            found.switches
        );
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

    /// Blind cases (ADR-090), as a fresh agent wrote them from the roadmap
    /// item, ADR-084 and `--help` alone, each figure from its algebra by hand
    /// (written beside each). It named a switch of the root decision by the
    /// root's `name:`; Forge names it `root`, as ADR-084's JSON does.
    mod blind {
        use super::super::*;

        /// The tree of `yaml` (a `decision_tree:` section's body), varied
        pub(super) fn varied(yaml: &str, branch: &str) -> Vary {
            let tree: DecisionTreeConfig = yaml_serde::from_str(yaml).unwrap();
            vary(&tree, branch).unwrap()
        }

        /// A side's probability and its two choices' values
        pub(super) type Seen = (f64, f64, f64);

        /// `s` is the switch named (decision, below, above) at `at`, tied to
        /// `tied`, worth `value`, with `before` and `after` either side
        pub(super) fn holds(
            s: &Switch,
            (decision, below, above): (&str, &str, &str),
            (at, tied, value): (f64, Option<f64>, f64),
            before: Seen,
            after: Seen,
        ) {
            assert_eq!(
                (s.decision.as_str(), s.below.as_str(), s.above.as_str()),
                (decision, below, above)
            );
            assert!((s.at - at).abs() <= 1e-9, "{s:?}");
            assert_eq!(s.tied_to.is_some(), tied.is_some(), "{s:?}");
            assert!(
                (s.tied_to.unwrap_or(0.0) - tied.unwrap_or(0.0)).abs() <= 1e-9,
                "{s:?}"
            );
            assert!((s.value - value).abs() <= 1e-6, "{s:?}");
            for (side, (p, b, a)) in [(&s.before, before), (&s.after, after)] {
                assert!((side.probability - p).abs() <= 1e-9, "{s:?}");
                assert!((side.below - b).abs() <= 1e-6, "{s:?}");
                assert!((side.above - a).abs() <= 1e-6, "{s:?}");
            }
        }

        /// The switches of `decision`
        pub(super) fn of(found: &Vary, decision: &str) -> Vec<Switch> {
            found
                .switches
                .iter()
                .filter(|s| s.decision == decision)
                .cloned()
                .collect()
        }

        const NEAR: &str = "
root:
  type: decision
  name: Choose
  branches:
    gamble: {next: C}
    safe: {value: SAFE}
nodes:
  C:
    type: chance
    branches:
      win: {probability: 0.5, value: 1000}
      lose: {probability: 0.5, value: -1000}
";

        /// Case 1: gamble 2000 p - 1000 = -999.2 at p = 0.0004; the step
        /// before is clamped to 0, where gamble is -1000
        #[test]
        fn case_1_a_switch_near_0() {
            let found = varied(&NEAR.replace("SAFE", "-999.2"), "C.win");
            assert!((found.probability - 0.5).abs() <= 1e-12);
            assert_eq!(found.switches.len(), 1);
            holds(
                &found.switches[0],
                ("root", "safe", "gamble"),
                (0.0004, None, -999.2),
                (0.0, -999.2, -1000.0),
                (0.0014, -999.2, -997.2),
            );
        }

        /// Case 2: 2000 p - 1000 = 999.2 at p = 0.9996; the step after is
        /// clamped to 1, where gamble is 1000
        #[test]
        fn case_2_a_switch_near_1() {
            let found = varied(&NEAR.replace("SAFE", "999.2"), "C.win");
            assert_eq!(found.switches.len(), 1);
            holds(
                &found.switches[0],
                ("root", "safe", "gamble"),
                (0.9996, None, 999.2),
                (0.9986, 999.2, 997.2),
                (1.0, 999.2, 1000.0),
            );
        }

        /// Case 3: gamble 1000 p >= 0 > -5 everywhere: no switch
        #[test]
        fn case_3_no_switch() {
            let yaml = "
root:
  type: decision
  name: Choose
  branches:
    gamble: {next: C}
    safe: {value: -5}
nodes:
  C:
    type: chance
    branches:
      win: {probability: 0.5, value: 1000}
      lose: {probability: 0.5, value: 0}
";
            let found = varied(yaml, "C.win");
            assert!((found.probability - 0.5).abs() <= 1e-12);
            assert_eq!(found.switches, Vec::<Switch>::new());
        }

        /// Case 4: flat 30, half 50 p + 20, direct 100 p: flat to half at
        /// 0.2, half to direct at 0.4
        #[test]
        fn case_4_three_options_two_switches() {
            let yaml = "
root:
  type: decision
  name: Pick
  branches:
    flat: {value: 30}
    half: {next: Y}
    direct: {next: X}
nodes:
  X:
    type: chance
    branches:
      hit: {probability: 0.5, value: 100}
      miss: {probability: 0.5, value: 0}
  Y:
    type: chance
    branches:
      via_x: {probability: 0.5, next: X}
      fixed: {probability: 0.5, value: 40}
";
            let found = varied(yaml, "X.hit");
            assert_eq!(found.switches.len(), 2, "{:?}", found.switches);
            holds(
                &found.switches[0],
                ("root", "flat", "half"),
                (0.2, None, 30.0),
                (0.199, 30.0, 29.95),
                (0.201, 30.0, 30.05),
            );
            holds(
                &found.switches[1],
                ("root", "half", "direct"),
                (0.4, None, 40.0),
                (0.399, 39.95, 39.9),
                (0.401, 40.05, 40.1),
            );
        }

        /// X is 100 p, Y 50 p + 10 (cases 5, 6 and 9)
        pub(super) const X_AND_Y: &str = "  X:
    type: chance
    branches:
      hit: {probability: 0.5, value: 100}
      miss: {probability: 0.5, value: 0}
  Y:
    type: chance
    branches:
      via_x: {probability: 0.5, next: X}
      fixed: {probability: 0.5, value: 20}
";

        /// Case 5: `E_node` max(40, 50 p + 10) switches at 0.6, `L_node`
        /// max(50 p + 10, 100 p - 30) at 0.8; the root's early and late are
        /// tied from 0.6 to 0.8: one switch
        #[test]
        fn case_5_a_tie_region_and_nested_switches() {
            let yaml = format!(
                "
root:
  type: decision
  name: Route
  branches:
    early: {{next: E_node}}
    late: {{next: L_node}}
nodes:
  E_node:
    type: decision
    branches:
      const: {{value: 40}}
      via_y: {{next: Y}}
  L_node:
    type: decision
    branches:
      via_y: {{next: Y}}
      direct: {{next: X, cost: 30}}
{X_AND_Y}"
            );
            let found = varied(&yaml, "X.hit");
            assert!((found.probability - 0.5).abs() <= 1e-12);
            let (e, l, root) = (
                of(&found, "E_node"),
                of(&found, "L_node"),
                of(&found, "root"),
            );
            assert_eq!(
                (e.len(), l.len(), root.len()),
                (1, 1, 1),
                "{:?}",
                found.switches
            );
            holds(
                &e[0],
                ("E_node", "const", "via_y"),
                (0.6, None, 40.0),
                (0.599, 40.0, 39.95),
                (0.601, 40.0, 40.05),
            );
            holds(
                &l[0],
                ("L_node", "via_y", "direct"),
                (0.8, None, 50.0),
                (0.799, 49.95, 49.9),
                (0.801, 50.05, 50.1),
            );
            holds(
                &root[0],
                ("root", "early", "late"),
                (0.6, Some(0.8), 40.0),
                (0.599, 40.0, 39.95),
                (0.801, 50.05, 50.1),
            );
        }

        /// Case 6: zeta, tied with alpha from 0.6 to 0.8, zeta again: no
        /// switch at the root; `E_node`'s two
        #[test]
        fn case_6_a_tie_that_ends_where_it_began() {
            let yaml = format!(
                "
root:
  type: decision
  name: Route
  branches:
    alpha: {{next: Y}}
    zeta: {{next: E_node}}
nodes:
  E_node:
    type: decision
    branches:
      const: {{value: 40}}
      via_y: {{next: Y}}
      direct: {{next: X, cost: 30}}
{X_AND_Y}"
            );
            let found = varied(&yaml, "X.hit");
            assert_eq!(found.switches.len(), 2, "{:?}", found.switches);
            holds(
                &found.switches[0],
                ("E_node", "const", "via_y"),
                (0.6, None, 40.0),
                (0.599, 40.0, 39.95),
                (0.601, 40.0, 40.05),
            );
            holds(
                &found.switches[1],
                ("E_node", "via_y", "direct"),
                (0.8, None, 50.0),
                (0.799, 49.95, 49.9),
                (0.801, 50.05, 50.1),
            );
        }

        /// Case 7: launch 180 p - 250 = hold -100 at p = 5/6
        #[test]
        fn case_7_negative_values_and_a_cost() {
            let yaml = "
root:
  type: decision
  name: Plan
  branches:
    hold: {value: -100}
    launch: {next: R, cost: 50}
nodes:
  R:
    type: chance
    branches:
      good: {probability: 0.5, value: -20}
      bad: {probability: 0.5, value: -200}
";
            let found = varied(yaml, "R.good");
            assert_eq!(found.switches.len(), 1);
            let at = 5.0 / 6.0;
            holds(
                &found.switches[0],
                ("root", "hold", "launch"),
                (at, None, -100.0),
                (at - 0.001, -100.0, -100.18),
                (at + 0.001, -100.0, -99.82),
            );
        }

        /// Case 8: b and c share 1 - p as 3 : 2, so T is 90 p + 10 and take
        /// 90 p - 10 = pass 26 at 0.4
        #[test]
        fn case_8_three_branches_share_the_rest() {
            let yaml = "
root:
  type: decision
  name: Bet
  branches:
    pass: {value: 26}
    take: {next: T, cost: 20}
nodes:
  T:
    type: chance
    branches:
      a: {probability: 0.5, value: 100}
      b: {probability: 0.3, value: 50}
      c: {probability: 0.2, value: -50}
";
            let found = varied(yaml, "T.a");
            assert_eq!(found.switches.len(), 1);
            holds(
                &found.switches[0],
                ("root", "pass", "take"),
                (0.4, None, 26.0),
                (0.399, 26.0, 25.91),
                (0.401, 26.0, 26.09),
            );
        }

        /// Case 9: alpha 40 and beta max(40, 50 p + 10) are tied from 0 to
        /// 0.6; the engine names alpha in the tie, so its end is a switch
        /// from alpha to beta at 0.6, with no tie region
        #[test]
        fn case_9_a_tie_from_0() {
            let yaml = format!(
                "
root:
  type: decision
  name: Hold
  branches:
    alpha: {{value: 40}}
    beta: {{next: E_node}}
nodes:
  E_node:
    type: decision
    branches:
      const: {{value: 40}}
      via_y: {{next: Y}}
{X_AND_Y}"
            );
            let found = varied(&yaml, "X.hit");
            let (root, e) = (of(&found, "root"), of(&found, "E_node"));
            assert_eq!((root.len(), e.len()), (1, 1), "{:?}", found.switches);
            holds(
                &root[0],
                ("root", "alpha", "beta"),
                (0.6, None, 40.0),
                (0.599, 40.0, 40.0),
                (0.601, 40.0, 40.05),
            );
            holds(
                &e[0],
                ("E_node", "const", "via_y"),
                (0.6, None, 40.0),
                (0.599, 40.0, 39.95),
                (0.601, 40.0, 40.05),
            );
        }
    }

    /// Cases the code review found, each worked by hand
    mod found_in_review {
        use super::blind::{holds, of, varied, X_AND_Y};

        /// stay is 10; go1 and go2 both lead to X, 100 p, so they are worth
        /// the same everywhere and pass 10 at 0.1: a switch from stay to the
        /// two tied, open to 1. It was no switch at all.
        #[test]
        fn a_switch_into_a_tie_that_runs_to_1_is_reported() {
            let yaml = format!(
                "
root:
  type: decision
  name: Go
  branches:
    stay: {{value: 10}}
    go1: {{next: X}}
    go2: {{next: X}}
nodes:
{X_AND_Y}"
            );
            let found = varied(&yaml, "X.hit");
            let root = of(&found, "root");
            assert_eq!(root.len(), 1, "{:?}", found.switches);
            assert_eq!(root[0].tied, vec!["go1", "go2"]);
            holds(
                &root[0],
                ("root", "stay", "go1"),
                (0.1, None, 10.0),
                (0.099, 10.0, 9.9),
                (0.101, 10.0, 10.1),
            );
        }

        /// The blind case 5's tree with `a_stay`, 45: early max(40, 50 p + 10)
        /// and late max(50 p + 10, 100 p - 30) pass 45 together at 0.7 and
        /// are tied to 0.8, where late's 100 p - 30 passes 50 p + 10.
        /// `a_stay` is in no tie: it was printed as tied with late.
        #[test]
        fn a_tie_of_two_that_overtake_a_third_names_the_two() {
            let yaml = format!(
                "
root:
  type: decision
  name: Route
  branches:
    a_stay: {{value: 45}}
    early: {{next: E_node}}
    late: {{next: L_node}}
nodes:
  E_node:
    type: decision
    branches:
      const: {{value: 40}}
      via_y: {{next: Y}}
  L_node:
    type: decision
    branches:
      via_y: {{next: Y}}
      direct: {{next: X, cost: 30}}
{X_AND_Y}"
            );
            let found = varied(&yaml, "X.hit");
            let root = of(&found, "root");
            assert_eq!(root.len(), 1, "{:?}", found.switches);
            assert_eq!(root[0].tied, vec!["early", "late"]);
            holds(
                &root[0],
                ("root", "a_stay", "late"),
                (0.7, Some(0.8), 45.0),
                (0.699, 45.0, 44.95),
                (0.801, 45.0, 50.1),
            );
        }

        /// `a_kink` is max(10, 20 p) and `b_line` 10 p + 5, the line through
        /// the kink at 0.5: `b_line` is below `a_kink` everywhere but at 0.5, where
        /// both are 10. Touching is no switch; the kink's own is at 0.5.
        #[test]
        fn two_choices_that_touch_at_a_point_do_not_switch() {
            let yaml = "
root:
  type: decision
  name: Touch
  branches:
    a_kink: {next: kink}
    b_line: {next: half}
nodes:
  kink:
    type: decision
    branches:
      sure: {value: 10}
      gamble: {next: X}
  half:
    type: chance
    branches:
      rides: {probability: 0.5, next: X}
      fixed: {probability: 0.5, value: 10}
  X:
    type: chance
    branches:
      hit: {probability: 0.5, value: 20}
      miss: {probability: 0.5, value: 0}
";
            let found = varied(yaml, "X.hit");
            assert_eq!(of(&found, "root").len(), 0, "{:?}", found.switches);
            let kink = of(&found, "kink");
            assert_eq!(kink.len(), 1, "{:?}", found.switches);
            holds(
                &kink[0],
                ("kink", "sure", "gamble"),
                (0.5, None, 10.0),
                (0.499, 10.0, 9.98),
                (0.501, 10.0, 10.02),
            );
        }
    }
}
