//! "Did you mean ...?" suggestions based on Levenshtein distance.

/// Computes the Levenshtein (edit) distance between two strings.
///
/// Implemented by hand with a rolling row, using `char`s so that
/// non-ASCII input is measured in characters rather than bytes.
/// Costs: insertion = deletion = substitution = 1.
///
/// ```
/// assert_eq!(bot_command_core::suggestion::levenshtein("kitten", "sitting"), 3);
/// assert_eq!(bot_command_core::suggestion::levenshtein("ping", "ping"), 0);
/// ```
pub fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();

    if a.is_empty() {
        return b.len();
    }
    if b.is_empty() {
        return a.len();
    }

    // prev[j] = distance between a[..i] and b[..j] for the previous i.
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut curr = vec![0usize; b.len() + 1];

    for (i, ca) in a.iter().enumerate() {
        curr[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            let deletion = prev[j + 1] + 1;
            let insertion = curr[j] + 1;
            let substitution = prev[j] + cost;
            curr[j + 1] = deletion.min(insertion).min(substitution);
        }
        std::mem::swap(&mut prev, &mut curr);
    }

    prev[b.len()]
}

/// Suggests the closest candidate to `input` when it is close enough.
///
/// Returns `None` when no candidate is within `max_distance`, when the list is
/// empty, or when the input already matches a candidate exactly.
/// Ties are broken by the order of `candidates`, so pass a sorted list for
/// deterministic output.
pub fn suggest<'a, I>(input: &str, candidates: I, max_distance: usize) -> Option<String>
where
    I: IntoIterator<Item = &'a str>,
{
    let input_lower = input.to_lowercase();
    let mut best: Option<(usize, &str)> = None;

    for candidate in candidates {
        let candidate_lower = candidate.to_lowercase();
        if candidate_lower == input_lower {
            return None;
        }
        let distance = levenshtein(&input_lower, &candidate_lower);
        if distance <= max_distance && best.is_none_or(|(d, _)| distance < d) {
            best = Some((distance, candidate));
        }
    }

    best.map(|(_, name)| name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_strings_have_zero_distance() {
        assert_eq!(levenshtein("ping", "ping"), 0);
        assert_eq!(levenshtein("", ""), 0);
    }

    #[test]
    fn classic_examples() {
        assert_eq!(levenshtein("kitten", "sitting"), 3);
        assert_eq!(levenshtein("flaw", "lawn"), 2);
        assert_eq!(levenshtein("saturday", "sunday"), 3);
    }

    #[test]
    fn empty_operands() {
        assert_eq!(levenshtein("", "abc"), 3);
        assert_eq!(levenshtein("abc", ""), 3);
    }

    #[test]
    fn works_with_unicode_characters() {
        // Measured in chars, not bytes.
        assert_eq!(levenshtein("halo", "hallo"), 1);
        assert_eq!(levenshtein("büku", "buku"), 1);
        assert_eq!(levenshtein("日本", "日本語"), 1);
    }

    #[test]
    fn symmetric() {
        assert_eq!(levenshtein("abc", "xyz"), levenshtein("xyz", "abc"));
    }

    #[test]
    fn suggests_close_candidate() {
        let cmds = ["ban", "balance", "help", "ping"];
        assert_eq!(suggest("pign", cmds, 2), Some("ping".to_string()));
        assert_eq!(suggest("hep", cmds, 2), Some("help".to_string()));
    }

    #[test]
    fn no_suggestion_when_too_far() {
        let cmds = ["ban", "help", "ping"];
        assert_eq!(suggest("zzzzzz", cmds, 2), None);
    }

    #[test]
    fn exact_match_does_not_suggest_itself() {
        let cmds = ["ban", "help", "ping"];
        assert_eq!(suggest("help", cmds, 2), None);
    }

    #[test]
    fn suggestion_is_case_insensitive_but_preserves_candidate_case() {
        let cmds = ["Ping", "Help"];
        assert_eq!(suggest("PIGN", cmds, 2), Some("Ping".to_string()));
    }

    #[test]
    fn empty_candidate_list() {
        let empty: [&str; 0] = [];
        assert_eq!(suggest("anything", empty, 2), None);
    }

    #[test]
    fn closest_candidate_wins() {
        let cmds = ["pong", "ping"];
        // "pign" -> ping = 2 (two substitutions), pong = 3
        assert_eq!(suggest("pign", cmds, 3), Some("ping".to_string()));
    }
}
