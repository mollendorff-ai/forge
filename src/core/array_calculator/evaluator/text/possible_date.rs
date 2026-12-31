//! Whether Excel may read a date or a time in a text that Forge reads none in

use chrono::NaiveDate;

const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

const WEEKDAYS: [&str; 7] = [
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
];

/// Whether Excel may read a date, a time or both in `text`, in one of the
/// ways Forge does not (`1/15/2024`, `15 Jan 2024`, `1:00PM`). A label with a
/// digit or a colon in it (`Q3`, `Total: 5`) is none, nor is a day the
/// calendar does not have (`2024-02-30`).
pub fn may_be_a_date(text: &str) -> bool {
    let text = text.to_lowercase();
    let words = words(&text);
    time_in(&words).map_or_else(
        || is_date(&words),
        |(from, to)| {
            let rest = [&words[..from], &words[to..]].concat();
            rest.is_empty() || is_date(&rest)
        },
    )
}

/// The runs of digits, the runs of letters and the signs of `text`, without
/// its spaces and commas
fn words(text: &str) -> Vec<&str> {
    let kind = |c: char| match c {
        c if c.is_ascii_digit() => 0,
        c if c.is_alphabetic() => 1,
        _ => 2,
    };
    let mut words = Vec::new();
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let same = |c: char| kind(c) == kind(first) && kind(c) < 2;
        let len = rest.find(|c| !same(c)).unwrap_or(rest.len());
        let (word, after) = rest.split_at(len.max(first.len_utf8()));
        if !first.is_whitespace() && first != ',' {
            words.push(word);
        }
        rest = after;
    }
    words
}

/// Where a time is among `words`: `h:mm`, `h:mm:ss`, with a fraction of a
/// second, and `am`, `pm`, `a` or `p` after it, or after an hour alone
fn time_in(words: &[&str]) -> Option<(usize, usize)> {
    let word = |at: usize| words.get(at).copied().unwrap_or_default();
    let number = |at: usize| word(at).parse::<u16>().ok().filter(|n| *n <= 9999);
    let half = |at: usize| matches!(word(at), "am" | "pm" | "a" | "p");
    let twelve = |at: usize| number(at).is_some_and(|hour| hour <= 12);
    let Some(colon) = words.iter().position(|word| *word == ":") else {
        let hour = (0..words.len()).find(|at| twelve(*at) && half(at + 1))?;
        return Some((hour, hour + 2));
    };
    let hour = colon.checked_sub(1).filter(|at| number(*at).is_some())?;
    number(colon + 1)?;
    let mut end = colon + 2;
    for sign in [":", "."] {
        if word(end) == sign && number(end + 1).is_some() {
            end += 2;
        }
    }
    Some((hour, end + usize::from(twelve(hour) && half(end))))
}

