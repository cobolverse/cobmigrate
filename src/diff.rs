//! Line differences, for --diff and the playground.

/// `(' ' | '-' | '+', line)` for every line of both texts, in order. Rewrites
/// touch few lines, so looking a short way ahead for the next common line is
/// enough.
pub fn lines<'a>(old: &'a str, new: &'a str) -> Vec<(char, &'a str)> {
    let (a, b): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    let (mut i, mut j) = (0, 0);
    let mut out = Vec::new();
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i] == b[j] {
            out.push((' ', a[i]));
            i += 1;
            j += 1;
            continue;
        }
        // the nearest pair of equal lines ahead
        let (mut di, mut dj) = (a.len() - i, b.len() - j);
        'found: for d in 1..=60 {
            for x in 0..=d {
                let y = d - x;
                if i + x < a.len() && j + y < b.len() && a[i + x] == b[j + y] {
                    (di, dj) = (x, y);
                    break 'found;
                }
            }
        }
        out.extend(a[i..i + di].iter().map(|l| ('-', *l)));
        out.extend(b[j..j + dj].iter().map(|l| ('+', *l)));
        i += di;
        j += dj;
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn finds_the_changed_lines() {
        let d = super::lines("a\nb\nc\nd\n", "a\nX\nY\nc\nd\ne\n");
        let s: String = d.iter().map(|(o, l)| format!("{o}{l} ")).collect();
        assert_eq!(s, " a -b +X +Y  c  d +e ");
    }
}
