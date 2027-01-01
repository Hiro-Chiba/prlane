//! Follow-ups: what a reviewer left for another pull request. Finds them in
//! the text, and says which ones are still to do. No input or output here.
//!
//! GitHub has no such concept, so a phrase is all there is to go by. One that is
//! shown too often costs a key, and one that is missed is forgotten. In doubt a
//! comment therefore counts, and stays open.

use crate::classify::PrState;
use crate::config::FOLLOWUP_PHRASES_0_1_5;
use crate::files::{Done, Local};
use crate::model::{Board, Followup, Mention, Pr, PrLink};
use crate::promise::{self, Voice};
use crate::text::{self, Ts, clean, excerpt};
use crate::tongues::{self, Tongues};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

const EXCERPT_CHARS: usize = 160;
/// A shorter one, such as "a separate PR is fine", does not say what it is
/// about, so the text before it is shown as well.
const BARE_CHARS: usize = 40;
/// Pull requests named in one description. Release notes can name hundreds.
const MAX_MENTIONS: usize = 30;
const MAX_MAYBE: usize = 5;
/// A host, an owner, and a repository are shorter.
const MAX_PATH: usize = 400;

/// How far around a phrase the words are looked at.
const BEFORE: usize = 80;
const BEHIND: usize = 24;
/// Right behind the phrase, these take it back: "not a separate PR".
const NOT_THIS: [&str; 9] = [
    "ではなく",
    "ではない",
    "じゃなく",
    "じゃない",
    "でなく",
    "との",
    "とコンフリクト",
    "と競合",
    "と衝突",
];
/// And so do these three in a row, each of the first two or none of them: "to",
/// "make one", "is not needed". Only what belongs to the phrase counts. "In a
/// separate PR, use this and not that" asks for one.
const TOWARDS: [&str; 9] = ["には", "にも", "まで", "に", "は", "も", "を", "で", "化"];
const MAKE: [&str; 33] = [
    "するほど",
    "する",
    "分けるほど",
    "分ける",
    "分け",
    "作るほど",
    "作る",
    "作ら",
    "作成する",
    "作成し",
    "立てるほど",
    "立てる",
    "立て",
    "出すほど",
    "出す",
    "出さ",
    "切る",
    "切ら",
    "切り出す",
    "切り出さ",
    "回す",
    "回さ",
    "対応する",
    "対応し",
    "対応",
    "修正し",
    "修正",
    "直す",
    "直さ",
    "やる",
    "やら",
    "し",
    "す",
];
const NOT_WANTED: [&str; 24] = [
    "なくて",
    "なくとも",
    "ないで",
    "ない方",
    "ないほう",
    "せず",
    "ず",
    "のではなく",
    "のではない",
    "のじゃなく",
    "んじゃなく",
    "のでなく",
    "必要はな",
    "必要もな",
    "必要はありません",
    "必要もありません",
    "必要ありません",
    "必要なく",
    "必要なさ",
    "必要ない",
    "までもな",
    "ではな",
    "でもな",
    "のはやめ",
];
/// Without anything to make: "is not needed".
const NEEDLESS: [&str; 10] = [
    "不要",
    "必要ない",
    "必要なく",
    "必要なさ",
    "必要ありません",
    "必要はありません",
    "いらない",
    "要らない",
    "いりません",
    "要りません",
];
/// What may follow these. Anything else is what is not needed, as in "remove
/// the unneeded code in a separate PR".
const THEN: [&str; 11] = [
    "です", "でい", "でok", "で大", "だ", "と", "か", "の", "よ", "ね", "って",
];
/// Right behind the phrase, these talk about one that is there already.
const ABOUT_ONE: [&str; 6] = [
    "の変更が混",
    "の差分が混",
    "のコミットが混",
    "の変更が入",
    "の差分が入",
    "のコミットが入",
];
/// Next to these, a phrase with several meanings asks for nothing.
const NO_REQUEST: [(&str, &[&str]); 3] = [
    // "The step that files a ticket", "its number".
    (
        "起票",
        &[
            "する処理",
            "する機能",
            "する画面",
            "する場合",
            "するとき",
            "すると落",
            "すると失敗",
            "するとエラー",
            "される",
            "処理",
            "機能",
            "画面",
            "者",
            "番号",
            "時に",
            "日",
            "フロー",
        ],
    ),
    (
        "次のpr",
        &["が来", "がマージ", "が出", "を見", "を参照", "を待"],
    ),
    // One that runs.
    (
        "別タスク",
        &[
            "の処理",
            "の完了",
            "の実行",
            "の結果",
            "の状態",
            "が終",
            "が完",
            "が動",
            "を待",
            "から",
        ],
    ),
];
/// "In an issue", behind one of these, says where to read about it.
const TOLD: [&str; 8] = [
    "reported",
    "described",
    "mentioned",
    "discussed",
    "explained",
    "raised",
    "noted",
    "asked",
];
/// "This could create an issue" is about a problem, "we could" is not.
const THINGS: [&str; 7] = ["this", "that", "it", "which", "these", "those", "they"];
const PEOPLE: [&str; 5] = ["we", "you", "i", "someone", "somebody"];
const MAY: [&str; 8] = [
    "could", "may", "might", "will", "would", "can", "does", "to",
];
/// Behind the phrase, one of each in this order says that it is done already.
const PARTICLES: [&str; 7] = ["にて", "として", "での", "で", "に", "を", "は"];
const VERBS: [&str; 19] = [
    "対応",
    "修正",
    "解消",
    "起票",
    "実装",
    "マージ",
    "作成",
    "直し",
    "直っ",
    "立て",
    "切り出し",
    "出し",
    "入れ",
    "作り",
    "作っ",
    "進め",
    "やっ",
    "やり",
    "し",
];
const PAST: [&str; 11] = [
    "済",
    "中です",
    "中な",
    "中と",
    "ました",
    "しました",
    "しています",
    "してあります",
    "されて",
    "ています",
    "てあります",
];
/// The same in English, without the blanks.
const NOT_NEEDED: [&str; 18] = [
    "isnotneeded",
    "isnotnecessary",
    "isnotrequired",
    "isnotworth",
    "isn'tneeded",
    "isn'tnecessary",
    "isn'trequired",
    "isn'tworth",
    "arenotneeded",
    "aren'tneeded",
    "aren'tnecessary",
    "aren'trequired",
    "notneeded",
    "notnecessary",
    "notrequired",
    "isunnecessary",
    "isoverkill",
    "wouldbeoverkill",
];
/// Before the phrase, a word of `NO` takes it back when only words of `BETWEEN`
/// stand in the way. So "not in a separate PR" does, and "not urgent, a separate
/// PR is fine" does not.
const NO: [&str; 18] = [
    "not",
    "no",
    "don't",
    "dont",
    "doesn't",
    "doesnt",
    "needn't",
    "shouldn't",
    "wouldn't",
    "isn't",
    "aren't",
    "can't",
    "cannot",
    "won't",
    "never",
    "without",
    "avoid",
    "didn't",
];
const BETWEEN: [&str; 47] = [
    "a",
    "an",
    "the",
    "in",
    "as",
    "into",
    "to",
    "for",
    "of",
    "need",
    "needs",
    "needed",
    "open",
    "make",
    "create",
    "split",
    "move",
    "put",
    "this",
    "that",
    "it",
    "them",
    "want",
    "require",
    "deserve",
    "worth",
    "be",
    "do",
    "send",
    "raise",
    "file",
    "necessary",
    "have",
    "opening",
    "go",
    "we",
    "you",
    "i",
    "think",
    "reason",
    "really",
    "sure",
    "believe",
    "belong",
    "see",
    "out",
    "leave",
];
/// "Was fixed in another PR."
const DONE: [&str; 13] = [
    "fixed",
    "handled",
    "addressed",
    "done",
    "moved",
    "resolved",
    "covered",
    "solved",
    "implemented",
    "changed",
    "added",
    "merged",
    "introduced",
];
/// A line that ends with one of these goes on in the next.
const GOES_ON: [&str; 26] = [
    "a",
    "an",
    "the",
    "in",
    "into",
    "to",
    "for",
    "of",
    "as",
    "not",
    "no",
    "separate",
    "another",
    "different",
    "future",
    "later",
    "next",
    "subsequent",
    "follow-up",
    "followup",
    "own",
    "its",
    "their",
    "new",
    "pull",
    "don't",
];
/// And a line that begins with one of these goes on from the one before.
const GOES_ON_WITH: [&str; 4] = ["in", "into", "to", "as"];
/// Words that say about a list next to them that all of it is meant.
const ALL_OF_IT: [&str; 24] = [
    "どれも",
    "いずれも",
    "どちらも",
    "すべて",
    "全て",
    "全部",
    "両方",
    "上記",
    "以上",
    "これら",
    "all",
    "both",
    "these",
    "those",
    "2つ",
    "3つ",
    "4つ",
    "5つ",
    "2点",
    "3点",
    "4点",
    "5点",
    "2件",
    "3件",
];
/// The same, but only about a list below.
const BELOW: [&str; 16] = [
    "以下",
    "下記",
    "次の",
    "残り",
    "none of",
    "the above",
    "the following",
    "the rest",
    "the others",
    "suggestions",
    "items",
    "points",
    "things",
    "nits",
    "comments",
    "a few",
];
/// And that it is the rest that is meant.
const ALL_BUT_IT: [&str; 6] = ["以外", "除い", "除き", "except", "other than", "apart from"];
/// The list may be what is wanted now, so the sentence is shown as well.
const PERHAPS_NOT: [&str; 4] = ["だけ", "のみ", "only", "must"];
/// Within an item of such a list: this one cannot wait.
const NOW: [&str; 3] = ["[must]", "must:", "(must)"];
/// Between the phrase and a list, these say that the list is about the rest:
/// "the name can wait, but please fix these here:".
const BUT: [&str; 6] = ["が、", "けど", "けれど", "but", "however", "though"];
/// Headings that say it without one of the phrases.
const HEADINGS: [&str; 7] = [
    "followup",
    "followups",
    "フォローアップ",
    "後続対応",
    "別対応",
    "後日対応",
    "later",
];
/// What people write below a heading when there is nothing.
const NOTHING: [&str; 8] = [
    "none",
    "n/a",
    "nothing",
    "なし",
    "特になし",
    "無し",
    "ありません",
    "特にありません",
];
/// Words that only agree. With nothing else beside the phrase, a sentence does
/// not say what it is about.
const AGREES: [&str; 63] = [
    "a",
    "an",
    "the",
    "is",
    "are",
    "in",
    "to",
    "for",
    "of",
    "as",
    "it",
    "this",
    "that",
    "these",
    "those",
    "all",
    "both",
    "above",
    "below",
    "following",
    "can",
    "could",
    "may",
    "go",
    "be",
    "do",
    "fine",
    "ok",
    "okay",
    "good",
    "please",
    "thanks",
    "thank",
    "you",
    "yes",
    "yeah",
    "sure",
    "lgtm",
    "so",
    "with",
    "me",
    "works",
    "agreed",
    "let's",
    "i",
    "think",
    "and",
    "would",
    "should",
    "well",
    "items",
    "points",
    "things",
    "they",
    "them",
    "done",
    "addressed",
    "handled",
    "two",
    "three",
    "few",
    "some",
    "later",
];
/// The same in Japanese, where no blanks part them. Longer ones come first.
const AGREES_JA: [&str; 54] = [
    "ありがとうございます",
    "よろしくお願いします",
    "お願いします",
    "おねがいします",
    "承知しました",
    "問題ないです",
    "問題ありません",
    "かと思います",
    "と思います",
    "いたします",
    "大丈夫",
    "いずれも",
    "どちらも",
    "こちら",
    "すべて",
    "ください",
    "しましょう",
    "了解",
    "どれも",
    "これら",
    "全て",
    "全部",
    "両方",
    "上記",
    "以上",
    "以下",
    "それ",
    "これ",
    "はい",
    "です",
    "ます",
    "でも",
    "ので",
    "対応",
    "して",
    "いい",
    "良い",
    "よい",
    "もの",
    "項目",
    "なら",
    "可",
    "次",
    "で",
    "に",
    "は",
    "の",
    "が",
    "を",
    "ね",
    "よ",
    "点",
    "件",
    "つ",
];

/// Something left for later, as the text says it.
#[derive(Debug, PartialEq)]
pub struct Found {
    /// The sentences that belong to it, on one line.
    pub text: String,
    pub excerpt: String,
    /// What stands before it, when it does not say what it is about.
    pub about: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Paragraph,
    /// With how far it is indented.
    Item(usize),
    /// With its level.
    Heading(usize),
}

