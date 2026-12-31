use std::collections::VecDeque;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use parking_lot::Mutex;

const DICT_PATH: &str = "/usr/share/duskytunes/dict/ipadic/system.dic.zst";
const DICT_ENV: &str = "DUSKYTUNES_JA_DICT";
const CACHED_SONGS: usize = 32;

static CACHE: Mutex<VecDeque<(u64, Arc<Vec<String>>)>> = Mutex::new(VecDeque::new());
static LOADING: Mutex<()> = Mutex::new(());
static BROKEN: AtomicBool = AtomicBool::new(false);

pub(super) fn romanize_lines(lines: &[&str]) -> Option<Arc<Vec<String>>> {
    let path = std::env::var_os(DICT_ENV).map(PathBuf::from).unwrap_or_else(|| DICT_PATH.into());
    romanize_lines_with(&path, lines)
}

fn romanize_lines_with(dictionary: &Path, lines: &[&str]) -> Option<Arc<Vec<String>>> {
    let key = song_key(lines);
    if let Some(hit) = cached(key) {
        return Some(hit);
    }
    if BROKEN.load(Ordering::Relaxed) {
        return None;
    }
    let _loading = LOADING.lock();
    if let Some(hit) = cached(key) {
        return Some(hit);
    }
    let readings = Arc::new(with_dictionary(dictionary, |tokenizer| {
        let mut worker = tokenizer.new_worker();
        lines.iter().map(|line| read_line(&mut worker, line)).collect::<Vec<_>>()
    })?);
    let mut cache = CACHE.lock();
    if cache.len() == CACHED_SONGS {
        cache.pop_front();
    }
    cache.push_back((key, readings.clone()));
    Some(readings)
}

fn song_key(lines: &[&str]) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    lines.hash(&mut hasher);
    hasher.finish()
}

fn cached(key: u64) -> Option<Arc<Vec<String>>> {
    let mut cache = CACHE.lock();
    let at = cache.iter().position(|(k, _)| *k == key)?;
    let entry = cache.remove(at)?;
    let readings = entry.1.clone();
    cache.push_back(entry);
    Some(readings)
}

fn with_dictionary<T>(path: &Path, f: impl FnOnce(&vibrato::Tokenizer) -> T) -> Option<T> {
    let file = std::fs::File::open(path).ok()?;
    let decoder = match ruzstd::decoding::StreamingDecoder::new(std::io::BufReader::new(file)) {
        Ok(decoder) => decoder,
        Err(e) => {
            tracing::warn!(error = %e, path = %path.display(), "romanize: unreadable Japanese dictionary");
            BROKEN.store(true, Ordering::Relaxed);
            return None;
        }
    };
    let dictionary = match vibrato::Dictionary::read(decoder) {
        Ok(dictionary) => dictionary,
        Err(e) => {
            tracing::warn!(error = %e, path = %path.display(), "romanize: invalid Japanese dictionary");
            BROKEN.store(true, Ordering::Relaxed);
            return None;
        }
    };
    let tokenizer = vibrato::Tokenizer::new(dictionary);
    let out = f(&tokenizer);
    drop(tokenizer);
    release_memory();
    Some(out)
}

/// glibc keeps freed heap pages for reuse, so ~45 MiB of the dictionary would stay resident in the
/// daemon after the drop. Hand them back to the system.
fn release_memory() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: malloc_trim only releases free heap memory; it has no preconditions.
    unsafe {
        libc::malloc_trim(0);
    }
}

#[derive(Clone, Debug)]
struct Token {
    surface: String,
    pos: String,
    pos1: String,
    base: String,
    reading: String,
}

