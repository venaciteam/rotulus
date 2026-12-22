//! Nombres écrits en chiffres → mots français, pour comparer « 2022 » du
//! script à « deux mille vingt-deux » entendu (ou l'inverse).

const UNITS: [&str; 17] = [
    "zéro", "un", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix", "onze",
    "douze", "treize", "quatorze", "quinze", "seize",
];
const TENS: [&str; 7] = ["", "dix", "vingt", "trente", "quarante", "cinquante", "soixante"];

fn below_100(n: u64, out: &mut Vec<String>) {
    let push = |out: &mut Vec<String>, s: &str| out.push(s.to_string());
    match n {
        0..=16 => push(out, UNITS[n as usize]),
        17..=19 => {
            push(out, "dix");
            push(out, UNITS[(n - 10) as usize]);
        }
        20..=69 => {
            let (t, u) = (n / 10, n % 10);
            push(out, TENS[t as usize]);
            if u == 1 {
                push(out, "et");
            }
            if u > 0 {
                push(out, UNITS[u as usize]);
            }
        }
        70..=79 => {
            push(out, "soixante");
            if n == 71 {
                push(out, "et");
            }
            below_100(n - 60, out);
        }
        _ => {
            push(out, "quatre");
            push(out, if n == 80 { "vingts" } else { "vingt" });
            if n > 80 {
                below_100(n - 80, out);
            }
        }
    }
}

fn below_1000(n: u64, out: &mut Vec<String>) {
    let (h, r) = (n / 100, n % 100);
    if h > 0 {
        if h > 1 {
            below_100(h, out);
        }
        out.push(if h > 1 && r == 0 { "cents" } else { "cent" }.to_string());
    }
    if r > 0 || h == 0 {
        below_100(r, out);
    }
}

/// Entier en mots (« 2022 » → deux mille vingt deux).
pub fn integer(n: u64) -> Vec<String> {
    let mut out = Vec::new();
    if n == 0 {
        out.push("zéro".into());
        return out;
    }
    let scales = [(1_000_000_000, "milliard"), (1_000_000, "million"), (1000, "mille")];
    let mut rest = n;
    for (value, name) in scales {
        let q = rest / value;
        if q > 0 {
            if !(value == 1000 && q == 1) {
                below_1000(q, &mut out);
            }
            let plural = q > 1 && value > 1000;
            out.push(if plural { format!("{name}s") } else { name.to_string() });
            rest %= value;
        }
    }
    if rest > 0 {
        below_1000(rest, &mut out);
    }
    out
}

/// Écriture d'un « mot » chiffré : « 2022 », « 89,99 », « 2,5 », « 40 % ».
/// Renvoie `None` si ce n'est pas un nombre.
pub fn spell(token: &str) -> Option<Vec<String>> {
    let t = token.replace(['\u{202f}', '\u{a0}', ' '], "");
    if t.is_empty() || !t.chars().next()?.is_ascii_digit() {
        return None;
    }
    let (int, dec) = match t.split_once([',', '.']) {
        Some((a, b)) => (a, Some(b)),
        None => (t.as_str(), None),
    };
    if !int.chars().all(|c| c.is_ascii_digit()) || int.len() > 12 {
        return None;
    }
    let mut out = integer(int.parse().ok()?);
    if let Some(d) = dec {
        if d.is_empty() || !d.chars().all(|c| c.is_ascii_digit()) || d.len() > 6 {
            return None;
        }
        out.push("virgule".into());
        // « 0,05 » se dit « zéro virgule zéro cinq »
        let zeros = d.chars().take_while(|&c| c == '0').count();
        for _ in 0..zeros.min(d.len() - 1) {
            out.push("zéro".into());
        }
        out.extend(integer(d.parse().ok()?));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(n: &str) -> String {
        spell(n).unwrap().join(" ")
    }

    #[test]
    fn nombres() {
        assert_eq!(s("2022"), "deux mille vingt deux");
        assert_eq!(s("71"), "soixante et onze");
        assert_eq!(s("80"), "quatre vingts");
        assert_eq!(s("91"), "quatre vingt onze");
        assert_eq!(s("200"), "deux cents");
        assert_eq!(s("201"), "deux cent un");
        assert_eq!(s("1001"), "mille un");
        assert_eq!(s("35400"), "trente cinq mille quatre cents");
        assert_eq!(s("2000000"), "deux millions");
        assert_eq!(s("89,99"), "quatre vingt neuf virgule quatre vingt dix neuf");
        assert_eq!(s("2,5"), "deux virgule cinq");
        assert_eq!(s("0,05"), "zéro virgule zéro cinq");
        assert!(spell("Model").is_none());
    }
}
