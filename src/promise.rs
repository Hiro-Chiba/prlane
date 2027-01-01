//! What I leave for another pull request myself: "I'll do that in a separate
//! PR", or a question about it that somebody said yes to. No input or output
//! here.
//!
//! The phrases are those of `later`, where a comment counts in doubt. My own
//! comments also explain the change, as in "the next PR uses this", so here the
//! sentence has to say that something will be done.

use crate::later::{Phrases, only_agrees, only_agrees_here, says, sentences, without_phrases};
use crate::tongues;

/// Who wrote a text, and so what a phrase in it means.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Voice {
    Theirs,
    Mine,
    /// Mine, and the answer was yes, so that a question counts.
    Agreed,
}

/// Behind the phrase, these say that I will do it.
const WILL_JA: [&str; 17] = [
    "ます",
    "する",
    "やる",
    "直す",
    "作る",
    "出す",
    "立てる",
    "切る",
    "分ける",
    "入れる",
    "回す",
    "たい",
    "予定",
    "つもり",
    "せてくだ",
    "せて下さ",
    "せていただ",
];
/// These ask for something, or say how things are.
const NOT_I_JA: [&str; 25] = [
    "お願い",
    "ください",
    "下さい",
    "あります",
    "ています",
    "でいます",
    "ございます",
    "ません",
    "した",
    "使",
    "見て",
    "見え",
    "参照",
    "レビュー",
    "先に",
    "待",
    "されます",
    "含ま",
    "競合",
    "依存",
    "影響",
    "必要にな",
    "呼",
    "ている",
    "場合",
];
/// Only an opinion, which waits for an answer like a question does.
const OPINION_JA: [&str; 8] = [
    "思い",
    "思う",
    "方が",
    "ほうが",
    "良さそう",
    "よさそう",
    "でしょう",
    "できます",
];
const OPINION: [&str; 8] = [
    "should", "could", "can", "think", "maybe", "better", "happy to", "glad to",
];
/// Right behind the phrase, these tell about one that is there already.
const ABOUT_ONE_JA: [&str; 8] = [
    "が",
    "の",
    "も",
    "より",
    "から",
    "を先",
    "をマージ",
    "を起動",
];
/// Before the phrase.
const I_WILL: [&str; 17] = [
    "i'll",
    "we'll",
    "it'll",
    "that'll",
    "i will",
    "we will",
    "i'd",
    "gonna",
    "going to",
    "let me",
    "let's",
    "plan to",
    "planning to",
    "want to",
    "intend to",
    "todo",
    "have to",
];
/// "Doing this in a separate PR."
const DOING: [&str; 15] = [
    "doing",
    "fixing",
    "addressing",
    "handling",
    "tracking",
    "moving",
    "deferring",
    "leaving",
    "splitting",
    "adding",
    "opening",
    "filing",
    "keeping",
    "creating",
    "punting",
];
/// "Will be used in the next PR" tells why something is there.
const NOT_I: [&str; 19] = [
    "used",
    "use",
    "uses",
    "useful",
    "need",
    "needs",
    "needed",
    "depends",
    "if you",
    "depend",
    "wait",
    "waiting",
    "rebase",
    "conflict",
    "conflicts",
    "merged",
    "please",
    "after",
    "once",
];
/// Words right before the phrase that make it a place for the work, or the
/// thing to make.
const LEADS: [&str; 20] = [
    "in", "into", "to", "as", "with", "via", "for", "open", "create", "raise", "file", "make",
    "submit", "send", "up", "do", "opening", "creating", "filing", "making",
];
const SMALL: [&str; 9] = [
    "a", "an", "the", "my", "another", "small", "quick", "new", "tiny",
];
/// "A separate PR will follow."
const COMING: [&str; 6] = [
    "will",
    "is coming",
    "coming",
    "incoming",
    "to follow",
    "soon",
];