fn read_line(worker: &mut vibrato::tokenizer::worker::Worker<'_>, line: &str) -> String {
    worker.reset_sentence(line);
    worker.tokenize();
    let tokens: Vec<Token> = worker
        .token_iter()
        .map(|token| {
            let feature: Vec<&str> = token.feature().split(',').collect();
            let field = |i: usize| feature.get(i).copied().filter(|f| *f != "*").unwrap_or("");
            Token {
                surface: token.surface().to_owned(),
                pos: field(0).to_owned(),
                pos1: field(1).to_owned(),
                base: field(6).to_owned(),
                reading: field(7).to_owned(),
            }
        })
        .collect();
    assemble(&tokens)
}

enum Piece {
    Kana(String),
    Literal(String),
    Punct(String, bool),
    Space,
}

fn assemble(tokens: &[Token]) -> String {
    let tokens = &merge_compounds(tokens)[..];
    let mut out = String::new();
    let mut word = String::new();
    let mut prev_conjugates = false;
    let mut prev_verb = false;
    let mut glue_next = false;
    let mut quote_open = false;
    let flush = |word: &mut String, out: &mut String| {
        if !word.is_empty() {
            out.push_str(&katakana_to_romaji(word));
            word.clear();
        }
    };
    for (i, token) in tokens.iter().enumerate() {
        let fixed;
        let token = match corrected_reading(tokens, i) {
            Some(reading) => {
                fixed = Token { reading: reading.to_owned(), ..token.clone() };
                &fixed
            }
            None => token,
        };
        match piece(token) {
            Piece::Space => {
                flush(&mut word, &mut out);
                if !out.is_empty() && !out.ends_with(' ') {
                    out.push(' ');
                }
                prev_conjugates = false;
                prev_verb = false;
            }
            Piece::Punct(text, opening) => {
                flush(&mut word, &mut out);
                let opening = if text == "\"" {
                    quote_open = !quote_open;
                    quote_open
                } else {
                    opening
                };
                if opening && !out.is_empty() && !out.ends_with(' ') {
                    out.push(' ');
                }
                out.push_str(&text);
                glue_next = opening;
                prev_conjugates = false;
                prev_verb = false;
            }
            Piece::Literal(text) => {
                flush(&mut word, &mut out);
                space_before(&mut out, glue_next);
                out.push_str(&text);
                glue_next = false;
                prev_conjugates = false;
                prev_verb = false;
            }
            Piece::Kana(kana) => {
                let joins = !word.is_empty() && attaches(token, prev_conjugates, prev_verb);
                if !joins {
                    flush(&mut word, &mut out);
                    space_before(&mut out, glue_next);
                }
                word.push_str(&kana);
                glue_next = false;
                prev_conjugates = matches!(token.pos.as_str(), "動詞" | "形容詞" | "助動詞");
                prev_verb = token.pos == "動詞";
            }
        }
    }
    flush(&mut word, &mut out);
    out.trim().to_owned()
}

fn space_before(out: &mut String, glued: bool) {
    if !glued && !out.is_empty() && !out.ends_with(' ') {
        out.push(' ');
    }
}

fn merge_compounds(tokens: &[Token]) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        let (token, next) = (&tokens[i], tokens.get(i + 1));
        let merged = next.and_then(|next| {
            let reading = match (token.surface.as_str(), next.surface.as_str()) {
                ("一", "人") if next.pos1 == "接尾" => "ヒトリ".to_owned(),
                ("二", "人") if next.pos1 == "接尾" => "フタリ".to_owned(),
                ("苛", verb) if verb.starts_with('つ') && next.pos == "動詞" => {
                    format!("イラ{}", next.reading)
                }
                _ => return None,
            };
            Some(Token {
                surface: format!("{}{}", token.surface, next.surface),
                reading,
                ..next.clone()
            })
        });
        match merged {
            Some(token) => {
                out.push(token);
                i += 2;
            }
            None => {
                out.push(token.clone());
                i += 1;
            }
        }
    }
    out
}

