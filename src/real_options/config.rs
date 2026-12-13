//! Real Options Configuration
//!
//! Handles parsing and validation of real options definitions from YAML.

use serde::{Deserialize, Serialize};

/// Type of real option
///
/// `switch` and `compound` are refused when read: neither has the inputs a
/// valuation needs (roadmap F-REAL-OPTIONS-SWITCH-COMPOUND-INPUTS), and the
/// values printed for them before were no reading of the file's inputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", try_from = "String")]
pub enum OptionType {
    /// Wait before investing
    Defer,
    /// Scale up if successful
    Expand,
    /// Scale down if weak
    Contract,
    /// Exit and recover salvage
    Abandon,
}

/// Why `type: switch` is refused.
pub const SWITCH_REFUSED: &str = "type: switch is not valued: it needs what the project \
switches to (its value, volatility and correlation) and the cost of switching each way, \
which a real option has no input for, and a value without them would be wrong. \
Write the choice as a decision tree (decision_tree:), or value an expand and a contract apart";

/// Why `type: compound` is refused.
pub const COMPOUND_REFUSED: &str = "type: compound is not valued: it needs each stage's \
cost and date (a pilot at one cost and date that opens the full project at another), \
which a real option has no input for, and a value without them would be wrong. \
Write the stages as a decision tree (decision_tree:), or value a defer and an expand apart";

impl TryFrom<String> for OptionType {
    type Error = String;

    fn try_from(name: String) -> Result<Self, String> {
        match name.as_str() {
            "defer" => Ok(Self::Defer),
            "expand" => Ok(Self::Expand),
            "contract" => Ok(Self::Contract),
            "abandon" => Ok(Self::Abandon),
            "switch" => Err(SWITCH_REFUSED.to_string()),
            "compound" => Err(COMPOUND_REFUSED.to_string()),
            _ => Err(format!(
                "unknown option type `{name}`: expected defer, expand, contract or abandon"
            )),
        }
    }
}

/// Why `monte_carlo_iterations` is refused
pub const MONTE_CARLO_ITERATIONS_REFUSED: &str = "monte_carlo_iterations is not used: \
method: monte_carlo is not a simulation yet but a binomial tree of 200 steps, which no number \
of iterations changes. Remove the key; for a tree of another size, write method: binomial and \
binomial_steps";

/// Valuation method
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ValuationMethod {
    /// Closed-form Black-Scholes (European options)
    BlackScholes,
    /// Binomial tree (American options, path-dependent)
    #[default]
    Binomial,
    /// Monte Carlo simulation (complex/exotic options)
    MonteCarlo,
}

/// Definition of a single option
///
/// The inputs an option's kind needs are refused when missing (`validate`):
/// `exercise_cost` and `max_deferral` for a defer, `exercise_cost` for an
/// expand, `salvage_value` for an abandon, and the saving, written as
/// `exercise_cost`, for a contract. `expansion_factor` is 1.5 and
/// `contraction_factor` 0.5 when not written.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptionDefinition {
    /// Type of option
    #[serde(rename = "type")]
    pub option_type: OptionType,
    /// Human-readable name
    pub name: String,
    /// Cost to exercise the option (for a contract, what contracting saves)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exercise_cost: Option<f64>,
    /// Salvage value (for abandon options)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub salvage_value: Option<f64>,
    /// Maximum deferral period in years (for defer options)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_deferral: Option<f64>,
    /// Expansion factor (for expand options)
    #[serde(default = "default_expansion_factor")]
    pub expansion_factor: f64,
    /// Contraction factor (for contract options)
    #[serde(default = "default_contraction_factor")]
    pub contraction_factor: f64,
}

const fn default_expansion_factor() -> f64 {
    1.5
}

const fn default_contraction_factor() -> f64 {
    0.5
}

impl OptionDefinition {
    /// Create a defer option
    #[must_use]
    pub fn defer(name: &str, max_deferral: f64, exercise_cost: f64) -> Self {
        Self {
            option_type: OptionType::Defer,
            name: name.to_string(),
            exercise_cost: Some(exercise_cost),
            salvage_value: None,
            max_deferral: Some(max_deferral),
            expansion_factor: default_expansion_factor(),
            contraction_factor: default_contraction_factor(),
        }
    }

