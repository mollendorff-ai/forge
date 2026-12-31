//! Real Options Configuration
//!
//! Handles parsing and validation of real options definitions from YAML.

use super::compound::{check_stages, Stage, STAGES_EXAMPLE};
use super::switch::{SwitchTo, MOST_SWITCH_STEPS, MOST_SWITCH_STEPS_WRITTEN};
use serde::{Deserialize, Serialize};

/// Type of real option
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
    /// Run the project in another mode (ADR-096)
    Switch,
    /// Invest in stages (ADR-096)
    Compound,
}

impl TryFrom<String> for OptionType {
    type Error = String;

    fn try_from(name: String) -> Result<Self, String> {
        match name.as_str() {
            "defer" => Ok(Self::Defer),
            "expand" => Ok(Self::Expand),
            "contract" => Ok(Self::Contract),
            "abandon" => Ok(Self::Abandon),
            "switch" => Ok(Self::Switch),
            "compound" => Ok(Self::Compound),
            _ => Err(format!(
                "unknown option type `{name}`: expected defer, expand, contract, abandon, \
                 switch or compound"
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
/// expand, `salvage_value` for an abandon, the saving, written as
/// `exercise_cost`, for a contract, `stages` for a compound, and `switch_to`
/// and `exercise_cost` (the cost to switch) for a switch. `expansion_factor`
/// is 1.5 and `contraction_factor` 0.5 when not written. A compound and a
/// switch refuse every input they do not read, and the other kinds refuse
/// theirs (ADR-096).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptionDefinition {
    /// Type of option
    #[serde(rename = "type")]
    pub option_type: OptionType,
    /// Human-readable name
    pub name: String,
    /// Cost to exercise the option (for a contract, what contracting saves;
    /// for a switch, what switching costs)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exercise_cost: Option<f64>,
    /// Salvage value (for abandon options)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub salvage_value: Option<f64>,
    /// Maximum deferral period in years (for defer options)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_deferral: Option<f64>,
    /// Expansion factor (for expand options); 1.5 when not written
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expansion_factor: Option<f64>,
    /// Contraction factor (for contract options); 0.5 when not written
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contraction_factor: Option<f64>,
    /// The stages of a compound option, in the order they start
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stages: Option<Vec<Stage>>,
    /// The mode a switch option can run the project in instead
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub switch_to: Option<SwitchTo>,
    /// What switching back costs; without it a switch is once and for all
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub switch_back_cost: Option<f64>,
}

/// The inputs a kind reads, beside `type` and `name`
const fn inputs_of(kind: OptionType) -> &'static [&'static str] {
    match kind {
        OptionType::Defer => &["exercise_cost", "max_deferral"],
        OptionType::Expand => &["exercise_cost", "expansion_factor"],
        OptionType::Contract => &["exercise_cost", "contraction_factor"],
        OptionType::Abandon => &["salvage_value"],
        OptionType::Switch => &["switch_to", "exercise_cost", "switch_back_cost"],
        OptionType::Compound => &["stages"],
    }
}

impl OptionDefinition {
    /// An option of `kind` named `name` with no inputs
    fn bare(kind: OptionType, name: &str) -> Self {
        Self {
            option_type: kind,
            name: name.to_string(),
            exercise_cost: None,
            salvage_value: None,
            max_deferral: None,
            expansion_factor: None,
            contraction_factor: None,
            stages: None,
            switch_to: None,
            switch_back_cost: None,
        }
    }

    /// Create a defer option
    #[must_use]
    pub fn defer(name: &str, max_deferral: f64, exercise_cost: f64) -> Self {
        Self {
            exercise_cost: Some(exercise_cost),
            max_deferral: Some(max_deferral),
            ..Self::bare(OptionType::Defer, name)
        }
    }

    /// Create an expand option
    #[must_use]
    pub fn expand(name: &str, expansion_factor: f64, exercise_cost: f64) -> Self {
        Self {
            exercise_cost: Some(exercise_cost),
            expansion_factor: Some(expansion_factor),
            ..Self::bare(OptionType::Expand, name)
        }
    }

    /// Create an abandon option
    #[must_use]
    pub fn abandon(name: &str, salvage_value: f64) -> Self {
        Self {
            salvage_value: Some(salvage_value),
            ..Self::bare(OptionType::Abandon, name)
        }
    }

    /// Create a contract option, to `contraction_factor` of the project,
    /// saving `cost_savings`
    #[must_use]
    pub fn contract(name: &str, contraction_factor: f64, cost_savings: f64) -> Self {
        Self {
            exercise_cost: Some(cost_savings),
            contraction_factor: Some(contraction_factor),
            ..Self::bare(OptionType::Contract, name)
        }
    }

    /// Create a compound option of `stages`, in the order they start
    #[must_use]
    pub fn compound(name: &str, stages: Vec<Stage>) -> Self {
        Self {
            stages: Some(stages),
            ..Self::bare(OptionType::Compound, name)
        }
    }

    /// Create a switch option to `other`, at `cost`, and back at `back`
    /// (`None`: once and for all)
    #[must_use]
    pub fn switch(name: &str, other: SwitchTo, cost: f64, back: Option<f64>) -> Self {
        Self {
            switch_to: Some(other),
            exercise_cost: Some(cost),
            switch_back_cost: back,
            ..Self::bare(OptionType::Switch, name)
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

    /// The expansion factor; 1.5 when not written
    #[must_use]
    pub fn expansion(&self) -> f64 {
        self.expansion_factor.unwrap_or(1.5)
    }

    /// The contraction factor; 0.5 when not written
    #[must_use]
    pub fn contraction(&self) -> f64 {
        self.contraction_factor.unwrap_or(0.5)
    }

    /// The stages of a compound; none when not written
    #[must_use]
    pub fn stage_list(&self) -> &[Stage] {
        self.stages.as_deref().unwrap_or_default()
    }

    /// The inputs written, by the name a file gives them
    const fn written(&self) -> [(&'static str, bool); 8] {
        [
            ("exercise_cost", self.exercise_cost.is_some()),
            ("salvage_value", self.salvage_value.is_some()),
            ("max_deferral", self.max_deferral.is_some()),
            ("expansion_factor", self.expansion_factor.is_some()),
            ("contraction_factor", self.contraction_factor.is_some()),
            ("stages", self.stages.is_some()),
            ("switch_to", self.switch_to.is_some()),
            ("switch_back_cost", self.switch_back_cost.is_some()),
        ]
    }

    /// An input written that the option's kind does not read, refused with
    /// what the kind reads instead (ADR-096): on a compound and a switch,
    /// any; on the four older kinds, only those of a compound or a switch
    fn check_inputs_read(&self) -> Result<(), String> {
        let kind = self.option_type;
        let new_kind = matches!(kind, OptionType::Switch | OptionType::Compound);
        let foreign = self.written().into_iter().find(|&(field, written)| {
            written
                && !inputs_of(kind).contains(&field)
                && (new_kind || matches!(field, "stages" | "switch_to" | "switch_back_cost"))
        });
        let Some((field, _)) = foreign else {
            return Ok(());
        };
        let instead = match kind {
            OptionType::Compound => format!("write its {STAGES_EXAMPLE}"),
            _ => format!("it reads {}", inputs_of(kind).join(", ")),
        };
        Err(format!(
            "Option '{}': {} takes no {field}: {instead}",
            self.name,
            kind_name(kind)
        ))
    }

    /// Check that the option has the inputs its kind needs, each one a value
    /// it can take (E-REAL-OPTIONS-NONSENSE-VALUED, ADR-096)
    ///
    /// # Errors
    ///
    /// Names the option and the field: an input its kind does not read, an
    /// input it needs and was not written, an amount or a wait below 0 or not
    /// a number, an `expansion_factor` below 1, a `contraction_factor`
    /// outside 0 to 1, a switch's other mode out of its bounds.
    pub fn validate(&self) -> Result<(), String> {
        self.check_inputs_read()?;
        let name = &self.name;
        let needed: &[(&str, bool, &str)] = match self.option_type {
            OptionType::Defer => &[
                (
                    "exercise_cost",
                    self.exercise_cost.is_some(),
                    "the cost to invest, now or later",
                ),
                (
                    "max_deferral",
                    self.max_deferral.is_some(),
                    "how many years it can wait; 0 to invest now",
                ),
            ],
            OptionType::Expand => &[(
                "exercise_cost",
                self.exercise_cost.is_some(),
                "the cost to expand",
            )],
            OptionType::Abandon => &[(
                "salvage_value",
                self.salvage_value.is_some(),
                "what leaving the project recovers",
            )],
            OptionType::Contract => &[(
                "exercise_cost",
                self.exercise_cost.is_some(),
                "what contracting saves",
            )],
            OptionType::Switch => &[
                (
                    "switch_to",
                    self.switch_to.is_some(),
                    "the other mode: its current_value, volatility, correlation with the \
                     underlying, and dividend_yield",
                ),
                (
                    "exercise_cost",
                    self.exercise_cost.is_some(),
                    "what switching to the other mode costs",
                ),
            ],
            OptionType::Compound => &[("stages", self.stages.is_some(), STAGES_EXAMPLE)],
        };
        for (field, written, what) in needed {
            if !written {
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
            ("switch_back_cost", self.switch_back_cost),
        ] {
            if let Some(v) = value.filter(|v| !v.is_finite() || *v < 0.0) {
                return Err(format!(
                    "Option '{name}': {field} is {v}, and it is a number of 0 or more"
                ));
            }
        }
        if let Some(other) = &self.switch_to {
            other.check(name)?;
        }
        if self.option_type == OptionType::Expand
            && !(1.0..f64::INFINITY).contains(&self.expansion())
        {
            return Err(format!(
                "Option '{name}': expansion_factor is {}, and an expand scales the project up, so it is 1 or more (2 doubles it)",
                self.expansion()
            ));
        }
        if self.option_type == OptionType::Contract && !(0.0..=1.0).contains(&self.contraction()) {
            return Err(format!(
                "Option '{name}': contraction_factor is {}, and a contract keeps a share of the project, from 0 to 1 (0.8 keeps 80%)",
                self.contraction()
            ));
        }
        Ok(())
    }

    /// Check what the option's kind needs of the underlying and the method
    /// (ADR-096): a compound's stages within the horizon, and two of them
    /// under `black_scholes`; a switch under `black_scholes` free and once,
    /// and on a tree of at most [`MOST_SWITCH_STEPS`] steps
    ///
    /// # Errors
    ///
    /// Names the option, what it asks for, and the method that values it.
    pub fn check_against(
        &self,
        underlying: &UnderlyingConfig,
        method: ValuationMethod,
        steps: u16,
    ) -> Result<(), String> {
        let name = &self.name;
        match self.option_type {
            OptionType::Compound => {
                let stages = self.stage_list();
                check_stages(name, stages, underlying.time_horizon)?;
                if method == ValuationMethod::BlackScholes && stages.len() != 2 {
                    return Err(format!(
                        "Option '{name}': black_scholes values a compound of two stages \
                         (Geske's formula), and this one has {}; write method: binomial",
                        stages.len()
                    ));
                }
            },
            OptionType::Switch => {
                if method == ValuationMethod::BlackScholes
                    && (self.cost() > 0.0 || self.switch_back_cost.is_some())
                {
                    return Err(format!(
                        "Option '{name}': black_scholes values a switch made once, for \
                         nothing, at the horizon (Margrabe's formula); a cost to switch \
                         (exercise_cost) or a switch back (switch_back_cost) has no closed form, \
                         so write method: binomial"
                    ));
                }
                if method == ValuationMethod::Binomial && steps > MOST_SWITCH_STEPS {
                    return Err(format!(
                        "Option '{name}': a switch is valued on a tree of at most \
                         {MOST_SWITCH_STEPS_WRITTEN} steps, as its work grows with their cube, \
                         and binomial_steps is {steps}"
                    ));
                }
            },
            _ => {},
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
        OptionType::Switch => "a switch",
        OptionType::Compound => "a compound",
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
            option.check_against(&self.underlying, self.method, self.binomial_steps)?;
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
    fn the_six_kinds_are_read_by_name() {
        for (name, kind) in [
            ("defer", OptionType::Defer),
            ("expand", OptionType::Expand),
            ("contract", OptionType::Contract),
            ("abandon", OptionType::Abandon),
            ("switch", OptionType::Switch),
            ("compound", OptionType::Compound),
        ] {
            assert_eq!(OptionType::try_from(name.to_string()), Ok(kind));
        }
        assert_eq!(
            OptionType::try_from("stage".to_string()),
            Err("unknown option type `stage`: expected defer, expand, contract, abandon, switch or compound".to_string())
        );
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
        assert_exact!(expand.expansion(), 1.5);
        // A factor other than the default of 1.5 is kept
        assert_eq!(
            OptionDefinition::expand("Double", 2.0, 1.0).expansion_factor,
            Some(2.0)
        );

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

    fn plant() -> UnderlyingConfig {
        UnderlyingConfig::new(12e6, 0.3, 0.05, 3.0)
    }

    fn gas() -> SwitchTo {
        SwitchTo::new(11e6, 0.25, 0.6)
    }

    fn pilot() -> OptionDefinition {
        OptionDefinition::compound("p", vec![Stage::new(2e6, 1.0), Stage::new(8e6, 3.0)])
    }

    /// ADR-096: a switch and a compound are read by name, and so are their
    /// inputs; the old single-cost forms are refused saying what to write
    #[test]
    fn a_switch_and_a_compound_are_read_with_their_inputs() {
        let read = |option: &str| {
            yaml_serde::from_str::<RealOptionsConfig>(&format!(
                "underlying: {{current_value: 12000000, volatility: 0.3, risk_free_rate: 0.05, \
                 time_horizon: 3}}\noptions: [{option}]\n"
            ))
            .map_err(|e| e.to_string())
            .and_then(|config| config.validate().map(|()| config))
        };
        let staged = read(
            "{type: compound, name: p, stages: [{cost: 2000000, at: 1}, {cost: 8000000, at: 3}]}",
        )
        .unwrap();
        assert_eq!(staged.options[0].option_type, OptionType::Compound);
        assert_eq!(
            staged.options[0].stage_list(),
            [Stage::new(2e6, 1.0), Stage::new(8e6, 3.0)]
        );
        let switch = read("{type: switch, name: g, switch_to: {current_value: 11000000, volatility: 0.25, correlation: 0.6, dividend_yield: 0.03}, exercise_cost: 500000, switch_back_cost: 300000}").unwrap();
        let option = &switch.options[0];
        assert_eq!(option.option_type, OptionType::Switch);
        assert_eq!(option.switch_to, Some(gas().with_dividend_yield(0.03)));
        assert_eq!(option.switch_back_cost, Some(300_000.0));
        // A key the other mode or a stage does not have is refused when read
        assert!(read(
            "{type: compound, name: p, stages: [{cost: 1, at: 1, when: 2}, {cost: 1, at: 2}]}"
        )
        .is_err());
        assert!(read("{type: switch, name: g, exercise_cost: 0, switch_to: {current_value: 1, volatility: 0.2, correlation: 0, cost: 1}}").is_err());
        assert_eq!(
            read("{type: compound, name: p, exercise_cost: 10000000, expansion_factor: 2}")
                .unwrap_err(),
            format!("Option 'p': a compound takes no exercise_cost: write its {STAGES_EXAMPLE}")
        );
    }

    /// Each input a kind does not read is refused, naming what it reads;
    /// a switch's and a compound's inputs on the four older kinds too
    #[test]
    fn an_input_the_kind_does_not_read_is_refused_naming_what_it_reads() {
        let mut stray = pilot();
        stray.salvage_value = Some(1.0);
        assert_eq!(
            stray.validate().unwrap_err(),
            format!("Option 'p': a compound takes no salvage_value: write its {STAGES_EXAMPLE}")
        );
        let switch = |edit: fn(&mut OptionDefinition)| {
            let mut option = OptionDefinition::switch("g", gas(), 0.0, None);
            edit(&mut option);
            option.validate()
        };
        assert_eq!(switch(|_| {}), Ok(()));
        for (edit, field) in [
            (
                (|o: &mut OptionDefinition| o.max_deferral = Some(1.0))
                    as fn(&mut OptionDefinition),
                "max_deferral",
            ),
            (|o| o.expansion_factor = Some(2.0), "expansion_factor"),
            (|o| o.contraction_factor = Some(0.5), "contraction_factor"),
            (|o| o.stages = Some(vec![]), "stages"),
        ] {
            assert_eq!(
                switch(edit).unwrap_err(),
                format!("Option 'g': a switch takes no {field}: it reads switch_to, exercise_cost, switch_back_cost")
            );
        }
        let mut defer = OptionDefinition::defer("d", 1.0, 1.0);
        defer.switch_back_cost = Some(1.0);
        assert_eq!(
            defer.validate().unwrap_err(),
            "Option 'd': a defer takes no switch_back_cost: it reads exercise_cost, max_deferral"
        );
        let mut expand = OptionDefinition::expand("e", 2.0, 1.0);
        expand.switch_to = Some(gas());
        assert_eq!(
            expand.validate().unwrap_err(),
            "Option 'e': an expand takes no switch_to: it reads exercise_cost, expansion_factor"
        );
        // An older kind keeps reading what it read before (ADR-096, Alternatives)
        let mut contract = OptionDefinition::contract("c", 0.5, 1.0);
        contract.salvage_value = Some(1.0);
        assert_eq!(contract.validate(), Ok(()));
    }

    /// A switch's and a compound's missing or impossible inputs, whole
    #[test]
    fn a_switch_and_a_compound_need_their_inputs() {
        let mut no_stages = pilot();
        no_stages.stages = None;
        assert_eq!(
            no_stages.validate().unwrap_err(),
            format!("Option 'p': a compound needs stages ({STAGES_EXAMPLE})")
        );
        let mut no_mode = OptionDefinition::switch("g", gas(), 1.0, None);
        no_mode.switch_to = None;
        assert_eq!(
            no_mode.validate().unwrap_err(),
            "Option 'g': a switch needs switch_to (the other mode: its current_value, volatility, correlation with the underlying, and dividend_yield)"
        );
        let mut no_cost = OptionDefinition::switch("g", gas(), 1.0, None);
        no_cost.exercise_cost = None;
        assert_eq!(
            no_cost.validate().unwrap_err(),
            "Option 'g': a switch needs exercise_cost (what switching to the other mode costs)"
        );
        assert_eq!(
            OptionDefinition::switch("g", gas(), 1.0, Some(-2.0))
                .validate()
                .unwrap_err(),
            "Option 'g': switch_back_cost is -2, and it is a number of 0 or more"
        );
        assert_eq!(
            OptionDefinition::switch("g", SwitchTo::new(1.0, 0.2, 2.0), 1.0, None)
                .validate()
                .unwrap_err(),
            "Option 'g': switch_to's correlation is 2, and it is from -1 to 1"
        );
    }

    /// What a compound and a switch need of the horizon and the method
    #[test]
    fn each_method_values_only_what_it_can() {
        let config = |option: OptionDefinition, method: ValuationMethod, steps: u16| {
            RealOptionsConfig::new("n", plant())
                .with_method(method)
                .with_binomial_steps(steps)
                .with_option(option)
                .validate()
        };
        let three = OptionDefinition::compound(
            "p",
            vec![
                Stage::new(1.0, 1.0),
                Stage::new(1.0, 2.0),
                Stage::new(1.0, 3.0),
            ],
        );
        let (closed_form, lattice, monte_carlo) = (
            ValuationMethod::BlackScholes,
            ValuationMethod::Binomial,
            ValuationMethod::MonteCarlo,
        );
        assert_eq!(config(pilot(), closed_form, 100), Ok(()));
        assert_eq!(config(three.clone(), lattice, 100), Ok(()));
        assert_eq!(config(three.clone(), monte_carlo, 100), Ok(()));
        assert_eq!(
            config(three, closed_form, 100).unwrap_err(),
            "Option 'p': black_scholes values a compound of two stages (Geske's formula), and this one has 3; write method: binomial"
        );
        let late =
            OptionDefinition::compound("p", vec![Stage::new(1.0, 1.0), Stage::new(1.0, 4.0)]);
        assert_eq!(
            config(late, lattice, 100).unwrap_err(),
            "Option 'p': the last stage is at 4, past the underlying's time_horizon of 3"
        );
        let free = OptionDefinition::switch("g", gas(), 0.0, None);
        assert_eq!(config(free.clone(), closed_form, 100), Ok(()));
        let refused = "Option 'g': black_scholes values a switch made once, for nothing, at the horizon (Margrabe's formula); a cost to switch (exercise_cost) or a switch back (switch_back_cost) has no closed form, so write method: binomial";
        for option in [
            OptionDefinition::switch("g", gas(), 1.0, None),
            OptionDefinition::switch("g", gas(), 0.0, Some(0.0)),
        ] {
            assert_eq!(config(option, closed_form, 100).unwrap_err(), refused);
        }
        assert_eq!(config(free.clone(), lattice, 1000), Ok(()));
        assert_eq!(config(free.clone(), monte_carlo, 1001), Ok(()));
        assert_eq!(
            config(free, lattice, 1001).unwrap_err(),
            "Option 'g': a switch is valued on a tree of at most 1,000 steps, as its work grows with their cube, and binomial_steps is 1001"
        );
    }

    #[test]
    fn the_factors_default_when_not_written() {
        let mut expand = OptionDefinition::expand("e", 2.0, 1.0);
        expand.expansion_factor = None;
        assert_exact!(expand.expansion(), 1.5);
        let mut contract = OptionDefinition::contract("c", 0.8, 1.0);
        assert_exact!(contract.contraction(), 0.8);
        contract.contraction_factor = None;
        assert_exact!(contract.contraction(), 0.5);
        let none: &[Stage] = &[];
        assert_eq!(OptionDefinition::defer("d", 1.0, 1.0).stage_list(), none);
    }
}
