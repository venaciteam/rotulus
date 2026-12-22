//! Lecture d'un script Markdown (format d'Obsidian) :
//! tri de ce qui se dit, de ce qui s'affiche seulement et de ce qui disparaît.
//!
//! Règles :
//! - en-tête YAML, commentaires `%% … %%`, encadrés `> [!…]` et balises HTML
//!   (`<mark …>`) retirés ;
//! - tout ce qui suit le premier `---` (les sources) est ignoré ;
//! - `# Titre` : affiché, jamais attendu ;
//! - `**[À L'ÉCRAN]** …` : encart affiché, jamais attendu ;
//! - `**[VOIX 2]** …`, ou `**[NOM]** …` pour les noms donnés dans les réglages :
//!   réplique d'une autre voix, affichée ;
//! - `_(didascalie)_` : affichée en petit, jamais attendue.

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use regex::Regex;
use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// Titre de partie (niveau 1 à 6).
    Heading(u8),
    /// Texte dit par la personne au prompteur.
    Text,
    /// Ce qui s'affiche à l'écran dans la vidéo.
    Screen,
    /// Réplique d'une autre voix (étiquette : « VOIX 2 », ou un nom des réglages).
    Voice(String),
    /// Ligne marquée d'une étiquette inconnue : affichée, jamais attendue.
    Note(String),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    /// Didascalie `_(…)_` : indication de jeu, jamais dite.
    pub dida: bool,
}

#[derive(Debug, Clone)]
pub struct Block {
    pub kind: Kind,
    pub spans: Vec<Span>,
}

impl Block {
    pub fn text(&self) -> String {
        self.spans.iter().map(|s| s.text.as_str()).collect()
    }
}

/// Un mot à dire, repéré dans un bloc.
#[derive(Debug, Clone)]
pub struct Word {
    pub block: usize,
    /// Position en caractères (pas en octets) dans `Block::text()`.
    pub start: usize,
    pub end: usize,
    /// Forme simplifiée pour la comparaison avec la reconnaissance vocale.
    pub norm: String,
    /// Mot d'une autre voix : suivi seulement si l'option est active.
    pub other: bool,
}

#[derive(Debug, Default, Clone)]
pub struct Stats {
    pub comments: usize,
    pub marks: usize,
    pub callouts: usize,
    pub sources_cut: bool,
    pub frontmatter: bool,
}

#[derive(Debug, Clone)]
pub struct Script {
    pub blocks: Vec<Block>,
    pub words: Vec<Word>,
    pub stats: Stats,
}

static COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)%%.*?%%").unwrap());
static HTML_TAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"</?[A-Za-z][^>\n]*>").unwrap());
static MARK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<mark\b").unwrap());
static WIKILINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[\[(?:[^\]|]*\|)?([^\]]*)\]\]").unwrap());
static HIGHLIGHT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"==([^=\n]+)==").unwrap());
static RULE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*-{3,}\s*$").unwrap());
static HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(#{1,6})\s+(.*)$").unwrap());
static LIST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:[-*+]|\d+[.)])\s+").unwrap());
static TAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\*\*\[([^\]]{1,40})\]\*\*\s*").unwrap());
static SCREEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^à\s+l['’]\s*écran$").unwrap());
static VOICE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^voix\s*\d+$").unwrap());

/// Longueur maximale d'une étiquette (voir `TAG`).
const LABEL_MAX: usize = 40;

/// Étiquette telle qu'elle est comparée : espaces simples, apostrophe droite, minuscules.
fn label_key(label: &str) -> String {
    let label = label.replace(['’', 'ʼ'], "'").to_lowercase();
    label.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Deux écritures de la même étiquette (« Camille », « CAMILLE »).
pub fn same_label(a: &str, b: &str) -> bool {
    label_key(a) == label_key(b)
}

/// Nom de voix saisi dans les réglages, nettoyé (« **[Camille]** » donne « Camille »).
/// Rien s'il est vide, trop long pour une étiquette, ou déjà reconnu d'office.
pub fn voice_name(input: &str) -> Option<String> {
    let name = input.trim_matches(|c: char| c.is_whitespace() || "*[]".contains(c));
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let usable = !name.is_empty()
        && name.chars().count() <= LABEL_MAX
        && !name.contains(']')
        && !SCREEN.is_match(&name)
        && !VOICE.is_match(&name);
    usable.then_some(name)
}

/// `voices` : noms des autres voix, reconnus en étiquette en plus de « VOIX 2 », « VOIX 3 »…
pub fn parse(source: &str, voices: &[String]) -> Script {
    let voices: Vec<String> = voices.iter().map(|v| label_key(v)).collect();
    let mut stats = Stats::default();
    let mut md = source.replace("\r\n", "\n");

    // En-tête YAML.
    if md.starts_with("---\n") {
        if let Some(end) = md[4..].find("\n---") {
            let after = 4 + end + 4;
            let next = md[after..].find('\n').map(|i| after + i + 1).unwrap_or(md.len());
            md = md[next..].to_string();
            stats.frontmatter = true;
        }
    }

    stats.comments = COMMENT.find_iter(&md).count();
    md = COMMENT.replace_all(&md, "").into_owned();
    stats.marks = MARK.find_iter(&md).count();
    md = HTML_TAG.replace_all(&md, "").into_owned();
    md = WIKILINK.replace_all(&md, "$1").into_owned();
    md = HIGHLIGHT.replace_all(&md, "$1").into_owned();

    let mut blocks = Vec::new();
    let mut in_callout = false;
    for raw in md.lines() {
        let trimmed = raw.trim();
        if RULE.is_match(trimmed) {
            stats.sources_cut = true;
            break;
        }
        // Encadrés Obsidian : `> [!type]` puis toutes les lignes `>` qui suivent.
        if let Some(rest) = trimmed.strip_prefix('>') {
            if rest.trim_start().starts_with("[!") {
                in_callout = true;
                stats.callouts += 1;
                continue;
            }
            if in_callout {
                continue;
            }
        } else {
            in_callout = false;
        }
        let line = trimmed.trim_start_matches('>').trim();
        if line.is_empty() {
            continue;
        }

        if let Some(c) = HEADING.captures(line) {
            let level = c[1].len() as u8;
            let spans = inline(&c[2]);
            if level <= 2 && plain(&spans).trim().eq_ignore_ascii_case("sources") {
                stats.sources_cut = true;
                break;
            }
            push(&mut blocks, Kind::Heading(level), spans);
            continue;
        }

        let line = LIST.replace(line, "");
        if let Some(c) = TAG.captures(&line) {
            let label = c[1].trim().to_string();
            let rest = &line[c.get(0).unwrap().end()..];
            let kind = if SCREEN.is_match(&label) {
                Kind::Screen
            } else if VOICE.is_match(&label) || voices.contains(&label_key(&label)) {
                Kind::Voice(label.to_uppercase())
            } else {
                Kind::Note(label)
            };
            push(&mut blocks, kind, inline(rest));
            continue;
        }
        push(&mut blocks, Kind::Text, inline(&line));
    }

    let words = collect_words(&blocks);
    Script { blocks, words, stats }
}

fn push(blocks: &mut Vec<Block>, kind: Kind, spans: Vec<Span>) {
    if spans.iter().any(|s| !s.text.trim().is_empty()) {
        blocks.push(Block { kind, spans });
    }
}

fn plain(spans: &[Span]) -> String {
    spans.iter().map(|s| s.text.as_str()).collect()
}

/// Mise en forme d'une ligne : gras, italique, didascalies.
fn inline(src: &str) -> Vec<Span> {
    let mut spans: Vec<Span> = Vec::new();
    let (mut bold, mut italic) = (0u32, 0u32);
    let mut add = |text: &str, bold: u32, italic: u32| {
        if text.is_empty() {
            return;
        }
        let (b, i) = (bold > 0, italic > 0);
        match spans.last_mut() {
            Some(last) if last.bold == b && last.italic == i => last.text.push_str(text),
            _ => spans.push(Span { text: text.to_string(), bold: b, italic: i, dida: false }),
        }
    };
    let opts = Options::ENABLE_STRIKETHROUGH;
    for ev in Parser::new_ext(src, opts) {
        match ev {
            Event::Start(Tag::Strong) => bold += 1,
            Event::End(TagEnd::Strong) => bold = bold.saturating_sub(1),
            Event::Start(Tag::Emphasis) => italic += 1,
            Event::End(TagEnd::Emphasis) => italic = italic.saturating_sub(1),
            Event::Text(t) | Event::Code(t) => add(&t, bold, italic),
            Event::SoftBreak | Event::HardBreak => add(" ", bold, italic),
            _ => {}
        }
    }
    // Didascalies : passage en italique entre parenthèses.
    for s in &mut spans {
        let t = s.text.trim();
        if s.italic && t.starts_with('(') && t.ends_with(')') {
            s.dida = true;
        }
    }
    // Espaces en trop au début et à la fin de la ligne.
    if let Some(first) = spans.first_mut() {
        first.text = first.text.trim_start().to_string();
    }
    if let Some(last) = spans.last_mut() {
        last.text = last.text.trim_end().to_string();
    }
    spans.retain(|s| !s.text.is_empty());
    spans
}

/// Forme simplifiée d'un mot : minuscules, apostrophe droite, sans ponctuation
/// autour. Vide si le « mot » n'est que de la ponctuation (« — », « → », « « »).
pub fn normalize(word: &str) -> String {
    let w: String = word
        .chars()
        .map(|c| if c == '’' || c == 'ʼ' { '\'' } else { c })
        .flat_map(char::to_lowercase)
        .collect();
    let keep = |c: char| c.is_alphanumeric();
    let start = w.find(keep);
    let end = w.rfind(keep);
    match (start, end) {
        (Some(s), Some(e)) => {
            let e = e + w[e..].chars().next().unwrap().len_utf8();
            w[s..e].to_string()
        }
        _ => String::new(),
    }
}

fn collect_words(blocks: &[Block]) -> Vec<Word> {
    let mut words = Vec::new();
    for (bi, block) in blocks.iter().enumerate() {
        let other = match block.kind {
            Kind::Text => false,
            Kind::Voice(_) => true,
            _ => continue,
        };
        // Caractère → didascalie ?
        let mut dida = Vec::new();
        for s in &block.spans {
            dida.extend(std::iter::repeat_n(s.dida, s.text.chars().count()));
        }
        let chars: Vec<char> = block.text().chars().collect();
        let mut i = 0;
        while i < chars.len() {
            if chars[i].is_whitespace() {
                i += 1;
                continue;
            }
            let start = i;
            while i < chars.len() && !chars[i].is_whitespace() {
                i += 1;
            }
            if dida[start] {
                continue;
            }
            let raw: String = chars[start..i].iter().collect();
            let mut norm = normalize(&raw);
            if norm.is_empty() {
                // « % », « $ », « € » isolés : ils se disent.
                norm = raw.chars().filter(|c| "%$€".contains(*c)).collect();
            }
            if !norm.is_empty() {
                words.push(Word { block: bi, start, end: i, norm, other });
            }
        }
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "> [!legende]- Légende\n> - <mark>Bleu</mark> : écran\n\n# Introduction\n\nEn 2022, Spotify vend un *petit* boîtier. %% note %%\n\n<mark style=\"background: #3A7BFFA6;\">**[À L’ÉCRAN]** « Car Thing · 89,99 $ »</mark>\n\n<mark style=\"background: #FF5582A6;\">**[VOIX 2]** _(qui n’en revient pas)_ « Attends. »</mark> %% perso %%\n\nIl n’a **plus** rien à faire.\n\n---\n\n# Sources\n\n- **Spotify** : https://exemple\n";

    #[test]
    fn tri_des_blocs() {
        let s = parse(SAMPLE, &[]);
        let kinds: Vec<_> = s.blocks.iter().map(|b| b.kind.clone()).collect();
        assert_eq!(
            kinds,
            vec![
                Kind::Heading(1),
                Kind::Text,
                Kind::Screen,
                Kind::Voice("VOIX 2".into()),
                Kind::Text
            ]
        );
        assert_eq!(s.stats.comments, 2);
        assert_eq!(s.stats.callouts, 1);
        assert!(s.stats.sources_cut);
        assert_eq!(s.blocks[1].text(), "En 2022, Spotify vend un petit boîtier.");
        assert!(s.blocks[1].spans.iter().any(|sp| sp.italic && sp.text == "petit"));
        assert_eq!(s.blocks[2].text(), "« Car Thing · 89,99 $ »");
        assert!(s.blocks[3].spans[0].dida);
        assert!(s.blocks[4].spans.iter().any(|sp| sp.bold && sp.text == "plus"));
    }

    #[test]
    fn noms_des_autres_voix() {
        const TEXTE: &str = "Bonjour.\n\n**[CAMILLE]** Salut à tous.\n\n**[Jean  d’Arc]** Et moi.\n\n**[MUSIQUE]** Piano.\n";
        let kinds = |voices: &[&str]| -> Vec<Kind> {
            let voices: Vec<String> = voices.iter().map(|v| v.to_string()).collect();
            parse(TEXTE, &voices).blocks.iter().map(|b| b.kind.clone()).collect()
        };
        // Aucun nom connu d'avance : affichés comme de simples notes.
        assert_eq!(
            kinds(&[]),
            vec![Kind::Text, Kind::Note("CAMILLE".into()), Kind::Note("Jean  d’Arc".into()), Kind::Note("MUSIQUE".into())]
        );
        // Majuscules, espaces et apostrophes ne comptent pas.
        assert_eq!(
            kinds(&["Camille", "jean d'arc"]),
            vec![Kind::Text, Kind::Voice("CAMILLE".into()), Kind::Voice("JEAN  D’ARC".into()), Kind::Note("MUSIQUE".into())]
        );
        let s = parse(TEXTE, &["Camille".into()]);
        let other: Vec<_> = s.words.iter().filter(|w| w.other).map(|w| w.norm.as_str()).collect();
        assert_eq!(other, vec!["salut", "à", "tous"]);
    }

    #[test]
    fn saisie_d_un_nom() {
        assert_eq!(voice_name("  **[Camille]** ").as_deref(), Some("Camille"));
        assert_eq!(voice_name("Jean   d’Arc").as_deref(), Some("Jean d’Arc"));
        assert_eq!(voice_name(" [] "), None);
        assert_eq!(voice_name("a] b"), None);
        assert_eq!(voice_name("voix 3"), None);
        assert_eq!(voice_name("À l’écran"), None);
        assert_eq!(voice_name(&"x".repeat(41)), None);
        assert!(same_label("CAMILLE", " camille "));
    }

    #[test]
    fn mots_a_dire() {
        let s = parse(SAMPLE, &[]);
        let mine: Vec<_> = s.words.iter().filter(|w| !w.other).map(|w| w.norm.as_str()).collect();
        assert_eq!(
            mine,
            vec!["en", "2022", "spotify", "vend", "un", "petit", "boîtier", "il", "n'a", "plus", "rien", "à", "faire"]
        );
        let other: Vec<_> = s.words.iter().filter(|w| w.other).map(|w| w.norm.as_str()).collect();
        assert_eq!(other, vec!["attends"]);
    }

    #[test]
    fn normalisation() {
        assert_eq!(normalize("«"), "");
        assert_eq!(normalize("l’allume,"), "l'allume");
        assert_eq!(normalize("89,99"), "89,99");
        assert_eq!(normalize("(Bon)"), "bon");
    }
}