    /// Create an expand option
    #[must_use]
    pub fn expand(name: &str, expansion_factor: f64, exercise_cost: f64) -> Self {
        Self {
            option_type: OptionType::Expand,
            name: name.to_string(),
            exercise_cost: Some(exercise_cost),
            salvage_value: None,
            max_deferral: None,
            expansion_factor,
            contraction_factor: default_contraction_factor(),
        }
    }

    /// Create an abandon option
    #[must_use]
    pub fn abandon(name: &str, salvage_value: f64) -> Self {
        Self {
            option_type: OptionType::Abandon,
            name: name.to_string(),
            exercise_cost: None,
            salvage_value: Some(salvage_value),
            max_deferral: None,
            expansion_factor: default_expansion_factor(),
            contraction_factor: default_contraction_factor(),
        }
    }

    /// Create a contract option, to `contraction_factor` of the project,
    /// saving `cost_savings`
    #[must_use]
    pub fn contract(name: &str, contraction_factor: f64, cost_savings: f64) -> Self {
        Self {
            option_type: OptionType::Contract,
            name: name.to_string(),
            exercise_cost: Some(cost_savings),
            salvage_value: None,
            max_deferral: None,
            expansion_factor: default_expansion_factor(),
            contraction_factor,
        }
    }

    /// The exercise cost (for a contract, the saving); 0 when not written,
    /// which `validate` refuses for each kind that needs one
    #[must_use]
    pub fn cost(&self) -> f64 {
        self.exercise_cost.unwrap_or_default()
    }

    /// The salvage value; 0 when not written
    #[must_use]
    pub fn salvage(&self) -> f64 {
        self.salvage_value.unwrap_or_default()
    }

    /// The longest wait, in years; 0 when not written
    #[must_use]
    pub fn deferral(&self) -> f64 {
        self.max_deferral.unwrap_or_default()
    }

    /// Check that the option has the inputs its kind needs, each one a value
    /// it can take (E-REAL-OPTIONS-NONSENSE-VALUED)
    ///
    /// # Errors
    ///
    /// Names the option and the field: an input its kind needs and was not
    /// written, an amount or a wait below 0 or not a number, an
    /// `expansion_factor` below 1, a `contraction_factor` outside 0 to 1.
    pub fn validate(&self) -> Result<(), String> {
        let name = &self.name;
        let needed: &[(&str, Option<f64>, &str)] = match self.option_type {
            OptionType::Defer => &[
                (
                    "exercise_cost",
                    self.exercise_cost,
                    "the cost to invest, now or later",
                ),
                (
                    "max_deferral",
                    self.max_deferral,
                    "how many years it can wait; 0 to invest now",
                ),
            ],
            OptionType::Expand => &[("exercise_cost", self.exercise_cost, "the cost to expand")],
            OptionType::Abandon => &[(
                "salvage_value",
                self.salvage_value,
                "what leaving the project recovers",
            )],
            OptionType::Contract => &[(
                "exercise_cost",
                self.exercise_cost,
                "what contracting saves",
            )],
        };
        for (field, value, what) in needed {
            if value.is_none() {
                return Err(format!(
                    "Option '{name}': {} needs {field} ({what})",
                    kind_name(self.option_type)
                ));
            }
        }
        for (field, value) in [
            ("exercise_cost", self.exercise_cost),
            ("salvage_value", self.salvage_value),
            ("max_deferral", self.max_deferral),
        ] {
            if let Some(v) = value.filter(|v| !v.is_finite() || *v < 0.0) {
                return Err(format!(
                    "Option '{name}': {field} is {v}, and it is a number of 0 or more"
                ));
            }
        }
        if self.option_type == OptionType::Expand
            && !(1.0..f64::INFINITY).contains(&self.expansion_factor)
        {
            return Err(format!(
                "Option '{name}': expansion_factor is {}, and an expand scales the project up, so it is 1 or more (2 doubles it)",
                self.expansion_factor
            ));
        }
        if self.option_type == OptionType::Contract
            && !(0.0..=1.0).contains(&self.contraction_factor)
        {
            return Err(format!(
                "Option '{name}': contraction_factor is {}, and a contract keeps a share of the project, from 0 to 1 (0.8 keeps 80%)",
                self.contraction_factor
            ));
        }
        Ok(())
    }
}