#[derive(Debug)]
struct Block {
    kind: Kind,
    text: String,
    /// All of it is bold, as people write a heading for a short list.
    bold: bool,
}

/// Leaves out what the writer did not say: code and quotes. Struck out text was
/// taken back. `marks_off` cleans up a line.
fn blocks(body: &str, marks_off: fn(&str) -> String) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    let mut fence: Option<(char, usize)> = None;
    let mut open = false;
    for line in body.lines() {
        let trimmed = line.trim();
        let mark = trimmed.chars().next().filter(|c| "`~".contains(*c));
        let run = mark.map_or(0, |m| trimmed.chars().take_while(|c| *c == m).count());
        if let Some((m, n)) = fence {
            if mark == Some(m) && run >= n && run == trimmed.chars().count() {
                fence = None;
            }
            continue;
        }
        // "```a``` b" is code within a line.
        let within = mark == Some('`') && trimmed[run..].contains('`');
        if let Some(m) = mark.filter(|_| run >= 3 && !within) {
            fence = Some((m, run));
            open = false;
            continue;
        }
        if trimmed.is_empty() || trimmed.starts_with('>') {
            open = false;
            continue;
        }
        let hashes = trimmed.chars().take_while(|c| *c == '#').count();
        if (1..=6).contains(&hashes) && trimmed[hashes..].starts_with(' ') {
            let text = marks_off(trimmed[hashes..].trim());
            out.push(Block {
                kind: Kind::Heading(hashes),
                text,
                bold: false,
            });
            open = false;
            continue;
        }
        if let Some(rest) = item(trimmed) {
            out.push(Block {
                kind: Kind::Item(line.len() - line.trim_start().len()),
                text: marks_off(rest),
                bold: false,
            });
            open = true;
            continue;
        }
        // "Both can wait" right below a list is about all of it, not about its
        // last item.
        let flat = !line.starts_with(char::is_whitespace);
        let after = |b: &Block| {
            let all = || ALL_OF_IT.iter().any(|w| begins(trimmed, w));
            matches!(b.kind, Kind::Item(_)) && flat && (all() || tongues::begins_with_all(trimmed))
        };
        match out.last_mut().filter(|b| open && !after(b)) {
            Some(b) => {
                b.bold = false;
                b.text.push('\n');
                b.text.push_str(&marks_off(trimmed));
            }
            None => out.push(Block {
                kind: Kind::Paragraph,
                text: marks_off(trimmed),
                bold: trimmed.len() > 4
                    && trimmed.starts_with("**")
                    && trimmed.ends_with("**")
                    && trimmed.matches("**").count() == 2,
            }),
        }
        open = true;
    }
    out.retain(|b| !b.text.trim().is_empty());
    out
}

/// The text of a list item, without its bullet or number.
fn item(line: &str) -> Option<&str> {
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    let rest = if (1..=3).contains(&digits) {
        line[digits..].strip_prefix(['.', ')'])
    } else if let Some(rest) = line.strip_prefix('・') {
        return Some(rest.trim_start());
    } else {
        line.strip_prefix(['-', '*', '+'])
    };
    let rest = rest.filter(|r| r.starts_with(' '))?.trim_start();
    let boxed = ["[ ] ", "[x] ", "[X] "].iter();
    Some(
        boxed
            .filter_map(|b| rest.strip_prefix(b))
            .next()
            .unwrap_or(rest),
    )
}

fn strike_off(line: &str) -> String {
    let mut s = String::with_capacity(line.len());
    let mut rest = line;
    while let Some((before, after)) = rest.split_once("~~") {
        s.push_str(before);
        // "Thanks~~ and more~~" are no marks, because a blank follows.
        let end = after.split_once("~~").filter(|(said, _)| {
            !said.starts_with(char::is_whitespace) && !said.ends_with(char::is_whitespace)
        });
        rest = match end {
            Some((_, after)) => after,
            None => {
                s.push_str("~~");
                after
            }
        };
    }
    s.push_str(rest);
    s
}

