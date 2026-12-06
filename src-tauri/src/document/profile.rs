//! The project profile (step 4 of `docs/DOCUMENT_MODEL.md`): how a file
//! encodes its transcription, inferred from the file and confirmed on
//! import. The compiler, the importer and the word panel ask it instead of
//! assuming MENOTA's three levels.

use super::tree::{NodeId, Tree};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A transcription level of a word (MENOTA's `me:facs`, `me:dipl`, `me:norm`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Facs,
    Dipl,
    Norm,
}

impl Level {
    pub const ALL: [Level; 3] = [Level::Facs, Level::Dipl, Level::Norm];

    /// The element's local name (`facs` for `<me:facs>`).
    pub fn local_name(self) -> &'static str {
        match self {
            Level::Facs => "facs",
            Level::Dipl => "dipl",
            Level::Norm => "norm",
        }
    }
}

/// How abbreviations are encoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Abbreviations {
    /// `<am>` for the mark and `<ex>` for the expansion (MENOTA)
    AmEx,
    /// `<choice><abbr>…</abbr><expan>…</expan></choice>` (TEI)
    ChoiceAbbrExpan,
}

/// The element punctuation is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Punctuation {
    /// `<pc>`
    Pc,
    /// `<me:punct>`
    MePunct,
}

/// How often the file uses each choice the profile makes, for confirming it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileCounts {
    /// `<w>` elements in the body
    pub words: usize,
    /// Words, numerals and punctuation (`<w>`, `<num>`, `<pc>`), whose
    /// levels are counted
    pub tokens: usize,
    /// Tokens with each level
    pub levels: BTreeMap<Level, usize>,
    /// Tokens whose levels are in a `<choice>`
    pub words_with_choice: usize,
    pub am: usize,
    pub ex: usize,
    pub choice_abbr: usize,
    pub pc: usize,
    pub me_punct: usize,
    /// Line breaks by edition (`ed`; the empty string for none)
    pub line_editions: BTreeMap<String, usize>,
    /// Elements in the body the shorthand has no syntax for, by name: kept
    /// as they are, but only seen in the XML view or the word panel
    pub hidden: BTreeMap<String, usize>,
}

/// Elements the shorthand shows (by local name), or that hold the text it
/// shows: everything else in the body is hidden from it.
pub(crate) const SHOWN: &[&str] = &[
    "body", "div", "p", "head", "w", "pc", "punct", "num", "choice", "facs", "dipl", "norm", "abbr", "expan", "am", "ex",
    "lb", "pb", "gap", "supplied", "del", "add", "unclear", "note",
];

/// Elements the shorthand also shows inside a word, numeral or punctuation
/// (`*{A}*nnat`, `.c{S}`, `.corr{a=b}`, `.space[3]`, `~///c=B`).
const SHOWN_INSIDE: &[&str] = &["hi", "c", "seg", "surplus", "damage", "sic", "corr", "orig", "reg", "space", "cb", "handShift"];

/// Elements the shorthand also shows between tokens, besides the markup it
/// shows around them (`project::shown_around`): `///c=B`, `.hs{…}`.
const SHOWN_BETWEEN: &[&str] = &["cb", "handShift"];

/// Whether the shorthand shows element `id` (or the text it holds), as the
/// projector writes it; the rest is only seen in the XML view and the word
/// panel.
pub(crate) fn shown(tree: &Tree, id: NodeId) -> bool {
    let Some(element) = tree.element(id) else { return true };
    let local_name = local(&element.name);
    if SHOWN.contains(&local_name) {
        return true;
    }
    if in_token(tree, id) {
        SHOWN_INSIDE.contains(&local_name)
    } else {
        SHOWN_BETWEEN.contains(&local_name) || super::project::shown_around(&element.name)
    }
}

/// A file's transcription encoding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    /// The levels a word has, in order (none: words are plain text)
    pub levels: Vec<Level>,
    /// Whether a word's levels are wrapped in `<choice>`
    pub choice: bool,
    pub abbreviations: Abbreviations,
    pub punctuation: Punctuation,
    /// The edition whose line breaks `//n` stands for, when the file has
    /// several (`<lb ed="…">`); `None` if it has one
    pub line_edition: Option<String>,
    pub counts: ProfileCounts,
    /// A line break typed without a number gets the next one (a new
    /// document's template option)
    #[serde(default)]
    pub auto_line_numbers: bool,
    /// A page break typed in a paragraph ends it, and the rest of it starts
    /// the page's (a new document's template option)
    #[serde(default)]
    pub pages_as_paragraphs: bool,
    /// The levels markup inside a word is on, by element (the first of a
    /// pair: `sic` for `<choice><sic>…</sic><corr>…</corr></choice>`), as
    /// the file has it; markup it doesn't have goes on facs and dipl
    /// (`Levels::of`). Always inferred from the file, so
    /// not saved.
    #[serde(skip)]
    pub inline_levels: BTreeMap<String, Vec<Level>>,
}

impl Profile {
    /// The level the shorthand writes: facs if there is one, otherwise dipl,
    /// otherwise the first.
    #[cfg(test)]
    pub fn primary(&self) -> Option<Level> {
        [Level::Facs, Level::Dipl].into_iter().find(|l| self.levels.contains(l)).or(self.levels.first().copied())
    }

