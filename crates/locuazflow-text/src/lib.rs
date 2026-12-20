//! Post-processing for LocuazFlow transcripts.
//!
//! Engines return plain text. This crate turns spoken formatting commands
//! ("nueva línea", "new paragraph") into the characters they stand for,
//! tidies spacing and capitalisation, and applies personal-dictionary
//! replacements. It is pure string processing, so it behaves the same on
//! every platform.

mod commands;
mod dictionary;
pub mod wer;

pub use locuazflow_core::DictionaryEntry;

/// What post-processing to apply.
#[derive(Clone, Debug)]
pub struct Options {
    /// Replace spoken commands with formatting.
    pub voice_commands: bool,
    /// Capitalise the first letter of each sentence.
    pub capitalize_sentences: bool,
    /// Personal dictionary entries applied after transcription.
    pub dictionary: Vec<DictionaryEntry>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            voice_commands: true,
            capitalize_sentences: true,
            dictionary: Vec::new(),
        }
    }
}

/// Applies `options` to raw engine output.
pub fn postprocess(raw: &str, options: &Options) -> String {
    let mut text = collapse_spaces(raw);
    if options.voice_commands {
        text = commands::apply(&text);
    }
    if options.capitalize_sentences {
        text = capitalize_sentences(&text);
    }
    if !options.dictionary.is_empty() {
        text = dictionary::apply(&text, &options.dictionary, options.capitalize_sentences);
    }
    text
}

fn collapse_spaces(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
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
            } else if !c.is_whitespace() && !matches!(c, '¿' | '¡' | '"' | '«' | '(') {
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

    #[test]
    fn pipeline_combines_commands_capitalisation_and_dictionary() {
        let options = Options {
            dictionary: vec![
                DictionaryEntry::new("locuaz flow", "LocuazFlow"),
                DictionaryEntry::new("iphone", "iPhone"),
                DictionaryEntry::new("api", "API"),
            ],
            ..Options::default()
        };
        assert_eq!(
            postprocess(
                "iphone funciona con locuaz flow punto y aparte abrir interrogación usa api cerrar interrogación",
                &options
            ),
            "iPhone funciona con LocuazFlow.\n¿Usa API?"
        );
    }
}