/// An answer is a yes when it has one of these and nothing else of its own.
const YES: [&str; 33] = [
    "no problem",
    "no worries",
    "no objection",
    "ok",
    "okay",
    "yes",
    "yeah",
    "yep",
    "sure",
    "fine",
    "good",
    "great",
    "perfect",
    "please",
    "agreed",
    "absolutely",
    "definitely",
    "go ahead",
    "works",
    "lgtm",
    "はい",
    "もちろん",
    "オッケー",
    "大丈夫",
    "お願い",
    "おねがい",
    "問題",
    "いい",
    "良い",
    "よい",
    "了解",
    "承知",
    "構いません",
];
/// Words of a yes that `only_agrees_here` does not know.
const MORE_YES: [&str; 20] = [
    "yep",
    "great",
    "perfect",
    "absolutely",
    "definitely",
    "ahead",
    "sounds",
    "makes sense",
    "no problem",
    "no worries",
    "no objection",
    "もちろん",
    "オッケー",
    "構いません",
    "助かります",
    "進めて",
    "いただ",
    "その",
    "方針",
    "ええ",
];
/// What a promise says about itself.
const CONFIRMS: [&str; 19] = [
    "i'll",
    "we'll",
    "will",
    "going",
    "fix",
    "handle",
    "address",
    "good point",
    "good catch",
    "させていただき",
    "修正",
    "直し",
    "やり",
    "やって",
    "進め",
    "行い",
    "おき",
    "ご指摘",
    "します",
];
/// "Yes, but", and "please do it here".
const NO_YES: [&str; 11] = [
    "こちら",
    "ここ",
    "この",
    "ただ",
    "でも",
    "けど",
    "が、",
    "but",
    "however",
    "here",
    "though",
];

fn has(text: &str, words: &[&str]) -> bool {
    words.iter().any(|w| says(text, w))
}

/// Whether the sentence says that I will do it there, or with `Agreed`, asks
/// whether I may. `before` and `behind` are what stands around the phrase.
pub fn counts(voice: Voice, before: &str, phrase: &str, behind: &str) -> bool {
    if voice == Voice::Theirs {
        return true;
    }
    let plain = |s: &str| s.to_lowercase().replace('\u{2019}', "'");
    let (before, phrase, behind) = (plain(before), plain(phrase), plain(behind));
    let (before, phrase, behind) = (before.trim(), phrase.as_str(), behind.trim());
    // One with its number is a card of its own.
    let next = behind.trim_start_matches([' ', ':', '：', '(', '（', '[']);
    let number = next.strip_prefix('#').and_then(|n| n.chars().next());
    if next.starts_with("http") || number.is_some_and(|c| c.is_ascii_digit()) {
        return false;
    }
    let asks = behind.ends_with(['?', '？']) || behind.trim_end_matches('。').ends_with('か');
    let kana = |c: char| !c.is_ascii() && c.is_alphabetic();
    let japanese = !phrase.is_ascii() || behind.starts_with(kana);
    let promised = match japanese {
        true => in_japanese(phrase, behind),
        false => in_english(before, phrase, behind),
    };
    // "If you want, I do it there."
    let offer = before.ends_with('ば');
    if promised && !asks && !offer {
        return true;
    }
    // "Here or in a separate PR?" has no yes.
    let choice = |s: &str| has(s, &["or", "それとも"]);
    let opinion = has(behind, &OPINION_JA) || has(before, &OPINION);
    voice == Voice::Agreed && (asks || opinion || offer) && !choice(before) && !choice(behind)
}

fn in_japanese(phrase: &str, behind: &str) -> bool {
    // "起票先", "起票は担当者が".
    let verb = ["し", "する", "させ", "予定", "を"];
    if phrase == "起票" && !verb.iter().any(|w| behind.starts_with(w)) {
        return false;
    }
    let behind = behind
        .trim_start_matches("の方で")
        .trim_start_matches("のほうで");
    if ABOUT_ONE_JA.iter().any(|w| behind.starts_with(w)) {
        return false;
    }
    let parts = behind.split(['、', '，', ',', '。', '！', '!', '（', '(']);
    for part in parts.map(str::trim) {
        // "で、まとめて対応します" goes on.
        if part.is_empty() || ["で", "に", "て"].iter().any(|w| part.ends_with(w)) {
            continue;
        }
        let meant = ["よう", "うと思", "たい", "予定", "つもり", "せていただ"];
        let part = &part
            .replace("したい", "たい")
            .replace("思っています", "思います");
        let asks =
            has(part, &NOT_I_JA) && !has(part, &["せてくだ", "せて下さ", "せていただ", "必要があ"]);
        let will = has(part, &WILL_JA) || ["対応", "修正"].iter().any(|w| part.ends_with(w));
        return !asks && will && (!has(part, &OPINION_JA) || has(part, &meant));
    }
    // "The name in a separate PR." and nothing behind it.
    let short = format!(
        "{phrase}{}",
        behind.trim_end_matches(['。', '！', '!', ' '])
    );
    ["で", "に", "対応", "修正"]
        .iter()
        .any(|w| short.ends_with(w))
}

