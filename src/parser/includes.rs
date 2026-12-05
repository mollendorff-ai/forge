//! Include file resolution for Forge models (v4.0)
//!
//! Handles parsing and resolution of _includes sections for cross-file references.

use crate::error::{ForgeError, ForgeResult};
use crate::types::{Include, ParsedModel, ResolvedInclude};
use std::collections::{HashMap, HashSet};
use std::hash::BuildHasher;
use std::path::{Component, Path, PathBuf};
use yaml_serde::Value;

use super::model::parse_v1_model;

/// Where the files a model includes come from (ADR-055): the file system for
/// the command line, a map of texts for a model held in memory.
pub(super) trait IncludeSource {
    /// Whether the file at `path` exists.
    fn exists(&self, path: &Path) -> bool;
    /// The text of the file at `path`.
    fn read(&self, path: &Path) -> ForgeResult<String>;
    /// The one name of the file at `path`, for finding circular includes.
    fn identity(&self, path: &Path) -> PathBuf;
}

/// Included files read from the file system.
pub(super) struct FileSource;

impl IncludeSource for FileSource {
    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn read(&self, path: &Path) -> ForgeResult<String> {
        super::memory::read_from_disk(path)
    }

    fn identity(&self, path: &Path) -> PathBuf {
        path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
    }
}

/// Included files read from the file system, each path first given to
/// `check` (`forge mcp --root`): a path it refuses is not opened, and the
/// first refusal is kept to report.
pub(super) struct CheckedFileSource<'a> {
    pub(super) check: &'a dyn Fn(&Path) -> Result<(), String>,
    pub(super) refused: std::cell::RefCell<Option<String>>,
}

impl IncludeSource for CheckedFileSource<'_> {
    fn exists(&self, path: &Path) -> bool {
        match (self.check)(path) {
            Ok(()) => path.exists(),
            Err(e) => {
                self.refused.borrow_mut().get_or_insert(e);
                false
            },
        }
    }

    fn read(&self, path: &Path) -> ForgeResult<String> {
        (self.check)(path).map_err(ForgeError::Validation)?;
        FileSource.read(path)
    }

    fn identity(&self, path: &Path) -> PathBuf {
        FileSource.identity(path)
    }
}

/// Included files held in memory, by the path written in `_includes`
/// relative to the main model (`costs.yaml`, `data/costs.yaml`).
pub(super) struct MemorySource<'a, S: BuildHasher> {
    pub(super) files: &'a HashMap<String, String, S>,
}

impl<S: BuildHasher> IncludeSource for MemorySource<'_, S> {
    fn exists(&self, path: &Path) -> bool {
        self.files.contains_key(&normalize(path))
    }

    fn read(&self, path: &Path) -> ForgeResult<String> {
        self.files.get(&normalize(path)).cloned().ok_or_else(|| {
            ForgeError::Parse(format!("Included file not found: {}", path.display()))
        })
    }

    fn identity(&self, path: &Path) -> PathBuf {
        PathBuf::from(normalize(path))
    }
}

/// A relative path without `.` and `..`, its parts joined with `/`
/// (`./a/../costs.yaml` is `costs.yaml`).
pub fn normalize(path: &Path) -> String {
    let mut parts: Vec<String> = Vec::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
            Component::ParentDir => {
                parts.pop();
            },
            Component::CurDir | Component::RootDir | Component::Prefix(_) => {},
        }
    }
    parts.join("/")
}

/// Resolve all includes in a model, loading and parsing referenced files.
///
/// Detects circular dependencies: `visited` is the chain of files being
/// read, each taken off once its includes are, so a file two includes reach
/// is read twice and is no cycle.
///
/// # Errors
///
/// Returns an error if an included file is not found, contains invalid YAML,
/// or creates a circular dependency.
pub fn resolve_includes<S: BuildHasher>(
    model: &mut ParsedModel,
    base_path: &Path,
    visited: &mut HashSet<PathBuf, S>,
) -> ForgeResult<()> {
    resolve_includes_from(&FileSource, model, base_path, visited)
}

