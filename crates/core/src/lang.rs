//! 多语言。代码里写中文原文，译文在 `locales/` 下，每种语言一个 PO 文件。
//!
//! - `t!("更新没装上")` 得到译文；
//! - `tf!("磁盘 {number}", number)` 得到译文并填好数值；
//! - `tc!("日期", "M-dd")` 用场合区分写法相同、译法不同的原文。
//!
//! 译文里可以写 `{count|one time|# times}`：按 `count` 选一种说法，`#` 是这个数。
//! 有几种说法、怎么选，由 [`Lang::plural`] 决定。

use std::collections::HashMap;
use std::fmt::{Display, Write as _};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use jiff::{Zoned, civil::Date};
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::Globalization::{
    GetDateFormatEx, GetUserPreferredUILanguages, MUI_LANGUAGE_NAME,
};
use windows::core::{HSTRING, PCWSTR, PWSTR};

/// 译文。没有译文时就是原文。
#[macro_export]
macro_rules! t {
    ($text:literal) => {
        $crate::lang::text($text)
    };
}

/// 同一句原文在不同场合译法不同时用，第一个参数说明场合。
#[macro_export]
macro_rules! tc {
    ($place:literal, $text:literal) => {
        $crate::lang::text(::std::concat!($place, "\u{4}", $text))
    };
}

/// 译文，并填入数值。写法和 `format!` 一样，但占位符必须有名字，也不能带格式。
#[macro_export]
macro_rules! tf {
    (@value $name:ident) => { $name };
    (@value $name:ident $value:expr) => { $value };
    ($text:literal $(, $name:ident $(= $value:expr)?)+ $(,)?) => {{
        // 从不执行，只为让编译器核对原文里的占位符。
        if false {
            let _ = ::std::format!($text $(, $name = $crate::tf!(@value $name $($value)?))+);
        }
        $crate::lang::fill(
            $crate::lang::text($text),
            &[$((
                ::std::stringify!($name),
                &$crate::tf!(@value $name $($value)?) as &dyn ::std::fmt::Display,
            )),+],
        )
    }};
}

/// 一种语言怎样区分单复数。
pub struct Plural {
    pub forms: usize,
    /// 得到第几种说法，从 0 数起。
    pub pick: fn(u64) -> usize,
}

/// 不区分。
const SAME: Plural = Plural {
    forms: 1,
    pick: |_| 0,
};
/// 1，其他。
const ONE: Plural = Plural {
    forms: 2,
    pick: |n| usize::from(n != 1),
};
/// 0 和 1，其他。
const UP_TO_ONE: Plural = Plural {
    forms: 2,
    pick: |n| usize::from(n > 1),
};
/// 末位是 1，末位是 2 到 4，其他。十几都算其他。
const EAST_SLAVIC: Plural = Plural {
    forms: 3,
    pick: |n| match (n % 10, n % 100) {
        (1, r) if r != 11 => 0,
        (2..=4, r) if !(12..=14).contains(&r) => 1,
        _ => 2,
    },
};
/// 1，末位是 2 到 4，其他。
const POLISH: Plural = Plural {
    forms: 3,
    pick: |n| match (n % 10, n % 100) {
        _ if n == 1 => 0,
        (2..=4, r) if !(12..=14).contains(&r) => 1,
        _ => 2,
    },
};
/// 1，2，末两位是 3 到 10，末两位是 11 到 99，其他。
const ARABIC: Plural = Plural {
    forms: 5,
    pick: |n| match (n, n % 100) {
        (1, _) => 0,
        (2, _) => 1,
        (_, 3..=10) => 2,
        (_, 11..=99) => 3,
        _ => 4,
    },
};

pub struct Lang {
    /// 存在设置里的名字，也是译文的文件名。
    pub tag: &'static str,
    /// 用它自己写的名字。
    pub name: &'static str,
    /// 向 Windows 要月份和星期的名称时用。
    locale: &'static str,
    pub po: &'static str,
    pub plural: Plural,
    /// 从右往左写。
    pub rtl: bool,
}

macro_rules! lang {
    ($tag:literal, $name:literal, $locale:literal, $plural:expr) => {
        Lang {
            tag: $tag,
            name: $name,
            locale: $locale,
            po: include_str!(concat!("../locales/", $tag, ".po")),
            plural: $plural,
            rtl: false,
        }
    };
}

