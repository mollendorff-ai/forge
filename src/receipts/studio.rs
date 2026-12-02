//! A write-up's link that opens a model in Forge Studio (ADR-085, question 5).
//!
//! It is in ADR-080's form: the model and each file it includes after the
//! `#`, each as `name=` and its text gzipped in base64url, as Studio writes
//! one. No server sees the model.

use base64::Engine as _;
use std::cell::RefCell;
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};

/// Studio's address; a link that starts with it carries a model.
pub const STUDIO: &str = "https://forge.mollendorff.ai/#";

/// The most text a link may carry, once decoded (`MOST` in `studio/link.js`)
const MOST: usize = 2_000_000;

/// The files a link to `model` carries, by the names Studio opens them by:
/// the model first, then each file it includes, directly or through another.
///
/// # Errors
///
/// Returns why when a file cannot be read, or when an included file is in
/// another folder: Studio opens files by name alone.
pub fn files(model: &Path) -> Result<Vec<(String, String)>, String> {
    let folder = model.with_file_name("");
    let seen = RefCell::new(Vec::new());
    // Each file the parser would open, in order; refusing none
    let _ = crate::parser::check_included_files(model, &|path| {
        seen.borrow_mut().push(path.to_path_buf());
        Ok(())
    });
    let mut paths: Vec<PathBuf> = vec![model.to_path_buf()];
    for path in seen.into_inner() {
        if !paths.contains(&path) {
            paths.push(path);
        }
    }
    paths
        .iter()
        .map(|path| {
            let name = path
                .strip_prefix(&folder)
                .ok()
                .filter(|name| name.components().count() == 1)
                .map(|name| name.to_string_lossy().to_string())
                .ok_or_else(|| {
                    format!(
                        "{} is not in the model's folder, and a Studio link carries files by name alone",
                        path.display()
                    )
                })?;
            let text = std::fs::read_to_string(path)
                .map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
            Ok((name, text))
        })
        .collect()
}

/// The link that carries `files`, the model first, in Markdown.
#[must_use]
pub fn markdown_link(files: &[(String, String)]) -> String {
    let fragment: Vec<String> = files
        .iter()
        .flat_map(|(name, text)| {
            [
                format!("name={}", component(name)),
                format!("gzip={}", gzipped(text)),
            ]
        })
        .collect();
    let main = files.first().map_or("", |(name, _)| name.as_str());
    format!(
        "[Open {main} in Forge Studio]({STUDIO}{})",
        fragment.join("&")
    )
}

/// `text` as `encodeURIComponent` writes it.
fn component(text: &str) -> String {
    const KEEP: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC
        .remove(b'-')
        .remove(b'_')
        .remove(b'.')
        .remove(b'!')
        .remove(b'~')
        .remove(b'*')
        .remove(b'\'')
        .remove(b'(')
        .remove(b')');
    percent_encoding::utf8_percent_encode(text, KEEP).to_string()
}

