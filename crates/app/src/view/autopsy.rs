//! 转储分析的画面：问题页里的一节，和单独打开转储文件时的整页。

use gpui::{AnyElement, Context, Div, FontWeight, div, prelude::*, px};
use klio_core::Incident;

use super::flow::{Flow as _, prose};
use super::reader::{bullets, facts, heading, section};
use super::{text_button, tile};
use crate::app::Klio;
use crate::autopsy::{Autopsy, Examined, OpenedDump};
use crate::theme::{self, Palette};

fn headline(autopsy: &Autopsy, title: &'static str, p: &Palette) -> Div {
    section(title, p)
        .child(prose(autopsy.verdict.headline.clone()).font_weight(FontWeight::SEMIBOLD))
        .children(
            (!autopsy.verdict.reasons.is_empty()).then(|| bullets(&autopsy.verdict.reasons, p)),
        )
}

fn evidence(autopsy: &Autopsy, p: &Palette) -> Div {
    let path = autopsy
        .path
        .iter()
        .map(|path| (t!("文件"), path.display().to_string()));
    let lines = autopsy.verdict.facts.iter().cloned().chain(path);
    section(t!("转储里的依据"), p).child(facts(lines, p))
}

impl Klio {
    fn dump_state(&self, incident: &Incident) -> Option<&Examined> {
        self.dumps.get(incident.sources.first()?)
    }

    /// 已经分析出来的转储，用来补充建议和依据。
    pub(super) fn autopsy(&self, incident: &Incident) -> Option<&Autopsy> {
        self.dump_state(incident)?.done()
    }

    pub(super) fn dump_section(&self, incident: &Incident, cx: &Context<Self>) -> Option<Div> {
        let p = Palette::get(cx);
        let expected = incident.dump.is_some_and(|w| w.expected);
        let state = self.dump_state(incident)?;
        if let Some(autopsy) = state.done() {
            return Some(headline(autopsy, t!("转储分析"), &p));
        }
        // 日志没说内核出过错时，找不到转储很正常，不必提。
        if !expected {
            return None;
        }
        let text = match state {
            Examined::Reading => t!("正在找这次的转储文件…").to_owned(),
            Examined::Asking => t!("请在系统弹出的窗口里确认…").into(),
            Examined::Missing => {
                t!("没有找到这次的转储文件，可能已经被清理，或者当时没有写成。").into()
            }
            Examined::Denied => {
                t!("存放转储的文件夹只有管理员能看。Klio 可以临时用管理员身份读出这一份，只读，不改动任何东西。")
                    .into()
            }
            Examined::Failed(err) => tf!("没能分析转储：{err}。", err),
            Examined::Done(_) => return None,
        };
        let retry = matches!(state, Examined::Denied | Examined::Failed(_));
        Some(
            section(t!("转储分析"), &p)
                .child(prose(text).text_color(p.text_muted))
                .when(retry, |d| {
                    d.child(
                        div().row().child(
                            text_button("dump-admin", "shield", t!("以管理员身份读取"), p)
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.seek_dump_as_admin(cx)),
                                ),
                        ),
                    )
                }),
        )
    }

    pub(super) fn dump_evidence(&self, incident: &Incident, p: &Palette) -> Option<Div> {
        Some(evidence(self.autopsy(incident)?, p))
    }

    /// 单独打开一份转储时的整页内容。
    pub(super) fn dump_page(&self, opened: &OpenedDump, cx: &Context<Self>) -> Vec<AnyElement> {
        let p = Palette::get(cx);
        let name = opened.path.file_name().unwrap_or(opened.path.as_os_str());
        let name = name.to_string_lossy().into_owned();
        let head = |note: String, actions| {
            let tile = tile("file-search", p.accent, &p);
            heading(tile, name.clone(), note, actions, &p).into_any_element()
        };
        let plain = |text: String, color| {
            let body = prose(text).w_full().max_w(theme::PROSE_W).at_start();
            let body = body.text_color(color);
            body.into_any_element()
        };
        match &opened.state {
            Examined::Done(autopsy) => {
                let time = self.clock(autopsy.dump.time, "%Y-%m-%d %H:%M:%S");
                let copy = self
                    .copy_button("report", t!("复制分析"), p)
                    .on_click(cx.listener(|this, _, _, cx| this.copy_current(cx)));
                let advice = &autopsy.verdict.advice;
                vec![
                    head(
                        tf!("蓝屏转储 · {time}", time),
                        vec![copy.into_any_element()],
                    ),
                    div()
                        .row()
                        .flex_wrap()
                        .gap(px(32.))
                        .child(
                            div()
                                .flex_1()
                                .flex_basis(px(340.))
                                .min_w(px(280.))
                                .max_w(theme::PROSE_W)
                                .flex()
                                .flex_col()
                                .gap(px(18.))
                                .child(headline(autopsy, t!("看出了什么"), &p))
                                .when(!advice.is_empty(), |d| {
                                    d.child(
                                        section(t!("可以这样做"), &p).child(bullets(advice, &p)),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .flex_basis(px(280.))
                                .min_w(px(260.))
                                .child(evidence(autopsy, &p)),
                        )
                        .into_any_element(),
                ]
            }
            Examined::Failed(err) => {
                vec![
                    head(t!("没能打开").into(), Vec::new()),
                    plain(tf!("{err}。", err), p.danger),
                ]
            }
            _ => vec![
                head(t!("蓝屏转储").into(), Vec::new()),
                plain(t!("正在读取…").into(), p.text_muted),
            ],
        }
    }
}
