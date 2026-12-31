//! Real Options Engine
//!
//! Orchestrates option valuation using configured method.

use super::binomial::BinomialTree;
use super::black_scholes::BlackScholes;
use super::config::{OptionDefinition, OptionType, RealOptionsConfig, ValuationMethod};
use super::{compound, switch};
use crate::core::precision::money;
use serde::{Deserialize, Serialize};

/// Result for a single option
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptionResult {
    /// Option name
    pub name: String,
    /// Option type
    pub option_type: OptionType,
    /// Option value
    pub value: f64,
    /// Probability of exercise (from simulation)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub probability_exercise: Option<f64>,
    /// Rule of thumb for when to exercise (not the optimal exercise boundary)
    pub optimal_trigger: String,
    /// Value of the project when it has this option. A defer option already
    /// includes investing today, so this is the option value itself; any other
    /// option is held on top of the project, so this is traditional NPV + value.
    /// `None` when that needs a traditional NPV and none was given.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_value: Option<f64>,
    /// What the option adds over the traditional NPV: for a defer option, what
    /// waiting adds; for any other, its value. `None` without a traditional NPV
    /// for a defer option.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value_added: Option<f64>,
}

/// Complete options analysis result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptionsResult {
    /// Analysis name
    pub name: String,
    /// How the options were valued
    #[serde(default)]
    pub method: ValuationMethod,
    /// Underlying asset parameters
    pub underlying: UnderlyingResult,
    /// Traditional NPV (without options), if given
    #[serde(skip_serializing_if = "Option::is_none")]
    pub traditional_npv: Option<f64>,
    /// Individual option results
    pub options: std::collections::BTreeMap<String, OptionResult>,
    /// The options' names, in the order the file lists them
    #[serde(default)]
    pub option_order: Vec<String>,
    /// Option whose project value is highest. Option values overlap (waiting and
    /// expanding both depend on the same project), so they are never added up.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub best_option: Option<String>,
    /// Project value with the best option
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_value_with_options: Option<f64>,
    /// Decision recommendation
    pub decision: String,
    /// Detailed recommendation
    pub recommendation: String,
}

/// Underlying asset summary
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnderlyingResult {
    pub current_value: f64,
    pub volatility: f64,
    pub risk_free_rate: f64,
    pub time_horizon: f64,
}

