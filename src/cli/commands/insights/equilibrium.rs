//! Check 5 of ADR-082: a game's equilibrium. A game with more than one
//! equilibrium (which is played depends on what each side expects); a pure
//! equilibrium that another cell of the table beats for every player (all
//! would leave it together, as in a prisoner's dilemma); and an equilibrium
//! that a scenario of the model changes. Each from `forge game`'s own core.

use super::{figure, word, Finding, Run};
use crate::cli::commands::game_core;
use crate::games::report::NamedEquilibrium;
use crate::games::{GameReport, TableReport};
use crate::types::ParsedModel;
use serde::Serialize;
use std::collections::BTreeMap;

/// A cell of a game, or an equilibrium: what each player plays, and gets.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Profile {
    /// One per player, in the game's order: a strategy, or a mix
    /// (`hold 0.4000, cut 0.6000`)
    pub plays: Vec<String>,
    /// One per player
    pub payoffs: Vec<f64>,
}

/// The figures of a game's finding.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Figures {
    /// `several`, `left_together` or `scenario`
    pub kind: &'static str,
    pub players: Vec<String>,
    /// The game's equilibria; for `left_together`, the one that is beaten
    pub equilibria: Vec<Profile>,
    /// The cell that beats it for every player
    #[serde(skip_serializing_if = "Option::is_none")]
    pub better: Option<Profile>,
    /// The scenario that changes the equilibria, and the ones it gives
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scenario: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub in_scenario: Vec<Profile>,
}

impl Figures {
    /// The order of the kinds within the check.
    pub(super) fn order(&self) -> usize {
        ["several", "left_together", "scenario"]
            .iter()
            .position(|k| *k == self.kind)
            .unwrap_or_default()
    }

    /// No game, no equilibrium: what each finding fills in.
    pub(super) const fn empty() -> Self {
        Self {
            kind: "several",
            players: Vec::new(),
            equilibria: Vec::new(),
            better: None,
            scenario: None,
            in_scenario: Vec::new(),
        }
    }
}

/// The findings on each game of `model`, the model of `run.file`.
pub(super) fn check(model: &ParsedModel, run: &mut Run<'_>) -> Vec<Finding> {
    run.calculations += 1;
    let reports = match game_core(run.file, None, None, true) {
        Ok(reports) => reports,
        Err(e) => {
            run.skip("games", format!("were not worked out: {e}"));
            return Vec::new();
        },
    };
    let mut findings = Vec::new();
    let mut tables = BTreeMap::new();
    for report in reports {
        match report {
            GameReport::Table(table) => {
                run.output(&table.game);
                findings.extend(several(&table, run));
                findings.extend(left_together(&table, run));
                tables.insert(table.game.clone(), table);
            },
            GameReport::Tournament(t) => run.skip(
                &t.game,
                "is a tournament: its standings are not an equilibrium".to_string(),
            ),
        }
    }
    for scenario in model.scenario_names() {
        findings.extend(in_scenario(&tables, scenario, run));
    }
    findings
}

/// What each player plays in an equilibrium, and gets.
fn profile(e: &NamedEquilibrium) -> Profile {
    let plays = e
        .players
        .values()
        .map(|play| {
            let used: Vec<(&String, f64)> = play
                .strategies
                .iter()
                .filter(|(_, p)| **p > 0.0)
                .map(|(s, p)| (s, *p))
                .collect();
            match used[..] {
                [(strategy, p)] if 1.0 - p < 1e-12 => strategy.clone(),
                _ => used
                    .iter()
                    .map(|(s, p)| format!("{s} {p:.4}"))
                    .collect::<Vec<_>>()
                    .join(", "),
            }
        })
        .collect();
    Profile {
        plays,
        payoffs: e.players.values().map(|play| play.payoff).collect(),
    }
}

