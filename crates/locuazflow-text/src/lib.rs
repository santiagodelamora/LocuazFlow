//! Post-processing for LocuazFlow transcripts.
//!
//! Engines return plain text. This crate turns spoken formatting commands
//! ("nueva línea", "new paragraph") into the characters they stand for and
//! tidies spacing and capitalisation. It is pure string processing, so it
//! behaves the same on every platform.

pub mod wer;

/// What post-processing to apply.
#[derive(Clone, Debug)]
pub struct Options {
    /// Replace spoken commands with formatting.
    pub voice_commands: bool,
    /// Capitalise the first letter of each sentence.
    pub capitalize_sentences: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            voice_commands: true,
            capitalize_sentences: true,
        }
    }
}

/// Spoken commands and what they become. Longer phrases come first so
/// "punto y aparte" wins over "punto".
const COMMANDS: &[(&str, &str)] = &[
    ("punto y aparte", ".\n"),
    ("nuevo párrafo", "\n\n"),
    ("nueva línea", "\n"),
    ("new paragraph", "\n\n"),
    ("new line", "\n"),
];

/// Applies `options` to raw engine output.
pub fn postprocess(raw: &str, options: &Options) -> String {
    let mut text = collapse_spaces(raw);
    if options.voice_commands {
        text = apply_commands(&text);
    }
    if options.capitalize_sentences {
        text = capitalize_sentences(&text);
    }
    text
}

fn collapse_spaces(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Replaces each command, swallowing the punctuation and spaces the engine
/// tends to put around it ("hola, nueva línea. adiós" -> "hola\nadiós").
fn apply_commands(text: &str) -> String {
    let lower = text.to_lowercase();
    // Work on char indices of the lowercase copy; lowercase of the Spanish and
    // English letters we match keeps the same byte length, but be safe and
    // fall back to no replacement if lengths ever differ.
    if lower.len() != text.len() {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    'outer: while i < text.len() {
        for (phrase, replacement) in COMMANDS {
            if lower[i..].starts_with(phrase) && is_word_boundary(&lower, i, phrase.len()) {
                // Drop separators already written before the command.
                while out.ends_with([' ', ',', '.', ';', ':']) {
                    out.pop();
                }
                out.push_str(replacement);
                i += phrase.len();
                // Skip separators after the command.
                while let Some(c) = text[i..].chars().next() {
                    if matches!(c, ' ' | ',' | '.' | ';' | ':') {
                        i += c.len_utf8();
                    } else {
                        break;
                    }
                }
                continue 'outer;
            }
        }
        let c = text[i..]
            .chars()
            .next()
            .expect("index is on a char boundary");
        out.push(c);
        i += c.len_utf8();
    }
    out.trim_end_matches(' ').to_owned()
}

fn is_word_boundary(s: &str, start: usize, len: usize) -> bool {
    let before_ok = s[..start]
        .chars()
        .next_back()
        .is_none_or(|c| !c.is_alphanumeric());
    let after_ok = s[start + len..]
        .chars()
        .next()
        .is_none_or(|c| !c.is_alphanumeric());
    before_ok && after_ok
}

fn capitalize_sentences(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut capitalize_next = true;
    for c in text.chars() {
        if capitalize_next && c.is_alphabetic() {
            out.extend(c.to_uppercase());
            capitalize_next = false;
        } else {
            out.push(c);
            if matches!(c, '.' | '!' | '?' | '\n') {
                capitalize_next = true;
            } else if !c.is_whitespace() && !matches!(c, '¿' | '¡' | '"' | '«') {
                capitalize_next = false;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pp(s: &str) -> String {
        postprocess(s, &Options::default())
    }

    #[test]
    fn spanish_new_line() {
        assert_eq!(pp("hola nueva línea adiós"), "Hola\nAdiós");
    }

    #[test]
    fn swallows_engine_punctuation_around_commands() {
        assert_eq!(pp("Hola, nueva línea. Adiós."), "Hola\nAdiós.");
    }

    #[test]
    fn punto_y_aparte_ends_the_sentence() {
        assert_eq!(
            pp("primera idea punto y aparte segunda idea"),
            "Primera idea.\nSegunda idea"
        );
    }

    #[test]
    fn new_paragraph_in_english() {
        assert_eq!(pp("first new paragraph second"), "First\n\nSecond");
    }

    #[test]
    fn does_not_match_inside_words() {
        assert_eq!(pp("renueva línea"), "Renueva línea");
    }

    #[test]
    fn capitalises_after_inverted_question_mark() {
        assert_eq!(pp("¿qué tal? bien"), "¿Qué tal? Bien");
    }

    #[test]
    fn commands_can_be_disabled() {
        let o = Options {
            voice_commands: false,
            ..Options::default()
        };
        assert_eq!(postprocess("hola nueva línea", &o), "Hola nueva línea");
    }

    #[test]
    fn collapses_whitespace() {
        assert_eq!(pp("  hola    mundo "), "Hola mundo");
    }
}
