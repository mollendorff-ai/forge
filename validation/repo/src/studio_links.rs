//! The links of the documentation that open a model in Forge Studio by
//! carrying it after the `#` (ADR-080).
//!
//! Such a link holds a copy of a file, so it would go on opening the old
//! model after the file changed. The check reads every file a link carries
//! by the rules of Studio's own reader (`readLink` in `studio/link.js`):
//! `name=` names the next file, `yaml=` is its text percent-encoded, `gzip=`
//! its text gzipped in base64url. A link Studio would refuse fails, and each
//! file must be, to the byte, the one file of `examples/` of its name.

use base64::Engine as _;
use std::io::Read as _;

/// The start of a link that carries a model
pub const STUDIO: &str = "https://forge.mollendorff.ai/#";

/// The most text a link may carry, once decoded (`MOST` in `studio/link.js`)
pub const MOST: usize = 2_000_000;

const KEYS: [&str; 3] = ["name", "yaml", "gzip"];

/// The end of a Markdown link's destination, as `CommonMark` reads one not
/// in angle brackets: at a space, or at a `)` that closes no `(` of its own,
/// since `encodeURIComponent` leaves parentheses as they are.
fn destination(rest: &str) -> &str {
    let mut depth = 0_usize;
    for (at, c) in rest.char_indices() {
        match c {
            '(' => depth += 1,
            ')' if depth == 0 => return &rest[..at],
            ')' => depth -= 1,
            c if c.is_whitespace() => return &rest[..at],
            _ => {},
        }
    }
    rest
}

/// Whether a fragment carries a model at all (`isModelLink`): `#an-sim`, a
/// place in the page, does not.
fn is_model(fragment: &str) -> bool {
    fragment
        .split('&')
        .any(|part| KEYS.contains(&part.split('=').next().unwrap_or_default()))
}

/// The fragments of the Markdown links in `doc` that carry a model: what
/// follows [`STUDIO`] to the end of the link's destination.
#[must_use]
pub fn fragments(doc: &str) -> Vec<&str> {
    doc.split(&format!("]({STUDIO}"))
        .skip(1)
        .map(destination)
        .filter(|fragment| is_model(fragment))
        .collect()
}

/// A file a link carries: its name, `model.yaml` when the link names none,
/// and its text.
#[derive(Debug, PartialEq, Eq)]
pub struct Carried {
    pub name: String,
    pub text: String,
}

/// A part's text as `decodeURIComponent` decodes it, which refuses a `%`
/// not followed by two hexadecimal digits and bytes that are not UTF-8.
fn percent_decoded(value: &str, part: &str) -> Result<String, String> {
    let bytes = value.as_bytes();
    let escapes_whole = bytes.iter().enumerate().all(|(at, &b)| {
        b != b'%'
            || bytes
                .get(at + 1..at + 3)
                .is_some_and(|hex| hex.iter().all(u8::is_ascii_hexdigit))
    });
    let decoded = percent_encoding::percent_decode_str(value).decode_utf8();
    match decoded {
        Ok(text) if escapes_whole => Ok(text.into_owned()),
        _ => Err(format!("its {part} is not percent-encoded")),
    }
}

fn gunzipped(value: &str, room: usize) -> Result<String, String> {
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(value)
        .map_err(|e| format!("its gzip= part is not base64url: {e}"))?;
    let mut unzipped = Vec::new();
    // One byte past the room is enough to know the text is too large
    let read = flate2::read::GzDecoder::new(bytes.as_slice())
        .take(room as u64 + 1)
        .read_to_end(&mut unzipped);
    if read.is_err() {
        return Err("its gzip= part is not gzip".to_string());
    }
    String::from_utf8(unzipped).map_err(|_| "its text is not UTF-8".to_string())
}

/// Whether `name` is a YAML file's name with no folder (`FILE`)
fn yaml_file(name: &str) -> bool {
    let lower = name.to_lowercase();
    let stem = lower
        .strip_suffix(".yaml")
        .or_else(|| lower.strip_suffix(".yml"));
    stem.is_some_and(|stem| !stem.is_empty()) && !name.contains(['/', '\\'])
}