/// The most included files one model reads, counting a file once for each
/// include that reaches it. A file included under several names, at several
/// depths, is read for each, and so many times over (k names at each of L
/// levels is k^L reads): a model read by `forge mcp`, `forge serve` or
/// Studio is refused before that fills the memory.
const MAX_INCLUDE_READS: usize = 1_000;

/// [`resolve_includes`], with the included files read from `source`.
pub(super) fn resolve_includes_from<S: BuildHasher>(
    source: &dyn IncludeSource,
    model: &mut ParsedModel,
    base_path: &Path,
    visited: &mut HashSet<PathBuf, S>,
) -> ForgeResult<()> {
    resolve_on_chain(source, model, base_path, visited, &mut 0)
}

/// [`resolve_includes_from`], with `reads` the included files read so far.
fn resolve_on_chain<S: BuildHasher>(
    source: &dyn IncludeSource,
    model: &mut ParsedModel,
    base_path: &Path,
    visited: &mut HashSet<PathBuf, S>,
    reads: &mut usize,
) -> ForgeResult<()> {
    let base_dir = base_path.parent().unwrap_or_else(|| Path::new("."));

    // A cycle is a file that includes, through its includes, itself: one on
    // the chain being read. A file two includes reach is no cycle
    let canonical = source.identity(base_path);
    if visited.contains(&canonical) {
        return Err(ForgeError::Parse(format!(
            "Circular dependency detected: {} is already included",
            base_path.display()
        )));
    }
    visited.insert(canonical.clone());
    let resolved = resolve_each_include(source, model, base_dir, visited, reads);
    visited.remove(&canonical);
    resolved
}

/// Read each include of `model`, and theirs, while `visited` holds the chain
/// that reached it.
fn resolve_each_include<S: BuildHasher>(
    source: &dyn IncludeSource,
    model: &mut ParsedModel,
    base_dir: &Path,
    visited: &mut HashSet<PathBuf, S>,
    reads: &mut usize,
) -> ForgeResult<()> {
    // One namespace reads one file: a second would replace the first. The
    // same file named again (in each document of a file, or spelt another
    // way) is the same include
    let mut named: std::collections::HashMap<&str, (PathBuf, &str)> =
        std::collections::HashMap::new();
    for include in &model.includes {
        let identity = source.identity(&base_dir.join(&include.file));
        match named.get(include.namespace.as_str()) {
            Some((first, _)) if *first == identity => {},
            Some((_, first)) => {
                return Err(ForgeError::Parse(format!(
                    "Include namespace '{}' names two files, '{first}' and '{}'. Each `as` \
                     names one included file: give the other its own",
                    include.namespace, include.file
                )))
            },
            None => {
                named.insert(&include.namespace, (identity, &include.file));
            },
        }
    }

    // Process each include
    for include in model.includes.clone() {
        // Named again: the same file, already read
        if model.resolved_includes.contains_key(&include.namespace) {
            continue;
        }
        *reads += 1;
        if *reads > MAX_INCLUDE_READS {
            return Err(ForgeError::Parse(format!(
                "The model reads more than {MAX_INCLUDE_READS} included files, counting a \
                 file once for each include that reaches it (at '{}'): include a shared \
                 file under one name",
                include.file
            )));
        }
        let include_path = base_dir.join(&include.file);

        if !source.exists(&include_path) {
            return Err(ForgeError::Parse(format!(
                "Included file not found: {} (referenced as '{}')",
                include_path.display(),
                include.file
            )));
        }

        // Parse the included file
        let content = source.read(&include_path)?;
        let yaml: Value = super::read_yaml(&content)?;
        let mut included_model = parse_v1_model(&yaml)?;
        // A decision is made on the main model's simulation (ADR-083)
        if included_model.decision.is_some() {
            return Err(ForgeError::Parse(format!(
                "'{}' has a `decision:`, and a decision belongs to the model that is \
                 simulated, not to a file it includes (ADR-083)",
                include.file
            )));
        }

        // Recursively resolve includes in the included file
        if !included_model.includes.is_empty() {
            resolve_on_chain(source, &mut included_model, &include_path, visited, reads)?;
        }

        // Store resolved include
        let resolved = ResolvedInclude {
            include: include.clone(),
            resolved_path: source.identity(&include_path),
            model: included_model,
        };
        model.resolved_includes.insert(include.namespace, resolved);
    }

    Ok(())
}