fn corrected_reading(tokens: &[Token], i: usize) -> Option<&'static str> {
    let token = &tokens[i];
    let prev = i.checked_sub(1).map(|p| &tokens[p]);
    let next = tokens.get(i + 1).map(|n| n.surface.as_str()).unwrap_or("");
    match token.surface.as_str() {
        "如何" if next.starts_with('か') => Some("ドウ"),
        "如何" if next.starts_with('に') => Some("イカ"),
        "前世" => Some("ゼンセ"),
        "愛し" if token.reading == "イトシ" && next.starts_with('て') => Some("アイシ"),
        "手" if token.reading == "シュ" && prev.is_some_and(|p| p.pos1 == "代名詞") => {
            Some("テ")
        }
        _ => None,
    }
}

fn piece(token: &Token) -> Piece {
    let surface = token.surface.as_str();
    if surface.trim().is_empty() {
        return Piece::Space;
    }
    if surface.chars().all(|c| c.is_ascii_punctuation() || is_cjk_punct(c)) {
        let opening = surface.chars().all(|c| "「『（(［[【〈《“‘".contains(c));
        return Piece::Punct(surface.to_owned(), opening);
    }
    if token.pos == "助詞" {
        match surface {
            "は" => return Piece::Kana("ワ".into()),
            "へ" => return Piece::Kana("エ".into()),
            "を" => return Piece::Kana("オ".into()),
            _ => {}
        }
    }
    if !token.reading.is_empty() {
        return Piece::Kana(token.reading.clone());
    }
    if surface.chars().all(|c| is_kana(c) || c == 'ー') {
        return Piece::Kana(surface.chars().map(to_katakana).collect());
    }
    Piece::Literal(surface.chars().map(halfwidth).collect())
}

fn halfwidth(c: char) -> char {
    if ('\u{FF01}'..='\u{FF5E}').contains(&c) {
        char::from_u32(c as u32 - 0xFEE0).unwrap_or(c)
    } else {
        c
    }
}

fn attaches(token: &Token, prev_conjugates: bool, prev_verb: bool) -> bool {
    match token.pos.as_str() {
        "助動詞" => {
            prev_conjugates && (prev_verb || !matches!(token.base.as_str(), "だ" | "です"))
        }
        "動詞" | "形容詞" => token.pos1 == "非自立" || token.pos1 == "接尾",
        "助詞" => {
            token.pos1 == "接続助詞" && matches!(token.surface.as_str(), "て" | "で" | "ば")
        }
        _ => false,
    }
}

fn is_kana(c: char) -> bool {
    ('\u{3041}'..='\u{3096}').contains(&c) || ('\u{30A1}'..='\u{30FA}').contains(&c)
}

fn is_cjk_punct(c: char) -> bool {
    let symbols = ('\u{3000}'..='\u{303F}').contains(&c) && !('\u{3005}'..='\u{3007}').contains(&c);
    let fullwidth =
        matches!(c as u32, 0xFF01..=0xFF0F | 0xFF1A..=0xFF20 | 0xFF3B..=0xFF40 | 0xFF5B..=0xFF65);
    symbols || fullwidth || matches!(c, '…' | '・' | '♪' | '☆' | '★' | '〜')
}

fn to_katakana(c: char) -> char {
    if ('\u{3041}'..='\u{3096}').contains(&c) {
        char::from_u32(c as u32 + 0x60).unwrap_or(c)
    } else {
        c
    }
}

