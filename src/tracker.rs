//! Suivi de la lecture : aligne les derniers mots entendus sur le script pour
//! savoir où en est la lectrice, y compris quand elle reprend une phrase,
//! saute un passage ou que la reconnaissance se trompe sur un mot.

use crate::numbers;
use crate::script::Script;
use std::collections::VecDeque;

/// Nombre de mots entendus gardés pour l'alignement.
const HEARD: usize = 8;
/// Fenêtre de recherche autour de la position (en mots élémentaires).
const BACK: usize = 60;
const AHEAD: usize = 120;

struct Tok {
    text: String,
    /// Rang du mot du script (`Script::words`) d'où vient ce morceau.
    word: usize,
}

pub struct Tracker {
    toks: Vec<Tok>,
    /// Prochain morceau attendu.
    pos: usize,
    heard: VecDeque<String>,
    word_count: usize,
}

impl Tracker {
    /// `tracked(i)` : le mot `i` du script fait-il partie de ce qui se dit ?
    pub fn new(script: &Script, tracked: impl Fn(usize) -> bool) -> Self {
        let words = &script.words;
        let mut toks = Vec::new();
        let mut i = 0;
        while i < words.len() {
            if !tracked(i) {
                i += 1;
                continue;
            }
            // « 35 400 » : le script coupe les milliers par une espace fine.
            let mut raw = words[i].norm.clone();
            let mut j = i + 1;
            while j < words.len()
                && tracked(j)
                && words[j].block == words[i].block
                && raw.chars().all(|c| c.is_ascii_digit())
                && words[j].norm.len() == 3
                && words[j].norm.chars().all(|c| c.is_ascii_digit())
            {
                raw.push_str(&words[j].norm);
                j += 1;
            }
            for t in pieces(&raw) {
                toks.push(Tok { text: t, word: i });
            }
            i = j;
        }
        Self { toks, pos: 0, heard: VecDeque::new(), word_count: words.len() }
    }

    /// Position actuelle, en rang de mot du script.
    pub fn word(&self) -> usize {
        self.toks.get(self.pos).map_or(self.word_count, |t| t.word)
    }

    /// Recalage manuel (clavier, clic).
    pub fn set_word(&mut self, word: usize) {
        self.pos = self.toks.iter().position(|t| t.word >= word).unwrap_or(self.toks.len());
        self.heard.clear();
    }

    /// Un mot vient d'être entendu. Renvoie la nouvelle position (rang de mot)
    /// si elle a changé.
    pub fn hear(&mut self, word: &str) -> Option<usize> {
        let before = self.word();
        let mut moved = false;
        for p in pieces(word) {
            self.heard.push_back(p);
            if self.heard.len() > HEARD {
                self.heard.pop_front();
            }
            if let Some(np) = self.align() {
                self.pos = np;
                moved = true;
            }
        }
        (moved && self.word() != before).then(|| self.word())
    }

    /// Meilleure position après le dernier mot entendu, si elle est assez sûre.
    fn align(&self) -> Option<usize> {
        let heard: Vec<&str> = self.heard.iter().map(String::as_str).collect();
        let k = heard.len();
        if k == 0 || self.toks.is_empty() {
            return None;
        }
        let lo = self.pos.saturating_sub(BACK);
        let hi = (self.pos + AHEAD).min(self.toks.len());
        let w = hi - lo;
        // Alignement local (Smith-Waterman) : h[i][j] = meilleur score d'un
        // alignement qui finit sur le i-ème mot entendu et le j-ème du script.
        const SKIP_SCRIPT: f32 = 0.6;
        const SKIP_HEARD: f32 = 0.8;
        let mut h = vec![vec![0f32; w + 1]; k + 1];
        let mut last_match = vec![f32::NEG_INFINITY; w + 1];
        for i in 1..=k {
            for j in 1..=w {
                let sim = similarity(heard[i - 1], &self.toks[lo + j - 1].text);
                let diag = h[i - 1][j - 1] + if sim >= 0.75 { 2.0 * sim } else { -1.0 };
                let v = diag.max(h[i - 1][j] - SKIP_HEARD).max(h[i][j - 1] - SKIP_SCRIPT).max(0.0);
                h[i][j] = v;
                if i == k && sim >= 0.75 {
                    last_match[j] = diag;
                }
            }
        }
        // Le dernier mot entendu doit correspondre à un mot du script.
        let mut best: Option<(f32, usize)> = None;
        for j in 1..=w {
            let score = last_match[j];
            if !score.is_finite() {
                continue;
            }
            let cand = lo + j; // morceau suivant celui reconnu
            let d = cand as i64 - self.pos as i64;
            let (penalty, need) = match d {
                0 => continue, // dernier mot répété : pas de changement
                1..=4 => (0.0, 1.5),
                5.. => (0.03 * (d - 4) as f32, 4.5),
                _ => (1.0 + 0.04 * (-d) as f32, 5.5),
            };
            let adjusted = score - penalty;
            if adjusted >= need && best.is_none_or(|(b, _)| adjusted > b) {
                best = Some((adjusted, cand));
            }
        }
        best.map(|(_, c)| c)
    }
}

