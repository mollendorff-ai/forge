//! The receipts of a write-up: each Markdown link to a model with a result
//! after the `#` (ADR-085, question 1). Markdown's own rules, read by
//! pulldown-cmark, decide what is a link, so a link in a code span or a
//! fenced block is text.

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use std::ops::Range;

/// A link that names a model's result, as the write-up has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// The line it is on, from 1
    pub line: usize,
    /// Its destination as written (`bagel.yaml?scenario=rainy_year#year.profit`)
    pub destination: String,
    /// Its text, the number a reader sees
    pub text: String,
    /// Where its text is in the write-up, `None` when it is not one piece of
    /// plain text (a number in bold, a code span)
    pub text_at: Option<Range<usize>>,
    /// What it names, or why it names nothing
    pub names: Result<Named, String>,
}

/// A link that opens a model in Forge Studio, as the write-up has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Studio {
    /// The line it is on, from 1
    pub line: usize,
    /// Where the whole link is in the write-up
    pub at: Range<usize>,
    /// What follows Studio's `#`
    pub fragment: String,
}

/// Every link of `markdown` to Forge Studio that carries a model.
#[must_use]
pub fn studio_links(markdown: &str) -> Vec<Studio> {
    Parser::new_ext(markdown, Options::empty())
        .into_offset_iter()
        .filter_map(|(event, at)| match event {
            Event::Start(Tag::Link { dest_url, .. }) => dest_url
                .strip_prefix(super::studio::STUDIO)
                .map(|fragment| Studio {
                    line: markdown[..at.start].matches('\n').count() + 1,
                    at,
                    fragment: fragment.to_string(),
                }),
            _ => None,
        })
        .collect()
}

/// A result of a model, under a scenario or at plan.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Named {
    /// The model's path, as written (read from the write-up's folder)
    pub model: String,
    pub scenario: Option<String>,
    pub plan: bool,
    /// The result's name, as `expect:` takes it
    pub result: String,
}

/// A link being read: its destination, the events of its text and where it
/// starts.
type Open<'a> = (String, Vec<(Event<'a>, Range<usize>)>, usize);

/// Every receipt of `markdown`, in the order they come.
#[must_use]
pub fn receipts(markdown: &str) -> Vec<Link> {
    let mut found = Vec::new();
    let mut open: Option<Open<'_>> = None;
    for (event, at) in Parser::new_ext(markdown, Options::empty()).into_offset_iter() {
        match event {
            Event::Start(Tag::Link { dest_url, .. }) => {
                open = Some((dest_url.to_string(), Vec::new(), at.start));
            },
            Event::End(TagEnd::Link) => {
                found.extend(open.take().and_then(|(destination, inside, start)| {
                    receipt(markdown, destination, &inside, start)
                }));
            },
            other => {
                if let Some((_, inside, _)) = open.as_mut() {
                    inside.push((other, at));
                }
            },
        }
    }
    found
}