/// The word a file writes for `kind`, with its article
const fn kind_name(kind: OptionType) -> &'static str {
    match kind {
        OptionType::Defer => "a defer",
        OptionType::Expand => "an expand",
        OptionType::Contract => "a contract",
        OptionType::Abandon => "an abandon",
    }
}

/// Underlying asset configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnderlyingConfig {
    /// Present value of project cash flows
    pub current_value: f64,
    /// Annual volatility of value
    pub volatility: f64,
    /// Annual risk-free rate
    pub risk_free_rate: f64,
    /// Time horizon in years
    pub time_horizon: f64,
    /// Dividend yield (continuous)
    #[serde(default)]
    pub dividend_yield: f64,
}

impl UnderlyingConfig {
    /// Create a new underlying configuration
    #[must_use]
    pub const fn new(
        current_value: f64,
        volatility: f64,
        risk_free_rate: f64,
        time_horizon: f64,
    ) -> Self {
        Self {
            current_value,
            volatility,
            risk_free_rate,
            time_horizon,
            dividend_yield: 0.0,
        }
    }

    /// Add dividend yield
    #[must_use]
    pub const fn with_dividend_yield(mut self, yield_rate: f64) -> Self {
        self.dividend_yield = yield_rate;
        self
    }

    /// Validate configuration
    ///
    /// # Errors
    ///
    /// Returns an error if the underlying parameters are out of range (e.g.,
    /// non-positive value, volatility, or time horizon).
    pub fn validate(&self) -> Result<(), String> {
        if self.current_value <= 0.0 {
            return Err("Current value must be positive".to_string());
        }
        if self.volatility <= 0.0 || self.volatility > 2.0 {
            return Err("Volatility must be between 0 and 200%".to_string());
        }
        if self.risk_free_rate < 0.0 || self.risk_free_rate > 1.0 {
            return Err("Risk-free rate must be between 0% and 100%".to_string());
        }
        if self.time_horizon <= 0.0 {
            return Err("Time horizon must be positive".to_string());
        }
        Ok(())
    }
}

/// Configuration for real options analysis
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RealOptionsConfig {
    /// Name of the analysis
    #[serde(default)]
    pub name: String,
    /// Valuation method
    #[serde(default)]
    pub method: ValuationMethod,
    /// Underlying asset configuration
    pub underlying: UnderlyingConfig,
    /// Options to value
    #[serde(default)]
    pub options: Vec<OptionDefinition>,
    /// Number of steps in binomial tree (at most 65,535: the work grows with
    /// the square of the steps)
    #[serde(default = "default_binomial_steps")]
    pub binomial_steps: u16,
    /// Refused when written: `method: monte_carlo` is not a simulation yet,
    /// but a binomial tree of 200 steps, so no number of iterations changes
    /// it (E-UNUSED-ANALYSIS-KEYS)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monte_carlo_iterations: Option<usize>,
    /// Random seed for reproducibility
    pub seed: Option<u64>,
    /// NPV of investing now without any flexibility. Needed to value options that
    /// are held on top of the project (expand, abandon, contract).
    #[serde(default)]
    pub traditional_npv: Option<f64>,
}

const fn default_binomial_steps() -> u16 {
    100
}

impl RealOptionsConfig {
    /// Create a new configuration
    #[must_use]
    pub fn new(name: &str, underlying: UnderlyingConfig) -> Self {
        Self {
            name: name.to_string(),
            method: ValuationMethod::Binomial,
            underlying,
            options: Vec::new(),
            binomial_steps: 100,
            monte_carlo_iterations: None,
            seed: None,
            traditional_npv: None,
        }
    }

    /// Set valuation method
    #[must_use]
    pub const fn with_method(mut self, method: ValuationMethod) -> Self {
        self.method = method;
        self
    }

    /// Add an option
    #[must_use]
    pub fn with_option(mut self, option: OptionDefinition) -> Self {
        self.options.push(option);
        self
    }