/// Découpe un mot en morceaux comparables : « l'allume » → l, allume ;
/// « 2022 » → deux, mille, vingt, deux ; « % » → pour, cent.
pub fn pieces(word: &str) -> Vec<String> {
    let mut out = Vec::new();
    let w = word.replace('’', "'");
    for part in w.split(|c: char| c.is_whitespace() || c == '\'' || c == '-' || c == '–') {
        if part.is_empty() {
            continue;
        }
        let trimmed = part.trim_matches(|c: char| !c.is_alphanumeric() && !"%$€".contains(c));
        if let Some(spelled) = numbers::spell(trimmed.trim_end_matches(['%', '$', '€'])) {
            out.extend(spelled.iter().map(|s| fold(s)));
        } else {
            let f = fold(trimmed);
            if !f.is_empty() {
                out.push(f);
            }
        }
        for (sym, said) in [("%", &["pour", "cent"][..]), ("$", &["dollars"]), ("€", &["euros"])] {
            if trimmed.contains(sym) {
                out.extend(said.iter().map(|s| s.to_string()));
            }
        }
    }
    out
}

/// Minuscules sans accents ni ponctuation.
fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        match c {
            'à' | 'â' | 'ä' | 'á' => out.push('a'),
            'é' | 'è' | 'ê' | 'ë' => out.push('e'),
            'î' | 'ï' | 'í' => out.push('i'),
            'ô' | 'ö' | 'ó' => out.push('o'),
            'ù' | 'û' | 'ü' | 'ú' => out.push('u'),
            'ç' => out.push('c'),
            'ÿ' => out.push('y'),
            'œ' => out.push_str("oe"),
            'æ' => out.push_str("ae"),
            c if c.is_alphanumeric() => out.push(c),
            _ => {}
        }
    }
    out
}

/// Ressemblance de deux mots entre 0 et 1 (distance d'édition).
fn similarity(a: &str, b: &str) -> f32 {
    if a == b {
        return 1.0;
    }
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let n = a.len().max(b.len());
    // Les mots très courts doivent être identiques (« le » ≠ « la »).
    if n <= 3 {
        return 0.0;
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        prev = cur;
    }
    1.0 - prev[b.len()] as f32 / n as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script;

    const TEXTE: &str = "# Intro\n\nEn 2022, Spotify vend un petit boîtier à fixer dans la voiture.\n\n**[À L’ÉCRAN]** « Car Thing · 89,99 $ »\n\n**[VOIX 2]** « Attends, ils te le vendent ? »\n\nUn peu plus de deux ans plus tard, en mai 2024, Spotify annonce qu’il cessera de fonctionner le 9 décembre. Et pour celles et ceux qui se demandent quoi en faire, sa page d’aide est claire.\n";

    fn setup() -> (script::Script, Tracker) {
        let s = script::parse(TEXTE, &[]);
        let words = s.words.clone();
        let t = Tracker::new(&s, |i| !words[i].other);
        (s, t)
    }

    fn say(t: &mut Tracker, phrase: &str) {
        for w in phrase.split_whitespace() {
            t.hear(w);
        }
    }

    fn current(s: &script::Script, t: &Tracker) -> String {
        s.words.get(t.word()).map_or("<fin>".into(), |w| w.norm.clone())
    }

    #[test]
    fn lecture_simple() {
        let (s, mut t) = setup();
        say(&mut t, "en deux mille vingt-deux spotify vend un petit");
        assert_eq!(current(&s, &t), "boîtier");
    }

    #[test]
    fn erreurs_de_reconnaissance() {
        let (s, mut t) = setup();
        // « boîte » au lieu de « boîtier », « fixé » au lieu de « fixer »
        say(&mut t, "en 2022 spotify vend un petit boîte à fixé dans la");
        assert_eq!(current(&s, &t), "voiture");
    }

    #[test]
    fn saute_ecran_et_autre_voix() {
        let (s, mut t) = setup();
        say(&mut t, "en 2022 spotify vend un petit boîtier à fixer dans la voiture");
        say(&mut t, "un peu plus de deux ans");
        assert_eq!(current(&s, &t), "plus");
    }

    #[test]
    fn reprise_de_phrase() {
        let (s, mut t) = setup();
        say(&mut t, "un peu plus de deux ans plus tard en mai 2024 spotify annonce");
        assert_eq!(current(&s, &t), "qu'il");
        // elle se trompe et reprend la phrase depuis le début
        say(&mut t, "un peu plus de deux ans plus");
        assert_eq!(current(&s, &t), "tard");
    }

    #[test]
    fn mots_parasites() {
        let (s, mut t) = setup();
        say(&mut t, "en 2022 euh spotify vend euh un petit boîtier");
        assert_eq!(current(&s, &t), "à");
    }

    #[test]
    fn saut_en_avant() {
        let (s, mut t) = setup();
        say(&mut t, "et pour celles et ceux qui se demandent");
        assert_eq!(current(&s, &t), "quoi");
    }

    #[test]
    fn un_mot_isole_ne_fait_pas_sauter_loin() {
        let (s, mut t) = setup();
        say(&mut t, "spotify");
        // « Spotify » existe plus loin aussi : un seul mot ne suffit pas pour y sauter
        assert!(t.word() < 10, "position {}", current(&s, &t));
    }

    #[test]
    fn morceaux() {
        assert_eq!(pieces("l’allume,"), vec!["l", "allume"]);
        assert_eq!(pieces("40 %"), vec!["quarante", "pour", "cent"]);
        assert_eq!(pieces("%"), vec!["pour", "cent"]);
        assert_eq!(pieces("Écran"), vec!["ecran"]);
    }
}
