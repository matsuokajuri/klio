//! 核对译文：每种语言都要译全，占位符和单复数都要对得上。
//!
//! 改动了代码里的原文之后，用 `KLIO_UPDATE_LOCALES=1` 运行一次，
//! 会把新的原文加进各个译文文件（译文留空），并去掉不再使用的。

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jiff::tz::TimeZone;
use klio_core::lang::{self, Lang};
use klio_core::{Channel, Event, Kind, Level, diagnose, remark, span};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// 一句原文，以及它第一次出现在哪个文件。
struct Entry {
    key: String,
    file: String,
}

fn rust_files(folder: &Path, out: &mut Vec<PathBuf>) {
    let mut found: Vec<_> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    found.sort();
    for path in found {
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") && !path.ends_with("tests.rs") {
            out.push(path);
        }
    }
}

/// 代码里所有 `t!`、`tf!`、`tc!` 的原文，按出现的先后。
fn wanted() -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    let mut known = HashSet::new();
    for folder in ["app/src", "core/src"] {
        let mut files = Vec::new();
        rust_files(&root().join(folder), &mut files);
        for path in files {
            let code = std::fs::read_to_string(&path).unwrap().replace('\r', "");
            let code = code.split("#[cfg(test)]\nmod").next().unwrap();
            let code = code.split("#[cfg(test)]\npub mod").next().unwrap();
            let file = path.strip_prefix(root()).unwrap().to_string_lossy();
            let file = file.replace('\\', "/");
            for key in keys(code) {
                if known.insert(key.clone()) {
                    let file = file.clone();
                    out.push(Entry { key, file });
                }
            }
        }
    }
    assert!(out.len() > 400, "只找到 {} 句", out.len());
    out
}

fn keys(code: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < code.len() {
        let rest = &code[at..];
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let fresh = !code[..at].ends_with(word);
        if rest.starts_with("//") {
            at += rest.find('\n').unwrap_or(rest.len());
        } else if rest.starts_with('"') {
            at += literal(rest).1;
        } else if rest.starts_with("'\"'") || rest.starts_with("'\\''") {
            at += 3;
        } else if let Some(name) = ["tc!(", "tf!(", "t!("]
            .iter()
            .find(|n| fresh && rest.starts_with(**n))
        {
            at += name.len();
            let mut parts = Vec::new();
            for _ in 0..if *name == "tc!(" { 2 } else { 1 } {
                let skip = code[at..].find(|c: char| !c.is_whitespace() && c != ',');
                at += skip.unwrap();
                if !code[at..].starts_with('"') {
                    break;
                }
                let (text, length) = literal(&code[at..]);
                parts.push(text);
                at += length;
            }
            if !parts.is_empty() {
                out.push(parts.join("\u{4}"));
            }
        } else {
            at += rest.chars().next().unwrap().len_utf8();
        }
    }
    out
}

/// 读出开头的字符串字面量，以及它在代码里占多长。
fn literal(code: &str) -> (String, usize) {
    let mut text = String::new();
    let mut chars = code.char_indices().skip(1).peekable();
    while let Some((at, c)) = chars.next() {
        match c {
            '"' => return (text, at + 1),
            '\\' => match chars.next().unwrap().1 {
                'n' => text.push('\n'),
                // 行尾的反斜杠：接到下一行，去掉缩进。
                '\n' => while chars.next_if(|(_, c)| c.is_whitespace()).is_some() {},
                other => text.push(other),
            },
            c => text.push(c),
        }
    }
    panic!("字符串没有结束：{code:.40}");
}

/// 原文或译文里的占位符：名字，和它有几种说法（0 表示直接填数值）。
fn blanks(text: &str) -> Vec<(&str, usize)> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find('{') {
        rest = &rest[at + 1..];
        let end = rest
            .find('}')
            .unwrap_or_else(|| panic!("缺少右括号：{text}"));
        let mut parts = rest[..end].split('|');
        out.push((parts.next().unwrap(), parts.count()));
        rest = &rest[end + 1..];
    }
    out
}

fn path(lang: &Lang) -> PathBuf {
    root().join(format!("core/locales/{}.po", lang.tag))
}

fn quoted(text: &str) -> String {
    let text = text.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{}\"", text.replace('\n', "\\n"))
}

fn update(lang: &Lang, wanted: &[Entry]) {
    let old = std::fs::read_to_string(path(lang)).unwrap_or_default();
    let old: HashMap<String, String> = lang::entries(&old).into_iter().collect();
    let mut out = format!(
        "msgid \"\"\nmsgstr \"\"\n\"Project-Id-Version: Klio\\n\"\n\"Language: {}\\n\"\n\
         \"Content-Type: text/plain; charset=UTF-8\\n\"\n\
         \"Content-Transfer-Encoding: 8bit\\n\"\n",
        lang.tag
    );
    for entry in wanted {
        let (place, text) = match entry.key.split_once('\u{4}') {
            Some((place, text)) => (format!("msgctxt {}\n", quoted(place)), text),
            None => (String::new(), entry.key.as_str()),
        };
        let translated = old.get(&entry.key).map_or("", String::as_str);
        let (text, translated) = (quoted(text), quoted(translated));
        let file = &entry.file;
        write!(
            out,
            "\n#: {file}\n{place}msgid {text}\nmsgstr {translated}\n"
        )
        .unwrap();
    }
    std::fs::write(path(lang), out).unwrap();
}