/// The files a link's fragment carries, in order, or what is wrong with it,
/// by the rules of `readLink`.
///
/// # Errors
///
/// A part that is not `name=`, `yaml=` or `gzip=`; a name that is not a
/// YAML file's, or with no file after it; two files of one name; a part
/// that does not decode; more than [`MOST`] bytes of text; no file.
pub fn carried(fragment: &str) -> Result<Vec<Carried>, String> {
    let mut files: Vec<Carried> = Vec::new();
    let mut name: Option<String> = None;
    let mut size = 0;
    for part in fragment.split('&').filter(|part| !part.is_empty()) {
        let (key, value) = part.split_once('=').unwrap_or((part, ""));
        if !KEYS.contains(&key) {
            return Err(format!(
                "it has \"{key}\", which Forge Studio does not read"
            ));
        }
        if key == "name" {
            if let Some(pending) = &name {
                return Err(format!("the name {pending} has no file after it"));
            }
            let named = percent_decoded(value, "name")?;
            if !yaml_file(&named) {
                return Err(format!("{named} is not the name of a YAML file"));
            }
            name = Some(named);
            continue;
        }
        let file = name.take().unwrap_or_else(|| "model.yaml".to_string());
        if files.iter().any(|f| f.name == file) {
            return Err(format!("it has two files named {file}"));
        }
        let text = if key == "yaml" {
            percent_decoded(value, "yaml= part")?
        } else {
            gunzipped(value, MOST - size)?
        };
        size += text.len();
        if size > MOST {
            return Err(format!("its text is more than {MOST} bytes"));
        }
        files.push(Carried { name: file, text });
    }
    if let Some(pending) = name {
        return Err(format!("the name {pending} has no file after it"));
    }
    if files.is_empty() {
        return Err("it has no file".to_string());
    }
    Ok(files)
}