fn in_english(before: &str, phrase: &str, behind: &str) -> bool {
    let parts = before.rsplit([',', ';', ':', '(']);
    let small = |w: &str| SMALL.contains(&w) || LEADS.contains(&w);
    // "I'll do that, in a separate PR."
    let all = |s: &&str| !s.split_whitespace().all(small);
    let clause = parts.clone().next().unwrap_or_default().trim();
    let verb = parts.into_iter().find(all).unwrap_or(clause).trim();
    if has(clause, &NOT_I) || has(behind, &NOT_I) {
        return false;
    }
    if clause.split_whitespace().all(|w| SMALL.contains(&w)) {
        // "Follow-up: the tests", and "a separate PR will follow".
        let coming = COMING.iter().any(|w| behind.starts_with(w));
        if phrase.ends_with(':') || coming {
            return true;
        }
    }
    let mut words = clause.split_whitespace().rev();
    let lead = words.find(|w| !SMALL.contains(w));
    let within = phrase.split_whitespace().next();
    let lead = [lead, within]
        .into_iter()
        .flatten()
        .any(|w| LEADS.contains(&w));
    let later = phrase.ends_with("later");
    let first = verb.split_whitespace().next().unwrap_or_default();
    // "The bot will open an issue" and "the error will be handled later" tell
    // how it works.
    let loose = later || phrase.contains("issue") || phrase.contains("ticket");
    let starts = first == "will" || later && ["this", "that", "it"].contains(&first);
    let will = has(verb, &I_WILL) || has(verb, &["will"]) && (!loose || starts);
    (lead || later) && (will || DOING.contains(&first) && !has(verb, &OPINION))
}

/// Whether a promise says nothing but "thanks, I'll do that there". Somebody
/// asked for it then, and that is listed already.
pub fn only_confirms(text: &str, phrases: &Phrases) -> bool {
    let (rest, tongues) = without_phrases(text, phrases);
    let others = tongues::only_agrees(tongues, &rest, true);
    let mut text = text.to_lowercase().replace('\u{2019}', "'");
    for w in CONFIRMS {
        text = text.replace(w, " ");
    }
    others || only_agrees(&text, phrases)
}

/// Whether an answer to my question says yes: in its first sentence, and with
/// no "but" behind it.
pub fn is_yes(answer: &str) -> bool {
    is_yes_here(answer) || !has(&answer.to_lowercase(), &NO_YES) && tongues::is_yes(answer)
}

