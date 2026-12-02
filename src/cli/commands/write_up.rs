//! `forge calculate memo.md` and `forge validate memo.md`: a write-up's
//! numbers filled in from their models, and checked against them (ADR-085).

use crate::cli::console::outln;
use crate::cli::Console;
use crate::error::{ForgeError, ForgeResult};
use crate::receipts::{read_write_up, write_filled, ModelLink, Receipt, WriteUp};
use colored::Colorize;
use std::path::Path;

/// `file` read, with its receipts resolved from its own folder; with
/// `add_links`, a Studio link added for each model that has none.
fn read(file: &Path, add_links: bool) -> ForgeResult<WriteUp> {
    let text = std::fs::read_to_string(file)
        .map_err(|e| ForgeError::Validation(format!("Cannot read {}: {e}", file.display())))?;
    Ok(read_write_up(&text, &file.with_file_name(""), add_links))
}

fn numbers(n: usize) -> String {
    if n == 1 {
        "1 number".to_string()
    } else {
        format!("{n} numbers")
    }
}

fn models(n: usize) -> String {
    if n == 1 {
        "1 model".to_string()
    } else {
        format!("{n} models")
    }
}

/// One receipt, as a list of differences shows it.
fn print_receipt(c: &mut Console<'_>, r: &Receipt) {
    outln!(c, "   line {}  {}", r.line, r.link.cyan());
    outln!(c, "      Written: {}", r.written);
    match &r.forge {
        Some(forge) => outln!(c, "      Forge:   {}", forge.green()),
        None => outln!(
            c,
            "      Why:     {}",
            r.reason.as_deref().unwrap_or_default().red()
        ),
    }
}

/// Fill in a write-up's numbers from their models (`forge calculate memo.md`).
///
/// Each model is calculated in memory and never written; only the receipts'
/// text changes, and a Studio link that is not the model as it is now, and
/// each that changes is printed with its line.
///
/// # Errors
///
/// Returns an error if the file cannot be read or written, if `--scenario`
/// or `--plan` is given, or if a receipt or a link names nothing Forge can
/// give (then nothing is written).
pub fn calculate(
    c: &mut Console<'_>,
    file: &Path,
    dry_run: bool,
    scenario: Option<&str>,
    plan: bool,
) -> ForgeResult<()> {
    fill(c, file, dry_run, scenario.is_some() || plan, false)
}

/// [`calculate`], and a link that opens each model in Forge Studio added
/// at the end of the write-up for each model that has none
/// (`forge calculate memo.md --studio-link`).
///
/// # Errors
///
/// As [`calculate`], and when a model's files cannot be carried by a link.
pub fn calculate_adding_links(
    c: &mut Console<'_>,
    file: &Path,
    dry_run: bool,
    scenario: Option<&str>,
    plan: bool,
) -> ForgeResult<()> {
    fill(c, file, dry_run, scenario.is_some() || plan, true)
}

