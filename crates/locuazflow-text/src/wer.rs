//! Word error rate, for benchmarks.

/// Lowercases, drops punctuation and splits into words, so "¡Hola, Ana!"
/// and "hola ana" compare equal. Accents are kept: "tu" and "tú" are
/// different words in Spanish.
pub fn normalize_words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

/// Edit distance between the words of `reference` and `hypothesis`
/// (substitutions + deletions + insertions), and the number of reference
/// words. WER is `errors / words`.
pub fn word_errors(reference: &str, hypothesis: &str) -> (usize, usize) {
    let r = normalize_words(reference);
    let h = normalize_words(hypothesis);
    // One row of the Levenshtein table at a time.
    let mut prev: Vec<usize> = (0..=h.len()).collect();
    for (i, rw) in r.iter().enumerate() {
        let mut row = Vec::with_capacity(h.len() + 1);
        row.push(i + 1);
        for (j, hw) in h.iter().enumerate() {
            let substitution = prev[j] + usize::from(rw != hw);
            row.push(substitution.min(prev[j + 1] + 1).min(row[j] + 1));
        }
        prev = row;
    }
    (prev[h.len()], r.len())
}

/// Word error rate in `0.0..`, or `None` for an empty reference.
pub fn wer(reference: &str, hypothesis: &str) -> Option<f32> {
    let (errors, words) = word_errors(reference, hypothesis);
    (words > 0).then(|| errors as f32 / words as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_after_normalising() {
        assert_eq!(wer("¡Hola, Ana! ¿Qué tal?", "hola ana qué tal"), Some(0.0));
    }

    #[test]
    fn counts_each_kind_of_error() {
        // substitution (tu→tú), deletion (por), insertion (ya)
        let (errors, words) = word_errors("no preguntes por tu país", "no preguntes tú país ya");
        assert_eq!((errors, words), (3, 5));
    }

    #[test]
    fn accents_matter() {
        assert_eq!(word_errors("qué", "que"), (1, 1));
    }

    #[test]
    fn empty_reference() {
        assert_eq!(wer("", "algo"), None);
        assert_eq!(wer("algo", ""), Some(1.0));
    }
}