/// Takes off bold marks and the addresses of links, and leaves out what was
/// struck out.
fn marks_off(line: &str) -> String {
    let s = strike_off(line).replace("**", "");
    let mut out = String::with_capacity(s.len());
    let mut rest = s.as_str();
    while let Some((before, after)) = rest.split_once("](") {
        match (before.rfind('['), after.split_once(')')) {
            (Some(at), Some((_, end))) => {
                out.push_str(before[..at].trim_end_matches('!'));
                out.push_str(&before[at + 1..]);
                rest = end;
            }
            _ => {
                out.push_str(before);
                out.push_str("](");
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Where each sentence ends, in characters. A new line ends one as well.
pub fn sentences(chars: &[char]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut from = 0;
    for (i, c) in chars.iter().enumerate() {
        let ends = match c {
            '\n' => !goes_on(&chars[from..i], &chars[i + 1..]),
            '。' | '！' | '？' | '．' => true,
            '.' | '!' | '?' => chars.get(i + 1).is_none_or(|n| n.is_whitespace()),
            _ => false,
        };
        if ends {
            out.push((from, i + 1));
            from = i + 1;
        }
    }
    if from < chars.len() {
        out.push((from, chars.len()));
    }
    out
}

/// Whether a line is wrapped in the middle of what matters here.
fn goes_on(line: &[char], next: &[char]) -> bool {
    let line = &line[..line
        .iter()
        .rposition(|c| !c.is_whitespace())
        .map_or(0, |i| i + 1)];
    let word = |c: &&char| is_narrow(**c) || matches!(c, '-' | '\'');
    let word: String = line.iter().rev().take(12).take_while(word).collect();
    let word: String = word.chars().rev().collect();
    let first: String = next
        .iter()
        .take_while(|c| !c.is_whitespace())
        .take(12)
        .collect();
    let word = word.to_lowercase();
    GOES_ON.contains(&word.as_str())
        || tongues::line_goes_on(&word)
        || !word.is_empty() && GOES_ON_WITH.contains(&first.as_str())
}

/// A letter of a language that puts blanks between words.
fn is_narrow(c: char) -> bool {
    c.is_alphabetic() && c < '\u{1100}'
}

/// One way to write a letter: no blanks, hyphens or capitals, and no wide
/// forms of ASCII.
fn squeezed(c: char) -> impl Iterator<Item = char> {
    let c = match c {
        '\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
        '\u{2019}' => '\'',
        c => c,
    };
    let skip = c.is_whitespace()
        || matches!(
            c,
            '-' | '\u{2010}' | '\u{2011}' | '*' | '_' | '\u{300}'..='\u{36F}'
        );
    c.to_lowercase().filter(move |_| !skip).map(without_accent)
}

/// People leave them out, and they can also be a letter of their own.
pub fn without_accent(c: char) -> char {
    match c {
        'à'..='å' => 'a',
        'ç' => 'c',
        'è'..='ë' => 'e',
        'ì'..='ï' => 'i',
        'ñ' => 'n',
        'ò'..='ö' => 'o',
        'ù'..='ü' => 'u',
        'ё' => 'е',
        'й' => 'и',
        c => c,
    }
}

/// Code within a line and addresses are not what someone says.
fn masked(sentence: &[char]) -> Vec<char> {
    const MASK: char = '\u{1}';
    let mut out = sentence.to_vec();
    let mut at = 0;
    while at < out.len() {
        if out[at] == '`' {
            let end = (at + 1..out.len()).find(|&i| out[i] == '`');
            if let Some(end) = end {
                out[at..=end].fill(MASK);
                at = end;
            }
        } else if out[at..].starts_with(&[':', '/', '/']) {
            let end = (at..out.len()).find(|&i| !out[i].is_ascii() || out[i] == ' ');
            let end = end.unwrap_or(out.len());
            out[at..end].fill(MASK);
            at = end;
        }
        at += 1;
    }
    out
}

fn squeeze(s: &str) -> Vec<char> {
    s.chars().flat_map(squeezed).collect()
}

/// The phrases, made ready once for many comments.
pub struct Phrases {
    /// Each without blanks and hyphens.
    all: Vec<(Vec<char>, Tongues)>,
    /// Those that begin with a letter.
    by_first: HashMap<char, Vec<usize>>,
}

impl Phrases {
    pub fn new(phrases: &[String]) -> Phrases {
        static KNOWN: LazyLock<HashMap<Vec<char>, Tongues>> = LazyLock::new(|| {
            let mut known = HashMap::new();
            for (n, t) in tongues::ALL.iter().enumerate() {
                for p in t.phrases {
                    *known.entry(squeeze(p)).or_default() |= 1 << n;
                }
            }
            known
        });
        let ready = |p: &String| {
            let p = squeeze(p);
            let tongues = KNOWN.get(&p).copied().unwrap_or_default();
            (!p.is_empty()).then_some((p, tongues))
        };
        let all: Vec<_> = phrases.iter().filter_map(ready).collect();
        let mut by_first: HashMap<char, Vec<usize>> = HashMap::new();
        for (n, (p, _)) in all.iter().enumerate() {
            by_first.entry(p[0]).or_default().push(n);
        }
        Phrases { all, by_first }
    }

    /// Where each of them stands in a text that was squeezed: which one, and at
    /// what letter.
    fn places(&self, flat: &[char]) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        for (at, c) in flat.iter().enumerate() {
            for &n in self.by_first.get(c).into_iter().flatten() {
                if flat[at..].starts_with(&self.all[n].0) {
                    out.push((n, at));
                }
            }
        }
        out.sort_unstable();
        out
    }
}

/// A phrase in a sentence, and the letters behind it.
struct Place {
    /// Without blanks and hyphens.
    phrase: String,
    tongues: Tongues,
    from: usize,
    to: usize,
    behind: String,
}

fn places(sentence: &[char], phrases: &Phrases) -> Vec<Place> {
    let sentence = masked(sentence);
    let (mut flat, mut origin) = (Vec::new(), Vec::new());
    for (i, c) in sentence.iter().enumerate() {
        for l in squeezed(*c) {
            flat.push(l);
            origin.push(i);
        }
    }
    let latin = |i: Option<usize>| i.is_some_and(|i| sentence[i].is_ascii_alphanumeric());
    let mut out = Vec::new();
    for (which, n) in phrases.places(&flat) {
        let (p, tongues) = &phrases.all[which];
        let (first, last) = (p[0], p[p.len() - 1]);
        let (from, to) = (origin[n], origin[n + p.len() - 1]);
        // "separate process" is not a "separate PR". "PRs" are.
        let mut next = to + 1;
        if sentence.get(next).is_some_and(|c| *c == 's') {
            next += 1;
        }
        let next = Some(next).filter(|i| *i < sentence.len());
        if last.is_ascii_alphanumeric() && latin(next)
            || first.is_ascii_alphanumeric() && latin(from.checked_sub(1))
            || is_narrow(first) && from > 0 && is_narrow(sentence[from - 1])
        {
            continue;
        }
        out.push(Place {
            phrase: p.iter().collect(),
            tongues: *tongues,
            from,
            to,
            behind: flat[n + p.len()..].iter().take(BEHIND).collect(),
        });
    }
    out
}

/// The place of the first phrase in a sentence that nothing takes back.
fn hit(sentence: &[char], phrases: &Phrases, voice: Voice) -> Option<usize> {
    let asks = matches!(
        sentence.iter().rfind(|c| !c.is_whitespace()),
        Some('?' | '？')
    );
    let words = |a: usize, z: usize| sentence[a..z].iter().collect::<String>();
    let by_letters = LazyLock::new(|| tongues::by_letters(sentence));
    let wanted = |p: &Place| {
        let before = words(p.from.saturating_sub(tongues::FAR), p.from);
        let phrase = words(p.from, p.to + 1);
        let behind = words(p.to + 1, sentence.len().min(p.to + 1 + tongues::FAR));
        let promised = |t| tongues::promised(t, voice, &before, &phrase, &behind, asks);
        // "An extra PR" is German and English.
        let english = p.tongues == 0 || p.phrase == "extrapr";
        let near = || words(p.from.saturating_sub(BEFORE), p.from);
        let counts = || {
            let rest = words(p.to + 1, sentence.len());
            promise::counts(voice, &words(0, p.from), &phrase, &rest)
        };
        if english && ruled_out(&near(), asks) {
            return false;
        }
        if p.tongues != 0 {
            return !tongues::taken_back(p.tongues, &before, &phrase, &behind, asks)
                && (voice == Voice::Theirs || promised(p.tongues) || english && counts());
        }
        if done_or_not_wanted(&p.behind) || is_no_request(&p.phrase, &near(), &p.behind) {
            return false;
        }
        let other = match p.phrase.is_ascii() {
            true => *by_letters,
            false => 0,
        };
        !tongues::taken_back(other, &before, &phrase, &behind, asks)
            && (counts() || other != 0 && promised(other))
    };
    let places = places(sentence, phrases).into_iter();
    places.filter(wanted).map(|p| p.from).min()
}

/// Whether the words behind a phrase say the opposite, or that it is done.
fn done_or_not_wanted(behind: &str) -> bool {
    let behind = behind.strip_prefix('s').unwrap_or(behind);
    // "Is not needed, but would be nice" still asks.
    if NOT_NEEDED.iter().any(|w| behind.starts_with(w)) && !behind.contains("but") {
        return true;
    }
    let ends = |c: char| "、。，！？!?,;；()（）\u{1}".contains(c);
    let clause = behind.split(ends).next().unwrap_or_default();
    let begins = |s: &str, words: &[&str]| words.iter().any(|w| s.starts_with(w));
    let has = |words: &[&str]| words.iter().any(|w| clause.contains(w));
    if begins(clause, &NOT_THIS) && !clause.starts_with("とのこと")
        || begins(clause, &ABOUT_ONE)
        || has(&["ありがとう"]) && !has(&["大丈夫", "願い", "いい", "ok", "問題"])
    {
        return true;
    }
    // Each way to read it, because "で" may be a word of its own or not.
    let either = |s: &str, words: &[&str]| -> Vec<String> {
        let rest = words.iter().filter_map(|w| s.strip_prefix(*w));
        rest.chain([s]).map(str::to_owned).collect()
    };
    for rest in either(clause, &TOWARDS) {
        let made = either(&rest, &MAKE);
        if made.iter().any(|r| *r != rest && begins(r, &NOT_WANTED))
            || rest != clause && begins(&rest, &["なくて", "なくとも", "せず"])
        {
            return true;
        }
        let is = ["", "は", "も"]
            .iter()
            .any(|w| clause == format!("{w}{rest}"));
        let needless = NEEDLESS.iter().filter_map(|w| rest.strip_prefix(w));
        if is
            && needless
                .into_iter()
                .any(|r| r.is_empty() || begins(r, &THEN))
        {
            return true;
        }
    }
    let skip = |s: &str, words: &[&str]| {
        let word = words.iter().find(|w| s.starts_with(**w));
        s[word.map_or(0, |w| w.len())..].to_owned()
    };
    let rest = skip(&skip(clause, &PARTICLES), &VERBS);
    PAST.iter().any(|w| {
        // "Did you?" asks, and "the one done there" is something else.
        let next = rest.strip_prefix(w).map(|s| s.trim_start_matches('み'));
        let not = ["か", "ら", "いな", "いません", "でな", "ない"];
        next.is_some_and(|s| {
            !not.iter().any(|n| s.starts_with(n)) && !(*w == "済" && s.starts_with('の'))
        })
    })
}

/// The same for the words before it.
fn ruled_out(before: &str, asks: bool) -> bool {
    let before = before.to_lowercase().replace('\u{2019}', "'");
    let clause = before.rsplit([',', ';', ':', '(', '、', '，', '—', '–']);
    let clause = clause.into_iter().next().unwrap_or_default();
    let mut words = clause.split_whitespace().rev().peekable();
    let mut articles = true;
    if clause.trim_start().starts_with("thank") {
        return true;
    }
    while let Some(w) = words.next() {
        let w = w.trim_matches(['*', '_']);
        let next = words.peek().copied();
        let is = |all: &[&str]| next.is_some_and(|n| all.contains(&n));
        if NO.contains(&w) {
            // "Why not a separate PR?" and "Can't this be a separate PR?" ask
            // for one.
            return !(is(&["why"]) || asks);
        }
        match w {
            "of" if is(&["instead"]) => return true,
            "than" if is(&["rather"]) => return true,
            "with" if is(&["conflicts", "conflict"]) => return true,
            "on" if is(&["depends", "based"]) => return true,
            "by" if is(&["blocked", "superseded", "caused", "broken"]) => return true,
            "did" if !asks => return true,
            "from" if articles => return true,
            _ => {}
        }
        articles &= ["a", "an", "the"].contains(&w);
        if !BETWEEN.contains(&w) {
            return DONE.contains(&w)
                && is(&["was", "were", "been", "already", "i", "we"])
                && !(asks || clause.contains("should"));
        }
    }
    false
}

/// Whether a phrase with several meanings has one here that asks for nothing.
fn is_no_request(phrase: &str, before: &str, behind: &str) -> bool {
    let of_this = NO_REQUEST.iter().find(|(p, _)| *p == phrase);
    if let Some((_, words)) = of_this {
        return words.iter().any(|w| behind.starts_with(w));
    }
    let before = before.to_lowercase().replace('\u{2019}', "'");
    let clause = before.rsplit([',', ';', ':', '(', '—', '–']);
    let clause = clause.into_iter().next().unwrap_or_default();
    let words: Vec<&str> = clause.split_whitespace().collect();
    let back = |n: usize| words.iter().rev().nth(n).copied().unwrap_or_default();
    let starts = |all: &[&str]| words.first().is_some_and(|w| all.contains(w));
    match phrase {
        "createanissue" | "creatinganissue" => {
            let thing = |w| THINGS.contains(&w);
            let person = back(1).is_empty() || PEOPLE.contains(&back(1));
            // "Feel free to", but "is going to".
            let may = match back(0) {
                "to" => ["going", "likely", "bound", "tends", "seems"].contains(&back(1)),
                w => MAY.contains(&w) && !person,
            };
            thing(back(0)) || may
        }
        "inanissue" => words.iter().any(|w| TOLD.contains(w)),
        // "The error is handled later" tells how it works. "Fine if it is" and
        // "it can be" do not.
        "donelater" | "fixedlater" | "handledlater" | "addressedlater" | "changedlater" => {
            let is = ["is", "are", "was", "were", "gets"];
            let how = is.contains(&back(0)) && !words.contains(&"if");
            // "Is this handled later?"
            how || starts(&is) && words.len() <= 3
        }
        _ => false,
    }
}

/// Whether a text only says yes, or that something next to it can wait.
pub fn only_agrees(text: &str, phrases: &Phrases) -> bool {
    let (rest, tongues) = without_phrases(text, phrases);
    only_agrees_here(&rest) || tongues::only_agrees(tongues, &rest, false)
}

/// Each phrase leaves a blank. Their languages are the ones to read the rest in:
/// "no" says no in most of them, and "in the" in Portuguese.
pub fn without_phrases(text: &str, phrases: &Phrases) -> (String, Tongues) {
    let mut chars: Vec<char> = text.chars().collect();
    let mut tongues = 0;
    for p in places(&chars, phrases) {
        chars[p.from..=p.to].fill(' ');
        tongues |= p.tongues;
    }
    (chars.into_iter().collect(), tongues)
}

/// In English and Japanese.
pub fn only_agrees_here(text: &str) -> bool {
    let rest = text.to_lowercase();
    let word = |c: char| c.is_ascii_alphanumeric() || c == '\'';
    let words = rest.split(|c| !word(c)).filter(|w| !w.is_empty());
    let number = |w: &str| w.bytes().all(|b| b.is_ascii_digit());
    if words
        .clone()
        .any(|w| w != "s" && !number(w) && !AGREES.contains(&w))
    {
        return false;
    }
    let mut rest: String = rest
        .chars()
        .filter(|c| c.is_alphabetic() && !c.is_ascii())
        .collect();
    for w in AGREES_JA {
        rest = rest.replace(w, "");
    }
    rest.is_empty()
}

/// What a line says about the list next to it.
struct Lead {
    list: Vec<usize>,
    /// Where the sentence about the list begins, when it says nothing else.
    cut: Option<usize>,
    /// What it says that the items do not.
    about: Option<String>,
}

/// "Follow-ups" and the like, above something else.
fn is_named_so(b: &Block) -> bool {
    let name = || squeeze(&b.text).into_iter().filter(|c| c.is_alphabetic());
    let above =
        matches!(b.kind, Kind::Heading(_)) || b.bold || b.text.trim_end().ends_with([':', '：']);
    let others = tongues::ALL.iter().flat_map(|t| t.headings);
    let mut all = HEADINGS.iter().chain(others);
    above && all.any(|h| squeeze(h).into_iter().eq(name()))
}

/// Whether a line leaves the list next to it for later as a whole.
fn lead(blocks: &[Block], i: usize, phrases: &Phrases, voice: Voice) -> Option<Lead> {
    let indent = |i: usize| match blocks.get(i)?.kind {
        Kind::Item(n) => Some(n),
        _ => None,
    };
    let b = &blocks[i];
    let chars: Vec<char> = b.text.chars().collect();
    let mut hits = sentences(&chars)
        .into_iter()
        .filter_map(|(a, z)| hit(&chars[a..z], phrases, voice).map(|at| (a, at, z)));
    let named = is_named_so(b);
    let (from, at, to) = match hits.next_back() {
        Some(hit) => hit,
        None if named => (0, 0, chars.len()),
        None => return None,
    };
    let whole: String = chars[from..to].iter().collect();
    let has = |s: &str, words: &[&str]| words.iter().any(|w| says(s, w));
    let level = match b.kind {
        Kind::Heading(n) => Some(n),
        _ => None,
    };
    let found = places(&chars[from..to], phrases);
    let t = found.iter().fold(0, |t, p| t | p.tongues);
    if level.is_none() && (has(&whole, &ALL_BUT_IT) || tongues::has(t, &whole, |t| t.except)) {
        return None;
    }
    let last = to == chars.len();
    let colon = last && (b.bold || b.text.trim_end().ends_with([':', '：']));
    let agrees = named || only_agrees(&whole, phrases);
    let behind = found.last().map(|p| &chars[from + p.to + 1..to]);
    let behind: String = behind.unwrap_or_default().iter().collect();
    let but = || BUT.iter().any(|w| says(&behind, w)) || tongues::has(t, &behind, tongues::but);
    if level.is_none() && but() {
        return None;
    }
    let below = |from: usize| (i + 1..).take_while(move |&n| indent(n).is_some_and(|n| n >= from));
    let list: Vec<usize> = if let Some(level) = level {
        let within = |n: &usize| !matches!(blocks[*n].kind, Kind::Heading(l) if l <= level);
        (i + 1..blocks.len()).take_while(within).collect()
    } else if let Some(n) = indent(i) {
        // Only what stands below it.
        below(n + 1).filter(|_| colon || agrees).collect()
    } else {
        // "All tests pass, but the name can go to a separate PR." In front of
        // that, only a few words such as "The following two," count.
        let before: String = chars[from..from + at].iter().collect();
        let before = before.to_lowercase().replace(" but ", ",");
        let mut parts = before.rsplit(['、', '，', ',', ';', '(', '（']);
        let clause = parts.next().unwrap_or_default().to_owned();
        let parts: Vec<&str> = parts.filter(|p| only_agrees_here(p)).collect();
        let about = |words: &[&str]| has(&clause, words) || parts.iter().any(|p| has(p, words));
        let all = about(&ALL_OF_IT) || tongues::has(t, &before, |t| t.all);
        // Without a word before the phrase, only the list can be meant.
        let bare = last && (agrees || at == 0 && from == 0);
        if last && indent(i + 1).is_some() && (colon || bare || all || about(&BELOW)) {
            below(0).collect()
        } else if all {
            let above = (0..i).rev();
            above.take_while(|&n| indent(n).is_some()).collect()
        } else {
            vec![]
        }
    };
    if list.is_empty() {
        return None;
    }
    // What stands before it may be what can wait.
    let clear = colon || agrees && from == 0;
    let clear = level.is_some() || clear && !has(&whole, &PERHAPS_NOT);
    Some(Lead {
        list,
        cut: clear.then_some(from),
        about: (!agrees).then(|| excerpt(&clean(&whole), Some(at), EXCERPT_CHARS)),
    })
}

fn begins(text: &str, word: &str) -> bool {
    let head = text.get(..word.len());
    let next = text.get(word.len()..).and_then(|s| s.chars().next());
    head.is_some_and(|h| h.eq_ignore_ascii_case(word))
        && !(word.is_ascii() && next.is_some_and(|c| c.is_ascii_alphanumeric()))
}

/// Whether a text has these words. English ones have to stand alone.
pub fn says(text: &str, words: &str) -> bool {
    let text = text.to_lowercase();
    let part = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric());
    text.match_indices(words).any(|(at, _)| {
        !words.is_ascii()
            || !part(text[..at].chars().next_back())
                && !part(text[at + words.len()..].chars().next())
    })
}

/// Everything in one comment that is left for later.
pub fn find(body: &str, phrases: &Phrases, voice: Voice) -> Vec<Found> {
    let blocks = blocks(body, marks_off);
    // Most comments have none, and this is quick.
    let any = |b: &Block| !phrases.places(&squeeze(&b.text)).is_empty() || is_named_so(b);
    if !blocks.iter().any(any) {
        return vec![];
    }
    // The items that can wait because a line next to them says so.
    let mut whole: HashMap<usize, Option<String>> = HashMap::new();
    let mut cuts: HashMap<usize, usize> = HashMap::new();
    for i in 0..blocks.len() {
        if whole.contains_key(&i) {
            continue;
        }
        let Some(lead) = lead(&blocks, i, phrases, voice) else {
            continue;
        };
        let waits = |n: &usize| {
            let text = blocks[*n].text.to_lowercase();
            !NOW.iter().any(|w| text.contains(w))
        };
        let all = lead.list.len();
        let list: Vec<usize> = lead.list.into_iter().filter(waits).collect();
        // Where one is left out, the line has to say so.
        if let (Some(cut), true) = (lead.cut, list.len() == all) {
            cuts.insert(i, cut);
        }
        whole.extend(list.into_iter().map(|n| (n, lead.about.clone())));
    }
    let mut out: Vec<Found> = Vec::new();
    let mut top = 0;
    for (i, b) in blocks.iter().enumerate() {
        if let Some(about) = whole.get(&i) {
            let indent = match b.kind {
                Kind::Item(n) => n,
                Kind::Heading(_) => continue,
                Kind::Paragraph => 0,
            };
            // What is indented further belongs to the item above.
            if i > 0 && whole.contains_key(&(i - 1)) && indent > top && !out.is_empty() {
                if let Some(Found { text, .. }) = out.last_mut() {
                    text.push('\n');
                    text.push_str(&b.text);
                }
                continue;
            }
            top = indent;
            let bare = b
                .text
                .trim_matches(|c: char| ".。".contains(c) || c.is_whitespace());
            let bare = bare.to_lowercase();
            let others = tongues::ALL.iter().flat_map(|t| t.nothing);
            if NOTHING.iter().chain(others).any(|w| *w == bare) {
                continue;
            }
            out.push(Found {
                text: b.text.clone(),
                excerpt: String::new(),
                about: about.clone(),
            });
            continue;
        }
        let text = match cuts.get(&i) {
            Some(cut) => b.text.chars().take(*cut).collect(),
            None => b.text.clone(),
        };
        let before = i.checked_sub(1).map(|n| clean(&blocks[n].text));
        out.extend(split(&text, before, phrases, voice));
    }
    for f in &mut out {
        if f.excerpt.is_empty() {
            f.text = clean(&f.text);
            f.excerpt = excerpt(&f.text, None, EXCERPT_CHARS);
        }
    }
    out.retain(|f| !f.text.is_empty());
    out
}

/// One for each sentence with a phrase. The sentences before it belong to it,
/// because people say what is wrong first and that it can wait last.
fn split(block: &str, before: Option<String>, phrases: &Phrases, voice: Voice) -> Vec<Found> {
    let chars: Vec<char> = block.chars().collect();
    let hits: Vec<(usize, usize)> = sentences(&chars)
        .into_iter()
        .filter_map(|(a, z)| hit(&chars[a..z], phrases, voice).map(|at| (a + at, z)))
        .collect();
    let mut from = 0;
    let mut out = Vec::new();
    for (n, &(at, end)) in hits.iter().enumerate() {
        let end = if n + 1 == hits.len() {
            chars.len()
        } else {
            end
        };
        let part = |a: usize, z: usize| clean(&chars[a..z].iter().collect::<String>());
        let text = part(from, end);
        let place = part(from, at).chars().count();
        out.push(Found {
            excerpt: excerpt(&text, Some(place), EXCERPT_CHARS),
            about: before
                .as_ref()
                .filter(|_| from == 0 && is_bare(&text))
                .map(|b| excerpt(b, None, EXCERPT_CHARS)),
            text,
        });
        from = end;
    }
    out
}

/// Too short to say what it is about.
pub fn is_bare(text: &str) -> bool {
    text.chars().count() <= BARE_CHARS
}

pub fn shorten(text: &str) -> String {
    excerpt(text, None, EXCERPT_CHARS)
}

/// A name that lasts over versions and machines. It comes from the comment and
/// its words, so that a comment that was changed comes back. The number of the
/// comment is enough, and stays when the repository gets another name.
pub fn id(url: &str, text: &str, taken: &HashSet<String>) -> String {
    // FNV-1a. The hash of the standard library may change.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut add = |b: u8| h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    let place = place_of(url);
    let place = place.as_deref().unwrap_or(url);
    place
        .bytes()
        .chain([0])
        .chain(text.bytes())
        .for_each(&mut add);
    loop {
        let id = format!("{:010x}", h >> 24);
        if !taken.contains(&id) {
            return id;
        }
        // The same words twice in one comment.
        h = (h ^ 1).wrapping_mul(0x0100_0000_01b3);
    }
}

/// The pull requests that a text names, as `#12`, `owner/repo#12` or a link.
pub fn mentions(body: &str) -> Vec<Mention> {
    let blocks = blocks(body, strike_off);
    // Links first, because they say the most.
    let links = blocks.iter().flat_map(|b| links(&b.text));
    let names = blocks.iter().flat_map(|b| names(&b.text));
    let mut out: Vec<Mention> = Vec::new();
    for m in links.chain(names) {
        if out.len() == MAX_MENTIONS {
            break;
        }
        if m.number > 0 && !out.contains(&m) {
            out.push(m);
        }
    }
    out
}

fn in_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || "-_.".contains(c)
}

/// What stands before a place, back to the first letter that no name has.
fn path_before(text: &str, at: usize) -> &str {
    let letters = text[..at].bytes().rev().take(MAX_PATH);
    let n = letters.take_while(|b| in_name(char::from(*b)) || *b == b'/');
    &text[at - n.count()..at]
}

fn names(text: &str) -> impl Iterator<Item = Mention> {
    text.match_indices('#').filter_map(|(i, _)| {
        // `&#39;` is an apostrophe.
        if text[..i].ends_with('&') {
            return None;
        }
        let repo = path_before(text, i);
        match repo.split('/').collect::<Vec<_>>()[..] {
            [""] => {}
            [o, r] if !o.is_empty() && !r.is_empty() => {}
            _ => return None,
        }
        let rest = &text[i + 1..];
        let end = rest.find(|c: char| !c.is_ascii_digit());
        let end = end.unwrap_or(rest.len());
        let next = rest[end..].chars().next();
        if next.is_some_and(|c| c.is_ascii_alphanumeric()) {
            return None;
        }
        Some(Mention {
            repo: repo.to_owned(),
            number: rest[..end].parse().ok()?,
            place: None,
        })
    })
}

fn links(text: &str) -> impl Iterator<Item = Mention> {
    text.match_indices("/pull/").filter_map(|(i, _)| {
        let parts: Vec<&str> = path_before(text, i).split('/').collect();
        // The host stands before the owner.
        let ["", "", host, owner, repo] = parts[..] else {
            return None;
        };
        if host.is_empty() || owner.is_empty() || repo.is_empty() {
            return None;
        }
        let rest = &text[i + "/pull/".len()..];
        let end = rest.find(|c: char| !(in_name(c) || "/#?=&".contains(c)));
        let link = &rest[..end.unwrap_or(rest.len())];
        let (path, fragment) = link.split_once('#').unwrap_or((link, ""));
        let number = path.split(['/', '?']).next().unwrap_or_default();
        let number = number.trim_end_matches(['.', '-', '_']);
        Some(Mention {
            repo: format!("{owner}/{repo}"),
            number: number.parse().ok()?,
            place: place(fragment),
        })
    })
}

/// The comment that a link goes to. The page of the files has another name for
/// the same one.
fn place(fragment: &str) -> Option<String> {
    let f = fragment.trim_end_matches(['.', '-', '_']);
    let number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if let Some(n) = f.strip_prefix("discussion_r").or(f.strip_prefix('r'))
        && number(n)
    {
        return Some(format!("discussion_r{n}"));
    }
    let known = ["pullrequestreview-", "issuecomment-"];
    let n = known.iter().find_map(|p| f.strip_prefix(p))?;
    number(n).then(|| f.to_owned())
}

fn place_of(url: &str) -> Option<String> {
    place(url.split_once('#')?.1)
}

type Name = (String, u32);

fn name(repo: &str, number: u32) -> Name {
    (repo.to_lowercase(), number)
}

/// `#12` means one of the repository it was written in.
fn named(m: &Mention, repo: &str) -> Name {
    name(if m.repo.is_empty() { repo } else { &m.repo }, m.number)
}

/// Finds the pull requests that take care of follow-ups, and what became of
/// them. Runs before anything leaves the board, because a merged one is there
/// for a day only, and its follow-up for longer.
pub fn connect(board: &mut Board) {
    if !board.prs.iter().any(has_any) {
        return;
    }
    struct Mine {
        repo: String,
        state: PrState,
        created_at: Ts,
        read: bool,
    }
    let mut mine: HashMap<Name, Mine> = HashMap::new();
    // Without the repository, which may have had another name back then.
    let mut by_comment: HashMap<String, Vec<Name>> = HashMap::new();
    let mut by_pr: HashMap<Name, Vec<Name>> = HashMap::new();
    for p in &board.prs {
        let me = name(&p.repo, p.number);
        for m in p.detail.iter().flat_map(|d| &d.mentions) {
            let of = named(m, &p.repo);
            if of == me {
                continue;
            }
            if let Some(place) = m.place.clone() {
                by_comment.entry(place).or_default().push(me.clone());
            }
            by_pr.entry(of).or_default().push(me.clone());
        }
        let known = Mine {
            repo: p.repo.clone(),
            state: p.state,
            created_at: p.created_at,
            read: p.detail.as_ref().is_some_and(|d| !d.missing),
        };
        mine.insert(me, known);
    }
    let link = |n: &Name| {
        let p = mine.get(n).filter(|p| p.state != PrState::Closed)?;
        Some(PrLink {
            repo: p.repo.clone(),
            number: n.1,
            state: Some(p.state),
        })
    };
    let merged = |l: &PrLink| l.state == Some(PrState::Merged);
    for p in board.prs.iter_mut().filter(|p| has_any(p)) {
        let me = name(&p.repo, p.number);
        let (created_at, repo) = (p.created_at, p.repo.clone());
        let Some(d) = &mut p.detail else { continue };
        let mut maybe: Vec<PrLink> = Vec::new();
        let mut points: HashMap<String, usize> = HashMap::new();
        for f in &d.followups {
            *points.entry(f.url.clone()).or_default() += 1;
        }
        for f in &mut d.followups {
            let told = place_of(&f.url).and_then(|c| by_comment.get(&c));
            // What I answered with. An older one cannot be the work on it.
            let answered = f.answers.iter().map(|m| named(m, &repo));
            let answered = answered.filter(|n| {
                let made = mine.get(n).map(|p| p.created_at);
                *n != me && made.is_some_and(|at| at >= f.at)
            });
            // One that is merged did the work. Else the latest one counts.
            let latest = |all: Vec<Name>| {
                let open = all.iter().filter(|n| link(n).is_some());
                let last = open.max_by_key(|n| {
                    let p = mine.get(*n);
                    let done = p.is_some_and(|p| p.state == PrState::Merged);
                    (done, p.map(|p| p.created_at), n.1)
                });
                last.and_then(link)
            };
            let told = told.into_iter().flatten().filter(|n| **n != me);
            let told = latest(told.cloned().collect());
            // Of several points, neither the comment nor the answer tells which.
            let vague = points[&f.url] > 1 || told.is_none() && f.several;
            let found = told.or_else(|| latest(answered.collect()));
            // Off the board, so what was last known about it stays.
            let before = f.pr.take().map(|l| (name(&l.repo, l.number), l));
            let gone = before.and_then(|(n, l)| match mine.get(&n) {
                None => Some(l),
                Some(k) if k.read => None,
                Some(_) => link(&n),
            });
            f.pr = match (found, gone) {
                // It did the work, whatever another one that is not merged says.
                (Some(new), Some(old)) if merged(&old) && !merged(&new) => Some(old),
                (new, old) => new.or(old),
            };
            if vague && f.pr.as_ref().is_some_and(merged) {
                maybe.extend(f.pr.take());
            }
        }
        // Names this one, but not the comment, so somebody has to look.
        for n in by_pr.get(&me).into_iter().flatten() {
            if mine.get(n).is_some_and(|m| m.created_at > created_at) {
                maybe.extend(link(n));
            }
        }
        maybe.extend(d.maybe.drain(..).filter(|l| {
            let known = mine.get(&name(&l.repo, l.number));
            known.is_none_or(|k| !k.read && k.state != PrState::Closed)
        }));
        maybe.sort_by_key(|l| (l.repo.to_lowercase(), l.number));
        maybe.dedup_by_key(|l| name(&l.repo, l.number));
        maybe.truncate(MAX_MAYBE);
        d.maybe = maybe;
    }
}

fn has_any(p: &Pr) -> bool {
    !all(p).is_empty()
}

/// Takes over what was seen of the same follow-ups before. `unseen` says which
/// of the old ones an answer could not hold, because it had no room for all.
pub fn carry_over(
    new: &mut Vec<Followup>,
    old: &[Followup],
    merged: bool,
    unseen: impl Fn(&Followup) -> bool,
) {
    for f in new.iter_mut() {
        let before = old.iter().find(|o| !o.id.is_empty() && o.id == f.id);
        f.open_after_merge =
            f.resolved == Some(false) && merged || before.is_some_and(|b| b.open_after_merge);
        f.pr = before.and_then(|b| b.pr.clone());
        f.done_at = before.and_then(|b| b.done_at);
    }
    let ids: HashSet<String> = new.iter().map(|f| f.id.clone()).collect();
    let lost = |f: &&Followup| !f.id.is_empty() && !ids.contains(&f.id) && unseen(f);
    new.extend(old.iter().filter(lost).cloned());
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    Open,
    /// A pull request of mine takes care of it, and is not merged yet.
    HasPr,
    Done,
}

/// What GitHub tells about it, without what was noted here, and what says so.
fn by_itself(f: &Followup) -> (Standing, Option<String>) {
    // Threads are often resolved to get a pull request merged, which does not
    // do the work. Resolved after that, it says something.
    if f.resolved == Some(true) && f.open_after_merge {
        return (Standing::Done, Some("thread".into()));
    }
    let Some(l) = &f.pr else {
        return (Standing::Open, None);
    };
    let standing = match l.state {
        Some(PrState::Closed) => return (Standing::Open, None),
        Some(PrState::Merged) => Standing::Done,
        Some(PrState::Open) | None => Standing::HasPr,
    };
    let (repo, number) = name(&l.repo, l.number);
    (standing, Some(format!("{repo}#{number}")))
}

/// Whether the note of 0.1.5 or older, which counted them, covers all. It was
/// about others when it could not know one of these, because that was said
/// later or without one of its phrases. It knew no promises of mine.
fn all_done(pr: &str, all: &[Followup], local: &Local) -> bool {
    let known = |f: &Followup| {
        let said = [Some(&f.excerpt), f.about.as_ref()].into_iter().flatten();
        let said: String = said.flat_map(|s| squeeze(s)).collect();
        let has = |p: &str| said.contains(&squeeze(p).into_iter().collect::<String>());
        FOLLOWUP_PHRASES_0_1_5.iter().any(|p| has(p))
    };
    let covers = |d: &Done| {
        let mut asked = all.iter().filter(|f| !f.mine);
        d.count >= asked.clone().count()
            && asked.all(|f| f.id.is_empty() || f.at <= d.at && known(f))
    };
    local.done.get(pr).is_some_and(covers)
}

pub fn all(pr: &Pr) -> &[Followup] {
    pr.detail.as_ref().map_or(&[], |d| &d.followups)
}

pub fn standing(pr: &Pr, f: &Followup, local: &Local) -> Standing {
    let note = local.followups.get(&f.id).filter(|_| !f.id.is_empty());
    let (standing, why) = by_itself(f);
    match note {
        Some(m) if m.done => Standing::Done,
        // Not what made it look done. Something else may.
        Some(m) if m.but.is_some() && m.but == why => Standing::Open,
        None if !f.mine && all_done(&pr.id, all(pr), local) => Standing::Done,
        _ => standing,
    }
}

/// Notes when GitHub first said that it is done.
pub fn note_time(pr: &mut Pr, now: Ts) {
    for f in pr.detail.iter_mut().flat_map(|d| &mut d.followups) {
        let done = by_itself(f).0 == Standing::Done;
        f.done_at = f.done_at.or(Some(now)).filter(|_| done);
    }
}

/// When it may leave the board. Never while something is left to do.
pub fn leaves_at(pr: &Pr, local: &Local, keep: Ts) -> Option<Ts> {
    let merged = pr.merged_at.filter(|_| pr.state == PrState::Merged)?;
    if left(pr, local).0 > 0 {
        return None;
    }
    let notes = all(pr).iter().filter_map(|f| local.followups.get(&f.id));
    let notes = notes
        .map(|m| m.at)
        .chain(local.done.get(&pr.id).map(|d| d.at));
    let by_itself = all(pr).iter().filter_map(|f| f.done_at);
    Some(notes.chain(by_itself).fold(merged, Ts::max) + keep)
}

/// How many are not done, and how many of those nobody works on.
pub fn left(pr: &Pr, local: &Local) -> (usize, usize) {
    let each = all(pr).iter().map(|f| standing(pr, f, local));
    each.fold((0, 0), |(left, open), s| {
        (
            left + usize::from(s != Standing::Done),
            open + usize::from(s == Standing::Open),
        )
    })
}

/// Notes made by hand on some follow-ups of one pull request.
#[derive(Clone, Debug, PartialEq)]
pub struct Edit {
    pub pr: String,
    pub all: Vec<Followup>,
    pub ids: Vec<String>,
    pub done: bool,
    pub at: Ts,
}

impl Edit {
    /// All of one pull request, or what was marked last when nothing is left.
    pub fn of_all(pr: &Pr, local: &Local, at: Ts) -> Edit {
        let (left, marked): (Vec<_>, Vec<_>) = all(pr)
            .iter()
            .partition(|f| standing(pr, f, local) != Standing::Done);
        let done = !left.is_empty();
        let note = |f: &&Followup| local.followups.get(&f.id).filter(|m| m.done).map(|m| m.at);
        let last = marked.iter().filter_map(note).max();
        let which = if done {
            left
        } else {
            let of_last = |f: &&Followup| last.is_none() || note(f) == last;
            marked.into_iter().filter(of_last).collect()
        };
        Edit {
            pr: pr.id.clone(),
            all: all(pr).to_vec(),
            ids: which.into_iter().map(|f| f.id.clone()).collect(),
            done,
            at,
        }
    }

    pub fn apply(&self, l: &mut Local) {
        // From a file of 0.1.5 that was not brought up to date yet. Then all of
        // them have one note.
        if self.all.iter().any(|f| f.id.is_empty()) {
            if self.done {
                let count = self.all.len();
                let note = Done { count, at: self.at };
                l.done.insert(self.pr.clone(), note);
            } else {
                l.done.remove(&self.pr);
            }
            return;
        }
        let note = |done, but| crate::files::Mark {
            pr: self.pr.clone(),
            done,
            but,
            at: self.at,
        };
        // From now on each has a note of its own.
        if all_done(&self.pr, &self.all, l) {
            for f in self.all.iter().filter(|f| !f.mine) {
                let entry = l.followups.entry(f.id.clone());
                entry.or_insert(note(true, None));
            }
        }
        l.done.remove(&self.pr);
        for f in self.all.iter().filter(|f| self.ids.contains(&f.id)) {
            let before = l.followups.remove(&f.id);
            if self.done {
                l.followups.insert(f.id.clone(), note(true, None));
                continue;
            }
            // Without a note, it goes back to what GitHub tells. Where that is
            // not what was meant, this says why not.
            let (standing, why) = by_itself(f);
            let was_noted = before.is_some_and(|m| m.done);
            if why.is_some() && (!was_noted || standing == Standing::Done) {
                l.followups.insert(f.id.clone(), note(false, why));
            }
        }
    }
}

/// A follow-up and where it comes from.
#[derive(Clone, Copy, Debug)]
pub struct Entry<'a> {
    pub pr: &'a Pr,
    pub what: &'a Followup,
    pub standing: Standing,
}