/// 第一种是原文。加一种语言，就是在这里加一行，再加一个译文文件。
pub static ALL: [Lang; 20] = [
    Lang {
        tag: "zh-CN",
        name: "简体中文",
        locale: "zh-CN",
        po: "",
        plural: SAME,
        rtl: false,
    },
    lang!("zh-TW", "繁體中文", "zh-TW", SAME),
    lang!("en", "English", "en-US", ONE),
    lang!("ja", "日本語", "ja-JP", SAME),
    lang!("ko", "한국어", "ko-KR", SAME),
    lang!("de", "Deutsch", "de-DE", ONE),
    lang!("es", "Español", "es-ES", ONE),
    lang!("fr", "Français", "fr-FR", UP_TO_ONE),
    lang!("it", "Italiano", "it-IT", ONE),
    lang!("pt-BR", "Português (Brasil)", "pt-BR", UP_TO_ONE),
    lang!("pl", "Polski", "pl-PL", POLISH),
    lang!("ru", "Русский", "ru-RU", EAST_SLAVIC),
    lang!("uk", "Українська", "uk-UA", EAST_SLAVIC),
    lang!("tr", "Türkçe", "tr-TR", ONE),
    lang!("vi", "Tiếng Việt", "vi-VN", SAME),
    lang!("id", "Bahasa Indonesia", "id-ID", SAME),
    lang!("th", "ไทย", "th-TH", SAME),
    lang!("hi", "हिन्दी", "hi-IN", UP_TO_ONE),
    lang!("bn", "বাংলা", "bn-BD", UP_TO_ONE),
    Lang {
        rtl: true,
        // 沙特阿拉伯默认用伊斯兰历，埃及用公历。
        ..lang!("ar", "العربية", "ar-EG", ARABIC)
    },
];

static CURRENT: AtomicUsize = AtomicUsize::new(0);

pub fn current() -> &'static Lang {
    &ALL[CURRENT.load(Ordering::Relaxed)]
}

/// 换一种语言，返回是否真的变了。已经生成的文字不会跟着变，要重新生成。
pub fn set(lang: &'static Lang) -> bool {
    let index = ALL.iter().position(|l| std::ptr::eq(l, lang)).unwrap_or(0);
    CURRENT.swap(index, Ordering::Relaxed) != index
}

/// 按存下的名字找语言。
pub fn by_tag(tag: &str) -> Option<&'static Lang> {
    ALL.iter().find(|l| l.tag == tag)
}

/// Windows 的显示语言。用户排在前面的都不支持时用英文。
pub fn system() -> &'static Lang {
    let (mut count, mut size) = (0, 0);
    let mut buffer = Vec::new();
    // SAFETY: 第一次只问需要多大，第二次传入的缓冲区正是那么大。
    let done = unsafe {
        GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, None, &mut size).and_then(|()| {
            buffer.resize(size as usize, 0u16);
            let start = PWSTR(buffer.as_mut_ptr());
            GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, Some(start), &mut size)
        })
    };
    let names = String::from_utf16_lossy(if done.is_ok() { &buffer } else { &[] });
    let mut wanted = names.split('\0').filter(|n| !n.is_empty());
    wanted
        .find_map(closest)
        .or_else(|| by_tag("en"))
        .unwrap_or(&ALL[0])
}

/// `de-AT` 用德语，`zh-Hant-HK` 用繁体中文。
fn closest(name: &str) -> Option<&'static Lang> {
    let mut parts = name.split('-');
    let main = parts.next()?.to_ascii_lowercase();
    if main == "zh" {
        let old = parts.any(|p| {
            ["hant", "tw", "hk", "mo"]
                .iter()
                .any(|o| p.eq_ignore_ascii_case(o))
        });
        return by_tag(if old { "zh-TW" } else { "zh-CN" });
    }
    ALL.iter().find(|l| l.tag.split('-').next() == Some(&main))
}

type Table = HashMap<String, &'static str>;

fn table(index: usize) -> &'static Table {
    static TABLES: [OnceLock<Table>; ALL.len()] = [const { OnceLock::new() }; ALL.len()];
    TABLES[index].get_or_init(|| {
        let entries = entries(ALL[index].po).into_iter();
        // 译文要一直用到程序结束，每种语言只读一次。
        entries
            .filter(|(key, text)| !key.is_empty() && !text.is_empty())
            .map(|(key, text)| (key, &*text.leak()))
            .collect()
    })
}