fn fill(
    c: &mut Console<'_>,
    file: &Path,
    dry_run: bool,
    model_only: bool,
    add_links: bool,
) -> ForgeResult<()> {
    if model_only {
        return Err(ForgeError::Validation(
            "A write-up's links say their own scenario (?scenario=<name>) and plan (?plan): \
             --scenario and --plan are for a model"
                .to_string(),
        ));
    }
    outln!(c, "{}", "🔥 Forge - Filling in a write-up".bold().green());
    outln!(c, "   File: {}\n", file.display());
    if dry_run {
        outln!(
            c,
            "{}",
            "📋 DRY RUN MODE - No changes will be written\n".yellow()
        );
    }
    let up = read(file, add_links)?;
    let refused: Vec<&Receipt> = up.refused().collect();
    let unlinkable: Vec<&ModelLink> = up
        .links
        .iter()
        .filter(|l| l.reason.is_some() && (add_links || !l.in_text.is_empty()))
        .collect();
    if !refused.is_empty() || !unlinkable.is_empty() {
        let mut what = Vec::new();
        if !refused.is_empty() {
            what.push(format!(
                "{} of {}",
                numbers(refused.len()),
                up.receipts.len()
            ));
        }
        if !unlinkable.is_empty() {
            what.push(format!("{} Studio link(s)", unlinkable.len()));
        }
        let what = what.join(" and ");
        outln!(
            c,
            "{}",
            format!("❌ {what} name nothing Forge can give; nothing was written")
                .bold()
                .red()
        );
        for r in &refused {
            print_receipt(c, r);
        }
        for l in &unlinkable {
            print_link(c, l);
        }
        return Err(ForgeError::Validation(format!(
            "{what} in {} name nothing Forge can give",
            file.display()
        )));
    }
    let changed: Vec<&Receipt> = up.wrong().collect();
    let relinked: Vec<&ModelLink> = up
        .links
        .iter()
        .filter(|l| !l.current || (add_links && l.in_text.is_empty()))
        .collect();
    if changed.is_empty() && relinked.is_empty() {
        print_all_right(c, &up);
        return Ok(());
    }
    // Written first, so that nothing is said to be written when it was not
    let written = if dry_run {
        Ok(())
    } else {
        write_filled(file, &up.filled).map_err(ForgeError::Validation)
    };
    written.map(|()| print_changed(c, &up, &changed, &relinked, dry_run))
}

/// The numbers and links `calculate` wrote, or with `dry_run` would write.
fn print_changed(
    c: &mut Console<'_>,
    up: &WriteUp,
    changed: &[&Receipt],
    relinked: &[&ModelLink],
    dry_run: bool,
) {
    let verb = if dry_run { "Would write" } else { "Wrote" };
    outln!(
        c,
        "{}",
        format!(
            "✅ {verb} {} of {} from {}",
            numbers(changed.len()),
            up.receipts.len(),
            models(up.models)
        )
        .bold()
        .green()
    );
    for r in changed {
        print_receipt(c, r);
    }
    for l in relinked {
        let what = if l.in_text.is_empty() {
            "added"
        } else {
            "rewritten: the model has changed"
        };
        outln!(c, "   Studio link to {}: {what}", l.model.cyan());
    }
    if !changed.is_empty() {
        outln!(
            c,
            "\n{}",
            "💡 Forge fills in numbers, not words: read the sentences around them again".cyan()
        );
    }
}

/// A Studio link that is not the model as it is, or that cannot be made.
fn print_link(c: &mut Console<'_>, l: &ModelLink) {
    let lines: Vec<String> = l.in_text.iter().map(ToString::to_string).collect();
    let at = if lines.is_empty() {
        "to add".to_string()
    } else {
        format!("line {}", lines.join(", "))
    };
    outln!(c, "   {at}  Studio link to {}", l.model.cyan());
    match &l.reason {
        Some(why) => outln!(c, "      Why:     {}", why.red()),
        None => outln!(c, "      It does not carry the model as it is now"),
    }
}

fn print_all_right(c: &mut Console<'_>, up: &WriteUp) {
    if up.receipts.is_empty() {
        outln!(
            c,
            "{}",
            "⚠️  No receipts found: a receipt is a link like [786.32](model.yaml#result)".yellow()
        );
        return;
    }
    let verb = if up.receipts.len() == 1 { "is" } else { "are" };
    outln!(
        c,
        "{}",
        format!(
            "✅ {} {verb} what their models give ({})",
            numbers(up.receipts.len()),
            models(up.models)
        )
        .bold()
        .green()
    );
}