    /// Set binomial steps
    #[must_use]
    pub const fn with_binomial_steps(mut self, steps: u16) -> Self {
        self.binomial_steps = steps;
        self
    }

    /// Set seed
    #[must_use]
    pub const fn with_seed(mut self, seed: u64) -> Self {
        self.seed = Some(seed);
        self
    }

    /// Validate configuration
    ///
    /// # Errors
    ///
    /// Returns an error if the underlying is invalid, no options are defined,
    /// or parameters are zero.
    pub fn validate(&self) -> Result<(), String> {
        self.underlying.validate()?;

        if self.options.is_empty() {
            return Err("At least one option must be defined".to_string());
        }

        if self.binomial_steps == 0 {
            return Err("Binomial steps must be positive".to_string());
        }

        if self.monte_carlo_iterations.is_some() {
            return Err(MONTE_CARLO_ITERATIONS_REFUSED.to_string());
        }

        let mut names = std::collections::HashSet::new();
        for option in &self.options {
            option.validate()?;
            if !names.insert(option.name.as_str()) {
                return Err(format!(
                    "Two options are named '{}': each option needs a name of its own",
                    option.name
                ));
            }
        }

        Ok(())
    }
}

#[cfg(test)]
// Financial math: exact float comparison validated against Excel/Gnumeric/R
mod config_tests {
    use super::*;

    /// Each kind a real option can be is read by its name
    #[test]
    fn the_four_kinds_are_read_by_name() {
        for (name, kind) in [
            ("defer", OptionType::Defer),
            ("expand", OptionType::Expand),
            ("contract", OptionType::Contract),
            ("abandon", OptionType::Abandon),
        ] {
            assert_eq!(OptionType::try_from(name.to_string()), Ok(kind));
        }
    }

    #[test]
    fn a_tree_has_at_most_65535_steps() {
        let yaml = |steps: u64| {
            format!(
                "name: t\nunderlying: {{current_value: 100, volatility: 0.3, risk_free_rate: 0.05, \
                 time_horizon: 1}}\noptions: []\nbinomial_steps: {steps}\n"
            )
        };
        let config: RealOptionsConfig = yaml_serde::from_str(&yaml(65_535)).unwrap();
        assert_eq!(config.binomial_steps, 65_535);
        let err = yaml_serde::from_str::<RealOptionsConfig>(&yaml(65_536)).unwrap_err();
        assert!(err.to_string().contains("binomial_steps"), "{err}");
    }

    #[test]
    fn test_underlying_validation() {
        let underlying = UnderlyingConfig::new(10_000_000.0, 0.30, 0.05, 3.0);
        assert!(underlying.validate().is_ok());

        let bad_value = UnderlyingConfig::new(-100.0, 0.30, 0.05, 3.0);
        assert!(bad_value.validate().is_err());

        let bad_vol = UnderlyingConfig::new(100.0, -0.1, 0.05, 3.0);
        assert!(bad_vol.validate().is_err());
    }

    #[test]
    fn test_config_builder() {
        let config = RealOptionsConfig::new(
            "Factory Investment",
            UnderlyingConfig::new(10_000_000.0, 0.30, 0.05, 3.0),
        )
        .with_method(ValuationMethod::Binomial)
        .with_option(OptionDefinition::defer("Wait 2 years", 2.0, 8_000_000.0))
        .with_option(OptionDefinition::abandon("Sell assets", 3_000_000.0))
        .with_binomial_steps(50);

        assert!(config.validate().is_ok());
        assert_eq!(config.options.len(), 2);
    }

    #[test]
    fn test_option_types() {
        let defer = OptionDefinition::defer("Wait", 2.0, 1_000_000.0);
        assert_eq!(defer.option_type, OptionType::Defer);

        let expand = OptionDefinition::expand("Scale up", 1.5, 500_000.0);
        assert_eq!(expand.option_type, OptionType::Expand);
        assert_exact!(expand.expansion_factor, 1.5);

        let abandon = OptionDefinition::abandon("Exit", 200_000.0);
        assert_eq!(abandon.option_type, OptionType::Abandon);
        assert_exact!(abandon.salvage(), 200_000.0);
    }

