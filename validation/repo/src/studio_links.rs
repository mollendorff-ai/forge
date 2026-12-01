//! The links of the documentation that open a model in Forge Studio by
//! carrying it after the `#` (ADR-080).
//!
//! Such a link holds a copy of a file, so it would go on opening the old
//! model after the file changed. The check decodes every file a link
//! carries, as Studio does (`studio/link.js`): `name=` names the next file,
//! `yaml=` is its text percent-encoded, `gzip=` its text gzipped in
//! base64url. Each file must be, to the byte, a file of `examples/` of the
//! same name.

use base64::Engine as _;
use std::io::Read as _;

/// The start of a link that carries a model
pub const STUDIO: &str = "https://forge.mollendorff.ai/#";

/// The fragments of the Markdown links in `doc` that carry a model: what
/// follows [`STUDIO`] up to the link's closing parenthesis.
#[must_use]
pub fn fragments(doc: &str) -> Vec<&str> {
    doc.split(&format!("]({STUDIO}"))
        .skip(1)
        .map(|rest| rest.split(')').next().unwrap_or_default())
        .collect()
}

/// A file a link carries: its name, `model.yaml` when the link names none,
/// and its text.
#[derive(Debug, PartialEq, Eq)]
pub struct Carried {
    pub name: String,
    pub text: String,
}

fn percent_decoded(value: &str, part: &str) -> Result<String, String> {
    percent_encoding::percent_decode_str(value)
        .decode_utf8()
        .map(std::borrow::Cow::into_owned)
        .map_err(|e| format!("its {part} is not UTF-8: {e}"))
}

fn gunzipped(value: &str) -> Result<String, String> {
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(value)
        .map_err(|e| format!("its gzip= part is not base64url: {e}"))?;
    let mut text = String::new();
    flate2::read::GzDecoder::new(bytes.as_slice())
        .read_to_string(&mut text)
        .map_err(|e| format!("its gzip= part does not unzip to text: {e}"))?;
    Ok(text)
}

/// The files a link's fragment carries, in order, or what is wrong with it.
///
/// # Errors
///
/// A part that is not `name=`, `yaml=` or `gzip=`, a name with no file
/// after it, a link with no file, and a part that does not decode.
pub fn carried(fragment: &str) -> Result<Vec<Carried>, String> {
    let mut files = Vec::new();
    let mut name = None;
    for part in fragment.split('&') {
        let (key, value) = part.split_once('=').unwrap_or((part, ""));
        let text = match key {
            "name" => {
                name = Some(percent_decoded(value, "name= part")?);
                continue;
            },
            "yaml" => percent_decoded(value, "yaml= part")?,
            "gzip" => gunzipped(value)?,
            _ => return Err(format!("it has a part '{key}', not name=, yaml= or gzip=")),
        };
        let name = name.take().unwrap_or_else(|| "model.yaml".to_string());
        files.push(Carried { name, text });
    }
    if let Some(name) = name {
        return Err(format!("it names {name} and carries no file after it"));
    }
    if files.is_empty() {
        return Err("it carries no file".to_string());
    }
    Ok(files)
}