#[test]
fn every_language_is_complete() {
    let wanted = wanted();
    let translations = lang::ALL.iter().skip(1);
    if std::env::var_os("KLIO_UPDATE_LOCALES").is_some() {
        translations.for_each(|lang| update(lang, &wanted));
        return;
    }
    let mut wrong = Vec::new();
    for lang in translations {
        let po = std::fs::read_to_string(path(lang)).unwrap();
        let mut known: HashMap<_, _> = lang::entries(&po).into_iter().collect();
        known.remove("");
        for Entry { key, .. } in &wanted {
            let text = known.remove(key).unwrap_or_default();
            let mut say = |what: &str| wrong.push(format!("{}：{what}：{key} → {text}", lang.tag));
            if text.is_empty() {
                say("没有译文");
                continue;
            }
            let source = lang::source(key);
            let names = |text| -> HashSet<&str> { blanks(text).iter().map(|b| b.0).collect() };
            if names(source) != names(&text) {
                say("占位符不一致");
            }
            let forms = lang.plural.forms;
            if blanks(&text).iter().any(|&(_, n)| n != 0 && n != forms) {
                say(&format!("单复数应该有 {forms} 种说法"));
            }
            if text.matches('\n').count() != source.matches('\n').count() {
                say("行数不一致");
            }
            let spaced = |s: &str| (s.starts_with(' '), s.ends_with(' '));
            if source.chars().count() > 2 && spaced(&text) != (false, false) {
                say("首尾有多余的空格");
            }
            let han = |c: char| ('\u{4E00}'..='\u{9FFF}').contains(&c);
            if !matches!(lang.tag, "zh-TW" | "ja") && text.contains(han) {
                say("还留着汉字");
            }
        }
        for key in known.keys() {
            wrong.push(format!("{}：代码里没有这一句：{key}", lang.tag));
        }
    }
    assert!(wrong.is_empty(), "{} 处\n{}", wrong.len(), wrong.join("\n"));
}

fn event(provider: &str, id: u32, seconds: i64, level: Level, data: &[&str]) -> Event {
    let base: jiff::Timestamp = "2026-12-20T08:00:00Z".parse().unwrap();
    Event {
        channel: Channel::SYSTEM,
        record: 1000 + seconds.unsigned_abs(),
        time: base + jiff::SignedDuration::from_secs(seconds),
        level,
        id,
        provider: Arc::from(provider),
        data: data.iter().map(|&d| d.into()).collect(),
    }
}

/// 同一批记录用每种语言各诊断一遍：都要填好数值，也都不能露出中文原文。
#[test]
fn every_language_tells_the_same_story() {
    let mut events = vec![
        event("disk", 7, 0, Level::Error, &["\\Device\\Harddisk1\\DR1"]),
        event(
            "Service Control Manager",
            7031,
            400,
            Level::Error,
            &["Spooler", "3"],
        ),
        event(
            "Application Error",
            1000,
            800,
            Level::Error,
            &[
                "demo.exe",
                "1.0",
                "",
                "ntdll.dll",
                "",
                "",
                "c0000005",
                "",
                "",
                "",
                "C:\\demo.exe",
            ],
        ),
        event("Microsoft-Windows-Perflib", 1008, 900, Level::Error, &[]),
        event("EventLog", 6008, 90_000, Level::Error, &[]),
    ];
    events.reverse();
    let han = |text: &str| text.contains(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c));
    let mut heard = HashSet::new();
    for lang in &lang::ALL {
        lang::set(lang);
        let found = diagnose(&events, &TimeZone::UTC);
        assert_eq!(found.len(), 4, "{}", lang.tag);
        let mut told = String::new();
        for incident in &found {
            writeln!(told, "{} {}", incident.kind.label(), incident.title).unwrap();
            writeln!(told, "{} {}", incident.note, incident.what).unwrap();
            for line in incident.causes.iter().chain(&incident.advice) {
                writeln!(told, "{line}").unwrap();
            }
            for (label, value) in &incident.facts {
                writeln!(told, "{}", lang::pair(label, value)).unwrap();
            }
        }
        let harmless = remark(&events, &events[1]).unwrap();
        assert!(harmless.ignorable);
        writeln!(told, "{}", harmless.text).unwrap();
        writeln!(told, "{}", span(jiff::SignedDuration::from_mins(75))).unwrap();
        let day = events[0].time.to_zoned(TimeZone::UTC);
        writeln!(told, "{}", lang::clock(&day, "%-m-%d %H:%M")).unwrap();

        for part in ["Spooler", "demo.exe", "ntdll.dll", "0xC0000005", "09:00"] {
            assert!(told.contains(part), "{} 缺少 {part}：\n{told}", lang.tag);
        }
        assert!(!told.contains(['{', '}', '|']), "{}：\n{told}", lang.tag);
        if !matches!(lang.tag, "zh-CN" | "zh-TW" | "ja") {
            assert!(!han(&told), "{}：\n{told}", lang.tag);
        }
        assert!(heard.insert(told), "{} 和别的语言完全一样", lang.tag);
    }
    lang::set(&lang::ALL[0]);
    assert_eq!(heard.len(), lang::ALL.len());
    assert_eq!(Kind::Stop.label(), "蓝屏与异常关机");
}
