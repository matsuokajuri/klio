//! 排版的方向。阿拉伯语从右往左写，整个界面也跟着左右对调；其他语言里这些写法不起作用。

use std::ops::Range;

use gpui::{Div, Length, Pixels, SharedString, Styled, Svg, Transformation, div, prelude::*, px};
use gpui_component::tooltip::Tooltip;
use klio_core::lang;

/// 从右往左排一段文字，到 `CLOSE` 或行尾为止。
const RTL: char = '\u{202B}';
/// 从左往右排一段文字。
const LTR: char = '\u{202A}';
const CLOSE: char = '\u{202C}';

pub fn rtl() -> bool {
    lang::current().rtl
}

/// 按行首、行尾来写的样式。行首在左还是在右，看当前语言。
pub trait Flow: Styled + Sized {
    /// 横排，第一个在行首。
    fn row(self) -> Self {
        let row = self.flex();
        if rtl() { row.flex_row_reverse() } else { row }
    }

    /// 横排的内容靠向行首。
    fn justify_first(self) -> Self {
        if rtl() {
            self.justify_end()
        } else {
            self.justify_start()
        }
    }

    /// 竖排里限了宽度的一块，靠向行首。
    fn at_start(self) -> Self {
        if rtl() { self.self_end() } else { self }
    }

    fn ps(self, length: Pixels) -> Self {
        if rtl() {
            self.pr(length)
        } else {
            self.pl(length)
        }
    }

    fn pe(self, length: Pixels) -> Self {
        if rtl() {
            self.pl(length)
        } else {
            self.pr(length)
        }
    }

    fn ms(self, length: Pixels) -> Self {
        if rtl() {
            self.mr(length)
        } else {
            self.ml(length)
        }
    }

    fn inset_s(self, length: impl Into<Length> + Clone) -> Self {
        if rtl() {
            self.right(length)
        } else {
            self.left(length)
        }
    }
}

impl<T: Styled> Flow for T {}

/// 有方向的图标，例如“返回”的箭头。
pub fn mirrored(icon: Svg) -> Svg {
    if rtl() {
        icon.with_transformation(Transformation::scale(gpui::size(-1., 1.)))
    } else {
        icon
    }
}

fn arabic(c: char) -> bool {
    matches!(c, '\u{590}'..='\u{8FF}' | '\u{FB1D}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFC}')
}

fn mixed(text: &str) -> bool {
    rtl() && text.contains(arabic)
}

/// 阿拉伯文里夹着的程序名、路径、时间和数字，自身仍然从左往右读。这里找出它们的位置。
fn islands(text: &str) -> Vec<Range<usize>> {
    let wall = |at: usize, c: char| {
        let after = &text[at + c.len_utf8()..];
        arabic(c) || matches!(c, '·' | '–' | '—') || c == ':' && after.starts_with(' ')
    };
    let loose = |c: char| c.is_whitespace() || ",:;!?()[]\"“”«»".contains(c);
    let mut out = Vec::new();
    let mut from = 0;
    let ends = text.char_indices().filter(|&(at, c)| wall(at, c));
    let ends = ends.map(|(at, c)| (at, at + c.len_utf8()));
    for (to, next) in ends.chain([(text.len(), text.len())]) {
        let part = &text[from..to];
        let mut start = from + part.len() - part.trim_start_matches(loose).len();
        let mut end = to - (part.len() - part.trim_end_matches(|c| loose(c) || c == '.').len());
        if start < end && text[start..end].contains(char::is_alphanumeric) {
            // 括号要么都算在里面，要么都不算。
            let count = |c| text[start..end].matches(c).count();
            let (open, close) = (count('('), count(')'));
            if open > close && text[end..to].starts_with(')') {
                end += 1;
            } else if close > open && text[from..start].ends_with('(') {
                start -= 1;
            }
            out.push(start..end);
        }
        from = next;
    }
    out
}

/// 标出一行里各段文字的方向。GPUI 总把一行当成从左往右的。
fn marked(line: &str) -> String {
    let mut out = String::from(RTL);
    let mut at = 0;
    for island in islands(line) {
        out.push_str(&line[at..island.start]);
        out.push(LTR);
        out.push_str(&line[island.clone()]);
        out.push(CLOSE);
        at = island.end;
    }
    out.push_str(&line[at..]);
    out.push(CLOSE);
    out
}

/// 只占一行的文字：标签、按钮、会被截断的标题。
pub fn line(text: impl Into<SharedString>) -> SharedString {
    let text = text.into();
    if mixed(&text) {
        marked(&text).into()
    } else {
        text
    }
}

/// 一行里能在哪里折行：每个词一段，从左往右读的片段不拆开。
fn words(line: &str) -> Vec<&str> {
    let islands = islands(line);
    let inside = |at| islands.iter().any(|i| i.contains(&at));
    let mut out = Vec::new();
    let mut from = 0;
    for (at, _) in line.match_indices(' ').filter(|&(at, _)| !inside(at)) {
        out.push(&line[from..at]);
        from = at + 1;
    }
    out.push(&line[from..]);
    out.retain(|word| !word.is_empty());
    out
}

/// 可能折成几行的文字。GPUI 折行时不管文字方向，会把阿拉伯文的行序弄反，
/// 所以把词一个个排开，由布局来折行。
pub fn prose(text: impl Into<SharedString>) -> Div {
    let text = text.into();
    if !mixed(&text) {
        return div().child(text);
    }
    div().children(text.lines().map(|line| {
        let words = words(line).into_iter();
        div()
            .row()
            .flex_wrap()
            .gap_x(px(4.))
            .children(words.map(|word| div().min_w_0().child(marked(word))))
    }))
}

/// 悬停时的说明，太长就折行。
pub fn hint(text: impl Into<SharedString>) -> Tooltip {
    let text = text.into();
    Tooltip::element(move |_, _| {
        let text = div().max_w(px(420.)).child(prose(text.clone()));
        text.when(rtl(), |d| d.text_right())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str) -> Vec<&str> {
        islands(text).into_iter().map(|i| &text[i]).collect()
    }

    #[test]
    fn left_to_right_parts_are_kept_whole() {
        assert_eq!(found("توقف demo.exe."), ["demo.exe"]);
        assert_eq!(found("خطأ 0xC0000005، ثم 12"), ["0xC0000005", "12"]);
        assert_eq!(
            found(r"افتح C:\Windows\Minidump أو .NET"),
            [r"C:\Windows\Minidump", ".NET"]
        );
        // 时间和编号各是各的，整行仍然从右往左。
        assert_eq!(
            found("خطأ · 41 · 2026-12-20 08:00:01 · سجل"),
            ["41", "2026-12-20 08:00:01"]
        );
        assert_eq!(
            found("20/12 08:00 – 21/12 09:00"),
            ["20/12 08:00", "21/12 09:00"]
        );
        assert_eq!(found("الإصدار (10.0) أو 10.0 (2)"), ["10.0", "10.0 (2)"]);
        assert_eq!(found("Klio: توقف"), ["Klio"]);
        assert!(found("توقف (فجأة)...").is_empty());
    }

    #[test]
    fn lines_break_between_words_only() {
        assert_eq!(
            words("شغّل DISM /Online /RestoreHealth ثم أعد"),
            ["شغّل", "DISM /Online /RestoreHealth", "ثم", "أعد"]
        );
        assert_eq!(
            marked("توقف demo.exe."),
            "\u{202B}توقف \u{202A}demo.exe\u{202C}.\u{202C}"
        );
    }
}