/// [`t!`] 和 [`tc!`] 的实现。
pub fn text(key: &'static str) -> &'static str {
    let index = CURRENT.load(Ordering::Relaxed);
    let known = (index > 0).then(|| table(index).get(key)).flatten();
    known.copied().unwrap_or_else(|| source(key))
}

/// 去掉前面说明场合的部分。
pub fn source(key: &str) -> &str {
    key.split_once('\u{4}').map_or(key, |(_, text)| text)
}

/// 读出 PO 文件的全部条目：原文（有场合时是“场合、U+0004、原文”）和译文。
pub fn entries(po: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut place = None;
    let mut into = "";
    for line in po.lines() {
        let line = line.trim();
        let (word, rest) = match line.find('"') {
            Some(at) if !line.starts_with('#') => (line[..at].trim(), &line[at..]),
            _ => continue,
        };
        match word {
            "" => {}
            "msgctxt" => place = Some(String::new()),
            "msgid" => {
                let place = place.take().map(|p| p + "\u{4}");
                out.push((place.unwrap_or_default(), String::new()));
            }
            _ => {}
        }
        if !word.is_empty() {
            into = word;
        }
        let text = unquote(rest);
        match (into, out.last_mut()) {
            ("msgctxt", _) => place.get_or_insert_default().push_str(&text),
            ("msgid", Some((key, _))) => key.push_str(&text),
            ("msgstr", Some((_, value))) => value.push_str(&text),
            _ => {}
        }
    }
    out
}

fn unquote(text: &str) -> String {
    let inner = text.trim().trim_start_matches('"');
    let inner = inner.strip_suffix('"').unwrap_or(inner);
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        out.push(match c {
            '\\' => match chars.next() {
                Some('n') => '\n',
                Some(other) => other,
                None => '\\',
            },
            c => c,
        });
    }
    out
}

/// [`tf!`] 的实现：换掉 `{名字}` 和 `{名字|说法|说法}`。
pub fn fill(template: &str, values: &[(&str, &dyn Display)]) -> String {
    fill_with(template, values, &current().plural)
}

pub fn fill_with(template: &str, values: &[(&str, &dyn Display)], plural: &Plural) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        let end = rest.find('}').unwrap_or(rest.len());
        let mut parts = rest[..end].split('|');
        rest = rest.get(end + 1..).unwrap_or_default();
        let name = parts.next().unwrap_or_default();
        let Some((_, value)) = values.iter().find(|(n, _)| *n == name) else {
            continue;
        };
        let forms: Vec<&str> = parts.collect();
        if forms.is_empty() {
            let _ = write!(out, "{value}");
            continue;
        }
        let shown = value.to_string();
        // 大的数可能带有千位分隔。
        let digits: String = shown.chars().filter(char::is_ascii_digit).collect();
        let form = (plural.pick)(digits.parse().unwrap_or(0)).min(forms.len() - 1);
        out.push_str(&forms[form].replace('#', &shown));
    }
    out.push_str(rest);
    out
}

/// 几样东西并列。
pub fn list<S: AsRef<str>>(items: &[S]) -> String {
    let items: Vec<&str> = items.iter().map(AsRef::as_ref).collect();
    items.join(tc!("列举", "、"))
}

/// `名称：内容`
pub fn pair(label: impl Display, value: impl Display) -> String {
    tf!("{label}：{value}", label, value)
}

/// `名称（补充）`
pub fn aside(name: impl Display, note: impl Display) -> String {
    tf!("{name}（{note}）", name, note)
}

/// 带千位分隔的整数。
pub fn count(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push_str(tc!("千位分隔", ","));
        }
        out.push(c);
    }
    out
}

/// 按 Windows 的日期写法（`yyyy`、`MMM`、`M`、`dd`、`ddd`，其余文字放在单引号里）写出日期。
pub fn date(date: Date, picture: &str) -> String {
    let day = SYSTEMTIME {
        wYear: date.year().unsigned_abs(),
        wMonth: date.month().unsigned_abs().into(),
        wDay: date.day().unsigned_abs().into(),
        ..Default::default()
    };
    // 泰国默认写佛历年份，和别处的公历对不上，所以年份自己填。
    // 后面紧跟着引号里的文字时，两段引号要并成一段。
    let year = date.year();
    let picture = picture.replace("yyyy'", &format!("'{year}"));
    let picture = picture.replace("yyyy", &format!("'{year}'"));
    let mut buffer = [0u16; 96];
    // SAFETY: 传入的指针在调用期间都有效，返回的长度不会超过缓冲区。
    let written = unsafe {
        GetDateFormatEx(
            &HSTRING::from(current().locale),
            Default::default(),
            Some(&day),
            &HSTRING::from(picture),
            Some(&mut buffer),
            PCWSTR::null(),
        )
    };
    match usize::try_from(written) {
        // 长度包括结尾的零。
        Ok(length @ 2..) => String::from_utf16_lossy(&buffer[..length - 1]),
        _ => date.to_string(),
    }
}