    pub fn has(&self, level: Level) -> bool {
        self.levels.contains(&level)
    }

    /// The levels markup `name` inside a word is on (see `inline_levels`).
    #[cfg(test)]
    pub fn inline_levels_of(&self, name: &str) -> &[Level] {
        self.inline_levels.get(name).map_or(&[Level::Facs, Level::Dipl], Vec::as_slice)
    }

    /// MENOTA's three levels in a `<choice>`: what new documents and files
    /// without a profile get.
    pub fn menota() -> Self {
        Self {
            levels: Level::ALL.to_vec(),
            choice: true,
            abbreviations: Abbreviations::AmEx,
            punctuation: Punctuation::Pc,
            line_edition: None,
            counts: ProfileCounts::default(),
            auto_line_numbers: false,
            pages_as_paragraphs: false,
            inline_levels: BTreeMap::new(),
        }
    }

    /// Words without levels.
    pub fn plain() -> Self {
        Self { levels: Vec::new(), choice: false, ..Self::menota() }
    }
}

/// A level that at least this share of the words have counts as one of the
/// file's levels (a few stray elements don't add a level).
const LEVEL_SHARE: f64 = 0.05;

fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

/// Whether `id` is inside a word, numeral or punctuation (where markup
/// around tokens isn't shown).
pub(super) fn in_token(tree: &Tree, id: NodeId) -> bool {
    let mut current = tree.parent(id);
    while let Some(parent) = current {
        if tree.element(parent).is_some_and(|e| matches!(local(&e.name), "w" | "pc" | "num")) {
            return true;
        }
        current = tree.parent(parent);
    }
    false
}

/// Markup inside a word that the compiler writes on some levels only
/// (`*{A}*nnat`, `.c{S}`, `.corr{a=b}`): the first element of a pair stands
/// for it.
const LEVELLED_INSIDE: &[&str] = &["hi", "c", "seg", "surplus", "damage", "sic", "orig"];

/// The level `id` is inside, if it is inside one.
fn level_of(tree: &Tree, id: NodeId) -> Option<Level> {
    let mut current = tree.parent(id);
    while let Some(parent) = current {
        let element = tree.element(parent)?;
        if let Some(("me", l)) = element.name.split_once(':') {
            if let Some(level) = Level::ALL.into_iter().find(|level| level.local_name() == l) {
                return Some(level);
            }
        }
        if matches!(local(&element.name), "w" | "pc" | "num") {
            return None;
        }
        current = tree.parent(parent);
    }
    None
}

/// The levels each kind of markup inside a word is on, by `counts`: a level
/// with at least [`LEVEL_SHARE`] of the element's commonest level counts.
fn inline_levels(counts: BTreeMap<String, BTreeMap<Level, usize>>) -> BTreeMap<String, Vec<Level>> {
    counts
        .into_iter()
        .map(|(name, by_level)| {
            let most = by_level.values().copied().max().unwrap_or(0);
            let levels = by_level.into_iter().filter(|(_, n)| *n as f64 >= LEVEL_SHARE * most as f64).map(|(l, _)| l).collect();
            (name, levels)
        })
        .collect()
}