/// Those of one pull request, as they were said.
pub fn of<'a>(pr: &'a Pr, local: &Local) -> Vec<Entry<'a>> {
    let one = |what: &'a Followup| Entry {
        pr,
        what,
        standing: standing(pr, what, local),
    };
    all(pr).iter().map(one).collect()
}

/// All follow-ups: what is left with the oldest first, then what is done with
/// the newest first.
pub fn list<'a>(prs: impl Iterator<Item = &'a Pr>, local: &Local) -> Vec<Entry<'a>> {
    let mut out: Vec<Entry> = prs.flat_map(|pr| of(pr, local)).collect();
    out.sort_by_key(|e| {
        let done = e.standing == Standing::Done;
        (done, if done { -e.what.at } else { e.what.at })
    });
    out
}

/// `#12` within the same repository, `repo#12` elsewhere.
pub fn short_name(l: &PrLink, from: &Pr) -> String {
    if l.repo.eq_ignore_ascii_case(&from.repo) {
        format!("#{}", l.number)
    } else {
        let repo = l.repo.rsplit('/').next().unwrap_or_default();
        format!("{}#{}", text::clean(repo), l.number)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::config::Rules;

    use crate::text::DAY;

    pub fn followup(id: &str) -> Followup {
        Followup {
            author: "aki".into(),
            mine: false,
            url: format!("https://github.com/example/web/pull/1#discussion_r{id}"),
            excerpt: "A separate PR is fine".into(),
            id: id.into(),
            at: 100,
            path: None,
            line: None,
            about: None,
            resolved: None,
            open_after_merge: false,
            answers: vec![],
            several: false,
            pr: None,
            done_at: None,
        }
    }

    fn texts(body: &str) -> Vec<String> {
        let all = find(
            body,
            &Phrases::new(&Rules::default().followup_phrases),
            Voice::Theirs,
        );
        all.into_iter().map(|f| f.text).collect()
    }

    #[test]
    fn asks_for_another_pull_request() {
        for body in [
            "別PRで大丈夫です",
            "別 PR でお願いします",
            "別ＰＲでお願いします",
            "**別PR**で大丈夫です",
            "この PR でなくて大丈夫です",
            "本PRのスコープ外だと思います",
            "ここは後で直してもらえれば大丈夫です",
            "後日対応でお願いします",
            "issueを立てておいてもらえますか",
            "別PRにしないと大きくなりすぎそうです",
            "このPRではなく別PRでお願いします",
            "別PRではなく別issueでお願いします",
            "別PRで直したほうが良さそうです",
            "別PRで対応いただけますか",
            "別PRで必要なら直してください",
            "別PRは必要ならで大丈夫です",
            "`foo`の整理は別PRで",
            "A separate PR is fine",
            "Could go to separate PRs.",
            "in a follow up pr please",
            "In a follow‑up PR, please",
            "Not urgent, a separate PR is fine",
            "This is not blocking so a separate PR is fine",
            "No objection to doing it in a separate PR",
            "I would not mind a separate PR",
            "Why not a separate PR?",
            "Why don't we do this in a separate PR",
            "Let's not do this here but in a separate PR",
            "This could be fixed in another PR",
            "This should be handled in a future PR.",
            "That is out of scope for this PR",
            "I don't think it matters. Another PR is fine",
            // Wrapped lines, and marks inside the phrase.
            "Please rename it in a separate\nPR",
            "This can go into a separate\r\npull request.",
            "in a *separate* PR",
            "in a _separate_ PR",
            "in a separate [PR](https://example.com)",
            // Words that look as if they took it back.
            "Could you put the changes that were unrelated in a separate PR?",
            "Can't this be a separate PR?",
            "Shouldn't this go into its own PR?",
            "Did you want a separate PR for this?",
            "This could be fixed by a separate PR",
            "別PRで実装済みのAPIに置き換えてほしいです",
            "別PRは不要な変更が混ざるので分けてください",
            "別PRは必要ないファイルを消す形でお願いします",
            "別PRでやりましたか？",
            "後で対応で、急がなくて大丈夫です",
            "別PRで急がなくて大丈夫です",
            "別PRとのことで了解です",
            "別PRで大丈夫です、ありがとうございます",
            // What is not wanted here is something else.
            "別PRで問題ありません！",
            "急ぎではないので別PRで問題ありません。",
            "別PRでも問題ありませんので修正お願いします",
            "この命名は気になりますが、別PRで対応いただいても問題ありません。",
            "別PRに回しても差し支えありません。",
            "別issueにしても問題ありません",
            "エラー型は別PRでanyではなくunknownにしてほしいです",
            "別PRでインラインではなく別ファイルに切り出してほしいです",
            "別PRで名前だけでなく型も直してほしいです",
            "別PRでテストだけじゃなくドキュメントも更新お願いします",
            "別PRでいらないコードを消してください",
            "別PRで無理せず対応してください",
            "別PRで再レンダリングせずに済むようにしたいです",
            "別PRで対応いただければここでは直さなくて大丈夫です",
            "issueを立ててもらえればここは対応しなくて大丈夫です",
            "別PRに分けてもらえないと全体が分かりません",
            "別PRで不要でしたら消してください",
            "別PRで対応しましたら教えてください",
            "この件は別PRの修正が必要です",
            "別PRで作成中のコンポーネントに置き換えてもらえると嬉しいです",
            "A separate PR already exists for the API part, but please open one for the UI.",
            "Doing this in a separate PR isn't required but would be appreciated.",
            "ありがとうございます~~ 別PRでお願いします~~",
            "別PRで修正されていないようなので、対応お願いします。",
            "別PRで対応されていなかったので、対応お願いします。",
            "起票されていないようなのでお願いします。",
            "別PRで対応済みでなければ、対応お願いします。",
            "Split it from this to a separate PR please",
            "This should have been done in a separate PR. Please split it.",
            "Could this not be a separate PR?",
            "I think this belongs in its\nown PR.",
            // Other ways to say it.
            "後で修正してもらえればOKです。",
            "別途修正お願いします。",
            "別でPR出してもらえると助かります",
            "今回のPRじゃなくて大丈夫なので、直したいです",
            "Not urgent, a follow-up is totally fine.",
            "Let's punt this to a follow-up.",
            "These can be follow-ups.",
            "Not for this PR, but we should rename it",
            "Could you open a ticket for this?",
            "Let's track this in an issue",
            "I'm okay with a follow-up",
            "フォローアップでお願いします",
            "issue切っておいてください",
            "後日修正お願いします",
            "Follow-up: rename this module",
            "Let's leave this for a follow-up",
            "Could be a follow up",
            "in a new PR please",
            "This can be done later",
            "It can be addressed later",
            "Can we open an issue for this?",
            "Please file a ticket for the rest",
            "次回のPRでお願いします",
            "別ブランチで対応お願いします",
            "今回のPRでは対応不要ですが、いずれ直したいです",
            "チケット切っておいてください",
            "後ほど対応でお願いします",
            "Please create an issue for the rest",
            "Can you create an issue to track it?",
            "Approved, but we should create an issue for the cache",
            "Maybe create an issue?",
            "Could create an issue for this.",
            "I'd create an issue for this",
            "Feel free to create an issue for it",
            "Let's capture this in an issue",
            "Fine if this is fixed later",
            "Can we get this fixed later?",
            "OK if done later",
            "Is it fine to get this fixed later?",
            "起票してもらえますか？",
            "起票だけお願いします",
            "起票願います",
            "起票するといいと思います",
            "別途起票をお願いします",
            "次のPRで直しましょう",
            "次のPRへ回しましょう",
            "次のPRがいいと思います",
            "別タスクで対応しましょう",
            "別タスク化しましょう",
            "別タスクの方が良さそうです",
        ] {
            assert_eq!(texts(body).len(), 1, "{body}");
        }
    }

    #[test]
    fn does_not_ask_for_one() {
        for body in [
            "",
            "LGTM",
            // The same words about something else.
            "This could create an issue when two threads write at the same time.",
            "Won't this create an issue on Windows?",
            "It is likely to create an issue in production.",
            "Calling it twice may create an issue with the cache.",
            "This was reported in an issue by a customer.",
            "The error is handled later, so this is fine.",
            "Is this handled later in the pipeline?",
            "The flag gets changed later by the worker.",
            "エラー時に起票する処理が抜けています",
            "起票者の名前が出ません",
            "起票するとエラーになります",
            "次のPRを見てください",
            "次のPRが来たら消えます",
            "別タスクの処理が終わるまで待つ必要があります",
            "別PRにしないでください",
            "別PRにしなくて大丈夫です",
            "別PRではなく、ここでお願いします",
            "別PRにする必要はないです",
            "別PRは不要です",
            "別PRで対応済みですね",
            "別PRで直しました",
            "別PRで対応しています",
            "issueを立てました",
            "起票済みです",
            "この別名PRは",
            "A separate process reads it",
            "another problem, another project",
            "Please do not put this in a separate PR",
            "No need for a separate PR",
            "There is no need to open a separate PR",
            "This doesn't need a separate PR",
            "Don’t split this into a separate PR",
            "without another PR",
            "Do it here instead of a separate PR",
            "I'd do it here rather than in a separate PR",
            "A separate PR is not needed",
            "A separate PR isn't necessary.",
            "It was fixed in another PR",
            "That has been handled in another PR",
            "別PRにする必要はありません",
            "別PRにはしなくて大丈夫です",
            "別PRは作らなくて大丈夫です",
            "別PRは要りません",
            "別PRは必要ないです",
            "別PRは不要",
            "別PRにするほどではないです",
            "別PRにするのはやめましょう",
            "別PRに分けなくて大丈夫です",
            "別PRで対応せず、ここでお願いします",
            "別PRにする必要もありません",
            "起票しなくて大丈夫です",
            "issue化しなくてOKです",
            "後で直すのではなく、今お願いします",
            "別PRで対応中です",
            "別PRでやっています",
            "別PRで進めています",
            "別PRで直っています",
            "別PRで対応されているので問題ないです",
            "別PRでの対応ありがとうございます",
            "起票ありがとうございます",
            "別PRとの競合に注意してください",
            "別PRの変更が混ざっています",
            "follow-up PR not needed",
            "separate PRs aren't needed",
            "I don't think we need a separate PR",
            "This shouldn't be a separate PR",
            "I wouldn't make it a separate PR",
            "This isn't worth a separate PR",
            "This doesn't have to go into a separate PR",
            "This can't be a separate PR",
            "No reason for a separate PR",
            "Do not put this\ninto a separate PR",
            "do this here, not in a\nseparate PR",
            "This is blocked by another PR",
            "The line comes from another PR",
            "We did this in another PR last week",
            "Thanks for doing this in a separate PR!",
            "Thanks for splitting this into a separate PR",
            "I fixed this in a separate PR.",
            "This conflicts with another PR, please rebase.",
            "This depends on another PR",
            "Please don't split this out into a separate PR.",
            "We shouldn't leave this for a follow-up PR.",
            "別PRとコンフリクトしそうです",
            // Somebody else's words, and code.
            "> 別PRで大丈夫です",
            "> A separate PR is fine\n\nI disagree.",
            "```\n別PRで\n```",
            "```rust\n// in a separate PR\n````",
            "~~~\n```\nin a separate PR\n~~~",
            "`in a separate PR` is a constant",
            "See https://example.com/a-separate-PR",
            // Never closed, so GitHub shows all of it as code.
            "Look:\n```\nin a separate PR",
            "~~別PRで大丈夫です~~ やっぱりここでお願いします",
            "~~In a separate PR~~",
        ] {
            assert_eq!(texts(body), Vec::<String>::new(), "{body}");
        }
    }

    #[test]
    fn a_reply_below_a_quote_or_code_counts() {
        for body in [
            "> どうしますか\n\n別PRで大丈夫です",
            "> どうしますか\n別PRで大丈夫です",
            "```\nlet a = 1;\n```\n別PRで大丈夫です",
            "```a``` は別PRで大丈夫です",
        ] {
            assert_eq!(texts(body).len(), 1, "{body}");
        }
    }

    #[test]
    fn each_one_counts() {
        assert_eq!(
            texts(
                "LGTM!\nThe name can change in a separate PR. The test is flaky. That can go to another PR. Thanks!"
            ),
            [
                "LGTM! The name can change in a separate PR.",
                "The test is flaky. That can go to another PR. Thanks!"
            ]
        );
        assert_eq!(
            texts("Aが残っています。別PRで大丈夫です。Bも残っています。別PRで大丈夫です。"),
            [
                "Aが残っています。別PRで大丈夫です。",
                "Bも残っています。別PRで大丈夫です。"
            ]
        );
        assert_eq!(
            texts("- Aは別PRで\n- Bはここで\n- Cは別PRで\n  続き"),
            ["Aは別PRで", "Cは別PRで 続き"]
        );
    }

    #[test]
    fn a_list_that_can_wait_as_a_whole() {
        let want = ["A を直す", "B を消す C も"];
        for body in [
            "別PRで大丈夫です:\n- A を直す\n- B を消す\n  - C も",
            "LGTM\n\n別PRで大丈夫です：\n\n1. A を直す\n2. B を消す\n   - C も\n\nありがとうございます",
            "別PRで大丈夫です\n- A を直す\n- B を消す\n  - C も",
            "以下は別PRで大丈夫です。\n- A を直す\n- B を消す\n  - C も",
            "- A を直す\n- B を消す\n  - C も\n\nどれも別PRで大丈夫です。",
            "## 別PRで大丈夫なもの\n- A を直す\n- B を消す\n  - C も\n\n## ここで\n- D",
            "* A を直す\n* B を消す\n  * C も\n\nAll of these can go to a separate PR.",
        ] {
            assert_eq!(texts(body), want, "{body}");
        }
        assert_eq!(
            texts("## Follow-up PR\nThe name.\n\nThe test.\n\n## Here\nThe rest."),
            ["The name.", "The test."]
        );
        // What the sentence says beside that stays, and so does what belongs to
        // the rest of it.
        for (body, want) in [
            (
                "All tests are slow and can go to a separate PR\n- x",
                vec!["All tests are slow and can go to a separate PR", "x"],
            ),
            (
                "A can go to a separate PR. These too, in another PR:\n- x\n- y",
                vec!["A can go to a separate PR.", "x", "y"],
            ),
            (
                "別PRで大丈夫なので、以下だけ直してください\n- x",
                vec!["別PRで大丈夫なので、以下だけ直してください", "x"],
            ),
            // One of them cannot wait.
            (
                "For a separate PR:\n- [must] x\n- y",
                vec!["For a separate PR:", "y"],
            ),
            // The list is what cannot.
            (
                "x は別PRで大丈夫ですが、以下は対応お願いします：\n- y",
                vec!["x は別PRで大丈夫ですが、以下は対応お願いします："],
            ),
            (
                "x can happen in a separate PR, but please fix these here:\n- y",
                vec!["x can happen in a separate PR, but please fix these here:"],
            ),
            // Before the list or in it, so both are shown.
            (
                "x が気になりました。別PRで大丈夫です。\n- y",
                vec!["x が気になりました。別PRで大丈夫です。", "y"],
            ),
            // Only the rest can.
            (
                "- x\n- y\n\n上記以外は別PRで大丈夫です",
                vec!["上記以外は別PRで大丈夫です"],
            ),
            (
                "Everything except these can go to a separate PR\n- x",
                vec!["Everything except these can go to a separate PR"],
            ),
            // The words are about something else.
            (
                "- [must] x\n- y\n\n全て直したらマージできます、z は別PRで大丈夫です",
                vec!["全て直したらマージできます、z は別PRで大丈夫です"],
            ),
            (
                "- x\n- y\n\nBoth must be fixed here, z can go to a separate PR",
                vec!["Both must be fixed here, z can go to a separate PR"],
            ),
            (
                "All tests pass but rename it in a separate PR\n- must: x",
                vec!["All tests pass but rename it in a separate PR"],
            ),
            // Nothing is left.
            ("## Follow-up PR\nNone", vec![]),
            ("## 別PRでOK\n特になし。", vec![]),
        ] {
            assert_eq!(texts(body), want, "{body}");
        }
        for body in [
            "以下、別PRで対応お願いします。\n- x\n- y",
            "以下2点、別PRで対応お願いします。\n- x\n- y",
            "下記は別PRで大丈夫です。\n- x\n- y",
            "この2つは別PRで大丈夫です。\n- x\n- y",
            "The rest can be done in a follow-up PR.\n1. x\n2. y",
            "Two suggestions for a separate PR.\n- x\n- y",
            "**Can wait for a follow-up PR**\n1. x\n2. y",
            "- Follow-up PR:\n  - x\n  - y\n- z",
            "## 別PRでOKなもの\n### API\n- x\n### UI\n- y\n## ここで\n- z",
            "- x\n- y\nどちらも別PRで大丈夫です。",
            "## 別PRで問題ありません\n- x\n- y",
            "次の2点は別PRで問題ありません：\n- x\n- y",
            "### Follow-ups\n- x\n- y\n\n### Nits\n- z",
            "## フォローアップ\n- x\n- y",
            "**Follow-ups**\n- x\n- y\n\n**Must fix**\n- z",
            "Follow-ups:\n- x\n- y",
            "**フォローアップ**\n- x\n- y",
            "フォローアップ：\n- x\n- y",
            "LGTM with two follow-ups:\n\n- x\n- y",
            "LGTMです！\n別PRで大丈夫です。\n- x\n- y",
            "以下の点については、\n別PRで対応お願いします。\n- x\n- y",
            "Some comments below. They can be addressed in a follow-up PR.\n\n- x\n- y",
            "- x\n- y\n\nこの2点は別PRで大丈夫です。",
            "- x\n- y\n\n2つとも別PRでお願いします",
            "- x\n- y\n\nありがとうございます。上記は別PRでお願いします。",
            "- x\n- y\n\nLGTM otherwise. These can be done in a follow-up PR.",
            "- 別PRでOK\n  - x\n  - y\n- このPRで\n  - z",
        ] {
            let got = texts(body);
            assert!(
                got.contains(&"x".to_owned()) && got.contains(&"y".to_owned()),
                "{body}: {got:?}"
            );
            assert!(!got.contains(&"z".to_owned()), "{body}: {got:?}");
        }
        // The rest is not what stands above.
        let got = texts("- x\n- y\n\n残りは別PRで大丈夫です");
        assert_eq!(got, ["残りは別PRで大丈夫です"]);
        // An item that says itself that it can wait.
        for item in [
            "このPRで追加された `foo` の命名",
            "the helper added in this PR could be renamed",
            "マージ前に確認していたスクリプトの削除",
            "ログの整理（このPRでやらなくて大丈夫です）",
            "型の整理。マージ前でなくて構いません",
            "rename the helper (not in this PR)",
            "the flag, no need to do it before merging",
        ] {
            assert_eq!(texts(&format!("Follow-up PR:\n- {item}\n- y")).len(), 2);
        }
        // What is asked for is in the line above the names.
        let phrases = Phrases::new(&Rules::default().followup_phrases);
        let all = find(
            "Please rename these in a separate PR:\n- `foo`\n- `bar`",
            &phrases,
            Voice::Theirs,
        );
        let about = Some("Please rename these in a separate PR:".to_owned());
        assert_eq!((all.len(), &all[1].about), (2, &about));
        // The list is about something else.
        for body in [
            "A の名前は別PRで大丈夫です\n- nit: B",
            "- A\n- B\n\nC can go to a separate PR",
            "The wall is fine. C can go to a separate PR\n- A",
        ] {
            let got = texts(body);
            assert_eq!(got.len(), 1, "{got:?}");
            assert!(!got[0].contains("nit") && got[0].contains("PR"), "{got:?}");
        }
        // A heading without anything below it.
        assert_eq!(texts("## In a separate PR"), ["In a separate PR"]);
    }

    #[test]
    fn a_short_one_brings_what_stands_before_it() {
        let phrases = Phrases::new(&Rules::default().followup_phrases);
        let about = |body: &str| find(body, &phrases, Voice::Theirs).remove(0).about;
        assert_eq!(
            about("The **list** is read [twice](https://example.com).\n\nA separate PR is fine."),
            Some("The list is read twice.".into())
        );
        assert_eq!(about("A separate PR is fine."), None);
        // As short as it gets, and one more.
        let long = |n: usize| format!("Before.\n\n{} separate PR", "x".repeat(n - 12));
        assert!(about(&long(BARE_CHARS)).is_some());
        assert!(about(&long(BARE_CHARS + 1)).is_none());
    }

    #[test]
    fn a_long_one_is_cut_around_the_phrase() {
        let body = format!("{} in a separate PR {}", "a".repeat(400), "b ".repeat(400));
        let f = find(
            &body,
            &Phrases::new(&Rules::default().followup_phrases),
            Voice::Theirs,
        )
        .remove(0);
        assert!(f.excerpt.contains("separate PR"), "{}", f.excerpt);
        assert!(f.excerpt.chars().count() <= EXCERPT_CHARS + 2);
        assert!(f.text.len() > 1_000);
    }

    /// Whatever somebody writes, nothing breaks.
    #[test]
    fn any_text_is_read() {
        let pieces = [
            "別PR",
            "separate PR",
            "not ",
            "~~",
            "```",
            "`",
            "> ",
            "\n",
            "- ",
            "](",
            "[",
            ")",
            "**",
            "。",
            ". ",
            "#",
            "# ",
            "#12",
            "https://",
            "/pull/",
            "a/b",
            "ß",
            "İ",
            "🙂",
            "\u{301}",
            "1. ",
            "s",
            " ",
            ":",
            "/pull/9#r1",
            "all ",
            "I'll do it in a ",
            "対応します",
            "はい",
            "？",
            "（",
            "별도 PR",
            "로 할게요",
            "另开 PR",
            "不需要",
            "um PR separado",
            "não ",
            "abriré un issue",
            "une autre PR",
            "j’ai fait ça ",
            "separater PR-",
            "отдельным PR-ом",
            "СДЕЛАЮ ",
            "é",
            ",",
            "...",
        ];
        let phrases = Phrases::new(&Rules::default().followup_phrases);
        let mut seed: u64 = 7;
        for _ in 0..4_000 {
            let mut body = String::new();
            for _ in 0..12 {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                body.push_str(pieces[(seed % pieces.len() as u64) as usize]);
            }
            for voice in [Voice::Theirs, Voice::Mine, Voice::Agreed] {
                for f in find(&body, &phrases, voice) {
                    assert!(!f.text.is_empty() && !f.excerpt.is_empty(), "{body:?}");
                }
            }
            promise::is_yes(&body);
            mentions(&body);
        }
    }

    #[test]
    fn a_name_lasts_and_follows_the_words() {
        let none = HashSet::new();
        // Saved in notes, so it must never change.
        assert_eq!(
            id("https://github.com/a/b/pull/1#discussion_r1", "x", &none),
            "89dd5267e8"
        );
        assert_eq!(
            id("https://github.com/c/d/pull/1#discussion_r1", "x", &none),
            id("https://github.com/a/b/pull/1#discussion_r1", "x", &none)
        );
        let a = id("u", "one", &none);
        assert_ne!(a, id("u", "two", &none));
        assert_ne!(a, id("v", "one", &none));
        let taken = HashSet::from([a.clone()]);
        let b = id("u", "one", &taken);
        assert!(a != b && b == id("u", "one", &taken) && b.len() == 10);
    }

    #[test]
    fn names_of_pull_requests() {
        let all = |s: &str| -> Vec<String> {
            let m = mentions(s).into_iter();
            m.map(|m| format!("{}#{} {}", m.repo, m.number, m.place.unwrap_or_default()))
                .collect()
        };
        for (body, want) in [
            ("#12", vec!["#12 "]),
            ("対応は#12で、a/b#3 も", vec!["#12 ", "a/b#3 "]),
            ("(#1),#2.", vec!["#1 ", "#2 "]),
            ("https://github.com/a/b/pull/12", vec!["a/b#12 "]),
            ("https://github.com/a/b/pull/12で対応", vec!["a/b#12 "]),
            ("See https://github.com/a/b/pull/12.", vec!["a/b#12 "]),
            (
                "[x](https://github.com/a/b/pull/12#discussion_r34)",
                vec!["a/b#12 discussion_r34"],
            ),
            (
                "https://github.com/a/b/pull/12/files#r34 and https://github.com/a/b/pull/12/changes#r34",
                vec!["a/b#12 discussion_r34"],
            ),
            (
                "https://github.com/a/b/pull/1#pullrequestreview-5 https://github.com/a/b/pull/1#issuecomment-6",
                vec!["a/b#1 pullrequestreview-5", "a/b#1 issuecomment-6"],
            ),
            ("https://github.com/a/b/pull/12#diff-34", vec!["a/b#12 "]),
            ("#0 #x abc#1 a/b/c#2 #12a color #fff &#39;", vec![]),
            ("#99999999999", vec![]),
            ("```\n#12\n```\n`x`", vec![]),
            // Not what I say.
            ("> https://github.com/a/b/pull/1#discussion_r1", vec![]),
            ("~~https://github.com/a/b/pull/1~~ #2", vec!["#2 "]),
            // Links say more, so they come first.
            ("#1 https://github.com/a/b/pull/2", vec!["a/b#2 ", "#1 "]),
            ("/pull/3 https://github.com/pull/3 a/b/pull/3", vec![]),
        ] {
            assert_eq!(all(body), want, "{body}");
        }
        let many: String = (1..=31).map(|n| format!("#{n} ")).collect();
        assert_eq!(mentions(&many).len(), 30);
        let link = "https://github.com/a/b/pull/2#discussion_r3";
        assert_eq!(mentions(&(many + link))[0].number, 2);
    }

    /// One merged pull request with follow-ups, and others that may do them.
    fn board() -> Board {
        let l = crate::ui_labels::choose(Some("en"));
        let mut b = crate::demo::board(1_800_000_000, l).0;
        let base = b.prs[0].clone();
        let pr = |n: u32, state| Pr {
            id: format!("PR_{n}"),
            repo: "Example/Web".into(),
            number: n,
            state,
            created_at: i64::from(n) * 100,
            detail: Some(Default::default()),
            ..base.clone()
        };
        b.prs = vec![pr(1, PrState::Merged), pr(2, PrState::Open)];
        b.prs[0].detail.as_mut().unwrap().followups = vec![followup("1"), followup("2")];
        b
    }

    fn says(b: &mut Board, n: usize, body: &str) {
        b.prs[n].detail.as_mut().unwrap().mentions = mentions(body);
        connect(b);
    }

    fn both(b: &Board) -> [Standing; 2] {
        let f = all(&b.prs[0]);
        [0, 1].map(|i| standing(&b.prs[0], &f[i], &Local::default()))
    }

    #[test]
    fn a_link_to_the_comment_connects_them() {
        use Standing::*;
        let mut b = board();
        connect(&mut b);
        assert_eq!(both(&b), [Open, Open]);
        says(
            &mut b,
            1,
            "From https://github.com/example/web/pull/1/files#r1",
        );
        assert_eq!(both(&b), [HasPr, Open]);
        let l = all(&b.prs[0])[0].pr.clone().unwrap();
        assert_eq!(
            (l.repo.as_str(), l.number, l.state),
            ("Example/Web", 2, Some(PrState::Open))
        );
        // Taken out of the description again.
        says(&mut b, 1, "");
        assert_eq!(both(&b), [Open, Open]);
        says(
            &mut b,
            1,
            "https://github.com/example/web/pull/1#discussion_r1",
        );
        // The details of a moment that could not be read change nothing.
        let read = b.prs[1].detail.replace(crate::model::Detail {
            missing: true,
            ..Default::default()
        });
        connect(&mut b);
        assert_eq!(both(&b), [HasPr, Open]);
        b.prs[1].detail = read;
        b.prs[1].state = PrState::Merged;
        connect(&mut b);
        assert_eq!(both(&b), [Done, Open]);
        // It leaves the board at midnight, and the follow-up stays done.
        b.prs.truncate(1);
        connect(&mut b);
        assert_eq!(both(&b), [Done, Open]);
    }

    /// The merged one is kept under the name that the repository had.
    #[test]
    fn a_repository_with_another_name_stays_connected() {
        let mut b = board();
        b.prs[1].repo = "example/site".into();
        for name in ["example/site", "example/web"] {
            let link = format!("https://github.com/{name}/pull/1#discussion_r1");
            says(&mut b, 1, &link);
            assert_eq!(both(&b), [Standing::HasPr, Standing::Open], "{name}");
        }
        // Still no connection to itself.
        says(&mut b, 1, "");
        let link = "https://github.com/example/site/pull/1#discussion_r1";
        says(&mut b, 0, link);
        assert_eq!(both(&b), [Standing::Open; 2]);
    }

    /// It may have done one of them only.
    #[test]
    fn one_link_for_several_points_leaves_them_open() {
        use Standing::*;
        let mut b = board();
        let d = b.prs[0].detail.as_mut().unwrap();
        d.followups[1].url = d.followups[0].url.clone();
        let link = "https://github.com/example/web/pull/1#discussion_r1";
        says(&mut b, 1, link);
        assert_eq!(both(&b), [HasPr, HasPr]);
        b.prs[1].state = PrState::Merged;
        // One of two in a thread, and my answer does not say which.
        let mut c = board();
        for f in &mut c.prs[0].detail.as_mut().unwrap().followups {
            (f.several, f.answers) = (true, mentions("in #2"));
        }
        connect(&mut c);
        assert_eq!(both(&c), [HasPr, HasPr]);
        c.prs[1].state = PrState::Merged;
        connect(&mut c);
        assert_eq!(both(&c), [Open, Open]);
        // A link does.
        says(&mut c, 1, link);
        assert_eq!(both(&c), [Done, Open]);
        // Again after that one has left the board.
        for _ in 0..2 {
            connect(&mut b);
            assert_eq!(both(&b), [Open, Open]);
            let maybe = &b.prs[0].detail.as_ref().unwrap().maybe;
            assert_eq!(maybe.iter().map(|l| l.number).collect::<Vec<_>>(), [2]);
            b.prs.truncate(1);
        }
    }

    #[test]
    fn a_second_one_does_not_undo_the_first() {
        use PrState as S;
        use Standing::*;
        let link = "https://github.com/example/web/pull/1#discussion_r1";
        let start = |second| {
            let mut b = board();
            b.prs[1].state = S::Merged;
            let mut other = b.prs[1].clone();
            (other.id, other.number, other.state) = ("PR_3".into(), 3, second);
            other.created_at = 300;
            other.detail.as_mut().unwrap().mentions = mentions(link);
            says(&mut b, 1, link);
            assert_eq!(both(&b)[0], Done);
            (b, other)
        };
        let number = |b: &Board| all(&b.prs[0])[0].pr.as_ref().map(|l| l.number);
        // One that is merged did it, and of those the latest.
        for (second, want, by) in [
            (S::Open, Done, 2),
            (S::Merged, Done, 3),
            (S::Closed, Done, 2),
        ] {
            let (mut b, other) = start(second);
            b.prs.push(other.clone());
            connect(&mut b);
            assert_eq!((both(&b)[0], number(&b)), (want, Some(by)));
            // The other way round it is the same.
            b.prs.swap(1, 2);
            connect(&mut b);
            assert_eq!((both(&b)[0], number(&b)), (want, Some(by)));
        }
        // Once the first is gone, nothing asks again whether it was merged.
        for (second, by) in [(S::Open, 2), (S::Merged, 3), (S::Closed, 2)] {
            let (mut b, other) = start(second);
            b.prs[1] = other;
            connect(&mut b);
            assert_eq!((both(&b)[0], number(&b)), (Done, Some(by)));
        }
    }

    /// No pull request can take care of what was said on it.
    #[test]
    fn a_link_to_itself_is_no_connection() {
        let mut b = board();
        says(
            &mut b,
            0,
            "https://github.com/example/web/pull/1#discussion_r1",
        );
        assert_eq!(both(&b), [Standing::Open; 2]);
        assert!(b.prs[0].detail.as_ref().unwrap().maybe.is_empty());
    }

    #[test]
    fn what_did_not_fit_into_an_answer_is_kept() {
        let mut new = vec![followup("1")];
        let mut old = vec![followup("1"), followup("2"), followup("3"), followup("")];
        old[1].open_after_merge = true;
        carry_over(&mut new, &old, true, |f| f.id != "3");
        let ids: Vec<_> = new.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids, ["1", "2"]);
        assert!(new[1].open_after_merge);
    }

    #[test]
    fn a_closed_one_did_not_do_it() {
        use Standing::*;
        let mut b = board();
        says(
            &mut b,
            1,
            "https://github.com/example/web/pull/1#discussion_r1",
        );
        assert_eq!(both(&b), [HasPr, Open]);
        b.prs[1].state = PrState::Closed;
        connect(&mut b);
        assert_eq!(both(&b), [Open, Open]);
        b.prs.truncate(1);
        connect(&mut b);
        assert_eq!(both(&b), [Open, Open]);
    }

    #[test]
    fn naming_the_pull_request_only_is_a_hint() {
        let mut b = board();
        says(&mut b, 1, "After #1 and other/web#1");
        assert_eq!(both(&b), [Standing::Open; 2]);
        let maybe = |b: &Board| -> Vec<u32> {
            let d = b.prs[0].detail.as_ref().unwrap();
            d.maybe.iter().map(|l| l.number).collect()
        };
        assert_eq!(maybe(&b), [2]);
        // It stays when that one has left the board, but not when it is gone.
        let gone = b.prs.pop().unwrap();
        connect(&mut b);
        assert_eq!(maybe(&b), [2]);
        b.prs.push(gone);
        says(&mut b, 1, "After #11");
        assert_eq!(maybe(&b), Vec::<u32>::new());
        // One made before cannot follow.
        b.prs[1].created_at = b.prs[0].created_at;
        says(&mut b, 1, "After #1");
        assert_eq!(maybe(&b), Vec::<u32>::new());
    }

    #[test]
    fn my_answer_connects_what_was_made_after_the_comment() {
        use Standing::*;
        let at = |made: i64, answer: &str| {
            let mut b = board();
            b.prs[1].created_at = made;
            b.prs[0].detail.as_mut().unwrap().followups[0].answers = mentions(answer);
            connect(&mut b);
            both(&b)[0]
        };
        assert_eq!(at(100, "in #2"), HasPr);
        assert_eq!(at(99, "as in #2"), Open);
        assert_eq!(at(100, "#1 and example/WEB#2"), HasPr);
        assert_eq!(at(100, "in #3, or other/web#2"), Open);
    }

    #[test]
    fn a_thread_resolved_after_the_merge_is_done() {
        use Standing::*;
        let read = |old: &[Followup], resolved, merged| {
            let mut f = vec![followup("1")];
            f[0].resolved = Some(resolved);
            carry_over(&mut f, old, merged, |_| false);
            f
        };
        let state = |f: &[Followup]| by_itself(&f[0]).0;
        // Before the merge, it only clears the way.
        let f = read(&[], false, false);
        let f = read(&f, true, false);
        let f = read(&f, true, true);
        assert_eq!(state(&f), Open);
        let f = read(&[], false, true);
        assert_eq!(state(&f), Open);
        let f = read(&f, true, true);
        assert_eq!(state(&f), Done);
        let f = read(&f, true, true);
        assert_eq!(state(&f), Done);
        let f = read(&f, false, true);
        assert_eq!(state(&f), Open);
        // Never seen open after the merge, so nobody knows when it was.
        assert_eq!(state(&read(&[], true, true)), Open);
    }

    fn edit(pr: &Pr, ids: &[&str], done: bool) -> Edit {
        Edit {
            pr: pr.id.clone(),
            all: all(pr).to_vec(),
            ids: ids.iter().map(|s| (*s).to_owned()).collect(),
            done,
            at: 7,
        }
    }

    #[test]
    fn notes_win_over_what_github_tells() {
        use Standing::*;
        let mut b = board();
        let mut l = Local::default();
        let now = |b: &Board, l: &Local| {
            let f = all(&b.prs[0]);
            [0, 1].map(|i| standing(&b.prs[0], &f[i], l))
        };
        edit(&b.prs[0], &["1"], true).apply(&mut l);
        assert_eq!(now(&b, &l), [Done, Open]);
        assert_eq!(left(&b.prs[0], &l), (1, 1));
        // Taken back, it follows GitHub again.
        edit(&b.prs[0], &["1"], false).apply(&mut l);
        assert_eq!((now(&b, &l), l.followups.len()), ([Open, Open], 0));
        says(
            &mut b,
            1,
            "https://github.com/example/web/pull/1#discussion_r1",
        );
        assert_eq!(now(&b, &l), [HasPr, Open]);
        assert_eq!(left(&b.prs[0], &l), (2, 1));
        // That pull request is about something else.
        edit(&b.prs[0], &["1"], false).apply(&mut l);
        assert_eq!(now(&b, &l), [Open, Open]);
        b.prs[1].state = PrState::Merged;
        connect(&mut b);
        assert_eq!(now(&b, &l), [Open, Open]);
        l = Local::default();
        assert_eq!(now(&b, &l), [Done, Open]);
        edit(&b.prs[0], &["1", "2"], false).apply(&mut l);
        assert_eq!(now(&b, &l), [Open, Open]);
        // It was open anyway, so there is nothing to remember, and another pull
        // request can still do it.
        assert_eq!(l.followups.len(), 1);
        edit(&b.prs[0], &["1", "1"], false).apply(&mut l);
        assert_eq!(now(&b, &l), [Open, Open]);
        b.prs[1].number = 3;
        says(
            &mut b,
            1,
            "https://github.com/example/web/pull/1#discussion_r1",
        );
        assert_eq!(now(&b, &l), [Done, Open]);
    }

    /// Until they are read again, those that 0.1.5 saved have no names, and
    /// must not share a note.
    #[test]
    fn without_a_name_there_is_one_note_for_all_of_them() {
        use Standing::*;
        let mut b = board();
        for f in &mut b.prs[0].detail.as_mut().unwrap().followups {
            f.id = String::new();
        }
        let mut other = b.prs[0].clone();
        other.id = "PR_9".into();
        let mut l = Local::default();
        Edit::of_all(&b.prs[0], &l, 5).apply(&mut l);
        assert!(l.followups.is_empty());
        assert_eq!(left(&b.prs[0], &l).0, 0);
        assert_eq!(left(&other, &l).0, 2);
        Edit::of_all(&b.prs[0], &l, 6).apply(&mut l);
        assert_eq!(l, Local::default());
        l.followups.insert(
            String::new(),
            crate::files::Mark {
                pr: "PR_1".into(),
                done: true,
                but: None,
                at: 1,
            },
        );
        assert_eq!(standing(&other, &all(&other)[0], &l), Open);
    }

    #[test]
    fn it_leaves_only_after_everything_is_done() {
        let mut b = board();
        b.prs[0].merged_at = Some(1_000);
        let mut l = Local::default();
        assert_eq!(leaves_at(&b.prs[0], &l, 10), None);
        edit(&b.prs[0], &["1"], true).apply(&mut l);
        assert_eq!(leaves_at(&b.prs[0], &l, 10), None);
        edit(&b.prs[0], &["2"], true).apply(&mut l);
        assert_eq!(leaves_at(&b.prs[0], &l, 10), Some(1_010));
        // Counted from when it was marked, so there is time to take it back.
        l.followups.get_mut("2").unwrap().at = 5_000;
        assert_eq!(leaves_at(&b.prs[0], &l, 10), Some(5_010));
        b.prs[0].state = PrState::Open;
        assert_eq!(leaves_at(&b.prs[0], &l, 10), None);
    }

    #[test]
    fn notes_of_older_versions_still_count() {
        use Standing::{Done as Is, Open};
        let b = board();
        let old = |count| {
            let mut l = Local::default();
            l.done.insert("PR_1".into(), Done { count, at: 100 });
            l
        };
        let now = |l: &Local| [0, 1].map(|i| standing(&b.prs[0], &all(&b.prs[0])[i], l));
        assert_eq!(now(&old(2)), [Is, Is]);
        // Another one came since.
        assert_eq!(now(&old(1)), [Open, Open]);
        // A promise was not known, so it is open and changes nothing else.
        let mut pr = b.prs[0].clone();
        pr.detail.as_mut().unwrap().followups[1].mine = true;
        let mut l = old(1);
        let each = |l: &Local| [0, 1].map(|i| standing(&pr, &all(&pr)[i], l));
        assert_eq!(each(&l), [Is, Open]);
        let mut other = l.clone();
        edit(&pr, &["1"], false).apply(&mut other);
        assert_eq!(each(&other), [Open, Open]);
        edit(&pr, &["2"], true).apply(&mut l);
        assert_eq!(each(&l), [Is, Is]);
        edit(&pr, &["2"], false).apply(&mut l);
        assert_eq!(each(&l), [Is, Open]);
        // Taking one back leaves the other as it was.
        let mut l = old(2);
        edit(&b.prs[0], &["2"], false).apply(&mut l);
        assert_eq!((now(&l), l.done.len()), ([Is, Open], 0));
        // As many as were counted, but not the same ones.
        let mut pr = b.prs[0].clone();
        let all = &mut pr.detail.as_mut().unwrap().followups;
        all[1].at = 101;
        assert_eq!(left(&pr, &old(2)).0, 2);
        let all = &mut pr.detail.as_mut().unwrap().followups;
        all[1].at = 100;
        all[1].excerpt = "This belongs in its own PR".into();
        assert_eq!(left(&pr, &old(2)).0, 2);
        let all = &mut pr.detail.as_mut().unwrap().followups;
        all[1].about = Some("以下は別 PRで".into());
        assert_eq!(left(&pr, &old(2)).0, 0);
    }

    #[test]
    fn what_is_left_comes_first_and_the_oldest_on_top() {
        let mut b = board();
        let d = b.prs[0].detail.as_mut().unwrap();
        d.followups = (1..=4).map(|n| followup(&n.to_string())).collect();
        for (f, day) in d.followups.iter_mut().zip([3, 1, 2, 4]) {
            f.at = day * DAY;
        }
        let mut l = Local::default();
        let ids = |l: &Local| -> Vec<String> {
            let all = list(b.prs.iter(), l);
            all.iter().map(|e| e.what.id.clone()).collect()
        };
        assert_eq!(ids(&l), ["2", "3", "1", "4"]);
        edit(&b.prs[0], &["2", "4"], true).apply(&mut l);
        assert_eq!(ids(&l), ["3", "1", "4", "2"]);
    }
}