/// Check a write-up's numbers, and its Studio links, against their models
/// (`forge validate memo.md`).
///
/// # Errors
///
/// Returns an error if the file cannot be read, if a number is not what its
/// model gives or names nothing Forge can give, or if a Studio link does not
/// carry the model as it is now.
pub fn validate(c: &mut Console<'_>, file: &Path) -> ForgeResult<()> {
    let up = read(file, false)?;
    let wrong: Vec<&Receipt> = up.wrong().collect();
    let stale: Vec<&ModelLink> = up.stale_links().collect();
    if wrong.is_empty() && stale.is_empty() {
        print_all_right(c, &up);
        return Ok(());
    }
    let verb = if wrong.len() == 1 { "is" } else { "are" };
    let links = if stale.is_empty() {
        String::new()
    } else {
        format!(
            ", and {} Studio link(s) are not the model as it is",
            stale.len()
        )
    };
    let summary = format!(
        "{} of {} {verb} not what their models give{links}",
        wrong.len(),
        numbers(up.receipts.len())
    );
    outln!(c, "{}", format!("❌ {summary}").bold().red());
    for r in &wrong {
        print_receipt(c, r);
    }
    for l in &stale {
        print_link(c, l);
    }
    outln!(
        c,
        "\n{}",
        format!(
            "💡 forge calculate {} writes Forge's numbers and links; then read the sentences around them again",
            file.display()
        )
        .cyan()
    );
    Err(ForgeError::Validation(summary))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::forge;

    const MODEL: &str = "_forge_version: \"5.4.0\"\nplan:\n  price: 40\n  units: 1234\n  revenue:\n    formula: \"=plan.price * plan.units\"\nscenarios:\n  slow:\n    scalars:\n      plan.units: 500\n";

    const MEMO: &str = "# Plan\n\nRevenue is [49,000](m.yaml#revenue), or\n[?](m.yaml?scenario=slow#revenue) when slow, at [40](m.yaml#price) each.\n";

    /// A folder with the model and the memo, and the memo's path.
    fn folder(memo: &str) -> (tempfile::TempDir, String) {
        let dir = tempfile::tempdir().expect("temp dir");
        std::fs::write(dir.path().join("m.yaml"), MODEL).expect("model written");
        let path = dir.path().join("memo.md");
        std::fs::write(&path, memo).expect("memo written");
        let path = path.to_string_lossy().to_string();
        (dir, path)
    }

    fn text(path: &str) -> String {
        std::fs::read_to_string(path).unwrap_or_default()
    }

    #[test]
    fn calculate_fills_in_the_numbers_and_validate_then_passes() {
        let (dir, memo) = folder(MEMO);
        let ran = forge(&["validate", &memo]);
        assert_eq!(ran.code, 1, "{}", ran.both());
        assert!(ran.out.contains("✅ Validating write-up"), "{}", ran.out);
        assert!(
            ran.out
                .contains("❌ 2 of 3 numbers are not what their models give"),
            "{}",
            ran.out
        );
        assert!(
            ran.out.contains(
                "   line 3  m.yaml#revenue\n      Written: 49,000\n      Forge:   49,360\n"
            ),
            "{}",
            ran.out
        );
        assert!(ran.out.contains("forge calculate "), "{}", ran.out);

        let dry = forge(&["calculate", &memo, "--dry-run"]).printed();
        assert!(dry.contains("🔥 Forge - Filling in a write-up"), "{dry}");
        assert!(
            dry.contains("✅ Would write 2 numbers of 3 from 1 model"),
            "{dry}"
        );
        assert_eq!(text(&memo), MEMO, "a dry run writes nothing");

        let wrote = forge(&["calculate", &memo]).printed();
        assert!(
            wrote.contains("✅ Wrote 2 numbers of 3 from 1 model"),
            "{wrote}"
        );
        assert!(wrote.contains("   line 4  m.yaml?scenario=slow#revenue\n      Written: ?\n      Forge:   20,000.00\n"), "{wrote}");
        assert!(
            wrote.contains("read the sentences around them again"),
            "{wrote}"
        );
        assert_eq!(
            text(&memo),
            MEMO.replace("[49,000]", "[49,360]")
                .replace("[?]", "[20,000.00]")
        );

        let ok = forge(&["validate", &memo]).printed();
        assert!(
            ok.contains("✅ 3 numbers are what their models give (1 model)"),
            "{ok}"
        );
        let again = forge(&["calculate", &memo]).printed();
        assert!(
            again.contains("✅ 3 numbers are what their models give (1 model)"),
            "{again}"
        );

        // An input changes: validate names each number that is now stale
        let changed = MODEL.replace("price: 40", "price: 41");
        std::fs::write(dir.path().join("m.yaml"), changed).expect("model changed");
        let stale = forge(&["validate", &memo]);
        assert_eq!(stale.code, 1);
        assert!(
            stale
                .out
                .contains("❌ 3 of 3 numbers are not what their models give"),
            "{}",
            stale.out
        );
        assert!(stale.out.contains("Forge:   50,594"), "{}", stale.out);
    }

    #[test]
    fn a_receipt_that_names_nothing_stops_calculate_before_it_writes() {
        let memo_text = "[1](m.yaml#nope) and [40](m.yaml#price)\n";
        let (_dir, memo) = folder(memo_text);
        let ran = forge(&["calculate", &memo]);
        assert_eq!(ran.code, 1, "{}", ran.both());
        assert!(
            ran.out
                .contains("❌ 1 number of 2 name nothing Forge can give; nothing was written"),
            "{}",
            ran.out
        );
        assert!(ran.out.contains("      Why:     "), "{}", ran.out);
        assert!(ran.err.contains("1 number of 2 in "), "{}", ran.err);
        assert_eq!(text(&memo), memo_text);
        let checked = forge(&["validate", &memo]);
        assert!(
            checked
                .out
                .contains("❌ 1 of 2 numbers is not what their models give"),
            "{}",
            checked.out
        );
    }

    #[test]
    fn one_right_number_and_none() {
        let (_dir, memo) = folder("[40](m.yaml#price)\n");
        let ok = forge(&["validate", &memo]).printed();
        assert!(
            ok.contains("✅ 1 number is what their models give (1 model)"),
            "{ok}"
        );
        let (_dir, memo) = folder("No receipts.\n");
        let none = forge(&["calculate", &memo]).printed();
        assert!(none.contains("⚠️  No receipts found"), "{none}");
        assert_eq!(models(2), "2 models");
    }

    #[test]
    fn scenario_and_plan_are_the_links_own() {
        let (_dir, memo) = folder(MEMO);
        for flag in [["--scenario", "slow"].as_slice(), ["--plan"].as_slice()] {
            let mut args = vec!["calculate", memo.as_str()];
            args.extend_from_slice(flag);
            let ran = forge(&args);
            assert_eq!(ran.code, 1);
            assert!(
                ran.err
                    .contains("A write-up's links say their own scenario"),
                "{}",
                ran.err
            );
        }
    }

    #[test]
    fn a_write_up_that_cannot_be_read_says_so() {
        for command in ["validate", "calculate"] {
            let ran = forge(&[command, "/nonexistent/memo.md"]);
            assert!(
                ran.err.contains("Cannot read /nonexistent/memo.md"),
                "{}",
                ran.err
            );
        }
    }

    #[test]
    fn a_write_up_beside_models_is_validated_with_them() {
        let (dir, memo) = folder("[40](m.yaml#price)\n");
        let model = dir.path().join("m.yaml").to_string_lossy().to_string();
        assert!(forge(&["calculate", &model]).success());
        let ran = forge(&["validate", &model, &memo]).printed();
        assert!(ran.contains("2 passed, 0 failed out of 2 files"), "{ran}");
    }

    #[test]
    fn a_studio_link_is_added_kept_up_to_date_and_checked() {
        let (dir, memo) = folder("[40](m.yaml#price)\n");
        let dry = forge(&["calculate", &memo, "--studio-link", "--dry-run"]).printed();
        assert!(dry.contains("   Studio link to m.yaml: added"), "{dry}");
        assert_eq!(text(&memo), "[40](m.yaml#price)\n");
        let added = forge(&["calculate", &memo, "--studio-link"]).printed();
        assert!(
            added.contains("✅ Wrote 0 numbers of 1 from 1 model"),
            "{added}"
        );
        assert!(
            !added.contains("read the sentences"),
            "no number changed: {added}"
        );
        let with_link = text(&memo);
        assert!(
            with_link.starts_with("[40](m.yaml#price)\n\n[Open m.yaml in Forge Studio](https://forge.mollendorff.ai/#name=m.yaml&gzip="),
            "{with_link}"
        );
        assert!(forge(&["validate", &memo]).success());
        // Asked again, nothing changes: the model has its link
        let again = forge(&["calculate", &memo, "--studio-link"]).printed();
        assert!(
            again.contains("✅ 1 number is what their models give (1 model)"),
            "{again}"
        );

        // The model changes: validate names the number and the link
        std::fs::write(
            dir.path().join("m.yaml"),
            MODEL.replace("price: 40", "price: 41"),
        )
        .expect("changed");
        let stale = forge(&["validate", &memo]);
        assert_eq!(stale.code, 1);
        assert!(
            stale.out.contains("❌ 1 of 1 number is not what their models give, and 1 Studio link(s) are not the model as it is"),
            "{}",
            stale.out
        );
        assert!(
            stale.out.contains(
                "   line 3  Studio link to m.yaml\n      It does not carry the model as it is now"
            ),
            "{}",
            stale.out
        );
        let rewritten = forge(&["calculate", &memo]).printed();
        assert!(
            rewritten.contains("   Studio link to m.yaml: rewritten: the model has changed"),
            "{rewritten}"
        );
        assert!(text(&memo).starts_with("[41](m.yaml#price)\n\n[Open m.yaml in Forge Studio]("));
        assert_ne!(text(&memo), with_link);
        assert!(forge(&["validate", &memo]).success());
    }

    #[test]
    fn a_studio_link_is_for_a_write_up_whose_models_it_can_carry() {
        let (dir, memo) = folder("[40](m.yaml#price)\n");
        let model = dir.path().join("m.yaml").to_string_lossy().to_string();
        let ran = forge(&["calculate", &model, "--studio-link"]);
        assert!(
            ran.err
                .contains("--studio-link adds links to a write-up (.md)"),
            "{}",
            ran.err
        );
        assert!(forge(&["calculate", &memo, "--studio-link", "--plan"])
            .err
            .contains("are for a model"));
        // A model that includes a file in another folder cannot be carried
        std::fs::create_dir(dir.path().join("sub")).expect("folder");
        std::fs::write(
            dir.path().join("sub/c.yaml"),
            "_forge_version: \"5.4.0\"\nc:\n  y: 2\n",
        )
        .expect("written");
        let including = MODEL.replace(
            "plan:",
            "_includes:\n  - file: sub/c.yaml\n    as: c\nplan:",
        );
        std::fs::write(dir.path().join("m.yaml"), including).expect("written");
        let refused = forge(&["calculate", &memo, "--studio-link"]);
        assert_eq!(refused.code, 1);
        assert!(
            refused
                .out
                .contains("❌ 1 Studio link(s) name nothing Forge can give; nothing was written"),
            "{}",
            refused.out
        );
        assert!(
            refused
                .out
                .contains("   to add  Studio link to m.yaml\n      Why:     m.yaml: "),
            "{}",
            refused.out
        );
        // Without --studio-link, the write-up needs no link
        assert!(forge(&["validate", &memo]).success());
        // A link already there that cannot be made again is named with why
        let carried = "[40](m.yaml#price)\n\n[Open m.yaml in Forge Studio](https://forge.mollendorff.ai/#name=m.yaml&yaml=x)\n";
        std::fs::write(&memo, carried).expect("written");
        let checked = forge(&["validate", &memo]);
        assert!(
            checked
                .out
                .contains("   line 3  Studio link to m.yaml\n      Why:     "),
            "{}",
            checked.out
        );
        let not_filled = forge(&["calculate", &memo]);
        assert!(
            not_filled.out.contains("❌ 1 Studio link(s) name nothing"),
            "{}",
            not_filled.out
        );
    }
}
