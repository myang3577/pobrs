//! The distance of a typed word from a line that does not contain it: skipped letters, such as
//! `clsbd` for "Close Build", and typing errors, such as `lihgtning` for "Lightning".

/// The cost of a skip to the start of a later word.
const WORD_SKIP: u32 = 1;
/// The cost of a skip to a letter inside a word.
const LETTER_SKIP: u32 = 2;
/// The cost of a typing error: a wrong, missing, extra, or swapped letter.
const TYPING_ERROR: u32 = 3;

/// The longest word that must skip less than the others, because it is close to too many lines.
const MAX_SHORT_LENGTH: usize = 4;
/// The shortest word that can have a typing error.
const MIN_ERROR_LENGTH: usize = 4;
/// The shortest word that can have two typing errors.
const MIN_TWO_ERRORS_LENGTH: usize = 8;

/// How far `word`, which is in lower case, is from `line`. `None` when they are not close.
pub(super) fn distance(line: &str, word: &str) -> Option<u32> {
    let word: Vec<char> = word.chars().collect();
    let line: Vec<char> = line.to_lowercase().chars().collect();
    let skips = skip_distance(&line, &word);
    let errors = line
        .split(|c| !c.is_alphanumeric())
        .filter_map(|line_word| typing_errors(line_word, &word))
        .min()
        .map(|errors| errors * TYPING_ERROR);
    skips.into_iter().chain(errors).min()
}

/// The lowest cost to find the letters of `word` in order in `line`, from the start of a word of
/// the line. `None` when the cost is too high for the length of `word`.
fn skip_distance(line: &[char], word: &[char]) -> Option<u32> {
    let (&first, rest) = word.split_first()?;
    // The lowest cost of the letters so far when the last of them is at each position.
    let mut costs: Vec<Option<u32>> = (0..line.len())
        .map(|at| (line[at] == first && starts_word(line, at)).then_some(0))
        .collect();
    for &letter in rest {
        let mut before = None;
        let mut next = vec![None; line.len()];
        for at in 1..line.len() {
            if line[at] == letter {
                let skipped = before.map(|cost: u32| cost + skip_cost(line, at));
                next[at] = costs[at - 1].into_iter().chain(skipped).min();
            }
            before = before.into_iter().chain(costs[at - 1]).min();
        }
        costs = next;
    }
    let limit = if word.len() <= MAX_SHORT_LENGTH {
        word.len() - 1
    } else {
        word.len()
    };
    let limit = u32::try_from(limit).ok()?;
    costs
        .into_iter()
        .flatten()
        .min()
        .filter(|cost| *cost <= limit)
}

/// Whether a word of `line` starts at `at`.
fn starts_word(line: &[char], at: usize) -> bool {
    line[at].is_alphanumeric() && (at == 0 || !line[at - 1].is_alphanumeric())
}

/// The cost of a skip to the letter at `at`.
fn skip_cost(line: &[char], at: usize) -> u32 {
    if starts_word(line, at) {
        WORD_SKIP
    } else {
        LETTER_SKIP
    }
}

/// The typing errors in `word` when the user means `line_word` or its start. `None` when there are
/// too many for the length of `word`, or when the first letters differ.
fn typing_errors(line_word: &[char], word: &[char]) -> Option<u32> {
    if word.len() < MIN_ERROR_LENGTH || line_word.first() != word.first() {
        return None;
    }
    let limit = if word.len() < MIN_TWO_ERRORS_LENGTH {
        1
    } else {
        2
    };
    // The errors between the letters of `word` so far and each start of `line_word`, for the last
    // two letters of `word`.
    let mut row: Vec<u32> = (0..).take(line_word.len() + 1).collect();
    let mut row_before = row.clone();
    for (at, &letter) in word.iter().enumerate() {
        let mut next = vec![row[0] + 1];
        for (column, &line_letter) in line_word.iter().enumerate() {
            let wrong = row[column] + u32::from(letter != line_letter);
            let one_side = row[column + 1].min(next[column]) + 1;
            let is_swap = at > 0
                && column > 0
                && letter == line_word[column - 1]
                && word[at - 1] == line_letter;
            let swapped = is_swap.then(|| row_before[column - 1] + 1);
            next.push(swapped.into_iter().fold(wrong.min(one_side), u32::min));
        }
        row_before = std::mem::replace(&mut row, next);
    }
    row.into_iter().min().filter(|errors| *errors <= limit)
}

#[cfg(test)]
mod tests {
    use super::distance;

    #[test]
    fn skips_letters_from_the_start_of_a_word() {
        assert_eq!(distance("Close Build", "clsbd"), Some(5));
        assert_eq!(distance("Headhunter", "hdhntr"), Some(6));
        assert_eq!(distance("The Headhunter", "hdhntr"), Some(6));
        assert_eq!(distance("Chaos Inoculation", "ci"), Some(1));
        assert_eq!(distance("Chaos Inoculation", "chino"), Some(1));
        assert_eq!(distance("Headhunter", "eadhntr"), None);
    }

    #[test]
    fn a_short_word_skips_only_to_the_start_of_a_word() {
        assert_eq!(distance("Tree", "te"), None);
        assert_eq!(distance("Build", "bld"), Some(2));
        assert_eq!(distance("Tree", "x"), None);
        assert_eq!(distance("Tree", ""), None);
    }

    #[test]
    fn many_skips_are_not_close() {
        assert_eq!(distance("Strength has a value here", "save"), None);
    }

    #[test]
    fn finds_a_word_with_typing_errors() {
        assert_eq!(distance("Lightning Damage", "lihgtning"), Some(3));
        assert_eq!(distance("Increased Damage", "damgae"), Some(3));
        assert_eq!(distance("Resistance", "resistamce"), Some(3));
        assert_eq!(distance("Resistance", "resisstamce"), Some(6));
        // The user still types the word.
        assert_eq!(distance("Configuration", "confih"), Some(3));
        assert_eq!(distance("Gold", "cold"), None);
        assert_eq!(distance("Life", "lore"), None);
    }

    #[test]
    fn a_skip_is_closer_than_a_typing_error() {
        assert_eq!(distance("Skill Tree", "sktree"), Some(1));
    }

    #[test]
    fn lines_can_have_any_letters() {
        assert_eq!(distance("Éclair Üben", "éü"), Some(1));
        assert_eq!(distance("", "tree"), None);
    }
}