fn katakana_to_romaji(kana: &str) -> String {
    let chars: Vec<char> = kana.chars().collect();
    let mut out = String::with_capacity(kana.len());
    let mut i = 0;
    let mut double = false;
    while i < chars.len() {
        let c = chars[i];
        if c == 'ッ' {
            double = true;
            i += 1;
            continue;
        }
        if c == 'ー' {
            if let Some(vowel) = out.chars().last().filter(|v| "aeiou".contains(*v)) {
                out.push(vowel);
            }
            i += 1;
            continue;
        }
        let (latin, len) = match chars.get(i + 1).and_then(|&n| digraph(c, n)) {
            Some(latin) => (latin, 2),
            None => (mora(c).unwrap_or(""), 1),
        };
        if c == 'ン' {
            let next = chars.get(i + 1).and_then(|&n| mora(n)).unwrap_or("");
            out.push_str(if next.starts_with(['a', 'i', 'u', 'e', 'o', 'y']) { "n'" } else { "n" });
            double = false;
            i += 1;
            continue;
        }
        if latin.is_empty() {
            out.push(c);
        } else {
            if double {
                let first =
                    if latin.starts_with("ch") { 't' } else { latin.chars().next().unwrap_or('t') };
                if !"aeiou".contains(first) {
                    out.push(first);
                }
            }
            out.push_str(latin);
        }
        double = false;
        i += len;
    }
    out
}

fn digraph(a: char, b: char) -> Option<&'static str> {
    Some(match (a, b) {
        ('キ', 'ャ') => "kya",
        ('キ', 'ュ') => "kyu",
        ('キ', 'ョ') => "kyo",
        ('シ', 'ャ') => "sha",
        ('シ', 'ュ') => "shu",
        ('シ', 'ョ') => "sho",
        ('チ', 'ャ') => "cha",
        ('チ', 'ュ') => "chu",
        ('チ', 'ョ') => "cho",
        ('ニ', 'ャ') => "nya",
        ('ニ', 'ュ') => "nyu",
        ('ニ', 'ョ') => "nyo",
        ('ヒ', 'ャ') => "hya",
        ('ヒ', 'ュ') => "hyu",
        ('ヒ', 'ョ') => "hyo",
        ('ミ', 'ャ') => "mya",
        ('ミ', 'ュ') => "myu",
        ('ミ', 'ョ') => "myo",
        ('リ', 'ャ') => "rya",
        ('リ', 'ュ') => "ryu",
        ('リ', 'ョ') => "ryo",
        ('ギ', 'ャ') => "gya",
        ('ギ', 'ュ') => "gyu",
        ('ギ', 'ョ') => "gyo",
        ('ジ', 'ャ') => "ja",
        ('ジ', 'ュ') => "ju",
        ('ジ', 'ョ') => "jo",
        ('ヂ', 'ャ') => "ja",
        ('ヂ', 'ュ') => "ju",
        ('ヂ', 'ョ') => "jo",
        ('ビ', 'ャ') => "bya",
        ('ビ', 'ュ') => "byu",
        ('ビ', 'ョ') => "byo",
        ('ピ', 'ャ') => "pya",
        ('ピ', 'ュ') => "pyu",
        ('ピ', 'ョ') => "pyo",
        ('シ', 'ェ') => "she",
        ('ジ', 'ェ') => "je",
        ('チ', 'ェ') => "che",
        ('フ', 'ァ') => "fa",
        ('フ', 'ィ') => "fi",
        ('フ', 'ェ') => "fe",
        ('フ', 'ォ') => "fo",
        ('テ', 'ィ') => "ti",
        ('デ', 'ィ') => "di",
        ('ト', 'ゥ') => "tu",
        ('ド', 'ゥ') => "du",
        ('ウ', 'ィ') => "wi",
        ('ウ', 'ェ') => "we",
        ('ウ', 'ォ') => "wo",
        ('ヴ', 'ァ') => "va",
        ('ヴ', 'ィ') => "vi",
        ('ヴ', 'ェ') => "ve",
        ('ヴ', 'ォ') => "vo",
        ('ツ', 'ァ') => "tsa",
        ('ツ', 'ィ') => "tsi",
        ('ツ', 'ェ') => "tse",
        ('ツ', 'ォ') => "tso",
        ('イ', 'ェ') => "ye",
        _ => return None,
    })
}