/// 只有月和日。
pub const SHORT_DATE: &str = "%-m-%d";

/// 写出时刻。`format` 是 strftime 的写法，其中的 [`SHORT_DATE`] 换成当前语言习惯的写法。
pub fn clock(time: &Zoned, format: &str) -> String {
    if !format.contains(SHORT_DATE) {
        return time.strftime(format).to_string();
    }
    let short = date(time.date(), tc!("日期", "M-dd"));
    time.strftime(&format.replace(SHORT_DATE, &short))
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn po_files_are_read_with_contexts_and_escapes() {
        let po = r#"
# 说明
msgid ""
msgstr "Language: xx\n"

#: a.rs
msgid "一行"
msgstr "one \"line\""

msgctxt "场合"
msgid "一"
"行"
msgstr ""
"two\n"
"lines"

#, fuzzy
msgid "没译"
msgstr ""
"#;
        let read = entries(po);
        let pairs: Vec<_> = read.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        assert_eq!(
            pairs,
            [
                ("", "Language: xx\n"),
                ("一行", "one \"line\""),
                ("场合\u{4}一行", "two\nlines"),
                ("没译", ""),
            ]
        );
        assert_eq!(source("场合\u{4}一行"), "一行");
    }

    #[test]
    fn values_fill_the_blanks() {
        let fill = |text, n: usize, plural: &Plural| {
            fill_with(text, &[("n", &count(n)), ("who", &"a{n}b")], plural)
        };
        assert_eq!(fill("{who}：{n} 次", 3, &SAME), "a{n}b：3 次");
        let english = "{n|once|# times} by {who}";
        assert_eq!(fill(english, 1, &ONE), "once by a{n}b");
        assert_eq!(fill(english, 1200, &ONE), "1,200 times by a{n}b");
    }

    #[test]
    fn plural_forms_follow_each_language() {
        let forms = |p: &Plural, all: &[u64]| -> Vec<usize> {
            all.iter()
                .map(|&n| (p.pick)(n))
                .inspect(|&f| assert!(f < p.forms))
                .collect()
        };
        assert_eq!(forms(&ONE, &[0, 1, 2]), [1, 0, 1]);
        assert_eq!(forms(&UP_TO_ONE, &[0, 1, 2]), [0, 0, 1]);
        let slavic = [1, 2, 5, 11, 12, 21, 22, 112, 101];
        assert_eq!(forms(&EAST_SLAVIC, &slavic), [0, 1, 2, 2, 2, 0, 1, 2, 0]);
        assert_eq!(forms(&POLISH, &slavic), [0, 1, 2, 2, 2, 2, 1, 2, 2]);
        let arabic = [0, 1, 2, 3, 10, 11, 99, 100, 102, 103];
        assert_eq!(forms(&ARABIC, &arabic), [4, 0, 1, 2, 2, 3, 3, 4, 4, 2]);
    }

    #[test]
    fn the_closest_language_is_found() {
        let tag = |name| closest(name).map(|l| l.tag);
        assert_eq!(tag("de-AT"), Some("de"));
        assert_eq!(tag("pt-PT"), Some("pt-BR"));
        assert_eq!(tag("zh-Hant-HK"), Some("zh-TW"));
        assert_eq!(tag("zh-TW"), Some("zh-TW"));
        assert_eq!(tag("zh-Hans-SG"), Some("zh-CN"));
        assert_eq!(tag("id-ID"), Some("id"));
        assert_eq!(tag("sv-SE"), None);
        // 不管这台电脑用什么语言，都要得到一种。
        assert!(!system().name.is_empty());
    }

    #[test]
    fn dates_are_written_in_the_original_style() {
        let day = Date::constant(2026, 12, 3);
        assert_eq!(date(day, "M-dd"), "12-03");
        assert_eq!(
            date(day, "yyyy' 年 'M' 月 'd' 日 'ddd"),
            "2026 年 12 月 3 日 周四"
        );
        let time = day.at(9, 5, 0, 0).in_tz("UTC").unwrap();
        assert_eq!(clock(&time, "%-m-%d %H:%M"), "12-03 09:05");
        assert_eq!(clock(&time, "%Y-%m-%d"), "2026-12-03");
    }
}
