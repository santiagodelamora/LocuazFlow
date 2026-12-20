//! Spoken formatting and editing commands.
//!
//! Matching operates on character indices (never assuming matching UTF-8 byte
//! lengths after lowercasing), folds case and Spanish/Latin vowel accents so
//! both `"nueva línea"` and `"nueva linea"` match, enforces word boundaries,
//! and checks longer phrases before shorter ones.

/// How a matched spoken command transforms the output buffer and surrounding
/// punctuation/spacing.
#[derive(Clone, Copy, Debug)]
enum Kind {
    /// Line or paragraph break (`"\n"`, `"\n\n"`, `".\n"`).
    Break(&'static str),
    /// Sentence or clause punctuation (`"."`, `";"`, `":"`, `"?"`, `"!"`).
    Punct(&'static str),
    /// Opening paired or inverted mark (`"¿"`, `"¡"`, `"("`, `"\""`).
    Open(&'static str),
    /// Closing paired mark (`")"`, `"\""`).
    Close(&'static str),
    /// Remove the last written word.
    DeleteLastWord,
}

/// Spoken commands ordered longest phrase first.
///
/// Phrases are stored in folded form (lowercase ASCII without vowel accents).
/// Ambiguous single words such as `"coma"`, `"punto"`, `"colon"`, `"period"`
/// or `"borrar"` are intentionally excluded.
const COMMANDS: &[(&str, Kind)] = &[
    // 22 chars
    ("signo de interrogacion", Kind::Open("¿")),
    // 21 chars
    ("borrar ultima palabra", Kind::DeleteLastWord),
    // 20 chars
    ("signo de exclamacion", Kind::Open("¡")),
    ("cerrar interrogacion", Kind::Punct("?")),
    ("cierra interrogacion", Kind::Punct("?")),
    ("borra ultima palabra", Kind::DeleteLastWord),
    // 19 chars
    ("abrir interrogacion", Kind::Open("¿")),
    // 18 chars
    ("cerrar exclamacion", Kind::Punct("!")),
    ("cierra exclamacion", Kind::Punct("!")),
    ("abre interrogacion", Kind::Open("¿")),
    // 17 chars
    ("abrir exclamacion", Kind::Open("¡")),
    ("cerrar parentesis", Kind::Close(")")),
    ("cierra parentesis", Kind::Close(")")),
    ("close parenthesis", Kind::Close(")")),
    // 16 chars
    ("abre exclamacion", Kind::Open("¡")),
    ("abrir parentesis", Kind::Open("(")),
    ("open parenthesis", Kind::Open("(")),
    ("exclamation mark", Kind::Punct("!")),
    ("delete last word", Kind::DeleteLastWord),
    // 15 chars
    ("punto y seguido", Kind::Punct(".")),
    ("abre parentesis", Kind::Open("(")),
    ("cerrar comillas", Kind::Close("\"")),
    ("cierra comillas", Kind::Close("\"")),
    // 14 chars
    ("punto y aparte", Kind::Break(".\n")),
    ("abrir comillas", Kind::Open("\"")),
    // 13 chars
    ("nuevo parrafo", Kind::Break("\n\n")),
    ("new paragraph", Kind::Break("\n\n")),
    ("question mark", Kind::Punct("?")),
    ("abre comillas", Kind::Open("\"")),
    // 12 chars
    ("punto y coma", Kind::Punct(";")),
    // 11 chars
    ("nueva linea", Kind::Break("\n")),
    ("punto final", Kind::Punct(".")),
    ("close quote", Kind::Close("\"")),
    // 10 chars
    ("dos puntos", Kind::Punct(":")),
    ("open quote", Kind::Open("\"")),
    // 9 chars
    ("semicolon", Kind::Punct(";")),
    ("full stop", Kind::Punct(".")),
    // 8 chars
    ("new line", Kind::Break("\n")),
];

/// Applies spoken voice commands to `text`.
pub(crate) fn apply(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let folded: Vec<char> = chars.iter().copied().map(fold_char).collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;

    while i < chars.len() {
        if let Some((len, kind)) = find_command(&chars, &folded, i) {
            i += len;
            match kind {
                Kind::Break(replacement) => {
                    strip_trailing(&mut out, &[' ', ',', '.', ';', ':']);
                    out.push_str(replacement);
                    skip_chars(&chars, &mut i, &[' ', ',', '.', ';', ':']);
                }
                Kind::Punct(mark) => {
                    strip_trailing(&mut out, &[' ', ',', '.', ';', ':']);
                    out.push_str(mark);
                    skip_chars(&chars, &mut i, &[' ', ',', '.', ';', ':']);
                    if i < chars.len() && !is_closing_or_trailing_punct(chars[i]) {
                        out.push(' ');
                    }
                }
                Kind::Open(mark) => {
                    strip_trailing(&mut out, &[' ', ',']);
                    if needs_space_after(&out) {
                        out.push(' ');
                    }
                    out.push_str(mark);
                    skip_chars(&chars, &mut i, &[' ', ',', '.', ';', ':']);
                }
                Kind::Close(mark) => {
                    strip_trailing(&mut out, &[' ', ',']);
                    out.push_str(mark);
                    skip_chars(&chars, &mut i, &[' ']);
                    if i < chars.len() && !is_closing_or_trailing_punct(chars[i]) {
                        out.push(' ');
                    }
                }
                Kind::DeleteLastWord => {
                    strip_trailing(&mut out, &[' ', ',', '.', ';', ':']);
                    delete_last_word(&mut out);
                    strip_trailing_spaces_keep_newline(&mut out);
                    skip_chars(&chars, &mut i, &[' ', ',', '.', ';', ':']);
                    if needs_space_after(&out)
                        && i < chars.len()
                        && !is_closing_or_trailing_punct(chars[i])
                    {
                        out.push(' ');
                    }
                }
            }
            continue;
        }

        let c = chars[i];
        if c == '\n' {
            strip_trailing_spaces_keep_newline(&mut out);
        }
        out.push(c);
        i += 1;
    }

    strip_trailing_spaces_keep_newline(&mut out);
    out
}

/// Folds a single character to lowercase and strips accents from Latin vowels,
/// keeping `ñ` distinct from `n`.
fn fold_char(c: char) -> char {
    let lower = c.to_lowercase().next().unwrap_or(c);
    match lower {
        'á' | 'à' | 'ä' | 'â' => 'a',
        'é' | 'è' | 'ë' | 'ê' => 'e',
        'í' | 'ì' | 'ï' | 'î' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' => 'o',
        'ú' | 'ù' | 'ü' | 'û' => 'u',
        other => other,
    }
}

fn find_command(chars: &[char], folded: &[char], start: usize) -> Option<(usize, Kind)> {
    if start > 0 && chars[start - 1].is_alphanumeric() {
        return None;
    }
    for &(phrase, kind) in COMMANDS {
        let len = phrase.len();
        if start + len > folded.len() {
            continue;
        }
        if start + len < chars.len() && chars[start + len].is_alphanumeric() {
            continue;
        }
        if folded[start..start + len]
            .iter()
            .copied()
            .eq(phrase.chars())
        {
            return Some((len, kind));
        }
    }
    None
}

fn strip_trailing(out: &mut String, chars: &[char]) {
    while out.ends_with(chars) {
        out.pop();
    }
}

fn strip_trailing_spaces_keep_newline(out: &mut String) {
    while out
        .chars()
        .next_back()
        .is_some_and(|c| c.is_whitespace() && c != '\n')
    {
        out.pop();
    }
}

fn skip_chars(chars: &[char], i: &mut usize, to_skip: &[char]) {
    while *i < chars.len() && to_skip.contains(&chars[*i]) {
        *i += 1;
    }
}

fn needs_space_after(out: &str) -> bool {
    let mut rev = out.chars().rev();
    let Some(last) = rev.next() else {
        return false;
    };
    if last == '"' {
        // An opening quote follows start-of-text, whitespace or another
        // opening mark; a closing quote follows text and needs a space.
        return rev.next().is_some_and(|prev| {
            !prev.is_whitespace() && !matches!(prev, '(' | '[' | '{' | '«' | '¿' | '¡')
        });
    }
    !matches!(last, '\n' | ' ' | '(' | '[' | '{' | '«' | '¿' | '¡')
}

fn is_closing_or_trailing_punct(c: char) -> bool {
    matches!(
        c,
        ')' | ']' | '}' | '"' | '»' | '.' | ',' | ';' | ':' | '?' | '!' | '\n'
    ) || c.is_whitespace()
}

fn delete_last_word(out: &mut String) {
    let mut removed_word_char = false;
    while let Some(c) = out.chars().next_back() {
        if c.is_whitespace() {
            break;
        }
        if matches!(c, '(' | '[' | '{' | '«' | '¿' | '¡') || (removed_word_char && c == '"') {
            break;
        }
        if c.is_alphanumeric() {
            removed_word_char = true;
        }
        out.pop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Options, postprocess};
    use std::collections::HashSet;

    fn pp(s: &str) -> String {
        postprocess(s, &Options::default())
    }

    #[test]
    fn commands_table_is_sorted_longest_first_and_folded() {
        let mut seen = HashSet::new();
        for &(phrase, _) in COMMANDS {
            assert!(phrase.is_ascii(), "command phrase must be ASCII: {phrase}");
            assert!(
                phrase.chars().all(|c| fold_char(c) == c),
                "command phrase must be already folded: {phrase}"
            );
            assert!(seen.insert(phrase), "duplicate command phrase: {phrase}");
        }
        for pair in COMMANDS.windows(2) {
            assert!(
                pair[0].0.len() >= pair[1].0.len(),
                "commands must be sorted longest-first: {:?} before {:?}",
                pair[0].0,
                pair[1].0
            );
        }
    }

    #[test]
    fn accent_and_case_insensitive_vowel_folding() {
        assert_eq!(pp("hola nueva linea adios"), "Hola\nAdios");
        assert_eq!(pp("hola NUEVA LÍNEA adiós"), "Hola\nAdiós");
        assert_eq!(pp("uno nuevo parrafo dos"), "Uno\n\nDos");
        assert_eq!(pp("uno Nuevo Párrafo dos"), "Uno\n\nDos");
        assert_eq!(pp("uno new line dos"), "Uno\nDos");

        for c in ['á', 'à', 'ä', 'â', 'Á', 'À', 'Ä', 'Â'] {
            assert_eq!(fold_char(c), 'a');
        }
        for c in ['é', 'è', 'ë', 'ê', 'É', 'È', 'Ë', 'Ê'] {
            assert_eq!(fold_char(c), 'e');
        }
        for c in ['í', 'ì', 'ï', 'î', 'Í', 'Ì', 'Ï', 'Î'] {
            assert_eq!(fold_char(c), 'i');
        }
        for c in ['ó', 'ò', 'ö', 'ô', 'Ó', 'Ò', 'Ö', 'Ô'] {
            assert_eq!(fold_char(c), 'o');
        }
        for c in ['ú', 'ù', 'ü', 'û', 'Ú', 'Ù', 'Ü', 'Û'] {
            assert_eq!(fold_char(c), 'u');
        }
    }

    #[test]
    fn keeps_enie_distinct_from_n() {
        assert_eq!(pp("hola nueva líñea adiós"), "Hola nueva líñea adiós");
        assert_eq!(fold_char('Ñ'), 'ñ');
        assert_eq!(fold_char('ñ'), 'ñ');
        assert_ne!(fold_char('ñ'), 'n');
    }

    #[test]
    fn handles_unicode_byte_length_change_without_bailing() {
        // Turkish dotted capital 'İ' expands to 2 chars (3 bytes) on to_lowercase().
        assert_eq!(pp("İstanbul nueva línea adiós"), "İstanbul\nAdiós");
    }

    #[test]
    fn word_boundaries_prevent_partial_word_matches() {
        assert_eq!(pp("renueva línea"), "Renueva línea");
        assert_eq!(pp("nueva líneas"), "Nueva líneas");
        assert_eq!(pp("dos puntosx"), "Dos puntosx");
        assert_eq!(pp("asemicolon"), "Asemicolon");
        assert_eq!(pp("semicolons"), "Semicolons");
    }

    #[test]
    fn ambiguous_single_words_are_not_commands() {
        assert_eq!(
            pp("coma punto colon period borrar"),
            "Coma punto colon period borrar"
        );
    }

    #[test]
    fn spanish_punctuation_commands() {
        assert_eq!(pp("primera punto y seguido segunda"), "Primera. Segunda");
        assert_eq!(pp("esto es todo punto final"), "Esto es todo.");
        assert_eq!(pp("esto es todo, punto final."), "Esto es todo.");
        assert_eq!(pp("uno punto y coma dos"), "Uno; dos");
        assert_eq!(pp("lista dos puntos pan"), "Lista: pan");
        assert_eq!(pp("que tal cerrar interrogacion bien"), "Que tal? Bien");
        assert_eq!(pp("que tal cierra interrogación"), "Que tal?");
        assert_eq!(pp("genial cerrar exclamacion si"), "Genial! Si");
        assert_eq!(pp("genial cierra exclamación"), "Genial!");
    }

    #[test]
    fn english_punctuation_commands() {
        assert_eq!(pp("how are you question mark fine"), "How are you? Fine");
        assert_eq!(pp("watch out exclamation mark now"), "Watch out! Now");
        assert_eq!(pp("first semicolon second"), "First; second");
        assert_eq!(pp("end full stop next"), "End. Next");
        assert_eq!(pp("end full stop"), "End.");
    }

    #[test]
    fn opening_and_closing_spanish_question_and_exclamation() {
        assert_eq!(
            pp("signo de interrogación cómo estás cerrar interrogación"),
            "¿Cómo estás?"
        );
        assert_eq!(
            pp("abrir interrogacion todo bien cierra interrogacion"),
            "¿Todo bien?"
        );
        assert_eq!(
            pp("hola. abre interrogación vienes cerrar interrogación"),
            "Hola. ¿Vienes?"
        );
        assert_eq!(
            pp("signo de exclamación qué alegría cerrar exclamación"),
            "¡Qué alegría!"
        );
        assert_eq!(
            pp("hola! abrir exclamacion bravo cierra exclamacion"),
            "Hola! ¡Bravo!"
        );
        assert_eq!(
            pp("dijo dos puntos abre exclamación genial cerrar exclamación"),
            "Dijo: ¡genial!"
        );
    }

    #[test]
    fn parentheses_and_quotes_spanish_and_english() {
        assert_eq!(
            pp("hola abrir paréntesis como ejemplo cerrar paréntesis adiós"),
            "Hola (como ejemplo) adiós"
        );
        assert_eq!(
            pp("hola abre parentesis nota cierra parentesis, gracias"),
            "Hola (nota), gracias"
        );
        assert_eq!(
            pp("hello open parenthesis note close parenthesis world"),
            "Hello (note) world"
        );
        assert_eq!(
            pp("dijo abrir comillas hola cerrar comillas ayer"),
            "Dijo \"hola\" ayer"
        );
        assert_eq!(
            pp("dijo abre comillas hola cierra comillas punto final"),
            "Dijo \"hola\"."
        );
        assert_eq!(
            pp("she said open quote hi close quote yesterday"),
            "She said \"hi\" yesterday"
        );
    }

    #[test]
    fn preserves_sentence_punctuation_inside_parens_and_quotes() {
        assert_eq!(
            pp("dijo abrir comillas hola cerrar interrogación cerrar comillas"),
            "Dijo \"hola?\""
        );
        assert_eq!(
            pp("dijo abrir comillas hola punto final cerrar comillas"),
            "Dijo \"hola.\""
        );
        assert_eq!(
            pp("nota abrir paréntesis ver capítulo 2. cerrar paréntesis"),
            "Nota (ver capítulo 2.)"
        );
    }

    #[test]
    fn nested_opening_and_closing_marks() {
        assert_eq!(
            pp("hola abrir paréntesis abrir comillas mundo cerrar comillas cerrar paréntesis"),
            "Hola (\"mundo\")"
        );
        assert_eq!(
            pp("abrir exclamación abrir interrogación qué cerrar interrogación cerrar exclamación"),
            "¡¿Qué?!"
        );
        assert_eq!(
            pp(
                "dijo dos puntos abrir comillas abrir interrogación vienes cerrar interrogación cerrar comillas"
            ),
            "Dijo: \"¿vienes?\""
        );
    }

    #[test]
    fn opening_mark_after_newline_has_no_leading_space() {
        assert_eq!(
            pp("hola nueva línea abrir interrogación cómo estás cerrar interrogación"),
            "Hola\n¿Cómo estás?"
        );
    }

    #[test]
    fn delete_last_word_variants_and_edge_cases() {
        assert_eq!(pp("hola mundo borrar última palabra amigos"), "Hola amigos");
        assert_eq!(pp("hola mundo borra ultima palabra"), "Hola");
        assert_eq!(pp("hello world delete last word friends"), "Hello friends");
        assert_eq!(pp("hola borrar última palabra"), "");
        assert_eq!(pp("borrar última palabra hola"), "Hola");
        assert_eq!(pp("borrar última palabra"), "");
        assert_eq!(pp("hola borrar última palabra adiós"), "Adiós");
    }

    #[test]
    fn delete_last_word_after_newline_and_chained() {
        assert_eq!(
            pp("hola nueva línea malo borrar última palabra bueno"),
            "Hola\nBueno"
        );
        assert_eq!(
            pp("hola nueva línea borrar última palabra bueno"),
            "Hola\nBueno"
        );
        assert_eq!(
            pp("uno dos tres borrar última palabra borrar última palabra cuatro"),
            "Uno cuatro"
        );
        assert_eq!(pp("uno dos, borrar última palabra, tres"), "Uno tres");
        assert_eq!(pp("uno dos borrar última palabra punto final"), "Uno.");
        assert_eq!(
            pp("abrir paréntesis malo borrar última palabra bueno cerrar paréntesis"),
            "(Bueno)"
        );
        assert_eq!(
            pp("abrir interrogación malo borrar última palabra bueno cerrar interrogación"),
            "¿Bueno?"
        );
        assert_eq!(
            pp("dijo abrir comillas malo borrar última palabra bueno cerrar comillas"),
            "Dijo \"bueno\""
        );
        assert_eq!(
            pp("dijo abrir comillas hola cerrar comillas abrir paréntesis nota cerrar paréntesis"),
            "Dijo \"hola\" (nota)"
        );
        assert_eq!(
            pp("dijo abrir comillas hola cerrar comillas malo borrar última palabra bueno"),
            "Dijo \"hola\" bueno"
        );
    }

    #[test]
    fn no_trailing_spaces_before_newline_or_at_end() {
        assert_eq!(apply("hola   \nadiós   "), "hola\nadiós");
        assert_eq!(pp("hola nueva línea adiós punto final"), "Hola\nAdiós.");
        assert_eq!(pp("hola punto y aparte"), "Hola.\n");
    }
}
