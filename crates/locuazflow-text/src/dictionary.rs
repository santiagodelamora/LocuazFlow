//! Personal dictionary replacements.
//!
//! Entries rewrite spoken phrases into a preferred written form (for example
//! `"locuaz flow"` → `"LocuazFlow"` or `"iphone"` → `"iPhone"`). Matching is
//! Unicode-safe, case-insensitive, word-bounded, longest-phrase-first, and
//! never crosses a newline.

use locuazflow_core::DictionaryEntry;

struct Rule<'a> {
    spoken: Vec<char>,
    written: &'a str,
    has_uppercase: bool,
}

/// Applies personal dictionary `entries` to `text`.
///
/// Entries with an empty (after trimming) `spoken` or `written` field are
/// ignored. When `capitalize_sentences` is `true`, a replacement whose
/// `written` value contains no uppercase characters has its first alphabetic
/// character capitalised at sentence starts; entries with any uppercase
/// character (such as `"iPhone"`, `"LocuazFlow"`, `"API"`, `"macOS"`,
/// `"GitHub"`) are always written verbatim.
pub(crate) fn apply(text: &str, entries: &[DictionaryEntry], capitalize_sentences: bool) -> String {
    let mut rules: Vec<Rule<'_>> = entries
        .iter()
        .filter_map(|entry| {
            let written = entry.written.trim();
            if written.is_empty() {
                return None;
            }
            let spoken = normalize_spoken(&entry.spoken);
            if spoken.is_empty() {
                return None;
            }
            let has_uppercase = written.chars().any(char::is_uppercase);
            Some(Rule {
                spoken,
                written,
                has_uppercase,
            })
        })
        .collect();

    if rules.is_empty() {
        return text.to_owned();
    }

    // Longest normalised spoken phrase first; stable sort keeps user order on ties.
    rules.sort_by_key(|rule| std::cmp::Reverse(rule.spoken.len()));

    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut at_sentence_start = true;
    let mut i = 0;

    while i < chars.len() {
        if (i == 0 || !chars[i - 1].is_alphanumeric())
            && let Some((end, rule)) = find_rule(&chars, i, &rules)
        {
            if capitalize_sentences && !rule.has_uppercase && at_sentence_start {
                let capitalised = capitalize_first_alpha(rule.written);
                push_and_track(&mut out, &capitalised, &mut at_sentence_start);
            } else {
                push_and_track(&mut out, rule.written, &mut at_sentence_start);
            }
            i = end;
            continue;
        }

        let c = chars[i];
        out.push(c);
        update_sentence_start(&mut at_sentence_start, c);
        i += 1;
    }

    out
}

/// Trims surrounding whitespace, collapses internal whitespace runs to a
/// single `' '`, and lowercases Unicode char-by-char.
fn normalize_spoken(s: &str) -> Vec<char> {
    let mut out = Vec::new();
    let mut in_ws = false;
    for c in s.trim().chars() {
        if c.is_whitespace() {
            if !in_ws {
                out.push(' ');
                in_ws = true;
            }
        } else {
            in_ws = false;
            out.extend(c.to_lowercase());
        }
    }
    out
}

fn find_rule<'a, 'b>(
    chars: &[char],
    start: usize,
    rules: &'b [Rule<'a>],
) -> Option<(usize, &'b Rule<'a>)> {
    for rule in rules {
        if let Some(end) = match_at(chars, start, &rule.spoken)
            && (end >= chars.len() || !chars[end].is_alphanumeric())
        {
            return Some((end, rule));
        }
    }
    None
}

/// Tries to match `pattern` (normalised lowercase chars with single `' '`
/// separators) at `chars[start]`. Returns the end index in `chars` on match,
/// never matching across `'\n'`.
fn match_at(chars: &[char], start: usize, pattern: &[char]) -> Option<usize> {
    let mut ci = start;
    let mut pi = 0;
    while pi < pattern.len() {
        let c = *chars.get(ci)?;
        if c == '\n' {
            return None;
        }
        if pattern[pi] == ' ' {
            if !c.is_whitespace() {
                return None;
            }
            ci += 1;
            while ci < chars.len() && chars[ci].is_whitespace() && chars[ci] != '\n' {
                ci += 1;
            }
            pi += 1;
        } else {
            for lc in c.to_lowercase() {
                if pattern.get(pi) != Some(&lc) {
                    return None;
                }
                pi += 1;
            }
            ci += 1;
        }
    }
    Some(ci)
}

fn capitalize_first_alpha(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut done = false;
    for c in s.chars() {
        if !done && c.is_alphabetic() {
            out.extend(c.to_uppercase());
            done = true;
        } else {
            out.push(c);
        }
    }
    out
}

fn push_and_track(out: &mut String, s: &str, at_sentence_start: &mut bool) {
    out.push_str(s);
    for c in s.chars() {
        update_sentence_start(at_sentence_start, c);
    }
}