/// A profile in words: `both cut (19,188.94 each)`, `all 5 keep (0 each)`,
/// `lune hold, rival cut (12,893.63 and 25,585.25)`.
fn said(players: &[String], p: &Profile) -> String {
    let plays = if p.plays.iter().all(|s| *s == p.plays[0]) {
        let who = if players.len() == 2 {
            "both".to_string()
        } else {
            format!("all {}", players.len())
        };
        format!("{who} {}", p.plays[0])
    } else {
        players
            .iter()
            .zip(&p.plays)
            .map(|(player, play)| format!("{player} {play}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let gets = if p
        .payoffs
        .iter()
        .all(|x| x.to_bits() == p.payoffs[0].to_bits())
    {
        format!("{} each", figure(p.payoffs[0]))
    } else {
        p.payoffs
            .iter()
            .map(|x| figure(*x))
            .collect::<Vec<_>>()
            .join(" and ")
    };
    format!("{plays} ({gets})")
}

/// Equilibria in words, `none found` when there are none (a game of more
/// than two players whose mixed equilibria are not looked for).
fn listed(players: &[String], list: &[Profile]) -> String {
    if list.is_empty() {
        return "none found".to_string();
    }
    list.iter()
        .map(|p| said(players, p))
        .collect::<Vec<_>>()
        .join("; ")
}

/// `forge game` on the file, for one game.
fn command(run: &Run<'_>, game: &str) -> String {
    format!(
        "forge game {} --game {}{}",
        run.file(),
        word(game),
        if run.uncertain { " --plan" } else { "" },
    )
}

/// More than one equilibrium: which is played depends on what each player
/// expects of the others.
fn several(table: &TableReport, run: &Run<'_>) -> Option<Finding> {
    let count = table.equilibria.len();
    if count < 2 {
        return None;
    }
    let equilibria: Vec<Profile> = table.equilibria.iter().map(profile).collect();
    let listed: Vec<String> = equilibria.iter().map(|p| said(&table.players, p)).collect();
    let says = format!(
        "{} has {count} equilibria, so which one is played depends on what each player expects \
         the others to do: {}.",
        table.game,
        listed.join("; ")
    );
    Some(Finding {
        check: "game_equilibrium",
        output: table.game.clone(),
        also: Vec::new(),
        input: None,
        plan: equilibria[0].payoffs[0],
        figures: super::Figures::Game(Figures {
            kind: "several",
            players: table.players.clone(),
            equilibria,
            ..Figures::empty()
        }),
        says,
        command: command(run, &table.game),
        weight: crate::core::precision::count(count),
    })
}

/// Each pure equilibrium that another cell beats for every player, with the
/// cell whose smallest gain is the largest.
fn left_together(table: &TableReport, run: &Run<'_>) -> Vec<Finding> {
    let only = table.equilibria.len() == 1;
    table
        .equilibria
        .iter()
        .filter(|e| e.kind == "pure")
        .filter_map(|e| {
            let at = profile(e);
            let better = table
                .cells
                .iter()
                .filter_map(|cell| {
                    let gains: Vec<f64> = cell
                        .payoffs
                        .iter()
                        .zip(&at.payoffs)
                        .map(|(c, a)| c - a)
                        .collect();
                    let least = gains.iter().copied().fold(f64::INFINITY, f64::min);
                    let tiny = 1e-9 * at.payoffs.iter().fold(1.0, |m: f64, p| m.max(p.abs()));
                    (least > tiny).then_some((least, cell))
                })
                .fold(None, |best: Option<(f64, _)>, (least, cell)| match best {
                    Some((top, _)) if top >= least => best,
                    _ => Some((least, cell)),
                })?;
            let (least, cell) = better;
            let better = Profile {
                plays: cell.strategies.clone(),
                payoffs: cell.payoffs.clone(),
            };
            let says = format!(
                "In {} {} equilibrium, {}, and every player gets more where {}: they would all \
                 rather leave it together.",
                table.game,
                if only { "the only" } else { "an" },
                said(&table.players, &at),
                said(&table.players, &better),
            );
            let first = at.payoffs[0];
            Some(Finding {
                check: "game_equilibrium",
                output: table.game.clone(),
                also: Vec::new(),
                input: None,
                plan: first,
                says,
                command: format!(
                    "{} -o {}",
                    command(run, &table.game),
                    word(&format!("{}.json", table.game))
                ),
                weight: least / first.abs(),
                figures: super::Figures::Game(Figures {
                    kind: "left_together",
                    players: table.players.clone(),
                    equilibria: vec![at],
                    better: Some(better),
                    ..Figures::empty()
                }),
            })
        })
        .collect()
}

/// Each game whose equilibria `scenario` changes.
fn in_scenario(
    tables: &BTreeMap<String, TableReport>,
    scenario: &str,
    run: &mut Run<'_>,
) -> Vec<Finding> {
    run.calculations += 1;
    let reports = match game_core(run.file, None, Some(scenario), true) {
        Ok(reports) => reports,
        Err(e) => {
            run.skip(
                &format!("scenario {scenario}"),
                format!("was not worked out: {e}"),
            );
            return Vec::new();
        },
    };
    reports
        .iter()
        .filter_map(|report| match report {
            GameReport::Table(table) => Some(table),
            GameReport::Tournament(_) => None,
        })
        .filter_map(|table| {
            let before = tables.get(&table.game)?;
            let was: Vec<Profile> = before.equilibria.iter().map(profile).collect();
            let now: Vec<Profile> = table.equilibria.iter().map(profile).collect();
            let plays = |list: &[Profile]| -> Vec<Vec<String>> {
                list.iter().map(|p| p.plays.clone()).collect()
            };
            if plays(&was) == plays(&now) {
                return None;
            }
            let says = format!(
                "Under scenario {scenario}, {}'s equilibria change from {} to {}.",
                table.game,
                listed(&table.players, &was),
                listed(&table.players, &now)
            );
            Some(Finding {
                check: "game_equilibrium",
                output: table.game.clone(),
                also: Vec::new(),
                input: None,
                plan: was.first().map_or(0.0, |p| p.payoffs[0]),
                says,
                command: format!(
                    "{} --scenario {}",
                    command(run, &table.game),
                    word(scenario)
                ),
                weight: 0.0,
                figures: super::Figures::Game(Figures {
                    kind: "scenario",
                    players: table.players.clone(),
                    equilibria: was,
                    scenario: Some(scenario.to_string()),
                    in_scenario: now,
                    ..Figures::empty()
                }),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::tests::{files, of};
    use super::super::{Figures as Any, Finding};
    use super::*;
    use crate::cli::forge;
    use std::path::Path;

    fn game_of(finding: &Finding) -> &Figures {
        const NONE: &Figures = &Figures::empty();
        match &finding.figures {
            Any::Game(f) => f,
            _ => NONE,
        }
    }

    fn games(found: &super::super::Insights) -> Vec<&Finding> {
        found
            .findings
            .iter()
            .filter(|f| f.check == "game_equilibrium")
            .collect()
    }

    /// What `command` prints, run in-process, and the file it wrote, if any
    fn printed(command: &str, dir: &Path) -> String {
        let words: Vec<String> = command
            .split_whitespace()
            .skip(1)
            .map(|w| {
                if Path::new(w).extension().is_some_and(|e| e == "json") {
                    dir.join(w).display().to_string()
                } else {
                    w.to_string()
                }
            })
            .collect();
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        forge(&words).printed()
    }

    #[test]
    fn both_bagel_shops_would_rather_leave_the_price_wars_equilibrium() {
        let found = of(Path::new("examples/bagel/price_war.yaml"));
        let all = games(&found);
        let first = all[0];
        let f = game_of(first);
        assert_eq!(f.kind, "left_together");
        assert_eq!(first.output, "price_war");
        assert_eq!(f.equilibria[0].plays, ["cut", "cut"]);
        assert_eq!(
            f.better.as_ref().map(|b| b.plays.clone()),
            Some(vec!["hold".to_string(); 2])
        );
        assert_eq!(
            first.says,
            "In price_war the only equilibrium, both cut (19,188.94 each), and every player gets \
             more where both hold (21,489.38 each): they would all rather leave it together."
        );
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            first.command,
            "forge game examples/bagel/price_war.yaml --game price_war -o price_war.json"
        );
        let out = printed(&first.command, dir.path());
        assert!(out.contains("rival: cut (payoff 19,188.94)"), "{out}");
        let json = std::fs::read_to_string(dir.path().join("price_war.json")).unwrap_or_default();
        assert!(json.contains("21489.38"), "{json}");
        // Loyal regulars make holding the equilibrium; the lease changes none
        let moved = all[1];
        let f = game_of(moved);
        assert_eq!(f.kind, "scenario");
        assert_eq!(f.scenario.as_deref(), Some("loyal_regulars"));
        assert_eq!(f.in_scenario[0].plays, ["hold", "hold"]);
        assert_eq!(
            moved.says,
            "Under scenario loyal_regulars, price_war's equilibria change from both cut \
             (19,188.94 each) to both hold (21,489.38 each)."
        );
        let out = printed(&moved.command, dir.path());
        assert!(out.contains("lune: hold (payoff 21,489.38)"), "{out}");
        assert_eq!(all.len(), 2, "{all:?}");
        // The tournament is named as not checked
        assert!(found.not_checked.iter().any(|n| n.name == "rivalry"));
        // A break-even is not a game's
        let bagel = of(Path::new("examples/bagel/bagel.yaml"));
        assert_eq!(game_of(&bagel.findings[0]).kind, "several");
        assert_eq!(game_of(&bagel.findings[0]).players, Vec::<String>::new());
    }

    /// A street whose payoffs read an uncertain share is worked out at plan,
    /// and the command that shows it says `--plan`
    #[test]
    fn an_uncertain_street_is_checked_at_plan() {
        let found = of(Path::new("examples/questions/price_cut_unsure.yaml"));
        let all = games(&found);
        assert!(!all.is_empty(), "{:?}", found.not_checked);
        assert!(all[0].command.ends_with(" --plan"), "{}", all[0].command);
        let out = printed(&all[0].command, Path::new("."));
        assert!(out.contains("AT PLAN"), "{out}");
    }

    #[test]
    fn five_shops_would_all_pay_into_the_festival_together() {
        let found = of(Path::new("examples/bagel/street_fund.yaml"));
        let first = games(&found)[0];
        assert_eq!(
            first.says,
            "In street the only equilibrium, all 5 keep (0 each), and every player gets more \
             where all 5 pay (2,125.73 each): they would all rather leave it together."
        );
        assert!(first.weight.is_infinite());
    }

    const HUNT: &str = "_forge_version: \"5.5.0\"
c: 0
scenarios:
  costly:
    c: 1
  broken:
    nope: 1
games:
  stag_hunt:
    players: [me, you]
    strategies: [stag, hare]
    symmetric: true
    payoffs:
      stag: {stag: 4, hare: 0}
      hare: {stag: =3 - c, hare: =3 - c}
  lopsided:
    players: [me, you]
    strategies: [up, down]
    payoffs:
      up: {up: [3, 1], down: [0, 0]}
      down: {up: [0, 0], down: [1, 3]}
";

    #[test]
    fn a_stag_hunt_has_three_equilibria_and_one_is_beaten() {
        let (_dir, file) = files(&[("m.yaml", HUNT)]);
        let found = of(&file);
        let all = games(&found);
        let kinds: Vec<(&str, &str)> = all
            .iter()
            .map(|f| (f.output.as_str(), game_of(f).kind))
            .collect();
        assert_eq!(
            kinds,
            [
                ("stag_hunt", "several"),
                ("lopsided", "several"),
                ("stag_hunt", "left_together"),
                ("stag_hunt", "scenario"),
            ],
            "{all:?}"
        );
        assert!(all[0].says.starts_with(
            "stag_hunt has 3 equilibria, so which one is played depends on what each player \
             expects the others to do: both stag (4 each); "
        ));
        assert!(all[1].says.contains("both up (3 and 1)"), "{}", all[1].says);
        assert!(
            all[1].says.contains("me up 0.7500, down 0.2500"),
            "{}",
            all[1].says
        );
        assert!(all[2]
            .says
            .contains("In stag_hunt an equilibrium, both hare (3 each)"));
        // The broken scenario is listed, and the costly one changes the game
        assert!(found
            .not_checked
            .iter()
            .any(|n| n.name == "scenario broken"));
        assert_eq!(game_of(all[3]).scenario.as_deref(), Some("costly"));
    }

    #[test]
    fn a_game_that_cannot_be_worked_out_is_not_checked_and_a_scenario_may_drop_a_game() {
        let (_dir, file) = files(&[(
            "m.yaml",
            "_forge_version: \"5.5.0\"
c: 1
games:
  g:
    players: [me, you]
    strategies: [a, b]
    symmetric: true
    payoffs:
      a: {a: =1 / (c - 1), b: 0}
      b: {a: 0, b: 1}
",
        )]);
        let found = of(&file);
        assert_eq!(found.not_checked[0].name, "games");
        let mut tables = BTreeMap::new();
        let (_dir, file) = files(&[("m.yaml", HUNT)]);
        let mut run = Run::new(&file);
        // A game the base had not: nothing to compare it with
        assert_eq!(
            in_scenario(&tables, "costly", &mut run),
            Vec::<Finding>::new()
        );
        tables.clear();
        assert_eq!(Figures::empty().order(), 0);
    }

    #[test]
    fn of_the_cells_that_beat_an_equilibrium_the_one_whose_least_gain_is_largest() {
        let (_dir, file) = files(&[(
            "m.yaml",
            "_forge_version: \"5.5.0\"
games:
  ladder:
    players: [me, you]
    strategies: [a, b, c]
    symmetric: true
    payoffs:
      a: {a: 1, b: 0, c: 0}
      b: {a: 0, b: 2, c: 0}
      c: {a: 0, b: 0, c: 3}
",
        )]);
        let found = of(&file);
        let beaten: Vec<&Figures> = games(&found)
            .into_iter()
            .map(game_of)
            .filter(|f| f.kind == "left_together")
            .collect();
        // Both a and b are beaten by c, though b beats a too
        assert_eq!(beaten.len(), 2);
        for f in beaten {
            assert_eq!(
                f.better.as_ref().map(|b| b.plays.clone()),
                Some(vec!["c".to_string(); 2])
            );
        }
    }

    #[test]
    fn equilibria_in_words() {
        let players = ["x".to_string(), "y".to_string()];
        let p = Profile {
            plays: vec!["a".to_string(), "b".to_string()],
            payoffs: vec![1.0, 2.0],
        };
        assert_eq!(
            listed(&players, &[p.clone(), p]),
            "x a, y b (1 and 2); x a, y b (1 and 2)"
        );
        assert_eq!(listed(&players, &[]), "none found");
    }
}