/// What is wrong with the links of `doc` that carry a model, against
/// `examples`, the YAML files of `examples/` as (path from `examples/`,
/// text).
#[must_use]
pub fn stale(doc: &str, examples: &[(String, String)]) -> Vec<String> {
    let mut wrong = Vec::new();
    for fragment in fragments(doc) {
        let files = match carried(fragment) {
            Ok(files) => files,
            Err(e) => {
                wrong.push(format!("Forge Studio would not open a link: {e}"));
                continue;
            },
        };
        for file in files {
            let named: Vec<&(String, String)> = examples
                .iter()
                .filter(|(path, _)| path.rsplit('/').next() == Some(file.name.as_str()))
                .collect();
            match named.as_slice() {
                [] => wrong.push(format!("{} is no file of examples/", file.name)),
                [(_, text)] if *text == file.text => {},
                [(path, _)] => wrong.push(format!(
                    "{} is not examples/{path} as it is: make the link again from it",
                    file.name
                )),
                _ => wrong.push(format!(
                    "{} names {} files of examples/: link one whose name is its own",
                    file.name,
                    named.len()
                )),
            }
        }
    }
    wrong
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::root;
    use std::io::Write as _;
    use std::path::Path;

    /// A text gzipped in base64url, as Files' Copy writes it
    fn gzip(bytes: &[u8]) -> String {
        let mut zip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
        assert!(zip.write_all(bytes).is_ok());
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(zip.finish().unwrap_or_default())
    }

    fn examples() -> Vec<(String, String)> {
        vec![
            ("a/one.yaml".to_string(), "x: 1\n".to_string()),
            ("b/two.yaml".to_string(), "y: 2\n".to_string()),
            ("c/costs.yaml".to_string(), "z: 3\n".to_string()),
            ("d/costs.yaml".to_string(), "z: 3\n".to_string()),
        ]
    }

    #[test]
    fn a_link_carries_its_files_in_order_named_or_not() {
        let fragment = format!(
            "name=one.yaml&gzip={}&&yaml=y%3A%20(2)%0A&",
            gzip(b"x: 1\n")
        );
        assert_eq!(
            carried(&fragment),
            Ok(vec![
                Carried {
                    name: "one.yaml".into(),
                    text: "x: 1\n".into()
                },
                Carried {
                    name: "model.yaml".into(),
                    text: "y: (2)\n".into()
                },
            ])
        );
    }

    #[test]
    fn a_link_studio_would_refuse_says_why() {
        let large = gzip(&vec![b'x'; MOST + 10]);
        for (fragment, why) in [
            ("tab=1", "has \"tab\""),
            ("name", " is not the name of a YAML file"),
            ("name=one.yaml", "the name one.yaml has no file after it"),
            (
                "name=a.yaml&name=b.yaml&yaml=x",
                "the name a.yaml has no file",
            ),
            (
                "name=a%2Fb.yaml&yaml=x",
                "a/b.yaml is not the name of a YAML file",
            ),
            ("name=a.txt&yaml=x", "a.txt is not the name"),
            ("yaml=x&yaml=y", "two files named model.yaml"),
            ("", "it has no file"),
            ("&", "it has no file"),
            ("gzip=not*base64", "not base64url"),
            ("gzip=bm90IGd6aXA", "is not gzip"),
            ("yaml=%FF", "yaml= part is not percent-encoded"),
            ("yaml=x%zz", "yaml= part is not percent-encoded"),
            ("yaml=x%2", "yaml= part is not percent-encoded"),
            ("name=%FF&yaml=x", "name is not percent-encoded"),
        ] {
            let error = carried(fragment).err().unwrap_or_default();
            assert!(error.contains(why), "{fragment}: {error}");
        }
        let unzipped = carried(&format!("gzip={large}")).err().unwrap_or_default();
        assert!(unzipped.contains("more than 2000000 bytes"), "{unzipped}");
        let not_text = carried(&format!("gzip={}", gzip(&[0xFF])))
            .err()
            .unwrap_or_default();
        assert_eq!(not_text, "its text is not UTF-8");
        // Under the most in each file, over it together
        let half = "x".repeat(MOST / 2 + 1);
        let two = carried(&format!("name=a.yml&yaml={half}&name=B.YAML&yaml={half}"));
        assert!(two.err().unwrap_or_default().contains("more than"));
        assert!(yaml_file("B.YAML") && yaml_file("a.yml") && !yaml_file(".yaml"));
        assert!(!yaml_file("a\\b.yaml"));
    }

    #[test]
    fn a_link_ends_where_markdown_ends_its_destination() {
        let doc = format!(
            "[a]({STUDIO}yaml=f(x)) then (b) [c]({STUDIO}yaml=y \"title\") [d]({STUDIO}yaml=z"
        );
        assert_eq!(fragments(&doc), ["yaml=f(x)", "yaml=y", "yaml=z"]);
        // A place in the page, and Studio with no model, are not models
        let others =
            format!("[a]({STUDIO}an-sim) [b](https://forge.mollendorff.ai/?example=bagel)");
        assert_eq!(fragments(&others), Vec::<&str>::new());
    }

    #[test]
    fn a_link_must_carry_the_one_example_of_its_name_as_it_is() {
        let good = format!(
            "[open]({STUDIO}name=one.yaml&gzip={}) and more",
            gzip(b"x: 1\n")
        );
        assert_eq!(stale(&good, &examples()), Vec::<String>::new());
        let old = format!("[open]({STUDIO}name=one.yaml&gzip={})", gzip(b"x: 0\n"));
        assert_eq!(
            stale(&old, &examples()),
            ["one.yaml is not examples/a/one.yaml as it is: make the link again from it"]
        );
        let unknown = stale(&format!("[a]({STUDIO}yaml=z%3A%203)"), &examples());
        assert_eq!(unknown, ["model.yaml is no file of examples/"]);
        let twice = stale(
            &format!("[a]({STUDIO}name=costs.yaml&yaml=z%3A%203%0A)"),
            &examples(),
        );
        assert_eq!(
            twice,
            ["costs.yaml names 2 files of examples/: link one whose name is its own"]
        );
        let broken = stale(&format!("[a]({STUDIO}tab=1&yaml=x)"), &examples());
        assert_eq!(broken, ["Forge Studio would not open a link: it has \"tab\", which Forge Studio does not read"]);
    }

    /// The Markdown pages under `dir`, and its YAML files, each as (path
    /// from `dir`, text), at any depth
    fn walk(
        dir: &Path,
        prefix: &str,
        pages: &mut Vec<(String, String)>,
        yaml: &mut Vec<(String, String)>,
    ) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let at = format!("{prefix}{name}");
            let text = || std::fs::read_to_string(&path).unwrap_or_default();
            if path.is_dir() {
                walk(&path, &format!("{at}/"), pages, yaml);
            } else if crate::guide::has_extension(&name, "md") {
                pages.push((at, text()));
            } else if yaml_file(&name) {
                yaml.push((at, text()));
            }
        }
    }

    /// Every Markdown page of the repository, the docs, the examples' and
    /// the READMEs, at any depth
    #[test]
    fn every_studio_link_of_the_repository_carries_its_example_as_it_is() {
        let (mut ignored, mut examples) = (Vec::new(), Vec::new());
        walk(&root().join("examples"), "", &mut ignored, &mut examples);
        assert!(examples.len() > 50, "{}", examples.len());
        let mut pages = Vec::new();
        walk(&root().join("docs"), "docs/", &mut pages, &mut ignored);
        walk(
            &root().join("examples"),
            "examples/",
            &mut pages,
            &mut ignored,
        );
        for page in [
            "README.md",
            "studio/README.md",
            "skills/forge-modelling/SKILL.md",
        ] {
            pages.push((page.to_string(), crate::read(page)));
        }
        assert!(pages.len() > 100, "{}", pages.len());
        let links: usize = pages.iter().map(|(_, doc)| fragments(doc).len()).sum();
        assert!(links >= 2, "{links}");
        for (page, doc) in &pages {
            assert_eq!(stale(doc, &examples), Vec::<String>::new(), "{page}");
        }
    }
}