/// `text` gzipped, in base64url without padding.
fn gzipped(text: &str) -> String {
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    // Writing to a Vec cannot fail
    let _ = gz.write_all(text.as_bytes());
    let bytes = gz.finish().unwrap_or_default();
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

/// The files a link's fragment (what follows the `#`) carries, read as
/// Studio reads them: `name=` names the next file, `gzip=` is its text
/// gzipped in base64url and `yaml=` its text percent-encoded.
///
/// # Errors
///
/// Returns why Studio would refuse the link.
pub fn carried(fragment: &str) -> Result<Vec<(String, String)>, String> {
    let mut files = Vec::new();
    let mut name: Option<String> = None;
    let mut size = 0;
    for part in fragment.split('&').filter(|p| !p.is_empty()) {
        let (key, value) = part.split_once('=').unwrap_or((part, ""));
        let text = match key {
            "name" => {
                name = Some(decoded(value)?);
                continue;
            },
            "yaml" => decoded(value)?,
            "gzip" => gunzipped(value, MOST - size)?,
            _ => {
                return Err(format!(
                    "it has \"{key}\", which Forge Studio does not read"
                ))
            },
        };
        size += text.len();
        files.push((
            name.take().unwrap_or_else(|| "model.yaml".to_string()),
            text,
        ));
    }
    Ok(files)
}

fn decoded(value: &str) -> Result<String, String> {
    percent_encoding::percent_decode_str(value)
        .decode_utf8()
        .map(std::borrow::Cow::into_owned)
        .map_err(|_| format!("'{value}' is not UTF-8 once its %-escapes are read"))
}

fn gunzipped(value: &str, room: usize) -> Result<String, String> {
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(value)
        .map_err(|e| format!("its gzip= part is not base64url: {e}"))?;
    let mut text = String::new();
    flate2::read::GzDecoder::new(bytes.as_slice())
        .take(u64::try_from(room).unwrap_or(u64::MAX) + 1)
        .read_to_string(&mut text)
        .map_err(|e| format!("its gzip= part is not gzipped text: {e}"))?;
    if text.len() > room {
        return Err(format!("it carries more than {MOST} bytes of text"));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bagel() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/bagel/bagel.yaml")
    }

    #[test]
    fn a_link_carries_the_model_and_the_files_it_includes() {
        let files = files(&bagel()).unwrap_or_default();
        let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["bagel.yaml", "costs.yaml"]);
        let link = markdown_link(&files);
        assert!(link.starts_with("[Open bagel.yaml in Forge Studio](https://forge.mollendorff.ai/#name=bagel.yaml&gzip="), "{link}");
        let fragment = link
            .trim_end_matches(')')
            .split_once('#')
            .map_or("", |(_, f)| f);
        assert_eq!(carried(fragment), Ok(files));
    }

    #[test]
    fn a_name_is_written_as_encode_uri_component_writes_it() {
        assert_eq!(component("my model (2).yaml"), "my%20model%20(2).yaml");
        assert_eq!(component("假设.yaml"), "%E5%81%87%E8%AE%BE.yaml");
    }

    #[test]
    fn a_link_studio_would_refuse_says_why() {
        assert!(carried("name=a.yaml&gzip=AAAA")
            .is_err_and(|e| e.starts_with("its gzip= part is not gzipped text")));
        assert!(carried("seed=1").is_err_and(|e| e.contains("\"seed\"")));
        assert!(
            carried("gzip=***").is_err_and(|e| e.starts_with("its gzip= part is not base64url"))
        );
        assert!(carried("name=%FF").is_err_and(|e| e.contains("not UTF-8")));
        assert!(carried("yaml=%FF").is_err_and(|e| e.contains("not UTF-8")));
        assert_eq!(
            carried("yaml=a%3A%201&name=b.yaml&yaml=b"),
            Ok(vec![
                ("model.yaml".to_string(), "a: 1".to_string()),
                ("b.yaml".to_string(), "b".to_string())
            ])
        );
        let big = gzipped(&"x".repeat(MOST + 1));
        assert!(
            carried(&format!("gzip={big}")).is_err_and(|e| e.starts_with("it carries more than"))
        );
    }

    #[test]
    fn an_included_file_in_another_folder_or_missing_is_refused() {
        let dir = tempfile::tempdir().expect("temp dir");
        let model = dir.path().join("m.yaml");
        std::fs::write(&model, "_forge_version: \"5.1.0\"\n_includes:\n  - file: sub/c.yaml\n    as: c\nplan:\n  x: 1\n").expect("written");
        std::fs::create_dir(dir.path().join("sub")).expect("folder");
        std::fs::write(
            dir.path().join("sub/c.yaml"),
            "_forge_version: \"5.1.0\"\nc:\n  y: 2\n",
        )
        .expect("written");
        assert!(files(&model).is_err_and(|e| e.contains("is not in the model's folder")));
        assert!(files(&dir.path().join("gone.yaml")).is_err_and(|e| e.starts_with("Cannot read ")));
    }
}