/// What is wrong with the links of `doc` that carry a model, each naming
/// its file, against `examples`, the files of `examples/` as (path from
/// `examples/`, text).
#[must_use]
pub fn stale(doc: &str, examples: &[(String, String)]) -> Vec<String> {
    let mut wrong = Vec::new();
    for fragment in fragments(doc) {
        match carried(fragment) {
            Err(e) => wrong.push(format!("a Studio link cannot be read: {e}")),
            Ok(files) => {
                for file in files {
                    let same_name: Vec<&(String, String)> = examples
                        .iter()
                        .filter(|(path, _)| path.rsplit('/').next() == Some(file.name.as_str()))
                        .collect();
                    if same_name.is_empty() {
                        wrong.push(format!("{} is no file of examples/", file.name));
                    } else if !same_name.iter().any(|(_, text)| *text == file.text) {
                        wrong.push(format!(
                            "{} is not the file of examples/ it is named after: make the \
                             link again from it",
                            file.name
                        ));
                    }
                }
            },
        }
    }
    wrong
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guide::pages_in;
    use crate::{read, root};
    use std::io::Write as _;

    /// A file gzipped in base64url, as Files' Copy writes it
    fn gzip(text: &str) -> String {
        let mut zip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
        assert!(zip.write_all(text.as_bytes()).is_ok());
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(zip.finish().unwrap_or_default())
    }

    fn examples() -> Vec<(String, String)> {
        vec![
            ("a/one.yaml".to_string(), "x: 1\n".to_string()),
            ("b/two.yaml".to_string(), "y: 2\n".to_string()),
        ]
    }

    #[test]
    fn a_link_carries_its_files_in_order_named_or_not() {
        let fragment = format!("name=one.yaml&gzip={}&yaml=y%3A%202%0A", gzip("x: 1\n"));
        assert_eq!(
            carried(&fragment),
            Ok(vec![
                Carried {
                    name: "one.yaml".into(),
                    text: "x: 1\n".into()
                },
                Carried {
                    name: "model.yaml".into(),
                    text: "y: 2\n".into()
                },
            ])
        );
    }

    #[test]
    fn a_link_that_cannot_be_read_says_why() {
        for (fragment, why) in [
            ("tab=1", "a part 'tab'"),
            ("name=one.yaml", "carries no file after it"),
            ("", "a part ''"),
            ("gzip=not*base64", "not base64url"),
            ("gzip=bm90IGd6aXA", "does not unzip"),
            ("yaml=%FF", "yaml= part is not UTF-8"),
            ("name=%FF&yaml=x", "name= part is not UTF-8"),
        ] {
            let error = carried(fragment).err().unwrap_or_default();
            assert!(error.contains(why), "{fragment}: {error}");
        }
        let empty = carried("name=a.yaml&name=b.yaml").err().unwrap_or_default();
        assert!(empty.contains("names b.yaml"), "{empty}");
    }

    #[test]
    fn a_link_must_carry_the_example_it_is_named_after() {
        let good = format!(
            "[open]({STUDIO}name=one.yaml&gzip={}) and more",
            gzip("x: 1\n")
        );
        assert_eq!(stale(&good, &examples()), Vec::<String>::new());
        let old = format!("[open]({STUDIO}name=one.yaml&gzip={})", gzip("x: 0\n"));
        let wrong = stale(&old, &examples());
        assert!(wrong[0].contains("one.yaml is not the file"), "{wrong:?}");
        let unknown = stale(&format!("[a]({STUDIO}yaml=z%3A%203)"), &examples());
        assert_eq!(unknown, ["model.yaml is no file of examples/"]);
        let broken = stale(&format!("[a]({STUDIO}tab=1)"), &examples());
        assert!(
            broken[0].starts_with("a Studio link cannot be read"),
            "{broken:?}"
        );
        // A link that opens Studio without a model is not one of these
        assert_eq!(
            fragments("[Studio](https://forge.mollendorff.ai/?example=bagel)").len(),
            0
        );
    }

    /// The files of `examples/`, at any depth, as (path from `examples/`, text)
    fn example_files(dir: &std::path::Path, prefix: &str, out: &mut Vec<(String, String)>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
            if path.is_dir() {
                example_files(&path, &format!("{name}/"), out);
            } else {
                out.push((name, std::fs::read_to_string(&path).unwrap_or_default()));
            }
        }
    }

    #[test]
    fn every_studio_link_of_the_docs_carries_its_example_as_it_is() {
        let mut examples = Vec::new();
        example_files(&root().join("examples"), "", &mut examples);
        assert!(examples.len() > 50, "{}", examples.len());
        let mut pages = Vec::new();
        for folder in ["docs", "docs/guide", "examples/questions"] {
            pages.extend(pages_in(&root().join(folder), folder));
        }
        let mut links = 0;
        for page in pages {
            let doc = read(&page);
            links += fragments(&doc).len();
            assert_eq!(stale(&doc, &examples), Vec::<String>::new(), "{page}");
        }
        assert!(links >= 2, "{links}");
    }
}