fn update_sentence_start(state: &mut bool, ch: char) {
    if matches!(ch, '.' | '!' | '?' | '\n') {
        *state = true;
    } else if !ch.is_whitespace() && !matches!(ch, '¿' | '¡' | '"' | '«' | '(') {
        *state = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Options, postprocess};

    fn entry(spoken: &str, written: &str) -> DictionaryEntry {
        DictionaryEntry::new(spoken, written)
    }

    fn pp_with(raw: &str, entries: Vec<DictionaryEntry>) -> String {
        postprocess(
            raw,
            &Options {
                dictionary: entries,
                ..Options::default()
            },
        )
    }

    #[test]
    fn multi_word_and_longest_first() {
        let entries = vec![
            entry("locuaz", "Locuaz"),
            entry("locuaz flow", "LocuazFlow"),
            entry("locuaz   flow   app", "LocuazFlow Desktop"),
        ];
        assert_eq!(
            pp_with("probando locuaz flow app, locuaz flow y locuaz", entries),
            "Probando LocuazFlow Desktop, LocuazFlow y Locuaz"
        );
    }

    #[test]
    fn word_boundaries_are_respected() {
        let entries = vec![entry("api", "API"), entry("flow", "Flow")];
        assert_eq!(
            pp_with("rapid api (api) api. workflow flow", entries),
            "Rapid API (API) API. Workflow Flow"
        );
    }

    #[test]
    fn never_matches_across_newlines() {
        let entries = vec![entry("locuaz flow", "LocuazFlow")];
        assert_eq!(
            apply("locuaz\nflow y locuaz flow", &entries, false),
            "locuaz\nflow y LocuazFlow"
        );
        assert_eq!(pp_with("locuaz nueva línea flow", entries), "Locuaz\nFlow");
    }

    #[test]
    fn mixed_case_written_is_preserved_at_sentence_start_and_mid_sentence() {
        let entries = vec![
            entry("iphone", "iPhone"),
            entry("macos", "macOS"),
            entry("locuaz flow", "LocuazFlow"),
            entry("api", "API"),
            entry("github", "GitHub"),
        ];
        assert_eq!(
            pp_with(
                "iphone y macos. iphone es mío. api en github con locuaz flow.",
                entries
            ),
            "iPhone y macOS. iPhone es mío. API en GitHub con LocuazFlow."
        );
    }

    #[test]
    fn lowercase_written_capitalises_at_sentence_start_only() {
        let entries = vec![entry("por qué", "porque"), entry("si", "sí")];
        assert_eq!(
            pp_with(
                "por qué dime por qué. ¿por qué? ¡si! «por qué»",
                entries.clone()
            ),
            "Porque dime porque. ¿Porque? ¡Sí! «Porque»"
        );
        assert_eq!(
            pp_with("hola nueva línea por qué si", entries.clone()),
            "Hola\nPorque sí"
        );
        // When capitalize_sentences is disabled, lowercase written stays lowercase.
        assert_eq!(
            postprocess(
                "por qué si",
                &Options {
                    capitalize_sentences: false,
                    dictionary: entries,
                    ..Options::default()
                }
            ),
            "porque sí"
        );
    }

    #[test]
    fn punctuation_adjacency() {
        let entries = vec![
            entry("github", "GitHub"),
            entry("locuaz flow", "LocuazFlow"),
        ];
        assert_eq!(
            pp_with("¿locuaz flow? ¡github!, \"locuaz flow\" (github).", entries),
            "¿LocuazFlow? ¡GitHub!, \"LocuazFlow\" (GitHub)."
        );
    }

    #[test]
    fn ignores_empty_or_whitespace_only_entries() {
        let entries = vec![
            DictionaryEntry {
                spoken: "   ".into(),
                written: "Ignored".into(),
            },
            DictionaryEntry {
                spoken: "hola".into(),
                written: "   ".into(),
            },
            DictionaryEntry {
                spoken: "".into(),
                written: "".into(),
            },
            DictionaryEntry {
                spoken: "  mundo  ".into(),
                written: "  Mundo  ".into(),
            },
        ];
        assert_eq!(pp_with("hola mundo", entries), "Hola Mundo");
    }

    #[test]
    fn unicode_characters_and_case_folding() {
        let entries = vec![
            entry("españa", "España"),
            entry("niño", "niño"),
            entry("ñandú", "ñandú"),
            entry("ümlaut", "ümlaut"),
            entry("İstanbul", "İstanbul"),
            entry("café", "café"),
        ];
        assert_eq!(
            apply(
                "ESPAÑA, NIÑO y ümlaut. ümlaut en İstanbul con CAFÉ. ñandú!",
                &entries,
                true
            ),
            "España, niño y ümlaut. Ümlaut en İstanbul con café. Ñandú!"
        );
    }

    #[test]
    fn lowercase_written_with_leading_punct_capitalises_first_alpha() {
        let entries = vec![entry("que", "¿qué?")];
        assert_eq!(apply("que", &entries, true), "¿Qué?");
        assert_eq!(apply("dime que", &entries, true), "dime ¿qué?");
    }

    #[test]
    fn single_pass_prevents_recursive_loops() {
        let entries = vec![entry("flow", "LocuazFlow flow")];
        assert_eq!(apply("flow", &entries, false), "LocuazFlow flow");
    }
}
