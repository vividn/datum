//! «Did you mean»: the words near one no level knows (da-1h170). Run only on
//! the unknown-word path, so a word that resolves pays nothing.

/// Up to three of `candidates` near `word`, nearest first, then by name: one
/// edit away (two for a word of five characters or more), a swap of two
/// neighbors one edit, or one that `word`, three characters or more, starts,
/// which counts as one edit however much longer it is. Case is ignored.
pub fn near_misses<'a>(word: &str, candidates: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let typed = word.to_lowercase();
    let len = typed.chars().count();
    let reach = if len >= 5 { 2 } else { 1 };
    let mut near: Vec<(usize, &str)> = candidates
        .into_iter()
        .filter(|c| *c != word)
        .filter_map(|c| {
            let lower = c.to_lowercase();
            let far = match len >= 3 && lower.starts_with(&typed) {
                true => 1,
                false => distance(&typed, &lower),
            };
            (far <= reach).then_some((far, c))
        })
        .collect();
    near.sort();
    near.dedup_by(|a, b| a.1 == b.1);
    near.into_iter()
        .take(3)
        .map(|(_, c)| c.to_string())
        .collect()
}

/// Edits between `a` and `b`, a swap of two neighbors one of them (the
/// optimal string alignment distance): `tial` is one from `tail`.
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut d = vec![vec![0; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    d[0] = (0..=b.len()).collect();
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[a.len()][b.len()]
}

#[cfg(test)]
mod tests {
    use super::near_misses;

    #[test]
    fn a_typo_a_swap_and_a_start_are_near() {
        let words = ["coffee", "tail", "environment", "tea", "mood"];
        assert_eq!(near_misses("cofee", words), ["coffee"]);
        assert_eq!(near_misses("tial", words), ["tail"]);
        assert_eq!(near_misses("envi", words), ["environment"]);
        assert_eq!(near_misses("Coffe", words), ["coffee"]);
    }

    #[test]
    fn a_far_word_has_none_and_the_nearest_come_first() {
        assert!(near_misses("zzz", ["coffee", "tea"]).is_empty());
        assert_eq!(near_misses("te", ["tea"]), ["tea"]);
        assert_eq!(
            near_misses("mod", ["mode", "mood", "moo"]),
            ["mode", "moo", "mood"]
        );
        assert_eq!(
            near_misses("abcdef", ["abcdxy", "abcdeg", "abcdef"]),
            ["abcdeg", "abcdxy"]
        );
    }
}