fn mora(c: char) -> Option<&'static str> {
    Some(match c {
        'ア' | 'ァ' => "a",
        'イ' | 'ィ' => "i",
        'ウ' | 'ゥ' => "u",
        'エ' | 'ェ' => "e",
        'オ' | 'ォ' => "o",
        'カ' => "ka",
        'キ' => "ki",
        'ク' => "ku",
        'ケ' => "ke",
        'コ' => "ko",
        'サ' => "sa",
        'シ' => "shi",
        'ス' => "su",
        'セ' => "se",
        'ソ' => "so",
        'タ' => "ta",
        'チ' => "chi",
        'ツ' => "tsu",
        'テ' => "te",
        'ト' => "to",
        'ナ' => "na",
        'ニ' => "ni",
        'ヌ' => "nu",
        'ネ' => "ne",
        'ノ' => "no",
        'ハ' => "ha",
        'ヒ' => "hi",
        'フ' => "fu",
        'ヘ' => "he",
        'ホ' => "ho",
        'マ' => "ma",
        'ミ' => "mi",
        'ム' => "mu",
        'メ' => "me",
        'モ' => "mo",
        'ヤ' | 'ャ' => "ya",
        'ユ' | 'ュ' => "yu",
        'ヨ' | 'ョ' => "yo",
        'ラ' => "ra",
        'リ' => "ri",
        'ル' => "ru",
        'レ' => "re",
        'ロ' => "ro",
        'ワ' => "wa",
        'ヲ' => "o",
        'ン' => "n",
        'ヴ' => "vu",
        'ガ' => "ga",
        'ギ' => "gi",
        'グ' => "gu",
        'ゲ' => "ge",
        'ゴ' => "go",
        'ザ' => "za",
        'ジ' => "ji",
        'ズ' => "zu",
        'ゼ' => "ze",
        'ゾ' => "zo",
        'ダ' => "da",
        'ヂ' => "ji",
        'ヅ' => "zu",
        'デ' => "de",
        'ド' => "do",
        'バ' => "ba",
        'ビ' => "bi",
        'ブ' => "bu",
        'ベ' => "be",
        'ボ' => "bo",
        'パ' => "pa",
        'ピ' => "pi",
        'プ' => "pu",
        'ペ' => "pe",
        'ポ' => "po",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(surface: &str, pos: &str, pos1: &str, base: &str, reading: &str) -> Token {
        Token {
            surface: surface.into(),
            pos: pos.into(),
            pos1: pos1.into(),
            base: base.into(),
            reading: reading.into(),
        }
    }

    #[test]
    fn kana_follow_hepburn_with_doubling_and_long_vowels() {
        assert_eq!(katakana_to_romaji("ウバッタ"), "ubatta");
        assert_eq!(katakana_to_romaji("マッチ"), "matchi");
        assert_eq!(katakana_to_romaji("トウキョウタワー"), "toukyoutawaa");
        assert_eq!(katakana_to_romaji("フェンス"), "fensu");
        assert_eq!(katakana_to_romaji("シャシン"), "shashin");
    }

    #[test]
    fn auxiliaries_join_their_verb_and_the_copula_stands_alone() {
        let tokens = [
            t("僕", "名詞", "代名詞", "僕", "ボク"),
            t("の", "助詞", "連体化", "の", "ノ"),
            t("心", "名詞", "一般", "心", "ココロ"),
            t("の", "助詞", "連体化", "の", "ノ"),
            t("全て", "名詞", "副詞可能", "全て", "スベテ"),
            t("を", "助詞", "格助詞", "を", "ヲ"),
            t("奪っ", "動詞", "自立", "奪う", "ウバッ"),
            t("た", "助動詞", "", "た", "タ"),
        ];
        assert_eq!(assemble(&tokens), "boku no kokoro no subete o ubatta");
        let tokens = [
            t("だけ", "助詞", "副助詞", "だけ", "ダケ"),
            t("だっ", "助動詞", "", "だ", "ダッ"),
            t("た", "助動詞", "", "た", "タ"),
        ];
        assert_eq!(assemble(&tokens), "dake datta");
        let tokens = [
            t("重なっ", "動詞", "自立", "重なる", "カサナッ"),
            t("て", "助詞", "接続助詞", "て", "テ"),
            t("い", "動詞", "非自立", "いる", "イ"),
            t("た", "助動詞", "", "た", "タ"),
        ];
        assert_eq!(assemble(&tokens), "kasanatteita");
    }

    #[test]
    fn particles_brackets_and_latin_keep_their_place() {
        let tokens = [
            t("君", "名詞", "代名詞", "君", "キミ"),
            t("の", "助詞", "連体化", "の", "ノ"),
            t("名", "名詞", "一般", "名", "ナ"),
            t("は", "助詞", "係助詞", "は", "ハ"),
        ];
        assert_eq!(assemble(&tokens), "kimi no na wa");
        let tokens = [
            t("「", "記号", "括弧開", "「", "「"),
            t("さよなら", "感動詞", "", "さよなら", "サヨナラ"),
            t("」", "記号", "括弧閉", "」", "」"),
            t("baby", "名詞", "固有名詞", "", ""),
            t("へ", "助詞", "格助詞", "へ", "ヘ"),
        ];
        assert_eq!(assemble(&tokens), "「sayonara」 baby e");
    }

    #[test]
    fn review_cases_interjections_quotes_fullwidth_and_syllabic_n() {
        let tokens =
            [t("えっ", "感動詞", "", "えっ", "エッ"), t("何", "名詞", "代名詞", "何", "ナニ")];
        assert_eq!(assemble(&tokens), "e nani");
        let tokens = [
            t("君", "名詞", "代名詞", "君", "キミ"),
            t("は", "助詞", "係助詞", "は", "ハ"),
            t("\"", "記号", "一般", "\"", ""),
            t("天使", "名詞", "一般", "天使", "テンシ"),
            t("\"", "記号", "一般", "\"", ""),
        ];
        assert_eq!(assemble(&tokens), "kimi wa \"tenshi\"");
        assert_eq!(assemble(&[t("ＬＯＶＥ", "記号", "アルファベット", "", "")]), "LOVE");
        assert!(!is_cjk_punct('〇') && !is_cjk_punct('々') && is_cjk_punct('、'));
        assert_eq!(katakana_to_romaji("レンアイ"), "ren'ai");
        assert_eq!(katakana_to_romaji("キンヨウ"), "kin'you");
        assert_eq!(katakana_to_romaji("ミンナ"), "minna");
    }

    #[test]
    fn cache_keeps_the_most_recently_used_song() {
        let (older, newer) = (u64::MAX - 2, u64::MAX - 1);
        let position = |key| CACHE.lock().iter().position(|(k, _)| *k == key);
        {
            let mut cache = CACHE.lock();
            cache.push_back((older, Arc::new(Vec::new())));
            cache.push_back((newer, Arc::new(Vec::new())));
        }
        assert!(cached(older).is_some());
        assert!(position(older) > position(newer), "a hit moves the song to the back");
        CACHE.lock().retain(|(k, _)| *k != older && *k != newer);
    }

    #[test]
    fn known_misreadings_are_corrected_from_context() {
        let tokens = [
            t("兄弟", "名詞", "一般", "兄弟", "キョウダイ"),
            t("よ", "助詞", "終助詞", "よ", "ヨ"),
            t("如何", "名詞", "形容動詞語幹", "如何", "イカガ"),
            t("か", "助詞", "副助詞／並立助詞／終助詞", "か", "カ"),
            t("しよ", "動詞", "自立", "する", "シヨ"),
            t("う", "助動詞", "", "う", "ウ"),
        ];
        assert_eq!(assemble(&tokens), "kyoudai yo dou ka shiyou");
        let tokens = [
            t("僕ら", "名詞", "代名詞", "僕ら", "ボクラ"),
            t("手", "名詞", "接尾", "手", "シュ"),
            t("を", "助詞", "格助詞", "を", "ヲ"),
        ];
        assert_eq!(assemble(&tokens), "bokura te o");
        let tokens = [
            t("運転", "名詞", "サ変接続", "運転", "ウンテン"),
            t("手", "名詞", "接尾", "手", "シュ"),
            t("を", "助詞", "格助詞", "を", "ヲ"),
        ];
        assert_eq!(assemble(&tokens), "unten shu o");
        let tokens = [t("前世", "名詞", "一般", "前世", "ゼンセイ")];
        assert_eq!(assemble(&tokens), "zense");
        let tokens = [
            t("愛し", "形容詞", "自立", "愛しい", "イトシ"),
            t("てる", "動詞", "非自立", "てる", "テル"),
        ];
        assert_eq!(assemble(&tokens), "aishiteru");
    }

    #[test]
    fn split_compounds_and_past_tense_da() {
        let tokens = [
            t("二", "名詞", "数", "二", "ニ"),
            t("人", "名詞", "接尾", "人", "ニン"),
            t("で", "助詞", "格助詞", "で", "デ"),
        ];
        assert_eq!(assemble(&tokens), "futari de");
        let tokens = [
            t("苛", "名詞", "一般", "", ""),
            t("つい", "動詞", "自立", "つく", "ツイ"),
            t("て", "助詞", "接続助詞", "て", "テ"),
        ];
        assert_eq!(assemble(&tokens), "iratsuite");
        let tokens = [
            t("迷い", "動詞", "自立", "迷う", "マヨイ"),
            t("込ん", "動詞", "非自立", "込む", "コン"),
            t("だ", "助動詞", "", "だ", "ダ"),
        ];
        assert_eq!(assemble(&tokens), "mayoikonda");
        let tokens = [
            t("よかっ", "形容詞", "自立", "よい", "ヨカッ"),
            t("た", "助動詞", "", "た", "タ"),
            t("でしょ", "助動詞", "", "です", "デショ"),
            t("う", "助動詞", "", "う", "ウ"),
        ];
        assert_eq!(assemble(&tokens), "yokatta deshou");
    }

    #[test]
    fn a_missing_dictionary_gives_no_reading() {
        assert!(
            romanize_lines_with(Path::new("/nonexistent/system.dic.zst"), &["君の名は"]).is_none()
        );
    }

    #[test]
    fn real_dictionary_reads_song_lines() {
        let path =
            std::env::var_os(DICT_ENV).map(PathBuf::from).unwrap_or_else(|| DICT_PATH.into());
        if !path.exists() {
            eprintln!("skipped: no Japanese dictionary at {}", path.display());
            return;
        }
        let lines = [
            "君の名は",
            "僕の心の全てを奪った",
            "日が沈み出した空と君の姿",
            "東京タワーへ行こう",
            "兄弟 よ 如何か しよう もう何も 考えない 様",
            "僕ら 手を叩いて笑い合う",
            "I love you 愛してる",
            "食べ尽くそう 二人 で くたばる まで",
            "邪魔 臭くて 苛ついて 迷い込んだ ニャンニャン",
        ];
        let readings = romanize_lines_with(&path, &lines).expect("dictionary loads");
        assert_eq!(readings[0], "kimi no na wa");
        assert_eq!(readings[1], "boku no kokoro no subete o ubatta");
        assert!(readings[2].starts_with("hi ga shizumi"), "{}", readings[2]);
        assert!(readings[3].contains("toukyou") && readings[3].contains(" e "), "{}", readings[3]);
        assert!(readings[4].contains("dou ka shiyou"), "{}", readings[4]);
        assert!(readings[5].starts_with("bokura te o tataite"), "{}", readings[5]);
        assert!(readings[6].ends_with("aishiteru"), "{}", readings[6]);
        assert!(readings[7].contains("futari de"), "{}", readings[7]);
        assert!(readings[8].contains("iratsuite mayoikonda"), "{}", readings[8]);
    }
}
