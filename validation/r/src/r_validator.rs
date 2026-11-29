//! R Validator for analytics E2E tests.
//!
//! Calls R validation scripts and compares results with forge output.

use anyhow::{anyhow, Context, Result};
use serde::Deserialize;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::Duration;

/// Parameters to pass to an R validator.
#[derive(Debug, Clone)]
pub struct RParams {
    /// Distribution type.
    pub distribution: Option<String>,
    /// Numeric parameters.
    pub params: HashMap<String, f64>,
    /// Random seed.
    pub seed: u64,
    /// Number of iterations.
    pub iterations: usize,
}

impl RParams {
    /// The parameters as the JSON the validator reads.
    #[must_use]
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "distribution": self.distribution,
            "params": self.params,
            "seed": self.seed,
            "iterations": self.iterations,
        })
    }
}

impl Default for RParams {
    fn default() -> Self {
        Self {
            distribution: None,
            params: HashMap::new(),
            seed: 42,
            iterations: 10_000,
        }
    }
}

/// Result from an R validator script.
#[derive(Debug, Clone, Deserialize)]
pub struct RResult {
    /// Validator name.
    pub validator: String,
    /// Validator version.
    #[serde(default)]
    pub version: String,
    /// Whether validation succeeded.
    pub success: bool,
    /// Results (if successful).
    pub results: Option<serde_json::Value>,
    /// Error message (if failed).
    pub error: Option<String>,
}

/// Configuration for the R validator.
#[derive(Debug, Clone)]
pub struct RConfig {
    /// Path to Rscript binary.
    pub rscript_bin: PathBuf,
    /// Directory containing R validator scripts.
    pub validators_dir: PathBuf,
    /// Timeout for R script execution.
    pub timeout: Duration,
}

impl Default for RConfig {
    fn default() -> Self {
        Self {
            rscript_bin: PathBuf::from("Rscript"),
            validators_dir: PathBuf::from("validators/r"),
            timeout: Duration::from_secs(30),
        }
    }
}

/// Runs an R validator script with the given parameters.
///
/// # Errors
///
/// Returns an error if the R script cannot be found, fails to execute, or produces invalid JSON.
pub fn validate_with_r(validator: &str, params: &RParams, config: &RConfig) -> Result<RResult> {
    validate_with_json(validator, &params.to_json(), config)
}

/// Runs an R validator script with arbitrary JSON parameters.
///
/// # Errors
///
/// Returns an error if the R script cannot be found, fails to execute, or produces invalid JSON.
pub fn validate_with_json(
    validator: &str,
    params: &serde_json::Value,
    config: &RConfig,
) -> Result<RResult> {
    let script_path = config.validators_dir.join(validator);
    if !script_path.exists() {
        return Err(anyhow!("R validator not found: {}", script_path.display()));
    }

    let params_json = params.to_string();

    let mut command = Command::new(&config.rscript_bin);
    command.arg(&script_path);
    command.arg("--json");
    command.arg(&params_json);

    let output = execute_with_timeout(&mut command, config.timeout, "Rscript")
        .with_context(|| format!("Failed to execute R validator: {validator}"))?;

    parse_r_output(&output, validator)
}