/// Whether `words` are a date: a month and a day, a month and a year, or the
/// three of a day the calendar has, a weekday before them or not, and not
/// numbers alone (`1 2`)
fn is_date(words: &[&str]) -> bool {
    let named = |names: &[&str], word: &str| {
        names
            .iter()
            .position(|name| *name == word || name[..3] == *word)
    };
    let words = match words {
        [day, rest @ ..] if named(&WEEKDAYS, day).is_some() => rest,
        all => all,
    };
    let sign = |word: &&str| matches!(*word, "/" | "-");
    if !words.iter().any(|w| sign(w) || named(&MONTHS, w).is_some()) {
        return false;
    }
    let number = |word: &str| word.parse::<u32>().ok();
    let month = |word: &str| {
        named(&MONTHS, word)
            .and_then(|at| u32::try_from(at + 1).ok())
            .or_else(|| number(word).filter(|n| (1..=12).contains(n)))
    };
    // Two digits are a year from 1930 to 2029; read as one from 2000 to 2099,
    // it has the same days
    let year = |word: &str| {
        let year = if word.len() <= 2 {
            format!("20{word:0>2}").parse::<i32>()
        } else {
            word.parse()
        };
        year.ok().filter(|year| (1900..=9999).contains(year))
    };
    let calendar_has = |y: &str, m: &str, d: &str| {
        year(y)
            .zip(month(m))
            .zip(number(d))
            .is_some_and(|((y, m), d)| NaiveDate::from_ymd_opt(y, m, d).is_some())
    };
    match words
        .iter()
        .copied()
        .filter(|word| !sign(word))
        .collect::<Vec<_>>()[..]
    {
        // The day of a month is one of the two-digit years
        [a, b] => {
            (month(a).is_some() && year(b).is_some()) || (month(b).is_some() && year(a).is_some())
        },
        [a, b, c] => calendar_has(a, b, c) || calendar_has(c, a, b) || calendar_has(c, b, a),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use crate::core::array_calculator::evaluator::tests as h;

    /// A text with a digit, a colon or a slash that is no date is Excel's
    /// `#VALUE!`, which IFERROR answers for: `LibreOffice` 26.2 and Gnumeric
    /// 1.12 give an error for the VALUE, the YEAR and the HOUR of each. Forge
    /// refused the model for a label with a colon (found by a code review)
    #[test]
    fn a_label_with_a_digit_is_an_error_iferror_answers_for() {
        for text in [
            "Total: 5",
            "Phase 1: Build",
            "Phase 1: 5",
            "Note 3:1",
            "13:00 PM",
            "3:1:2:4",
            "5 apples",
            "Q3",
            "FY24",
            "item 5",
            "1/2/3/4",
            "2024-02-30",
            "2023-02-29",
            "2/30/2024",
            "2/29/23",
            "2/29/99",
            "10:20:x",
            "2024-15-01",
            "12-34-56",
            "45-67",
            "2024-Q1",
            "1-2 years",
            "Item 1-2",
            "15.01.2024",
            "lot 10:20:30",
            "10:20:30 lot",
            "10:12345",
            "3PM 5:00",
            "é 1:30",
            "1 2",
            "pm",
            "14 pm",
        ] {
            for formula in [
                "VALUE(\"_\")",
                "\"_\" * 1",
                "YEAR(\"_\")",
                "EDATE(\"_\", 1)",
                "HOUR(\"_\")",
            ] {
                let formula = format!("IFERROR({}, -999)", formula.replace('_', text));
                h::is_exactly(&formula, -999.0);
            }
        }
    }

    /// Text Excel may read a date or a time in is refused, under IFERROR
    /// too. `LibreOffice` 26.2 or Gnumeric 1.12 reads a number in each of the
    /// first list. Neither does in the second, and Excel may (a month and a
    /// two-digit year, `a` for `am`, a time before a date): not known here, so
    /// refused rather than answered for
    #[test]
    fn what_may_be_a_date_is_refused() {
        for text in [
            "1/15/99",
            "1/15/45",
            "Jan-99",
            "jan 45",
            "1/15/2024",
            "15 Jan 2024",
            "Jan 15, 2024",
            "10-11-12",
            "1-1-1",
            "Monday, January 15, 2024",
            "15Jan2024",
            "2024/01/15",
            "Dec 2024",
            "1:00PM",
            "0:75",
            "1/15/2024 10:30",
            "2/29/00",
            "2/29/96",
            "1/15/2024 3 PM",
            "2024-01-15 24:00",
        ]
        .into_iter()
        .chain([
            "1/50",
            "5 a",
            "3 p",
            "10:00 1/15/2024",
            "10:00:30.5 PM Jan 5",
            "2024 Dec",
            "13/1",
            "1 / 15 / 2024",
        ]) {
            for formula in [
                "VALUE(\"_\")",
                "YEAR(\"_\")",
                "EDATE(\"_\", 1)",
                "HOUR(\"_\")",
            ] {
                let formula = format!("IFERROR({}, -999)", formula.replace('_', text));
                let got = h::eval(&formula, &h::table(&[]));
                assert!(got.as_ref().is_err_and(|e| e.refused), "{formula}: {got:?}");
            }
        }
    }

    /// A date with a time, as `LibreOffice` 26.2 and Gnumeric 1.12 read it:
    /// HOUR read 1 for 1 PM, and 10 for the time in a label
    #[test]
    fn a_date_with_a_time_is_a_number() {
        for (formula, expected) in [
            ("VALUE(\"2024-01-15 10:30\")", 45_306.437_5),
            ("\"2024-01-15 10:30\" * 1", 45_306.437_5),
            ("HOUR(\"2024-01-15 1:00:30 PM\")", 13.0),
            ("MINUTE(\"2024-01-15 1:05:30 PM\")", 5.0),
            ("SECOND(\"2024-01-15 1:00:30 PM\")", 30.0),
            ("YEAR(\"2024-01-15 10:30\")", 2024.0),
            // the serial written as text, 15 January 2024; a month on
            ("EDATE(\"45306\", 1) * 1", 45_337.0),
        ] {
            h::is_exactly(formula, expected);
        }
    }
}