/// Parse _includes section from YAML (v4.0 cross-file references)
///
/// Expected format:
/// ```yaml
/// _includes:
///   - file: "data_sources.yaml"
///     as: "sources"
///   - file: "pricing.yaml"
///     as: "pricing"
/// ```
///
/// # Errors
///
/// Returns an error if an include entry is missing required `file` or `as` fields,
/// or is not a valid mapping.
pub fn parse_includes(includes_seq: &[Value], model: &mut ParsedModel) -> ForgeResult<()> {
    for include_val in includes_seq {
        if let Value::Mapping(include_map) = include_val {
            // Extract 'file' field (required)
            let file = include_map
                .get("file")
                .and_then(|v| v.as_str())
                .ok_or_else(|| ForgeError::Parse("Include must have a 'file' field".to_string()))?
                .to_string();

            // Extract 'as' field (required - the namespace alias)
            let namespace = include_map
                .get("as")
                .and_then(|v| v.as_str())
                .ok_or_else(|| {
                    ForgeError::Parse(format!(
                        "Include '{file}' must have an 'as' field for the namespace"
                    ))
                })?
                .to_string();

            model.add_include(Include::new(file, namespace));
        } else {
            return Err(ForgeError::Parse(
                "Each include must be a mapping with 'file' and 'as' fields".to_string(),
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::{NamedTempFile, TempDir};

    #[test]
    fn test_parse_includes_section() {
        let temp_dir = TempDir::new().unwrap();

        let included_path = temp_dir.path().join("external.yaml");
        std::fs::write(
            &included_path,
            r#"
_forge_version: "5.0.0"
ext_data:
  values: [10, 20, 30]
"#,
        )
        .unwrap();

        let main_content = r#"
_forge_version: "5.0.0"
_includes:
  - file: "external.yaml"
    as: "ext"
main_data:
  values: [1, 2, 3]
"#
        .to_string();

        let main_path = temp_dir.path().join("main.yaml");
        std::fs::write(&main_path, main_content).unwrap();

        let content = std::fs::read_to_string(&main_path).unwrap();
        let yaml: Value = yaml_serde::from_str(&content).unwrap();
        let mut model = parse_v1_model(&yaml).unwrap();

        resolve_includes(&mut model, &main_path, &mut HashSet::new()).unwrap();

        assert!(model.tables.contains_key("main_data"));
        assert!(model.resolved_includes.contains_key("ext"));
    }

    #[test]
    fn test_parse_includes_missing_file() {
        let yaml_content = r#"
_forge_version: "5.0.0"
_includes:
  - file: "nonexistent.yaml"
    as: "ext"
data:
  values: [1, 2, 3]
"#;

        let mut temp_file = NamedTempFile::new().unwrap();
        temp_file.write_all(yaml_content.as_bytes()).unwrap();

        let content = std::fs::read_to_string(temp_file.path()).unwrap();
        let yaml: Value = yaml_serde::from_str(&content).unwrap();
        let mut model = parse_v1_model(&yaml).unwrap();

        let result = resolve_includes(&mut model, temp_file.path(), &mut HashSet::new());
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().to_string(),
            format!(
                "Parse error: Included file not found: {} (referenced as 'nonexistent.yaml')",
                temp_file
                    .path()
                    .parent()
                    .unwrap()
                    .join("nonexistent.yaml")
                    .display()
            )
        );
    }

    #[test]
    fn test_parse_includes_missing_as_field() {
        let yaml_content = r#"
_forge_version: "5.0.0"
_includes:
  - file: "external.yaml"
data:
  values: [1, 2, 3]
"#;

        let yaml: Value = yaml_serde::from_str(yaml_content).unwrap();

        let includes_seq = yaml["_includes"].as_sequence().unwrap();
        let mut model = ParsedModel::new();
        let result = parse_includes(includes_seq, &mut model);
        assert_eq!(
            result.unwrap_err().to_string(),
            "Parse error: Include 'external.yaml' must have an 'as' field for the namespace"
        );
    }

    #[test]
    fn test_parse_includes_invalid_format() {
        let yaml_content = r#"
_forge_version: "5.0.0"
_includes:
  - "just a string, not a mapping"
data:
  values: [1, 2, 3]
"#;

        let yaml: Value = yaml_serde::from_str(yaml_content).unwrap();

        let includes_seq = yaml["_includes"].as_sequence().unwrap();
        let mut model = ParsedModel::new();
        let result = parse_includes(includes_seq, &mut model);
        assert_eq!(
            result.unwrap_err().to_string(),
            "Parse error: Each include must be a mapping with 'file' and 'as' fields"
        );
    }

    #[test]
    fn a_file_missing_from_memory_is_named() {
        let files: HashMap<String, String> = HashMap::new();
        let source = MemorySource { files: &files };
        assert_eq!(
            source
                .read(Path::new("costs.yaml"))
                .unwrap_err()
                .to_string(),
            "Parse error: Included file not found: costs.yaml"
        );
    }

    fn model_of(text: &str) -> ParsedModel {
        let versioned = format!("_forge_version: \"5.0.0\"\n{text}");
        parse_v1_model(&yaml_serde::from_str::<Value>(&versioned).unwrap()).unwrap()
    }

    /// Two includes `as` one name are refused, not the first replaced by
    /// the second, in one document or across a file's documents
    #[test]
    fn one_namespace_cannot_be_two_files() {
        let dir = TempDir::new().unwrap();
        for (name, n) in [("a.yaml", 1), ("b.yaml", 2)] {
            std::fs::write(
                dir.path().join(name),
                format!("_forge_version: \"5.1.0\"\nn: {n}\n"),
            )
            .unwrap();
        }
        let expected = "Parse error: Include namespace 'x' names two files, 'a.yaml' and \
                        'b.yaml'. Each `as` names one included file: give the other its own";
        let main = dir.path().join("main.yaml");
        let one = "_forge_version: \"5.1.0\"\n_includes:\n  - file: a.yaml\n    as: x\n  \
                   - file: b.yaml\n    as: x\nout:\n  value: 0\n  formula: \"=@x.n\"\n";
        std::fs::write(&main, one).unwrap();
        let err = crate::parser::parse_model(&main).unwrap_err().to_string();
        assert_eq!(err, expected);
        let two = "---\n_forge_version: \"5.1.0\"\n_includes:\n  - file: a.yaml\n    as: x\n\
                   ---\n_forge_version: \"5.1.0\"\n_includes:\n  - file: b.yaml\n    as: x\n";
        std::fs::write(&main, two).unwrap();
        let err = crate::parser::parse_model(&main).unwrap_err().to_string();
        assert_eq!(err, expected);
        // The same file, named in each document and spelt two ways, is one
        let same = "---\n_forge_version: \"5.1.0\"\n_includes:\n  - file: a.yaml\n    as: x\n\
                    ---\n_forge_version: \"5.1.0\"\n_includes:\n  - file: ./a.yaml\n    as: x\n\
                    out:\n  value: 0\n  formula: \"=@x.n\"\n";
        std::fs::write(&main, same).unwrap();
        let model = crate::parser::parse_model(&main).unwrap();
        assert_eq!(model.resolved_includes.len(), 1);
    }

    #[test]
    fn an_include_without_a_file_is_refused() {
        let yaml: Value = yaml_serde::from_str("_includes:\n  - as: costs\n").unwrap();
        let seq = yaml["_includes"].as_sequence().unwrap();
        assert_eq!(
            parse_includes(seq, &mut ParsedModel::new())
                .unwrap_err()
                .to_string(),
            "Parse error: Include must have a 'file' field"
        );
    }

    #[test]
    fn an_include_that_cannot_be_read_or_parsed_says_why() {
        let dir = TempDir::new().unwrap();
        // A folder exists, and cannot be read as a file
        std::fs::create_dir(dir.path().join("folder")).unwrap();
        let text = "_includes:\n  - file: folder\n    as: f\n";
        let err = resolve_includes(
            &mut model_of(text),
            &dir.path().join("main.yaml"),
            &mut HashSet::new(),
        )
        .unwrap_err();
        assert_eq!(
            err.to_string(),
            format!(
                "IO error: {}: Is a directory (os error 21)",
                dir.path().join("folder").display()
            )
        );

        // A file that is not a model
        std::fs::write(
            dir.path().join("bad.yaml"),
            "_forge_version: \"5.0.0\"\n1:\n  value: 5\n",
        )
        .unwrap();
        let text = "_includes:\n  - file: bad.yaml\n    as: b\n";
        let err = resolve_includes(
            &mut model_of(text),
            &dir.path().join("main.yaml"),
            &mut HashSet::new(),
        )
        .unwrap_err();
        assert_eq!(err.to_string(), "Parse error: Table name must be a string");
    }

    #[test]
    fn a_checked_source_reads_only_what_its_check_allows() {
        let check = |path: &Path| {
            if path.ends_with("secret.yaml") {
                Err("outside the folder".to_string())
            } else {
                Ok(())
            }
        };
        let source = CheckedFileSource {
            check: &check,
            refused: std::cell::RefCell::new(None),
        };
        assert_eq!(
            source
                .read(Path::new("secret.yaml"))
                .unwrap_err()
                .to_string(),
            "Validation error: outside the folder"
        );
        assert!(!source.exists(Path::new("secret.yaml")));
        assert!(!source.exists(Path::new("absent.yaml")));
        assert_eq!(
            source.refused.borrow().as_deref(),
            Some("outside the folder")
        );
    }

    /// A file included under two names at each of ten levels is 2,046
    /// reads: refused at the 1,001st, not read to the end
    #[test]
    fn a_model_that_reads_too_many_includes_is_refused() {
        let mut files: HashMap<String, String> = (0..10)
            .map(|level| {
                let next = level + 1;
                (
                    format!("f{level}.yaml"),
                    format!(
                        "_forge_version: \"5.0.0\"\n_includes:\n  - file: f{next}.yaml\n    \
                         as: a\n  - file: f{next}.yaml\n    as: b\n"
                    ),
                )
            })
            .collect();
        files.insert(
            "f10.yaml".to_string(),
            "_forge_version: \"5.1.0\"\nn: 1\n".to_string(),
        );
        let mut model = model_of(&files["f0.yaml"].replace("_forge_version: \"5.0.0\"\n", ""));
        let error = resolve_includes_from(
            &MemorySource { files: &files },
            &mut model,
            Path::new("f0.yaml"),
            &mut HashSet::new(),
        )
        .unwrap_err()
        .to_string();
        assert_eq!(
            error,
            "Parse error: The model reads more than 1000 included files, counting a file once \
             for each include that reaches it (at 'f10.yaml'): include a shared file under one \
             name"
        );
    }

    #[test]
    fn a_model_with_no_folder_includes_from_the_current_one() {
        let files = HashMap::from([(
            "costs.yaml".to_string(),
            "_forge_version: \"5.0.0\"\nt:\n  x: [1]\n".to_string(),
        )]);
        let text = "_includes:\n  - file: costs.yaml\n    as: costs\n";
        let mut model = model_of(text);
        resolve_includes_from(
            &MemorySource { files: &files },
            &mut model,
            Path::new(""),
            &mut HashSet::new(),
        )
        .unwrap();
        assert_eq!(
            model.resolved_includes.keys().collect::<Vec<_>>(),
            ["costs"]
        );
    }
}