/// Runs `command` and collects its output, killing it after `timeout`. `what`
/// names the process in the errors ("forge", "Rscript").
///
/// A process that cannot be waited for is treated like one that does not
/// finish: it is killed when the time is up.
///
/// # Errors
///
/// Returns an error if the process cannot be started or runs past `timeout`.
pub fn execute_with_timeout(
    command: &mut Command,
    timeout: Duration,
    what: &str,
) -> Result<Output> {
    let mut child = command
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .with_context(|| format!("Failed to spawn {what} process"))?;

    let start = std::time::Instant::now();

    loop {
        if let Ok(Some(status)) = child.try_wait() {
            return Ok(Output {
                status,
                stdout: lines_of(child.stdout.take()),
                stderr: lines_of(child.stderr.take()),
            });
        }
        if start.elapsed() > timeout {
            let _ = child.kill();
            return Err(anyhow!("{what} timed out after {timeout:?}"));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// What a process wrote to a stream, its lines joined by line feeds (so
/// without the last one's)
fn lines_of(stream: Option<impl Read>) -> Vec<u8> {
    stream.map_or_else(Vec::new, |s| {
        BufReader::new(s)
            .lines()
            .map_while(Result::ok)
            .collect::<Vec<_>>()
            .join("\n")
            .into_bytes()
    })
}

fn parse_r_output(output: &Output, validator: &str) -> Result<RResult> {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    if !output.status.success() {
        return Ok(RResult {
            validator: validator.to_string(),
            version: String::new(),
            success: false,
            results: None,
            error: Some(format!(
                "R script failed (exit {}): {}",
                output.status.code().unwrap_or(-1),
                stderr
            )),
        });
    }

    serde_json::from_str(&stdout).with_context(|| {
        format!(
            "Failed to parse R validator JSON: {}",
            stdout.chars().take(200).collect::<String>()
        )
    })
}

/// Checks if R is available on the system.
///
/// # Errors
///
/// Returns an error if Rscript cannot be executed.
pub fn check_r_available(config: &RConfig) -> Result<String> {
    let output = Command::new(&config.rscript_bin)
        .arg("--version")
        .output()
        .context("Failed to run Rscript --version")?;

    let version = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if version.contains("version") || output.status.success() {
        Ok(version)
    } else {
        Err(anyhow!("Rscript not available"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{script, serial};

    #[test]
    fn a_process_that_finishes_gives_its_output() {
        let _serial = serial();
        let mut command = Command::new("sh");
        command.args(["-c", "echo out; echo err >&2"]);
        let output = execute_with_timeout(&mut command, Duration::from_secs(30), "sh").unwrap();
        assert!(output.status.success());
        assert_eq!(output.stdout, b"out");
        assert_eq!(output.stderr, b"err");
    }

    #[test]
    fn a_process_past_its_time_is_killed_and_named() {
        let _serial = serial();
        let mut command = Command::new("sleep");
        command.arg("30");
        let error =
            execute_with_timeout(&mut command, Duration::from_millis(50), "sleep").unwrap_err();
        assert_eq!(error.to_string(), "sleep timed out after 50ms");
    }

    #[test]
    fn a_process_that_cannot_start_is_named() {
        let _serial = serial();
        let mut command = Command::new("/nonexistent/forge-e2e-r-test");
        let error =
            execute_with_timeout(&mut command, Duration::from_secs(1), "ghost").unwrap_err();
        assert_eq!(error.to_string(), "Failed to spawn ghost process");
    }

    #[test]
    fn the_params_and_the_config_start_as_the_runners_expect() {
        let params = RParams::default();
        assert_eq!(params.distribution, None);
        assert_eq!(params.params, HashMap::new());
        assert_eq!(params.seed, 42);
        assert_eq!(params.iterations, 10_000);
        let config = RConfig::default();
        assert_eq!(config.rscript_bin, PathBuf::from("Rscript"));
        assert_eq!(config.validators_dir, PathBuf::from("validators/r"));
        assert_eq!(config.timeout, Duration::from_secs(30));
    }

    /// A config whose Rscript is `sh`, so that a validator is a shell script
    fn sh_config(dir: &std::path::Path, body: &str) -> RConfig {
        std::fs::write(dir.join("v.sh"), body).unwrap();
        RConfig {
            rscript_bin: PathBuf::from("sh"),
            validators_dir: dir.to_path_buf(),
            timeout: Duration::from_secs(30),
        }
    }

    #[test]
    fn a_validator_is_given_json_and_its_answer_is_read() {
        let _serial = serial();
        let dir = tempfile::tempdir().unwrap();
        // $1 is the script's own first argument (--json), $2 the parameters
        let config = sh_config(
            dir.path(),
            "[ \"$1\" = --json ] || exit 9\n\
             printf '{\"validator\":\"v\",\"version\":\"2\",\"success\":true,\"results\":%s}' \"$2\"\n",
        );
        let params = serde_json::json!({"seed": 7, "list": [1, 2]});
        let result = validate_with_json("v.sh", &params, &config).unwrap();
        assert_eq!(result.validator, "v");
        assert_eq!(result.version, "2");
        assert!(result.success);
        assert_eq!(result.results, Some(params));
        assert_eq!(result.error, None);
    }

    #[test]
    fn rparams_are_written_as_json_for_the_validator() {
        let _serial = serial();
        let dir = tempfile::tempdir().unwrap();
        let config = sh_config(
            dir.path(),
            "printf '{\"validator\":\"v\",\"success\":true,\"results\":%s}' \"$2\"\n",
        );
        let params = RParams {
            distribution: Some("normal".to_string()),
            params: HashMap::from([("mean".to_string(), 1.5)]),
            seed: 9,
            iterations: 100,
        };
        let result = validate_with_r("v.sh", &params, &config).unwrap();
        assert_eq!(result.version, "");
        assert_eq!(
            result.results,
            Some(serde_json::json!({
                "distribution": "normal", "params": {"mean": 1.5}, "seed": 9, "iterations": 100
            }))
        );
    }

    #[test]
    fn a_validator_that_is_not_there_is_named() {
        let _serial = serial();
        let dir = tempfile::tempdir().unwrap();
        let config = sh_config(dir.path(), "");
        let error = validate_with_json("none.sh", &serde_json::json!({}), &config).unwrap_err();
        assert_eq!(
            error.to_string(),
            format!(
                "R validator not found: {}",
                dir.path().join("none.sh").display()
            )
        );
    }

    #[test]
    fn a_validator_that_fails_gives_its_exit_code_and_what_it_said() {
        let _serial = serial();
        let dir = tempfile::tempdir().unwrap();
        let config = sh_config(dir.path(), "echo boom >&2\nexit 3\n");
        let result = validate_with_json("v.sh", &serde_json::json!({}), &config).unwrap();
        assert!(!result.success);
        assert_eq!(result.validator, "v.sh");
        assert_eq!(result.results, None);
        assert_eq!(
            result.error,
            Some("R script failed (exit 3): boom".to_string())
        );
    }

    #[test]
    fn a_validator_that_answers_in_something_else_than_json_is_an_error() {
        let _serial = serial();
        let dir = tempfile::tempdir().unwrap();
        let config = sh_config(dir.path(), "echo not json\n");
        let error = validate_with_json("v.sh", &serde_json::json!({}), &config).unwrap_err();
        assert_eq!(
            error.to_string(),
            "Failed to parse R validator JSON: not json"
        );
    }

    #[test]
    fn an_rscript_that_cannot_start_is_named_with_the_validator() {
        let _serial = serial();
        let dir = tempfile::tempdir().unwrap();
        let mut config = sh_config(dir.path(), "");
        config.rscript_bin = dir.path().join("no-rscript");
        let error = validate_with_json("v.sh", &serde_json::json!({}), &config).unwrap_err();
        assert_eq!(error.to_string(), "Failed to execute R validator: v.sh");
    }

    #[test]
    fn r_is_available_when_rscript_prints_its_version_or_succeeds() {
        let _serial = serial();
        let dir = tempfile::tempdir().unwrap();
        let config = |body: &str, name: &str| RConfig {
            rscript_bin: script(dir.path(), name, body),
            ..RConfig::default()
        };
        // R prints its version on stderr, and a failing exit does not matter
        let printed = config(
            "echo 'R scripting front-end version 4.3.3' >&2\nexit 1",
            "a",
        );
        assert_eq!(
            check_r_available(&printed).unwrap(),
            "R scripting front-end version 4.3.3"
        );
        assert_eq!(check_r_available(&config("exit 0", "b")).unwrap(), "");
        let error = check_r_available(&config("exit 1", "c")).unwrap_err();
        assert_eq!(error.to_string(), "Rscript not available");
        let missing = RConfig {
            rscript_bin: dir.path().join("none"),
            ..RConfig::default()
        };
        let error = check_r_available(&missing).unwrap_err();
        assert_eq!(error.to_string(), "Failed to run Rscript --version");
    }
}