/// The profile of the file whose body is `body`.
pub fn infer(tree: &Tree, body: NodeId) -> Profile {
    let mut counts = ProfileCounts::default();
    let mut inline: BTreeMap<String, BTreeMap<Level, usize>> = BTreeMap::new();
    for id in tree.descendants(body) {
        let Some(element) = tree.element(id) else { continue };
        let name = element.name.as_str();
        let local_name = local(name);
        if LEVELLED_INSIDE.contains(&local_name) {
            if let Some(level) = level_of(tree, id) {
                *inline.entry(local_name.to_string()).or_default().entry(level).or_default() += 1;
            }
        }
        if local_name == "w" {
            counts.words += 1;
        }
        if !shown(tree, id) {
            *counts.hidden.entry(name.to_string()).or_default() += 1;
        }
        match local_name {
            "w" | "num" | "pc" => {
                counts.tokens += 1;
                let mut has_choice = false;
                let mut seen = [false; 3];
                let mut stack: Vec<NodeId> = tree.children(id).to_vec();
                while let Some(child) = stack.pop() {
                    let Some(e) = tree.element(child) else { continue };
                    match (e.name.split_once(':').map(|(p, _)| p), local(&e.name)) {
                        (_, "choice") => {
                            has_choice = true;
                            stack.extend_from_slice(tree.children(child));
                        }
                        (Some("me"), l) => {
                            if let Some(i) = Level::ALL.iter().position(|level| level.local_name() == l) {
                                seen[i] = true;
                            }
                        }
                        _ => {}
                    }
                }
                for (i, level) in Level::ALL.iter().enumerate() {
                    if seen[i] {
                        *counts.levels.entry(*level).or_default() += 1;
                    }
                }
                if has_choice && seen.iter().any(|&s| s) {
                    counts.words_with_choice += 1;
                }
                if local_name == "pc" {
                    counts.pc += 1;
                }
            }
            "am" => counts.am += 1,
            "ex" => counts.ex += 1,
            "abbr" => counts.choice_abbr += 1,
            "punct" if name.starts_with("me:") => counts.me_punct += 1,
            "lb" => *counts.line_editions.entry(element.attribute("ed").unwrap_or("").to_string()).or_default() += 1,
            _ => {}
        }
    }

    let levels: Vec<Level> = Level::ALL
        .into_iter()
        .filter(|level| {
            let n = counts.levels.get(level).copied().unwrap_or(0);
            n > 0 && n as f64 >= LEVEL_SHARE * counts.tokens as f64
        })
        .collect();
    let with_levels = counts.levels.values().copied().max().unwrap_or(0);
    let named: Vec<(&String, &usize)> = counts.line_editions.iter().filter(|(ed, _)| !ed.is_empty()).collect();
    // Several editions: the manuscript's, or the one with most line breaks
    let line_edition = (named.len() > 1).then(|| {
        named
            .iter()
            .find(|(ed, _)| ed.as_str() == "ms")
            .or_else(|| named.iter().max_by_key(|(_, n)| **n))
            .map(|(ed, _)| (*ed).clone())
    });
    Profile {
        choice: counts.words_with_choice * 2 > with_levels,
        abbreviations: if counts.choice_abbr > counts.am + counts.ex { Abbreviations::ChoiceAbbrExpan } else { Abbreviations::AmEx },
        punctuation: if counts.me_punct > counts.pc { Punctuation::MePunct } else { Punctuation::Pc },
        line_edition: line_edition.flatten(),
        levels,
        counts,
        auto_line_numbers: false,
        pages_as_paragraphs: false,
        inline_levels: inline_levels(inline),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::find_body;

    fn profile_of(body: &str) -> Profile {
        let xml = format!(r#"<TEI xmlns="http://www.tei-c.org/ns/1.0" xmlns:me="http://www.menota.org/ns/1.0"><text><body>{body}</body></text></TEI>"#);
        let tree = Tree::parse(&xml).unwrap();
        infer(&tree, find_body(&tree).unwrap())
    }

    #[test]
    fn three_levels_in_a_choice() {
        let p = profile_of(
            "<p><w><choice><me:facs>a</me:facs><me:dipl>a</me:dipl><me:norm>a</me:norm></choice></w> <pc>.</pc><lb ed=\"ms\" n=\"2\"/></p>",
        );
        assert_eq!((p.levels.as_slice(), p.choice, p.primary()), (&Level::ALL[..], true, Some(Level::Facs)));
        assert_eq!((p.punctuation, p.line_edition.as_deref()), (Punctuation::Pc, None));
    }

    #[test]
    fn a_diplomatic_charter_with_two_lineations() {
        let p = profile_of(
            "<p><w><me:dipl>al<ex>en</ex></me:dipl></w><lb ed=\"DN\" n=\"3\"/> <w><me:dipl>b</me:dipl></w><lb ed=\"ms\" n=\"2\"/><me:punct>.</me:punct></p>",
        );
        assert_eq!((p.levels.as_slice(), p.choice, p.primary()), (&[Level::Dipl][..], false, Some(Level::Dipl)));
        assert_eq!((p.abbreviations, p.punctuation), (Abbreviations::AmEx, Punctuation::MePunct));
        assert_eq!(p.line_edition.as_deref(), Some("ms"));
        assert_eq!(p.counts.ex, 1);
    }

    #[test]
    fn markup_the_shorthand_doesnt_show() {
        // `<s>` around words is shown (`.s{…}`), and `<hi>` inside a word
        // (`a*{b}*`), column breaks and changes of hand, also inside a word
        // (`e.hs{}f`); `<l>` isn't
        let p = profile_of(
            "<p><s><w>a<hi rend=\"red\">b</hi></w></s> <w>c<hi>d</hi></w> <cb n=\"B\"/><handShift new=\"#h1\"/> <l><w>e<handShift/>f<c>g</c></w></l></p>",
        );
        assert_eq!(p.counts.hidden.into_iter().collect::<Vec<_>>(), vec![("l".to_string(), 1)]);
    }

    #[test]
    fn markup_inside_words_on_the_levels_the_file_has_it() {
        let p = profile_of(
            "<p><w><choice><me:facs><hi>A</hi>b</me:facs><me:dipl><hi>A</hi>b</me:dipl><me:norm>Ab</me:norm></choice></w> \
             <w><choice><me:facs>c</me:facs><me:dipl><choice><sic>c</sic><corr>d</corr></choice></me:dipl><me:norm>d</me:norm></choice></w></p>",
        );
        assert_eq!(p.inline_levels_of("hi"), &[Level::Facs, Level::Dipl]);
        assert_eq!(p.inline_levels_of("sic"), &[Level::Dipl]);
        assert_eq!(p.inline_levels_of("c"), &[Level::Facs, Level::Dipl]);
    }

    #[test]
    fn plain_words() {
        let p = profile_of("<p><w>a</w> <w>b</w></p>");
        assert!(p.levels.is_empty() && p.primary().is_none());
    }
}