    #[test]
    fn each_bad_parameter_is_refused_with_its_own_message() {
        let good = UnderlyingConfig::new(100.0, 0.3, 0.05, 1.0);
        assert_eq!(
            UnderlyingConfig::new(100.0, 0.3, 1.5, 1.0)
                .validate()
                .unwrap_err(),
            "Risk-free rate must be between 0% and 100%"
        );
        assert_eq!(
            UnderlyingConfig::new(100.0, 0.3, -0.1, 1.0)
                .validate()
                .unwrap_err(),
            "Risk-free rate must be between 0% and 100%"
        );
        assert_eq!(
            UnderlyingConfig::new(100.0, 0.3, 0.05, 0.0)
                .validate()
                .unwrap_err(),
            "Time horizon must be positive"
        );
        let config =
            RealOptionsConfig::new("n", good).with_option(OptionDefinition::abandon("exit", 1.0));
        assert!(config.validate().is_ok());
        assert_eq!(
            config
                .clone()
                .with_binomial_steps(0)
                .validate()
                .unwrap_err(),
            "Binomial steps must be positive"
        );
        let mut iterations = config;
        iterations.monte_carlo_iterations = Some(0);
        assert_eq!(
            iterations.validate().unwrap_err(),
            MONTE_CARLO_ITERATIONS_REFUSED
        );
    }

    #[test]
    fn the_builders_set_their_fields() {
        let underlying = UnderlyingConfig::new(100.0, 0.3, 0.05, 1.0).with_dividend_yield(0.02);
        assert!((underlying.dividend_yield - 0.02).abs() < f64::EPSILON);
        let config = RealOptionsConfig::new("n", underlying).with_seed(7);
        assert_eq!(config.seed, Some(7));
    }

    /// E-UNUSED-ANALYSIS-KEYS: `monte_carlo_iterations` was checked and then
    /// not used (`method: monte_carlo` is a tree of 200 steps), so a file that
    /// wrote it got nothing for it and no word. It is refused, saying why
    #[test]
    fn monte_carlo_iterations_is_refused_as_it_does_nothing() {
        let yaml = |extra: &str| {
            format!(
                "method: monte_carlo\nunderlying: {{current_value: 100, volatility: 0.3, \
                 risk_free_rate: 0.05, time_horizon: 1}}\noptions: [{{type: abandon, name: a, \
                 salvage_value: 90}}]\n{extra}"
            )
        };
        let read = |extra: &str| {
            yaml_serde::from_str::<RealOptionsConfig>(&yaml(extra))
                .map_err(|e| e.to_string())
                .and_then(|config| config.validate())
        };
        assert_eq!(read(""), Ok(()));
        // A count that is no count is refused when read
        assert!(read("monte_carlo_iterations: -1\n").is_err());
        for n in [1, 10_000, 100_000_000] {
            let message = read(&format!("monte_carlo_iterations: {n}\n")).unwrap_err();
            assert!(
                message.starts_with("monte_carlo_iterations is not used")
                    && message.contains("200 steps"),
                "{message}"
            );
        }
    }

    /// A missing input is refused in words that name the kind of option, the
    /// field and what it is: one of each kind, whole
    #[test]
    fn a_missing_input_names_the_kind_the_field_and_what_it_is() {
        let missing = |kind: OptionType| OptionDefinition {
            option_type: kind,
            exercise_cost: None,
            salvage_value: None,
            max_deferral: None,
            ..OptionDefinition::defer("x", 1.0, 1.0)
        };
        let cases = [
            (
                OptionType::Defer,
                "a defer needs exercise_cost (the cost to invest, now or later)",
            ),
            (
                OptionType::Expand,
                "an expand needs exercise_cost (the cost to expand)",
            ),
            (
                OptionType::Contract,
                "a contract needs exercise_cost (what contracting saves)",
            ),
            (
                OptionType::Abandon,
                "an abandon needs salvage_value (what leaving the project recovers)",
            ),
        ];
        for (kind, words) in cases {
            assert_eq!(
                missing(kind).validate(),
                Err(format!("Option 'x': {words}"))
            );
        }
    }
}