/// In English and Japanese.
fn is_yes_here(answer: &str) -> bool {
    let answer = answer.to_lowercase().replace('\u{2019}', "'");
    let answer = answer.replace("'s", " ");
    let chars: Vec<char> = answer.trim().chars().collect();
    let first = sentences(&chars).first().map_or(0, |s| s.1);
    let mut first: String = chars[..first].iter().collect();
    if ["👍", "🙆", ":+1:", "+1"]
        .iter()
        .any(|w| first.trim() == *w)
    {
        return true;
    }
    if first.trim_end().ends_with(['?', '？']) || has(&answer, &NO_YES) || !has(&first, &YES) {
        return false;
    }
    for w in MORE_YES {
        first = first.replace(w, " ");
    }
    only_agrees_here(&first)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Rules;
    use crate::later::find;

    fn found(voice: Voice, body: &str) -> usize {
        find(
            body,
            &Phrases::new(&Rules::default().followup_phrases),
            voice,
        )
        .len()
    }

    /// Names all that are wrong at once.
    fn none<const N: usize>(all: [&str; N], wrong: impl Fn(&str) -> bool) {
        let all: Vec<&str> = all.into_iter().filter(|s| wrong(s)).collect();
        assert!(all.is_empty(), "{all:#?}");
    }

    #[test]
    fn what_i_will_do_counts() {
        let all = [
            "別PRで対応します",
            "別PRで対応します！",
            "ありがとうございます。別PRで対応しますね。",
            "ご指摘の通りです。影響範囲が広いので、別PRで対応させてください🙏",
            "別PRで直します",
            "別PRにします",
            "別PRに切り出します",
            "別PRとして出します",
            "別PRを作ります",
            "別PR出します",
            "別PRの方で対応します",
            "別PRで、テストと一緒に直します",
            "別PRに切り出して、そちらで直します",
            "別PRでテストの追加とドキュメントの修正をまとめて対応します",
            "別PRでやる",
            "別PRで対応する予定です",
            "別PRで対応しようと思います",
            "ここは別PRで直そうと思っています",
            "落ち着いたら別PRで対応します",
            "型の整理は別PRでやらせてください",
            "広いので別PRとさせていただければと思います",
            "→ 別PRで対応",
            "テストは別途対応",
            "Opening a separate PR for this",
            "Punting this to a follow-up PR",
            "That'll be done in a follow-up PR",
            "別PRに含めます",
            "I'll do that, in a separate PR",
            "Sure, follow-up PR incoming",
            "This will be handled later",
            "Mocap and option flags will go in a follow-up PR",
            "別PRで対応したいと思います",
            "別PRで対応する必要があります",
            "命名の整理は別PRで。",
            "命名の整理は別PRで",
            "後続のPRで対応します",
            "次のPRで追加します",
            "次のPRへ回します",
            "フォローアップPRで直します",
            "follow-up PRで直します",
            "別途対応します",
            "後で直します",
            "後ほど対応します",
            "別タスクにします",
            "起票しておきます",
            "起票して別途対応します",
            "issueを立てておきます",
            "別チケットで対応します",
            "Good catch, I'll fix this in a separate PR.",
            "I\u{2019}ll do this in a follow-up PR",
            "Will do in a follow-up PR.",
            "Will fix in a follow-up",
            "I will open a separate PR for that",
            "I'd like to do this in a separate PR",
            "Let me do that in a separate PR.",
            "Let's leave it as is, I'll handle it in another PR",
            "Doing this in a separate PR",
            "Thanks! Tracking this in a separate issue.",
            "Leaving this for a future PR.",
            "I'll create an issue",
            "I'll file a ticket for this",
            "I'll do it later",
            "I'm going to address it in the next PR",
            "We'll handle the rest in a small follow-up PR",
            "Another PR will fix this.",
            "A separate PR is coming",
            "Follow-up: tests for the empty list",
        ];
        none(all, |s| found(Voice::Mine, s) != 1);
        let list = "残りは別PRで対応します：\n\n- 命名\n- テスト";
        assert_eq!(found(Voice::Mine, list), 2);
    }

    #[test]
    fn how_things_are_does_not() {
        let all = [
            "次のPRで使います",
            "この関数は次のPRで使うものです",
            "次のPRで使用します",
            "別PRの変更が混ざっていました",
            "別PRで対応しました",
            "別PRで対応済みです",
            "別PRで直しています",
            "別PRに切り出しました",
            "別PRを先にレビューお願いします",
            "別PRを見てください",
            "別PRがマージされたら対応します",
            "別PRのマージを待っています",
            "別PRとコンフリクトします",
            "別PRにはしません",
            "別PRもあります",
            "別PR（#34）で対応します",
            "別PR #34 で対応します",
            "起票されています",
            "起票者を表示します",
            "起票されたら通知が飛びます",
            "起票は担当者の判断に回します",
            "無ければ起票します",
            "次のPRに影響します",
            "次のPRで必要になります",
            "別タスクを起動します",
            "この変更は別PRに含まれます",
            "別PRで追加したカラムを参照しています",
            "この画面は別PRで入っています",
            "別PRでお願いします",
            "This will be used in the next PR",
            "The next PR uses this",
            "This is needed by another PR.",
            "I'll rebase on another PR",
            "I'll wait for another PR",
            "I'll rebase once another PR is merged",
            "Fixed in a separate PR",
            "I fixed this in another PR.",
            "I opened a separate PR",
            "I'll fix it in a separate PR (#34)",
            "I'll fix it in a separate PR: https://github.com/example/web/pull/34",
            "Split out of another PR",
            "I won't do this in a separate PR",
            "The next PR will use it",
            "The bot will open an issue when it fails",
            "The error will be handled later in the pipeline",
            "If you prefer to open a separate PR, that is fine too",
            "Handling this should probably be done in another PR",
            "This was reported in an issue",
            "That's out of scope for this PR",
            "Please open an issue if it happens again",
            "> I'll do this in a separate PR\n\nDone here.",
            "`I'll do this in a separate PR`",
        ];
        none(all, |s| found(Voice::Mine, s) != 0);
    }

    #[test]
    fn a_question_needs_a_yes() {
        let all = [
            "別PRでもいいですか？",
            "別PRで対応してもよいでしょうか。",
            "影響が大きいので別PRにしましょうか？",
            "別PRの方が良いと思います",
            "別PRで対応できます",
            "別PRにしますか。",
            "必要であれば別PRで対応します",
            "Can I do this in a separate PR?",
            "Is it fine to do this in a follow-up PR?",
            "I think this should be a separate PR",
        ];
        none(all, |s| {
            [Voice::Mine, Voice::Agreed].map(|v| found(v, s)) != [0, 1]
        });
        let all = [
            "このPRで直しますか、それとも別PRにしますか？",
            "Here or in a separate PR?",
            "別PRにしますか、それともここで直しますか？",
            "次のPRで使います",
        ];
        none(all, |s| found(Voice::Agreed, s) != 0);
    }

    #[test]
    fn thanks_adds_nothing() {
        let only = |s: &str| only_confirms(s, &Phrases::new(&Rules::default().followup_phrases));
        let all = [
            "別PRで対応します",
            "承知しました、別PRで修正します。",
            "ご指摘ありがとうございます！別PRで直します",
            "Thanks, I'll do that in a follow-up PR",
            "Good point, will fix in a separate PR",
            "Gracias, lo haré en otro PR",
            "Danke, das mache ich in einem separaten PR",
            "감사합니다, 다음 PR에서 할게요",
            "Obrigado, vou fazer em outro PR",
            "Спасибо, вынесу в отдельный PR",
        ];
        none(all, |s| !only(s));
        let all = [
            "キャッシュは別PRで対応します",
            "I'll fix the cache in a follow-up PR",
            "Arreglaré la caché en otro PR",
        ];
        none(all, only);
    }

    #[test]
    fn only_a_yes_is_one() {
        let all = [
            "はい",
            "はい！",
            "はい、大丈夫です！",
            "はい、お願いします。",
            "OKです",
            "大丈夫です。ありがとうございます！",
            "いいと思います",
            "問題ないです",
            "承知しました！",
            "もちろんです",
            "それでお願いします",
            "👍",
            "Yes",
            "Yes please!",
            "Sure, thanks",
            "Sounds good",
            "sounds good to me 👍",
            "That's fine. Could you also rename the test?",
            "No problem",
            "OK!",
            "LGTM",
        ];
        none(all, |s| !is_yes(s));
        let all = [
            "",
            "いいえ",
            "いいえ、このPRでお願いします",
            "このPRでお願いします",
            "こちらでお願いします",
            "ここで直してほしいです",
            "ありがとうございます",
            "👎",
            "No",
            "No, please",
            "Please do it here",
            "OK, but please fix the name now",
            "はい、ただテストはこのPRでお願いします",
            "大丈夫じゃないです",
            "どうしてですか？",
            "I'd prefer to have it in now",
            "Not sure",
            "Is that OK?",
        ];
        none(all, is_yes);
    }
}
