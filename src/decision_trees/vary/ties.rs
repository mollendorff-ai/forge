//! How a decision's changes of choice become its switches (ADR-084): a
//! band of the engine's tolerance around a crossing is folded to its exact
//! point, and a change into a tie and out of it again is one switch, a tie
//! region whose ends are where the values meet.

use super::{Change, Choice, Point, Side, Switch, Varied, STEP};

impl Varied<'_> {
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
    /// it began from and ends on it. Its ends are where the values meet, each
    /// halved on whether the choice on that side is still worth more than
    /// every other tied choice, and not where the values come within the
    /// engine's tolerance, which is off by more as the values are smaller
    /// (E-TREE-TIE-REGION-ENDS).
    fn through_a_tie(&self, decision: &str, into: &Change, out: &Change) -> Option<Point> {
        let (below, above) = (&into.from, &out.to);
        let tied = &into.to_tied;
        // `best` is worth more than each other tied choice, by more than
        // the last bits of a float
        let ahead = |c: &Choice, best: &str| {
            let v = c.options[best];
            tied.iter().filter(|t| t.as_str() != best).all(|t| {
                let w = c.options[t];
                (v - w)
                    .total_cmp(&(4.0 * f64::EPSILON * v.abs().max(w.abs())))
                    .is_gt()
            })
        };
        (!(tied.contains(below) && below == above)).then(|| {
            // Inside the region the choices are worth the same; where one is
            // still ahead there, by less than the engine's tolerance, the
            // values never meet, and the end is the engine's
            let inside = f64::midpoint(into.past, out.lo);
            let middle = self.at(inside, decision);
            let at = if ahead(&middle, below) {
                into.at()
            } else {
                let (lo, past) = self.bisect(decision, (into.lo, inside), |c| ahead(c, below));
                f64::midpoint(lo, past)
            };
            let tied_to = if ahead(&middle, above) {
                out.at()
            } else {
                let (last, gone) = self.bisect(decision, (inside, out.past), |c| !ahead(c, above));
                f64::midpoint(last, gone)
            };
            Point {
                at,
                tied_to: Some(tied_to),
                below: below.clone(),
                above: above.clone(),
                tied: tied.clone(),
            }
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
    pub(super) fn switches(&self, decision: &str, changes: Vec<Change>) -> Vec<Switch> {
        let changes = self.settled(decision, changes);
        let mut points = Vec::new();
        let mut i = 0;
        while i < changes.len() {
            let change = &changes[i];
            let out = changes.get(i + 1).filter(|out| {
                change.from_tied.len() == 1 && change.to_tied.len() > 1 && out.to_tied.len() == 1
            });
            if let Some(out) = out {
                points.extend(self.through_a_tie(decision, change, out));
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decision_trees::vary::vary;
    use crate::decision_trees::DecisionTreeConfig;
    use crate::decision_trees::{Branch, Node};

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

    /// The audit lane's tree of E-TREE-TIE-REGION-ENDS, every value times
    /// `scale`
    fn audit_tree(scale: f64) -> String {
        "
root:
  type: decision
  name: When
  branches:
    early: {next: e}
    late: {next: l}
nodes:
  e:
    type: decision
    branches:
      safe: {value: SAFE_E}
      risky: {next: h}
  l:
    type: decision
    branches:
      safe: {value: SAFE_L}
      risky: {next: h}
      bold: {next: m}
  h:
    type: chance
    branches:
      x: {probability: 0.5, next: m}
      y: {probability: 0.5, value: SIXTY}
  m:
    type: chance
    branches:
      up: {probability: 0.5, value: UP}
      down: {probability: 0.5, value: DOWN}
"
        .replace("SAFE_E", &(50.0 * scale).to_string())
        .replace("SAFE_L", &(30.0 * scale).to_string())
        .replace("SIXTY", &(60.0 * scale).to_string())
        .replace("UP", &(200.0 * scale).to_string())
        .replace("DOWN", &(-60.0 * scale).to_string())
    }

    /// The code review's case: a cost of 1e-8 on one choice's way to h
    /// leaves the two a hundred-millionth apart across the region, which
    /// the engine still calls tied, so the values never meet there. That
    /// end is where they come within 1e-8 (hand: 1e-8 / 130 from 5/13 or
    /// 6/13, under 1e-9 with the engine's tolerance), not the middle of
    /// the region; the other end is where the values meet, exactly
    #[test]
    fn a_tie_whose_values_never_meet_ends_where_the_engine_says() {
        let risky = "risky: {next: h}";
        for (nth, near_at, near_to) in [(1, 1e-9, 1e-15), (0, 1e-15, 1e-9)] {
            let yaml = audit_tree(1.0);
            let k = yaml.match_indices(risky).nth(nth).map_or(0, |m| m.0);
            let yaml = format!(
                "{}risky: {{next: h, cost: 0.00000001}}{}",
                &yaml[..k],
                &yaml[k + risky.len()..]
            );
            let tree: DecisionTreeConfig = yaml_serde::from_str(&yaml).unwrap();
            let found = vary(&tree, "m.up").unwrap();
            let s: Vec<&Switch> = found
                .switches
                .iter()
                .filter(|s| s.decision == "root")
                .collect();
            assert_eq!(s.len(), 1, "{nth}: {s:?}");
            let to = s[0].tied_to.unwrap_or_default();
            assert!(
                (s[0].at - 5.0 / 13.0).abs() <= near_at && (to - 6.0 / 13.0).abs() <= near_to,
                "{nth}: {} to {to}",
                s[0].at
            );
        }
    }

    /// E-TREE-TIE-REGION-ENDS, the audit lane's tree. With p the chance of
    /// m.up, m is 260 p - 60 and h is 130 p, so early is max(50, 130 p) and
    /// late max(30, 130 p, 260 p - 60) (hand): early is best up to 5/13,
    /// the two are worth 130 p up to 6/13, and late is best past it. The
    /// ends are where the values meet, to the last digit, whatever the
    /// values' scale: before, they were where the values came within the
    /// engine's tolerance, 3.8e-10 off at this scale and 7.7e-6 at 1e-6
    #[test]
    fn a_tie_regions_ends_are_where_the_values_meet() {
        for scale in [1.0, 1e-6, 1e6] {
            let yaml = audit_tree(scale);
            let tree: DecisionTreeConfig = yaml_serde::from_str(&yaml).unwrap();
            let found = vary(&tree, "m.up").unwrap();
            let root: Vec<&Switch> = found
                .switches
                .iter()
                .filter(|s| s.decision == "root")
                .collect();
            assert_eq!(root.len(), 1, "{scale}: {root:?}");
            let s = root[0];
            assert_eq!((s.below.as_str(), s.above.as_str()), ("early", "late"));
            let to = s.tied_to.unwrap_or_default();
            assert!(
                (s.at - 5.0 / 13.0).abs() <= 1e-15 && (to - 6.0 / 13.0).abs() <= 1e-15,
                "{scale}: {} to {to}",
                s.at
            );
            // The switches of e and l were exact already: l at 3/13 (130 p
            // = 30) and 6/13, e at 5/13
            let l: Vec<f64> = found
                .switches
                .iter()
                .filter(|s| s.decision == "l")
                .map(|s| s.at)
                .collect();
            assert!((l[0] - 3.0 / 13.0).abs() <= 1e-15, "{scale}: {l:?}");
            // End to end: the command writes the same two ends
            let dir = tempfile::tempdir().unwrap();
            let (file, out) = (dir.path().join("t.yaml"), dir.path().join("t.json"));
            let body = yaml.replace('\n', "\n  ");
            std::fs::write(
                &file,
                format!("_forge_version: \"5.1.0\"\ndecision_tree:{body}"),
            )
            .unwrap();
            let ran = crate::cli::forge(&[
                "decision-tree",
                file.to_str().unwrap(),
                "--vary",
                "m.up",
                "-o",
                out.to_str().unwrap(),
            ]);
            assert!(ran.success(), "{}", ran.both());
            let json: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
            let written = &json["vary"]["switches"][1];
            assert_eq!(written["decision"], "root", "{json}");
            let (at, to) = (
                written["at"].as_f64().unwrap(),
                written["tied_to"].as_f64().unwrap(),
            );
            assert!(
                (at - 5.0 / 13.0).abs() <= 1e-15 && (to - 6.0 / 13.0).abs() <= 1e-15,
                "{json}"
            );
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
}