/// The link to `destination` with `inside` as its text, if it is a receipt.
fn receipt(
    markdown: &str,
    destination: String,
    inside: &[(Event<'_>, Range<usize>)],
    start: usize,
) -> Option<Link> {
    let names = named(&destination)?;
    let plain = inside.iter().all(|(e, _)| matches!(e, Event::Text(_)));
    let whole = match (inside.first(), inside.last()) {
        (Some((_, first)), Some((_, last))) => first.start..last.end,
        _ => start..start,
    };
    let text = markdown[whole.clone()].to_string();
    let text_at = (plain && !whole.is_empty()).then_some(whole);
    Some(Link {
        line: markdown[..start].matches('\n').count() + 1,
        destination,
        text,
        text_at,
        names,
    })
}

/// What a link's destination names: `None` when it is not a receipt (no
/// `#`, not a model, or an address on the web), and the reason when it is
/// one that names nothing Forge can find.
fn named(destination: &str) -> Option<Result<Named, String>> {
    let (path_and_query, result) = destination.split_once('#')?;
    let (path, query) = path_and_query
        .split_once('?')
        .unwrap_or((path_and_query, ""));
    let is_model = std::path::Path::new(path)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("yaml") || e.eq_ignore_ascii_case("yml"));
    // An address on the web, `https://` or `//host/`, is not a file Forge reads
    if !is_model || path.contains("://") || path.starts_with("//") {
        return None;
    }
    Some(decoded(path, query, result))
}

/// What a receipt's path, query and result name, each %-decoded as a
/// Markdown editor writes a space or a letter outside ASCII (`my%20model.yaml`).
fn decoded(path: &str, query: &str, result: &str) -> Result<Named, String> {
    let decode = |text: &str| {
        percent_encoding::percent_decode_str(text)
            .decode_utf8()
            .map(std::borrow::Cow::into_owned)
            .map_err(|_| format!("'{text}' is not UTF-8 once its %-escapes are read"))
    };
    if result.is_empty() {
        return Err("it names no result after the #".to_string());
    }
    let mut named = Named {
        model: decode(path)?,
        scenario: None,
        plan: false,
        result: decode(result)?,
    };
    for part in query.split('&').filter(|p| !p.is_empty()) {
        match part.split_once('=') {
            None if part == "plan" => named.plan = true,
            Some(("scenario", name)) if !name.is_empty() => named.scenario = Some(decode(name)?),
            Some(("run", _)) => {
                return Err(
                    "?run= is not read yet: a receipt names a result of the model, under a scenario or at plan (ADR-085)".to_string(),
                )
            },
            _ => {
                return Err(format!(
                    "'{part}' is not read: a receipt takes ?scenario=<name>, ?plan, or both"
                ))
            },
        }
    }
    Ok(named)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named_ok(model: &str, scenario: Option<&str>, plan: bool, result: &str) -> Named {
        Named {
            model: model.to_string(),
            scenario: scenario.map(str::to_string),
            plan,
            result: result.to_string(),
        }
    }

    #[test]
    fn inline_and_reference_links_are_receipts() {
        let text = "The shop makes [786.32](bagel.yaml#year.profit) a year,\n\
                    and [-71,197](bagel.yaml?scenario=rainy_year#year.profit) in rain.\n\
                    Its margin is [0.2%][margin].\n\n[margin]: bagel.yaml#year.margin\n";
        let found = receipts(text);
        assert_eq!(found.len(), 3);
        assert_eq!(found[0].line, 1);
        assert_eq!(found[0].text, "786.32");
        assert_eq!(
            found[0].names,
            Ok(named_ok("bagel.yaml", None, false, "year.profit"))
        );
        assert_eq!(found[1].line, 2);
        assert_eq!(found[1].text, "-71,197");
        assert_eq!(
            found[1].names,
            Ok(named_ok(
                "bagel.yaml",
                Some("rainy_year"),
                false,
                "year.profit"
            ))
        );
        assert_eq!(found[2].line, 3);
        assert_eq!(
            found[2].names,
            Ok(named_ok("bagel.yaml", None, false, "year.margin"))
        );
        let at = found[0].text_at.clone().unwrap_or_default();
        assert_eq!(&text[at], "786.32");
    }

    #[test]
    fn a_link_in_code_is_text_and_other_links_are_not_receipts() {
        let text = "`[1](a.yaml#x)`\n\n```\n[2](a.yaml#x)\n```\n\n\
                    [the model](bagel.yaml), [site](https://forge.mollendorff.ai/#name=a.yaml), \
                    [web](https://example.com/a.yaml#x), [page](notes.md#top), [Up](A.YML#x)\n";
        let found = receipts(text);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].names, Ok(named_ok("A.YML", None, false, "x")));
        assert_eq!(found[0].text, "Up");
    }

    #[test]
    fn plan_and_a_scenario_are_read_from_the_query() {
        let found = receipts("[1](m.yaml?plan&scenario=s#x) [2](m.yaml?scenario=s&plan#x)");
        assert_eq!(found[0].names, Ok(named_ok("m.yaml", Some("s"), true, "x")));
        assert_eq!(found[1].names, found[0].names);
    }

    #[test]
    fn a_receipt_that_names_nothing_says_why() {
        let reason = |d: &str| {
            receipts(&format!("[1]({d})"))
                .pop()
                .and_then(|l| l.names.err())
                .unwrap_or_default()
        };
        assert_eq!(reason("m.yaml#"), "it names no result after the #");
        assert!(reason("m.yaml?run=simulate#x").starts_with("?run= is not read yet"));
        assert!(reason("m.yaml?scenario=#x").starts_with("'scenario=' is not read"));
        assert!(reason("m.yaml?seed=1#x").starts_with("'seed=1' is not read"));
        assert!(reason("m.yaml?planned#x").starts_with("'planned' is not read"));
    }

    #[test]
    fn studio_links_are_found_whole() {
        let text = "See [the model](https://forge.mollendorff.ai/#name=m.yaml&yaml=a).\n\
                    [Studio](https://forge.mollendorff.ai/) `[x](https://forge.mollendorff.ai/#yaml=b)`\n";
        let found = studio_links(text);
        // Studio's address alone carries no model, and a link in code is text
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(
            &text[found[0].at.clone()],
            "[the model](https://forge.mollendorff.ai/#name=m.yaml&yaml=a)"
        );
        assert_eq!(found[0].fragment, "name=m.yaml&yaml=a");
        assert_eq!(found[0].line, 1);
    }

    #[test]
    fn a_name_is_read_as_an_editor_escapes_it() {
        let found = receipts(
            "[1](my%20model.yaml?scenario=rainy%20year#%E5%81%87%E8%AE%BE.%E5%8D%95%E4%BB%B7) \
             [2](<my model.yaml#假设.单价>) [3](//host/m.yaml#x) [4](m.yaml#%FF) \
             [5](%FF.yaml#x) [6](m.yaml?scenario=%FF#x)",
        );
        assert_eq!(found.len(), 5, "{found:?}");
        for (at, bad) in [(3, "%FF.yaml"), (4, "%FF")] {
            assert_eq!(
                found[at].names,
                Err(format!("'{bad}' is not UTF-8 once its %-escapes are read"))
            );
        }
        assert_eq!(
            found[0].names,
            Ok(named_ok(
                "my model.yaml",
                Some("rainy year"),
                false,
                "假设.单价"
            ))
        );
        assert_eq!(
            found[1].names,
            Ok(named_ok("my model.yaml", None, false, "假设.单价"))
        );
        assert_eq!(
            found[2].names,
            Err("'%FF' is not UTF-8 once its %-escapes are read".to_string())
        );
    }

    #[test]
    fn a_number_that_is_not_plain_text_has_no_place_to_fill() {
        let found = receipts("[**786**](m.yaml#x) [`786`](m.yaml#x) [](m.yaml#x)");
        assert_eq!(found.len(), 3);
        assert_eq!(found[0].text_at, None);
        assert_eq!(found[0].text, "**786**");
        assert_eq!(found[1].text, "`786`");
        assert_eq!(found[2].text_at, None);
        assert_eq!(found[2].text, "");
    }
}