impl OptionsResult {
    /// Export results to YAML format
    ///
    /// # Panics
    ///
    /// Cannot panic: the result is text and numbers, which YAML holds.
    #[must_use]
    pub fn to_yaml(&self) -> String {
        yaml_serde::to_string(&crate::core::precision::Rounded(self))
            .expect("an options result is text and numbers")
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

/// Real Options Engine
pub struct RealOptionsEngine {
    config: RealOptionsConfig,
    /// Traditional NPV (from the config, or set externally)
    traditional_npv: Option<f64>,
}

impl RealOptionsEngine {
    /// Create a new real options engine
    ///
    /// # Errors
    ///
    /// Returns an error if the configuration is invalid.
    pub fn new(config: RealOptionsConfig) -> Result<Self, String> {
        config.validate()?;
        let traditional_npv = config.traditional_npv;
        Ok(Self {
            config,
            traditional_npv,
        })
    }

    /// Set the traditional NPV for comparison
    #[must_use]
    pub const fn with_traditional_npv(mut self, npv: f64) -> Self {
        self.traditional_npv = Some(npv);
        self
    }

    /// Analyze all options
    ///
    /// # Panics
    ///
    /// Cannot panic: `new` refuses a configuration without options.
    #[must_use]
    pub fn analyze(&self) -> OptionsResult {
        let mut option_results = std::collections::BTreeMap::new();
        let mut best: Option<(String, f64)> = None;

        for option in &self.config.options {
            let result = self.value_option(option);
            if let Some(value) = result.project_value {
                let better = best.as_ref().is_none_or(|(name, v)| {
                    value
                        .total_cmp(v)
                        .then_with(|| name.cmp(&option.name))
                        .is_gt()
                });
                if better {
                    best = Some((option.name.clone(), value));
                }
            }
            option_results.insert(option.name.clone(), result);
        }

        // A best option can only be named when every option has a project value.
        let needs_npv = option_results.values().any(|r| r.project_value.is_none());
        if needs_npv {
            best = None;
        }
        let decision = if needs_npv {
            "UNDECIDED: set traditional_npv to value expand, abandon, contract or switch options"
                .to_string()
        } else {
            // `validate` asks for an option, and each has a project value here
            let (name, value) = best.as_ref().expect("an option with a project value");
            if *value > 0.0 {
                format!("ACCEPT (with {name})")
            } else {
                "REJECT".to_string()
            }
        };

        let recommendation = self.generate_recommendation(&option_results, best.as_ref());

        OptionsResult {
            name: self.config.name.clone(),
            method: self.config.method,
            underlying: UnderlyingResult {
                current_value: self.config.underlying.current_value,
                volatility: self.config.underlying.volatility,
                risk_free_rate: self.config.underlying.risk_free_rate,
                time_horizon: self.config.underlying.time_horizon,
            },
            traditional_npv: self.traditional_npv,
            options: option_results,
            option_order: self.config.options.iter().map(|o| o.name.clone()).collect(),
            best_option: best.as_ref().map(|(name, _)| name.clone()),
            project_value_with_options: best.map(|(_, value)| value),
            decision,
            recommendation,
        }
    }

    /// Value a single option
    fn value_option(&self, option: &OptionDefinition) -> OptionResult {
        let value = match self.config.method {
            ValuationMethod::BlackScholes => self.value_with_black_scholes(option),
            ValuationMethod::Binomial => {
                self.value_with_binomial(option, self.config.binomial_steps)
            },
            // Not a simulation yet: a binomial tree of 200 steps, whatever
            // `binomial_steps` says (`monte_carlo_iterations` is refused:
            // MONTE_CARLO_ITERATIONS_REFUSED)
            ValuationMethod::MonteCarlo => self.value_with_binomial(option, 200),
        };

        let trigger = Self::determine_trigger(option);
        // A defer and a compound buy the project; the others are held on it
        let buys_the_project =
            matches!(option.option_type, OptionType::Defer | OptionType::Compound);
        let project_value = if buys_the_project {
            Some(value)
        } else {
            self.traditional_npv.map(|npv| npv + value)
        };
        let value_added = if buys_the_project {
            self.traditional_npv.map(|npv| value - npv)
        } else {
            Some(value)
        };

        OptionResult {
            name: option.name.clone(),
            option_type: option.option_type,
            value,
            probability_exercise: None, // Would be populated from simulation
            optimal_trigger: trigger,
            project_value,
            value_added,
        }
    }

    /// Value option using Black-Scholes
    fn value_with_black_scholes(&self, option: &OptionDefinition) -> f64 {
        let u = &self.config.underlying;

        match option.option_type {
            OptionType::Defer => {
                let bs = BlackScholes::new(
                    u.current_value,
                    option.cost(),
                    u.risk_free_rate,
                    u.volatility,
                    option.deferral().min(u.time_horizon),
                )
                .with_dividend_yield(u.dividend_yield);
                bs.call_price()
            },
            OptionType::Expand => {
                let additional_value = (option.expansion() - 1.0) * u.current_value;
                let bs = BlackScholes::new(
                    additional_value,
                    option.cost(),
                    u.risk_free_rate,
                    u.volatility,
                    u.time_horizon,
                )
                .with_dividend_yield(u.dividend_yield);
                bs.call_price()
            },
            OptionType::Abandon => {
                let bs = BlackScholes::new(
                    u.current_value,
                    option.salvage(),
                    u.risk_free_rate,
                    u.volatility,
                    u.time_horizon,
                )
                .with_dividend_yield(u.dividend_yield);
                bs.put_price()
            },
            OptionType::Contract => {
                let reduction = (1.0 - option.contraction()) * u.current_value;
                let bs = BlackScholes::new(
                    reduction,
                    option.cost(), // Cost savings
                    u.risk_free_rate,
                    u.volatility,
                    u.time_horizon,
                )
                .with_dividend_yield(u.dividend_yield);
                bs.put_price()
            },
            // `check_against` asks for two stages, and a free switch made once
            OptionType::Compound => {
                let stages = option.stage_list();
                compound::geske(u, stages[0], stages[1])
            },
            OptionType::Switch => switch::margrabe(u, &Self::other_mode(option)),
        }
    }

    /// A switch's other mode, which `validate` asks for
    const fn other_mode(option: &OptionDefinition) -> switch::SwitchTo {
        option
            .switch_to
            .expect("validate asks a switch for switch_to")
    }

    /// Value option using a binomial tree of `steps` steps
    fn value_with_binomial(&self, option: &OptionDefinition, steps: u16) -> f64 {
        let u = &self.config.underlying;

        let tree = BinomialTree::new(
            u.current_value,
            u.current_value, // Placeholder, actual strike varies by option type
            u.risk_free_rate,
            u.volatility,
            u.time_horizon,
            steps,
        )
        .with_dividend_yield(u.dividend_yield);

        match option.option_type {
            OptionType::Defer => tree.defer_option_value(option.deferral(), option.cost()),
            OptionType::Expand => tree.expand_option_value(option.expansion(), option.cost()),
            OptionType::Abandon => tree.abandon_option_value(option.salvage()),
            OptionType::Contract => tree.contract_option_value(option.contraction(), option.cost()),
            OptionType::Compound => compound::on_tree(u, option.stage_list(), steps),
            OptionType::Switch => switch::on_tree(
                u,
                &Self::other_mode(option),
                option.cost(),
                option.switch_back_cost,
                steps,
            ),
        }
    }

    /// Determine optimal trigger condition
    fn determine_trigger(option: &OptionDefinition) -> String {
        match option.option_type {
            OptionType::Defer => {
                let trigger_value = option.cost() * 1.1; // 10% above exercise cost
                format!("value > {}", money(trigger_value))
            },
            OptionType::Expand => {
                // It adds (factor - 1) of the value, for the cost
                let added = option.expansion() - 1.0;
                if added > 0.0 {
                    format!("value > {}", money(option.cost() / added))
                } else {
                    "no value is high enough: an expansion_factor of 1 adds nothing".to_string()
                }
            },
            // An American put is exercised only below its strike (Hull,
            // ch. 13): never abandon a project worth more than its salvage
            OptionType::Abandon => format!("value < {}", money(option.salvage())),
            OptionType::Contract => {
                // It gives up (1 - factor) of the value, for what it saves
                let given_up = 1.0 - option.contraction();
                if given_up > 0.0 {
                    format!("value < {}", money(option.cost() / given_up))
                } else {
                    format!("value > {}", money(0.0))
                }
            },
            // Each stage when the project is worth more than the costs left
            OptionType::Compound => {
                let costs: f64 = option.stage_list().iter().map(|s| s.cost).sum();
                format!("value > {} (the stages' costs)", money(costs))
            },
            OptionType::Switch => {
                format!("switch_to value > value + {}", money(option.cost()))
            },
        }
    }

    /// Generate recommendation text
    fn generate_recommendation(
        &self,
        options: &std::collections::BTreeMap<String, OptionResult>,
        best: Option<&(String, f64)>,
    ) -> String {
        let mut parts = Vec::new();

        if let Some((name, value)) = best {
            parts.push(format!(
                "Best option: {name}, project value {}",
                money(*value)
            ));
            if let Some(npv) = self.traditional_npv {
                if npv < 0.0 && *value > 0.0 {
                    parts.push(format!(
                        "Traditional NPV is negative ({}), but with {name} the project is worth {}",
                        money(npv),
                        money(*value)
                    ));
                }
                let what = match options.get(name).map(|o| o.option_type) {
                    Some(OptionType::Defer) => Some("Keeping the right to wait"),
                    Some(OptionType::Compound) => Some("Investing in stages"),
                    _ => None,
                };
                if let Some(what) = what {
                    let premium = value - npv.max(0.0);
                    parts.push(format!(
                        "{what} is worth {} more than deciding now",
                        money(premium)
                    ));
                }
            }
        }

        if options.len() > 1 {
            parts.push(
                "Option values overlap, so they are compared, not added together".to_string(),
            );
        }

        // Rules of thumb by option type, in a fixed order
        let mut names: Vec<&String> = options.keys().collect();
        names.sort();
        for name in names {
            let trigger = &options[name].optimal_trigger;
            parts.push(format!("{name}: rule of thumb, exercise when {trigger}"));
        }

        parts.join(". ")
    }
}

#[cfg(test)]
mod engine_tests {
    use super::*;
    use crate::real_options::config::{OptionDefinition, UnderlyingConfig};

    fn create_test_config() -> RealOptionsConfig {
        RealOptionsConfig::new(
            "Factory Investment",
            UnderlyingConfig::new(10_000_000.0, 0.30, 0.05, 3.0),
        )
        .with_option(OptionDefinition::defer("Wait 2 years", 2.0, 8_000_000.0))
        .with_option(OptionDefinition::expand("Build Phase 2", 1.5, 4_000_000.0))
        .with_option(OptionDefinition::abandon("Sell assets", 3_000_000.0))
        .with_binomial_steps(100)
    }

    #[test]
    fn test_engine_creation() {
        let config = create_test_config();
        let engine = RealOptionsEngine::new(config);
        assert!(engine.is_ok());
    }

    #[test]
    fn test_option_valuation() {
        let config = create_test_config();
        let engine = RealOptionsEngine::new(config)
            .unwrap()
            .with_traditional_npv(-500_000.0);

        let result = engine.analyze();

        // All options should have positive value
        for opt_result in result.options.values() {
            assert!(
                opt_result.value > 0.0,
                "{} should have positive value",
                opt_result.name
            );
        }

        // Every option has a project value, because an NPV was given
        assert!(result.options.values().all(|o| o.project_value.is_some()));
        assert!(result.project_value_with_options.is_some());
    }

    #[test]
    fn test_adr020_example() {
        // From ADR-020:
        // Traditional NPV: -$500K
        // With options: +$1.9M
        // Options add $2.4M of value

        let config = RealOptionsConfig::new(
            "Phased Factory Investment",
            UnderlyingConfig::new(10_000_000.0, 0.30, 0.05, 3.0),
        )
        .with_method(ValuationMethod::Binomial)
        .with_option(OptionDefinition::defer(
            "Wait up to 2 years",
            2.0,
            8_000_000.0,
        ))
        .with_option(OptionDefinition::expand("Build Phase 2", 1.5, 4_000_000.0))
        .with_option(OptionDefinition::abandon("Sell assets", 3_000_000.0))
        .with_binomial_steps(100);

        let engine = RealOptionsEngine::new(config)
            .unwrap()
            .with_traditional_npv(-500_000.0);

        let result = engine.analyze();

        // The best option turns the -$500K project into a positive one
        let best = result.best_option.as_deref().unwrap();
        let value = result.project_value_with_options.unwrap();
        assert!(value > 1_000_000.0, "best project value: {value}");
        assert_eq!(result.decision, format!("ACCEPT (with {best})"));
    }

    #[test]
    fn test_black_scholes_method() {
        let config =
            RealOptionsConfig::new("BS Test", UnderlyingConfig::new(100.0, 0.20, 0.05, 1.0))
                .with_method(ValuationMethod::BlackScholes)
                .with_option(OptionDefinition::defer("Wait 1 year", 1.0, 100.0));

        let engine = RealOptionsEngine::new(config).unwrap();
        let result = engine.analyze();

        // Defer option value should be close to BS call value
        let defer_value = result.options.get("Wait 1 year").unwrap().value;
        assert!(defer_value > 5.0 && defer_value < 20.0);
    }

    #[test]
    fn test_yaml_export() {
        let config = create_test_config();
        let engine = RealOptionsEngine::new(config)
            .unwrap()
            .with_traditional_npv(-500_000.0);
        let result = engine.analyze();
        let yaml = result.to_yaml();

        assert!(yaml.contains("best_option"));
        assert!(yaml.contains("project_value_with_options"));
        assert!(!yaml.contains("total_option_value"));
        assert!(yaml.contains("decision"));
    }

    #[test]
    fn test_json_export() {
        let config = create_test_config();
        let engine = RealOptionsEngine::new(config)
            .unwrap()
            .with_traditional_npv(-500_000.0);
        let result = engine.analyze();
        let json = result.to_json().unwrap();

        assert!(json.contains("\"project_value_with_options\""));
        assert!(json.contains("\"options\""));
    }

    /// A project of 10M with 30% volatility, 5% rates, 3 years and a 1%
    /// dividend yield
    fn underlying() -> UnderlyingConfig {
        UnderlyingConfig::new(10_000_000.0, 0.30, 0.05, 3.0).with_dividend_yield(0.01)
    }

    fn analyze(method: ValuationMethod, option: OptionDefinition, npv: f64) -> OptionsResult {
        let config = RealOptionsConfig::new("p", underlying())
            .with_method(method)
            .with_option(option)
            .with_binomial_steps(50);
        RealOptionsEngine::new(config)
            .unwrap()
            .with_traditional_npv(npv)
            .analyze()
    }

    /// Black-Scholes with a dividend yield (Merton), against mpmath at 40
    /// digits, to within 1e-12 of the project's value: expanding by half
    /// is a call on 5M at 4M, abandoning for 3M a put on 10M at 3M, and
    /// contracting by a fifth for savings of 1M a put on 2M at 1M
    #[test]
    fn black_scholes_values_each_option_as_its_call_or_put() {
        for (option, want) in [
            (
                OptionDefinition::expand("e", 1.5, 4_000_000.0),
                1_727_720.784_089_318_4,
            ),
            (
                OptionDefinition::abandon("a", 3_000_000.0),
                4_363.531_923_619_636,
            ),
            (
                OptionDefinition::contract("c", 0.8, 1_000_000.0),
                16_534.191_782_498_034,
            ),
        ] {
            let name = option.name.clone();
            let value = analyze(ValuationMethod::BlackScholes, option, 0.0).options[&name].value;
            assert!(
                (value - want).abs() <= 1e-12 * 10_000_000.0,
                "{name}: {value}"
            );
        }
    }

    /// `method: monte_carlo` is not a simulation yet: it is the binomial tree
    /// with 200 steps
    #[test]
    fn monte_carlo_is_the_binomial_tree_with_200_steps() {
        let option = OptionDefinition::defer("d", 2.0, 8_000_000.0);
        let config = |method, steps| {
            RealOptionsConfig::new("p", underlying())
                .with_method(method)
                .with_option(option.clone())
                .with_binomial_steps(steps)
        };
        let value = |method, steps| {
            RealOptionsEngine::new(config(method, steps))
                .unwrap()
                .analyze()
                .options["d"]
                .value
        };
        assert_eq!(
            value(ValuationMethod::MonteCarlo, 50).to_bits(),
            value(ValuationMethod::Binomial, 200).to_bits()
        );
    }

    /// Of two options worth as much, the first by name is the best; a project
    /// worth less than nothing with its best option is rejected
    #[test]
    fn a_tie_goes_to_the_first_name_and_a_losing_project_is_rejected() {
        let config = RealOptionsConfig::new("p", underlying())
            .with_option(OptionDefinition::abandon("b", 3_000_000.0))
            .with_option(OptionDefinition::abandon("a", 3_000_000.0));
        let result = RealOptionsEngine::new(config)
            .unwrap()
            .with_traditional_npv(-1_000_000_000.0)
            .analyze();
        assert_eq!(
            (result.best_option.as_deref(), result.decision.as_str()),
            (Some("a"), "REJECT")
        );
    }

    /// `yaml`'s `real_options:` section valued, or why it is refused
    /// ADR-096 through the engine: a switch is held on top of the project
    /// (its project value is the NPV plus its value) and a compound buys it;
    /// each method reaches its valuation; the rules of thumb and the
    /// recommendation name them. The figures: Margrabe 1,271,474.51
    /// (`QuantLib` 1.44's `AnalyticEuropeanMargrabeEngine`) and Geske
    /// 2,654,565.61 (mpmath, 30 digits)
    #[test]
    fn a_switch_and_a_compound_through_the_engine() {
        let section = |method: &str, npv: &str, options: &str| {
            format!(
                "name: p\nmethod: {method}\nunderlying: {{current_value: 12000000, volatility: 0.3, \
                 risk_free_rate: 0.05, time_horizon: 3, dividend_yield: 0.02}}\nbinomial_steps: 60\n\
                 {npv}options:\n{options}"
            )
        };
        let gas = "  - {type: switch, name: gas, switch_to: {current_value: 11000000, volatility: 0.25, correlation: 0.6, dividend_yield: 0.03}, exercise_cost: 0}\n";
        let pilot = "  - {type: compound, name: pilot, stages: [{cost: 5000000, at: 1}, {cost: 5000000, at: 3}]}\n";
        let both = format!("{gas}{pilot}");
        let result = analyzed(&section(
            "black_scholes",
            "traditional_npv: 1000000\n",
            &both,
        ))
        .unwrap();
        let (switch, staged) = (&result.options["gas"], &result.options["pilot"]);
        assert!(
            (switch.value - 1_271_474.51).abs() < 0.01,
            "{}",
            switch.value
        );
        assert!(
            (staged.value - 2_654_565.61).abs() < 0.01,
            "{}",
            staged.value
        );
        assert_eq!(switch.project_value, Some(1e6 + switch.value));
        assert_eq!(switch.value_added, Some(switch.value));
        assert_eq!(staged.project_value, Some(staged.value));
        assert_eq!(staged.value_added, Some(staged.value - 1e6));
        assert_eq!(switch.optimal_trigger, "switch_to value > value + $0.00");
        assert_eq!(result.best_option.as_deref(), Some("pilot"));
        assert!(
            result
                .recommendation
                .contains("Investing in stages is worth $1,654,565.61 more than deciding now"),
            "{}",
            result.recommendation
        );
        // Without an NPV a switch has no project value, and nothing is decided
        let result = analyzed(&section("binomial", "", gas)).unwrap();
        assert_eq!(result.options["gas"].project_value, None);
        assert_eq!(
            result.decision,
            "UNDECIDED: set traditional_npv to value expand, abandon, contract or switch options"
        );
        // monte_carlo is the tree of 200 steps, for both kinds
        let tree =
            section("binomial", "", &both).replace("binomial_steps: 60", "binomial_steps: 200");
        let mc = section("monte_carlo", "", &both);
        for name in ["gas", "pilot"] {
            assert!(
                (value_of(&tree, name) - value_of(&mc, name)).abs() < 1e-9,
                "{name}"
            );
        }
    }

    fn analyzed(yaml: &str) -> Result<OptionsResult, String> {
        let config: RealOptionsConfig = yaml_serde::from_str(yaml).map_err(|e| e.to_string())?;
        RealOptionsEngine::new(config).map(|engine| engine.analyze())
    }

    /// The value of one option of `yaml`'s `real_options:` section
    fn value_of(yaml: &str, name: &str) -> f64 {
        analyzed(yaml).map_or(f64::NAN, |result| result.options[name].value)
    }

    /// E-REAL-OPTIONS-TREE-PROBABILITY, the audit's file as it was written:
    /// at the default 100 steps the defer of 10 years at volatility 1% gave
    /// 0.0, where waiting to the end is worth 100 - 100 e^(-0.5) = 39.346934
    /// (by hand; `QuantLib`'s finite differences 39.34700). The tree of
    /// `method: monte_carlo` (200 steps) gives it too.
    #[test]
    fn a_defer_at_a_low_volatility_is_worth_waiting_to_the_end() {
        for method in ["binomial", "monte_carlo"] {
            let yaml = format!(
                "method: {method}\nunderlying: {{current_value: 100, volatility: 0.01, \
                 risk_free_rate: 0.05, time_horizon: 10}}\noptions: [{{type: defer, name: d, \
                 max_deferral: 10, exercise_cost: 100}}]\n"
            );
            let value = value_of(&yaml, "d");
            assert!(
                (value - 39.346_934_028_736_66).abs() < 1e-3,
                "{method}: {value}"
            );
        }
    }

    /// The audit's underlying (E-REAL-OPTIONS-NONSENSE-VALUED) with `options`
    fn atm(method: &str, options: &str) -> String {
        format!(
            "method: {method}\nunderlying: {{current_value: 100, volatility: 0.2, \
             risk_free_rate: 0.05, time_horizon: 1}}\noptions: [{options}]\n"
        )
    }

    /// A defer of no wait (`max_deferral: 0`) is the payoff of investing now,
    /// max(100 - 100, 0) = 0 by hand, by either method: Black-Scholes gave NaN.
    /// At a cost of 90 it is 10, and at 110 it is 0.
    #[test]
    fn a_defer_of_no_wait_is_the_payoff_now_never_nan() {
        for method in ["black_scholes", "binomial"] {
            for (cost, payoff) in [(100.0, 0.0), (90.0, 10.0), (110.0, 0.0)] {
                let yaml = atm(
                    method,
                    &format!("{{type: defer, name: d, max_deferral: 0, exercise_cost: {cost}}}"),
                );
                let value = value_of(&yaml, "d");
                assert!((value - payoff).abs() < 1e-9, "{method} {cost}: {value}");
            }
        }
    }

    /// Inputs that no option has, and inputs an option needs left out, are
    /// refused, naming the option and the field, by either method: before,
    /// Black-Scholes gave NaN and the tree a number (60 for a contract to
    /// 150%, 200 for a defer costing -100, the whole project for a defer
    /// with no cost).
    #[test]
    fn an_impossible_or_missing_input_is_refused_naming_its_field() {
        let cases = [
            (
                "{type: expand, name: x, expansion_factor: 0.5, exercise_cost: 10}",
                "expansion_factor",
            ),
            (
                "{type: expand, name: x, expansion_factor: .nan, exercise_cost: 10}",
                "expansion_factor",
            ),
            (
                "{type: contract, name: x, contraction_factor: 1.5, exercise_cost: 10}",
                "contraction_factor",
            ),
            (
                "{type: contract, name: x, contraction_factor: -0.1, exercise_cost: 10}",
                "contraction_factor",
            ),
            (
                "{type: abandon, name: x, salvage_value: -5}",
                "salvage_value",
            ),
            (
                "{type: defer, name: x, max_deferral: -1, exercise_cost: 100}",
                "max_deferral",
            ),
            (
                "{type: defer, name: x, max_deferral: 1, exercise_cost: -100}",
                "exercise_cost",
            ),
            (
                "{type: defer, name: x, max_deferral: 1, exercise_cost: .inf}",
                "exercise_cost",
            ),
            (
                "{type: contract, name: x, contraction_factor: 0.8, exercise_cost: -30}",
                "exercise_cost",
            ),
            (
                "{type: expand, name: x, expansion_factor: 2, exercise_cost: -1}",
                "exercise_cost",
            ),
            ("{type: defer, name: x, max_deferral: 1}", "exercise_cost"),
            ("{type: defer, name: x, exercise_cost: 100}", "max_deferral"),
            (
                "{type: expand, name: x, expansion_factor: 2}",
                "exercise_cost",
            ),
            ("{type: abandon, name: x}", "salvage_value"),
            (
                "{type: contract, name: x, contraction_factor: 0.8}",
                "exercise_cost",
            ),
        ];
        for (option, field) in cases {
            for method in ["black_scholes", "binomial"] {
                let message = analyzed(&atm(method, option)).err().unwrap_or_default();
                assert!(
                    message.contains("'x'") && message.contains(field),
                    "{method} {option}: {message}"
                );
            }
        }
    }

    /// Two options of one name: one was dropped in silence. Refused, naming it
    #[test]
    fn two_options_of_one_name_are_refused() {
        let message = analyzed(&atm(
            "black_scholes",
            "{type: defer, name: same, max_deferral: 1, exercise_cost: 100}, \
             {type: abandon, name: same, salvage_value: 100}",
        ))
        .err()
        .unwrap_or_default();
        assert!(message.contains("'same'"), "{message}");
    }

    /// The edges that are inputs, not nonsense, are valued: an expand by 1 (by
    /// nothing) is a call on 0, worth 0; a contract that keeps all of it
    /// (factor 1) is a put on 0 struck at the saving, worth the saving now by
    /// the tree (100 - 100 e^0) and 30 e^(-0.05) = 28.536882 by Black-Scholes
    /// (by hand); costs and salvage of 0, and a contract to nothing (factor 0)
    /// saving 30, a put on 100 struck at 30, are valued, not refused. The
    /// defaults no file has to write: expand by 1.5 and contract to 0.5, the
    /// same value as writing them.
    #[test]
    fn the_edges_of_each_input_are_valued() {
        let edges = "{type: expand, name: e1, expansion_factor: 1, exercise_cost: 10}, \
             {type: contract, name: c1, contraction_factor: 1, exercise_cost: 30}, \
             {type: contract, name: c0, contraction_factor: 0, exercise_cost: 30}, \
             {type: defer, name: d0, max_deferral: 1, exercise_cost: 0}, \
             {type: abandon, name: a0, salvage_value: 0}";
        for method in ["black_scholes", "binomial"] {
            let result = analyzed(&atm(method, edges)).ok();
            let value = |name: &str| result.as_ref().map_or(f64::NAN, |r| r.options[name].value);
            assert!(value("e1").abs() < 1e-9, "{method}: {}", value("e1"));
            let saving = if method == "binomial" {
                30.0
            } else {
                30.0 * (-0.05_f64).exp()
            };
            assert!(
                (value("c1") - saving).abs() < 1e-9,
                "{method}: {}",
                value("c1")
            );
            assert!(value("c0").is_finite() && value("c0") >= 0.0, "{method}");
            assert!(
                (value("d0") - 100.0).abs() < 1e-9,
                "{method}: {}",
                value("d0")
            );
            assert!(value("a0").abs() < 1e-9, "{method}: {}", value("a0"));
        }
        let defaults = "{type: expand, name: e, exercise_cost: 40}, \
             {type: contract, name: c, exercise_cost: 60}";
        let written = "{type: expand, name: e, exercise_cost: 40, expansion_factor: 1.5}, \
             {type: contract, name: c, exercise_cost: 60, contraction_factor: 0.5}";
        for name in ["e", "c"] {
            let (a, b) = (
                value_of(&atm("binomial", defaults), name),
                value_of(&atm("binomial", written), name),
            );
            assert!(a > 0.0 && (a - b).abs() < 1e-12, "{name}: {a} {b}");
        }
    }

    /// A file that is not a real options section is refused by the reader
    #[test]
    fn a_section_that_is_not_read_is_refused() {
        assert!(analyzed("underlying: 7").is_err());
    }

    /// The rules of thumb, as the code states them and by hand: invest when
    /// the project is worth 10% more than the cost (1.1 x 8,000,000 =
    /// 8,800,000), expand when it is worth twice the cost of expanding (2 x
    /// 4,000,000 = 8,000,000). Abandon only below the salvage, 3,000,000: an
    /// American put is exercised only below its strike (Hull, Options,
    /// Futures and Other Derivatives, ch. 13), so a project worth more than
    /// its salvage is never given up for it; the rule was 1.2 times the
    /// salvage, 3,600,000 (E-REAL-OPTIONS-ABANDON-TRIGGER;
    /// validation/sweep/realopt.py asks for the salvage or lower)
    #[test]
    fn the_rules_of_thumb_of_a_defer_an_expand_and_an_abandon() {
        let result = RealOptionsEngine::new(create_test_config()).map(|e| e.analyze());
        let trigger = |name: &str| {
            result
                .as_ref()
                .map(|r| r.options[name].optimal_trigger.clone())
                .unwrap_or_default()
        };
        assert_eq!(trigger("Wait 2 years"), "value > $8,800,000.00");
        assert_eq!(trigger("Build Phase 2"), "value > $8,000,000.00");
        assert_eq!(trigger("Sell assets"), "value < $3,000,000.00");
    }

    /// A contract keeps a share c and saves K, so it pays only where the
    /// (1 - c) of the value it gives up is less than K, and an expand by f
    /// for K only where (f - 1) of the value is more. By hand, the reported
    /// project worth 100: an expand by 1.1 for 20 pays above 20 / 0.1 = 200,
    /// a contract to 0.5 that saves 10 below 10 / 0.5 = 20, an abandon below
    /// its salvage. The rules were 2 x 20 = 40 and 0.5 x 100 = 50, each at a
    /// loss, and the last, in whole dollars, $0
    #[test]
    fn an_expand_and_a_contract_are_taken_where_they_pay() {
        let expand = |factor, cost| OptionDefinition::expand("o", factor, cost);
        let contract = |factor, saved| OptionDefinition::contract("o", factor, saved);
        for (option, rule) in [
            (expand(1.1, 20.0), "value > $200.00"),
            (expand(2.0, 5_000_000.0), "value > $5,000,000.00"),
            (
                expand(1.0, 20.0),
                "no value is high enough: an expansion_factor of 1 adds nothing",
            ),
            (contract(0.5, 10.0), "value < $20.00"),
            (contract(0.0, 0.41), "value < $0.41"),
            // It gives nothing up and saves 10 at every value
            (contract(1.0, 10.0), "value > $0.00"),
            (OptionDefinition::abandon("o", 0.41), "value < $0.41"),
        ] {
            let config = create_test_config().with_option(option);
            let result = RealOptionsEngine::new(config).map(|e| e.analyze());
            assert_eq!(
                result.map(|r| r.options["o"].optimal_trigger.clone()),
                Ok(rule.to_string())
            );
        }
    }

    /// At the rule's own value exercising neither gains nor loses, and it
    /// gains on the side the rule names and loses on the other
    #[test]
    fn at_the_rules_value_exercising_gains_nothing() {
        let rule = |option: OptionDefinition| -> f64 {
            let config = create_test_config().with_option(option);
            let result = RealOptionsEngine::new(config).map(|e| e.analyze());
            let rule = result.map(|r| r.options["o"].optimal_trigger.clone());
            let amount = rule.unwrap_or_default().split_off("value > $".len());
            amount.replace(',', "").parse().unwrap_or(f64::NAN)
        };
        for (factor, cost) in [(1.1, 20.0), (1.5, 3.0), (4.0, 900.0)] {
            let at = rule(OptionDefinition::expand("o", factor, cost));
            let gain = |value: f64| (factor - 1.0_f64).mul_add(value, -cost);
            assert!(gain(at).abs() < 1e-9, "{at}");
            assert!(gain(at * 1.01) > 0.0 && gain(at * 0.99) < 0.0);
        }
        for (factor, saved) in [(0.5, 10.0), (0.0, 7.0), (0.9, 300.0)] {
            let at = rule(OptionDefinition::contract("o", factor, saved));
            let gain = |value: f64| (1.0 - factor).mul_add(-value, saved);
            assert!(gain(at).abs() < 1e-9, "{at}");
            assert!(gain(at * 1.01) < 0.0 && gain(at * 0.99) > 0.0);
        }
    }

    mod blind_cases {
        //! Blind cases of E-REAL-OPTIONS-TREE-PROBABILITY,
        //! E-REAL-OPTIONS-NONSENSE-VALUED and E-UNUSED-ANALYSIS-KEYS (2026-12-13),
        //! as a fresh agent wrote them from the items and the documented
        //! definitions alone, without the diff. Each figure is its, computed
        //! outside Forge: "CRR" is a Cox-Ross-Rubinstein American tree of the
        //! same steps in Python; "fwd" the forward-centred tree of the same
        //! steps; "det" the best over t in [0, T] of the discounted payoff on
        //! the forward (a 2,000,001-point grid); "hand" a closed form written
        //! in the source.

        use super::*;

        /// One case: its name, method, steps, underlying, option, expected
        /// value, tolerance, and whether the tolerance is relative
        type Case = (
            &'static str,
            &'static str,
            u16,
            &'static str,
            &'static str,
            f64,
            f64,
            bool,
        );

        /// The value of the one option of a case, or why it was refused
        fn run(method: &str, steps: u16, underlying: &str, option: &str) -> Result<f64, String> {
            let yaml = format!(
                "method: {method}\nbinomial_steps: {steps}\nunderlying: {underlying}\noptions: [{option}]\n"
            );
            analyzed(&yaml).map(|result| result.options.values().map(|o| o.value).sum())
        }

        const VALUES: &[Case] = &[
            // source: 100 - 100 e^(-0.5); fwd 39.346934028736996, det 39.34693402873666
            ("defer_lowvol_base_item1", "binomial", 100,
             "{current_value: 100, volatility: 0.01, risk_free_rate: 0.05, time_horizon: 10, dividend_yield: 0}",
             "{type: defer, name: d, exercise_cost: 100, max_deferral: 10}", 39.346_934_028_737, 1e-6, false),
            // source: the forward falls (q > r): exercise now, 100 - 90; fwd and det 10.0
            ("defer_lowvol_q_gt_r", "binomial", 50,
             "{current_value: 100, volatility: 0.0001, risk_free_rate: 0.02, time_horizon: 5, dividend_yield: 0.06}",
             "{type: defer, name: d, exercise_cost: 90, max_deferral: 5}", 10.0, 1e-6, false),
            // source: the forward rises: the put is exercised now, 110 - 100; fwd and det 10.0
            ("abandon_lowvol_r_gt_q", "binomial", 40,
             "{current_value: 100, volatility: 0.0001, risk_free_rate: 0.05, time_horizon: 4, dividend_yield: 0.01}",
             "{type: abandon, name: a, salvage_value: 110}", 10.0, 1e-6, false),
            // source: 110 e^(-0.04) - 100 e^(-0.16), waiting to T; fwd, det and BS agree
            ("abandon_lowvol_q_gt_r", "binomial", 40,
             "{current_value: 100, volatility: 0.0001, risk_free_rate: 0.01, time_horizon: 4, dividend_yield: 0.05}",
             "{type: abandon, name: a, salvage_value: 110}", 23.813_762_998_957_2, 1e-6, false),
            // source: 100 - 95 e^(-0.1); fwd (1 step) 14.040445286583834, det 14.040445286583845
            ("defer_lowvol_one_step", "binomial", 1,
             "{current_value: 100, volatility: 0.0001, risk_free_rate: 0.05, time_horizon: 2, dividend_yield: 0}",
             "{type: defer, name: d, exercise_cost: 95, max_deferral: 2}", 14.040_445_286_583_8, 1e-6, false),
            // source: exercised now, 120 - 100; fwd (2 steps) and det 20.0
            ("abandon_lowvol_two_steps", "binomial", 2,
             "{current_value: 100, volatility: 0.0001, risk_free_rate: 0.03, time_horizon: 3, dividend_yield: 0}",
             "{type: abandon, name: a, salvage_value: 120}", 20.0, 1e-6, false),
            // source: a call on 50 struck at 40: 50 - 40 e^(-0.15); fwd 15.571680942997
            ("expand_lowvol_r_gt_q", "binomial", 60,
             "{current_value: 100, volatility: 0.0001, risk_free_rate: 0.05, time_horizon: 3, dividend_yield: 0}",
             "{type: expand, name: e, exercise_cost: 40, expansion_factor: 1.5}", 15.571_680_942_997_7, 1e-6, false),
            // source: CRR, 100 steps, p = 0.49647
            ("defer_atm_dividend_crr", "binomial", 100,
             "{current_value: 100, volatility: 0.3, risk_free_rate: 0.05, time_horizon: 2, dividend_yield: 0.02}",
             "{type: defer, name: d, exercise_cost: 100, max_deferral: 2}", 18.586_091_803_406_62, 1e-9, true),
            // source: CRR; 100 - 10 e^(-0.05) = 90.4877057549928 to 1E-12
            ("defer_deep_itm", "binomial", 100,
             "{current_value: 100, volatility: 0.3, risk_free_rate: 0.05, time_horizon: 1, dividend_yield: 0}",
             "{type: defer, name: d, exercise_cost: 10, max_deferral: 1}", 90.487_705_754_992_19, 1e-9, true),
            // source: CRR 6.4561721913177335e-15: about 0, not negative or NaN
            ("defer_deep_otm", "binomial", 100,
             "{current_value: 100, volatility: 0.3, risk_free_rate: 0.05, time_horizon: 1, dividend_yield: 0}",
             "{type: defer, name: d, exercise_cost: 1000, max_deferral: 1}", 6.456_172_191_317_733_5e-15, 1e-9, false),
            // source: CRR, p = 0.49957
            ("defer_large_1e9", "binomial", 100,
             "{current_value: 1000000000, volatility: 0.25, risk_free_rate: 0.04, time_horizon: 3, dividend_yield: 0.01}",
             "{type: defer, name: d, exercise_cost: 1100000000, max_deferral: 3}", 164_056_116.498_579_08, 1e-9, true),
            // source: CRR; exercising now for K = 0 gets S
            ("defer_zero_cost", "binomial", 100,
             "{current_value: 100, volatility: 0.3, risk_free_rate: 0.05, time_horizon: 2, dividend_yield: 0}",
             "{type: defer, name: d, exercise_cost: 0, max_deferral: 2}", 100.0, 1e-9, true),
            // source: S e^(-qT), by hand
            ("defer_zero_cost_bs_dividend", "black_scholes", 100,
             "{current_value: 100, volatility: 0.3, risk_free_rate: 0.05, time_horizon: 2, dividend_yield: 0.03}",
             "{type: defer, name: d, exercise_cost: 0, max_deferral: 2}", 94.176_453_358_424_87, 1e-9, true),
            // source: a put struck at 0 is worthless (tree and BS)
            ("abandon_zero_salvage", "binomial", 100,
             "{current_value: 100, volatility: 0.3, risk_free_rate: 0.05, time_horizon: 2, dividend_yield: 0}",
             "{type: abandon, name: a, salvage_value: 0}", 0.0, 1e-12, false),
            ("abandon_zero_salvage_bs", "black_scholes", 100,
             "{current_value: 100, volatility: 0.3, risk_free_rate: 0.05, time_horizon: 2, dividend_yield: 0}",
             "{type: abandon, name: a, salvage_value: 0}", 0.0, 1e-12, false),
            // source: lives min(0, T) = 0: max(100 - 70, 0) by hand
            ("defer_wait_zero_bs_item2", "black_scholes", 100,
             "{current_value: 100, volatility: 0.3, risk_free_rate: 0.05, time_horizon: 2, dividend_yield: 0}",
             "{type: defer, name: d, exercise_cost: 70, max_deferral: 0}", 30.0, 1e-9, false),
            ("defer_wait_zero_bs_item2_k130", "black_scholes", 100,
             "{current_value: 100, volatility: 0.3, risk_free_rate: 0.05, time_horizon: 2, dividend_yield: 0}",
             "{type: defer, name: d, exercise_cost: 130, max_deferral: 0}", 0.0, 1e-9, false),
            // source: invest now, 100 - 70, by hand
            ("defer_wait_zero_binomial", "binomial", 100,
             "{current_value: 100, volatility: 0.3, risk_free_rate: 0.05, time_horizon: 2, dividend_yield: 0}",
             "{type: defer, name: d, exercise_cost: 70, max_deferral: 0}", 30.0, 1e-9, false),
            // source: Merton's call with T = min(5, 2) = 2
            ("defer_max_deferral_capped_at_T", "black_scholes", 100,
             "{current_value: 100, volatility: 0.3, risk_free_rate: 0.05, time_horizon: 2, dividend_yield: 0}",
             "{type: defer, name: d, exercise_cost: 100, max_deferral: 5}", 21.193_735_255_280_203, 1e-9, true),
            ("defer_max_deferral_1", "black_scholes", 100,
             "{current_value: 100, volatility: 0.3, risk_free_rate: 0.05, time_horizon: 2, dividend_yield: 0}",
             "{type: defer, name: d, exercise_cost: 100, max_deferral: 1}", 14.231_254_785_985_819, 1e-9, true),
            // source: CRR 1 step, p = 0.50974 (the 1-step fwd tree agrees)
            ("defer_one_step_tree", "binomial", 1,
             "{current_value: 100, volatility: 0.3, risk_free_rate: 0.05, time_horizon: 1, dividend_yield: 0}",
             "{type: defer, name: d, exercise_cost: 100, max_deferral: 1}", 16.963_971_698_644_112, 1e-9, true),
            // source: CRR American put, 2 steps
            ("abandon_two_step_tree", "binomial", 2,
             "{current_value: 100, volatility: 0.3, risk_free_rate: 0.05, time_horizon: 1, dividend_yield: 0}",
             "{type: abandon, name: a, salvage_value: 100}", 9.202_050_594_640_639, 1e-9, true),
            // source: CRR with 200 steps
            ("monte_carlo_is_binomial_200", "monte_carlo", 100,
             "{current_value: 100, volatility: 0.3, risk_free_rate: 0.05, time_horizon: 2, dividend_yield: 0}",
             "{type: defer, name: d, exercise_cost: 100, max_deferral: 2}", 21.173_259_358_078_93, 1e-9, true),
            // source: CRR American call on 50 struck at 40
            ("expand_factor_1_5", "binomial", 100,
             "{current_value: 100, volatility: 0.3, risk_free_rate: 0.05, time_horizon: 2, dividend_yield: 0}",
             "{type: expand, name: e, exercise_cost: 40, expansion_factor: 1.5}", 16.107_128_657_560_256, 1e-9, true),
            // source: a call on 0: max(0 - 40, 0), by hand
            ("expand_factor_exactly_1", "binomial", 100,
             "{current_value: 100, volatility: 0.3, risk_free_rate: 0.05, time_horizon: 2, dividend_yield: 0}",
             "{type: expand, name: e, exercise_cost: 40, expansion_factor: 1}", 0.0, 1e-12, false),
            ("expand_factor_exactly_1_bs", "black_scholes", 100,
             "{current_value: 100, volatility: 0.3, risk_free_rate: 0.05, time_horizon: 2, dividend_yield: 0}",
             "{type: expand, name: e, exercise_cost: 40, expansion_factor: 1}", 0.0, 1e-12, false),
            // source: CRR American call on 100 struck at 80, q = 0.03
            ("expand_dividend_factor_2", "binomial", 100,
             "{current_value: 100, volatility: 0.3, risk_free_rate: 0.05, time_horizon: 2, dividend_yield: 0.03}",
             "{type: expand, name: e, exercise_cost: 80, expansion_factor: 2}", 27.614_924_512_780_21, 1e-9, true),
            // source: CRR American put on 50 struck at 40
            ("contract_factor_0_5", "binomial", 100,
             "{current_value: 100, volatility: 0.3, risk_free_rate: 0.05, time_horizon: 2, dividend_yield: 0}",
             "{type: contract, name: c, exercise_cost: 40, contraction_factor: 0.5}", 2.470_282_188_132_056_7, 1e-9, true),
            // source: CRR American put on 100 struck at 90
            ("contract_factor_0", "binomial", 100,
             "{current_value: 100, volatility: 0.3, risk_free_rate: 0.05, time_horizon: 2, dividend_yield: 0}",
             "{type: contract, name: c, exercise_cost: 90, contraction_factor: 0}", 8.349_046_938_048_136, 1e-9, true),
            // source: CRR American put on 75 struck at 60
            ("contract_factor_0_25_dividend", "binomial", 100,
             "{current_value: 100, volatility: 0.3, risk_free_rate: 0.05, time_horizon: 2, dividend_yield: 0.02}",
             "{type: contract, name: c, exercise_cost: 60, contraction_factor: 0.25}", 4.161_085_013_307_685_5, 1e-9, true),
            // source: a put on 0 exercised now for K (tree); 60 e^(-0.1) (BS), by hand
            ("contract_factor_1_zero_underlying", "binomial", 100,
             "{current_value: 100, volatility: 0.3, risk_free_rate: 0.05, time_horizon: 2, dividend_yield: 0}",
             "{type: contract, name: c, exercise_cost: 60, contraction_factor: 1}", 60.0, 1e-9, false),
            ("contract_factor_1_zero_underlying_bs", "black_scholes", 100,
             "{current_value: 100, volatility: 0.3, risk_free_rate: 0.05, time_horizon: 2, dividend_yield: 0}",
             "{type: contract, name: c, exercise_cost: 60, contraction_factor: 1}", 54.290_245_082_157_57, 1e-9, true),
            // source: a put on 50 struck at 60, exercised now, 60 - 50; fwd and det 10.0
            ("contract_lowvol_r_gt_q", "binomial", 50,
             "{current_value: 100, volatility: 0.0001, risk_free_rate: 0.05, time_horizon: 2, dividend_yield: 0}",
             "{type: contract, name: c, exercise_cost: 60, contraction_factor: 0.5}", 10.0, 1e-6, false),
            // source: max(100 - 60, 0) by hand, the life being 0
            ("bs_sigma_sqrtT_zero_dividend", "black_scholes", 100,
             "{current_value: 100, volatility: 0.3, risk_free_rate: 0.05, time_horizon: 2, dividend_yield: 0.02}",
             "{type: defer, name: d, exercise_cost: 60, max_deferral: 0}", 40.0, 1e-9, false),
        ];

        #[test]
        fn each_value_is_the_figure_found_outside_forge() {
            // Each case's name and whether it is within its tolerance
            let checked: Vec<(&str, bool)> = VALUES
                .iter()
                .map(
                    |&(name, method, steps, underlying, option, want, tol, relative)| {
                        let got = run(method, steps, underlying, option).unwrap_or(f64::NAN);
                        let bound = if relative { tol * want.abs() } else { tol };
                        (name, (got - want).abs() <= bound)
                    },
                )
                .collect();
            let all: Vec<(&str, bool)> = VALUES.iter().map(|case| (case.0, true)).collect();
            assert_eq!(checked, all);
        }

        /// Each refusal and the field its message must name, by any method
        const REFUSED: &[(&str, &str)] = &[
            ("{type: defer, name: d, exercise_cost: 100}", "max_deferral"),
            ("{type: defer, name: d, max_deferral: 2}", "exercise_cost"),
            ("{type: expand, name: d}", "exercise_cost"),
            ("{type: contract, name: d}", "exercise_cost"),
            ("{type: abandon, name: d}", "salvage_value"),
            ("{type: defer, name: d, exercise_cost: -1, max_deferral: 2}", "exercise_cost"),
            ("{type: expand, name: d, exercise_cost: -1}", "exercise_cost"),
            ("{type: contract, name: d, exercise_cost: -1}", "exercise_cost"),
            ("{type: abandon, name: d, salvage_value: -5}", "salvage_value"),
            ("{type: defer, name: d, exercise_cost: 100, max_deferral: -1}", "max_deferral"),
            ("{type: defer, name: d, exercise_cost: .inf, max_deferral: 2}", "exercise_cost"),
            ("{type: defer, name: d, exercise_cost: .nan, max_deferral: 2}", "exercise_cost"),
            ("{type: abandon, name: d, salvage_value: .inf}", "salvage_value"),
            ("{type: defer, name: d, exercise_cost: 100, max_deferral: .nan}", "max_deferral"),
            ("{type: expand, name: d, exercise_cost: 40, expansion_factor: 0.999}", "expansion_factor"),
            ("{type: contract, name: d, exercise_cost: 40, contraction_factor: 1.01}", "contraction_factor"),
            ("{type: contract, name: d, exercise_cost: 40, contraction_factor: -0.01}", "contraction_factor"),
            ("{type: defer, name: d, exercise_cost: 100, max_deferral: 2}, {type: abandon, name: d, salvage_value: 50}", "'d'"),
        ];

        #[test]
        fn each_refusal_names_its_field() {
            let underlying =
                "{current_value: 100, volatility: 0.3, risk_free_rate: 0.05, time_horizon: 2}";
            for &(option, field) in REFUSED {
                for method in ["binomial", "black_scholes", "monte_carlo"] {
                    let message = run(method, 100, underlying, option)
                        .err()
                        .unwrap_or_default();
                    assert!(
                        message.contains(field) && message.contains("'d'"),
                        "{method} {option}: {message}"
                    );
                }
            }
        }

        /// `monte_carlo_iterations` refused under either method; without it the
        /// defer is CRR's 200-step 21.17325935807893
        #[test]
        fn monte_carlo_iterations_is_refused_by_any_method() {
            let underlying =
                "{current_value: 100, volatility: 0.3, risk_free_rate: 0.05, time_horizon: 2}";
            let defer = "{type: defer, name: d, exercise_cost: 100, max_deferral: 2}";
            for method in ["monte_carlo", "binomial"] {
                let message = run(
                    method,
                    100,
                    underlying,
                    &format!("{defer}]\nmonte_carlo_iterations: 10000\n#"),
                )
                .err()
                .unwrap_or_default();
                assert!(
                    message.contains("monte_carlo_iterations"),
                    "{method}: {message}"
                );
            }
            let value = run("monte_carlo", 100, underlying, defer).unwrap_or(f64::NAN);
            assert!(
                (value - 21.173_259_358_078_93).abs() <= 1e-9 * 21.17,
                "{value}"
            );
        }
    }
}
