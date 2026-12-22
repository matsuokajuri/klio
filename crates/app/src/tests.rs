//! 用真正的按键和鼠标事件检查界面操作。不读取本机日志，也不显示窗口。

use gpui::{
    AppContext as _, Entity, Modifiers, MouseButton, Pixels, Point, ScrollDelta, ScrollEvent,
    TestAppContext, VisualTestContext, point, px,
};
use jiff::{SignedDuration, Timestamp, tz::TimeZone};
use klio_core::{Event, Kind, Origin};

use crate::app::{Current, Klio, Mode, Row};
use crate::data::tests::{at, crash, event, file};
use crate::data::{Loaded, Range, source_of};
use crate::theme;

const START: &str = "2026-12-01T00:00:00Z";

fn hours(n: i64) -> Timestamp {
    at(START) + SignedDuration::from_hours(n)
}

/// 100 小时的日志：每小时一条普通记录，另有三次崩溃和一次无响应。
fn sample() -> Vec<Event> {
    let mut events: Vec<Event> = (0..=100)
        .map(|n| event(hours(n), n as u64, "plain", 1, &["noise"]))
        .collect();
    let mins = |h, m| hours(h) + SignedDuration::from_mins(m);
    events.push(crash(mins(10, 5), 1001, "alpha.exe"));
    events.push(crash(mins(50, 5), 1002, "beta.exe"));
    events.push(crash(mins(90, 5), 1003, "alpha.exe"));
    let hang = event(mins(50, 10), 1004, "Application Hang", 1002, &["beta.exe"]);
    events.push(hang);
    events
}

fn load(events: Vec<Event>) -> Loaded {
    Loaded::build(file(), events, vec![], &TimeZone::system())
}

fn start(cx: &mut TestAppContext) -> (Entity<Klio>, VisualTestContext) {
    cx.update(crate::init);
    let mut view = None;
    let window = cx.add_window(|window, cx| {
        let klio = cx.new(|cx| Klio::new(window, cx));
        view = Some(klio.clone());
        gpui_component::Root::new(klio, window, cx)
    });
    let view = view.unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    install(&view, load(sample()), &mut cx);
    (view, cx)
}

fn install(view: &Entity<Klio>, loaded: Loaded, cx: &mut VisualTestContext) {
    cx.update(|window, cx| view.update(cx, |klio, cx| klio.install(loaded, window, cx)));
    cx.run_until_parked();
}

fn titles(klio: &Klio) -> Vec<String> {
    let groups = klio.rows.iter().filter_map(|row| match row {
        Row::Group(group) => Some(klio.incident(group.members[0])?.title.clone()),
        Row::Day { .. } => None,
    });
    groups.collect()
}

fn picked(klio: &Klio) -> Option<u64> {
    klio.picked.map(|s| s.record)
}

/// 时间轴上某类问题那一行、某个时刻所在的位置。
fn spot(view: &Entity<Klio>, kind: Kind, time: Timestamp, cx: &VisualTestContext) -> Point<Pixels> {
    view.read_with(cx, |klio, _| {
        let chart = klio.chart.get();
        point(
            chart.left() + chart.size.width * klio.view.fraction(time),
            chart.top() + theme::LANE_H * (kind as usize as f32 + 0.5),
        )
    })
}

fn drag(from: Point<Pixels>, to: Point<Pixels>, cx: &mut VisualTestContext) {
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn a_file_opens_with_everything_visible(cx: &mut TestAppContext) {
    let (view, cx) = start(cx);
    view.read_with(&cx, |klio, _| {
        assert_eq!(klio.preset, Some(Range::All));
        assert_eq!(klio.counts, [0, 3, 1, 0, 0]);
        assert_eq!(titles(klio).len(), 4);
        assert_eq!(klio.listed.as_ref().unwrap().rows.len(), 105);
        assert!(klio.current().is_none());
    });
}

#[gpui::test]
fn arrows_choose_results_while_typing_a_search(cx: &mut TestAppContext) {
    let (view, mut cx) = start(cx);
    cx.simulate_keystrokes("ctrl-f");
    cx.simulate_input("ALPHA");
    cx.run_until_parked();
    view.read_with(&cx, |klio, _| {
        assert_eq!(titles(klio), ["alpha.exe", "alpha.exe"]);
        assert_eq!(klio.counts, [0, 2, 0, 0, 0]);
        assert_eq!(klio.listed.as_ref().unwrap().rows.len(), 2);
    });
    cx.simulate_keystrokes("down");
    view.read_with(&cx, |klio, _| assert_eq!(picked(klio), Some(1003)));
    cx.simulate_keystrokes("down");
    view.read_with(&cx, |klio, _| assert_eq!(picked(klio), Some(1001)));
    cx.simulate_keystrokes("up");
    view.read_with(&cx, |klio, _| assert_eq!(picked(klio), Some(1003)));
}

#[gpui::test]
fn escape_undoes_one_thing_at_a_time(cx: &mut TestAppContext) {
    let (view, mut cx) = start(cx);
    cx.update(|_, cx| {
        view.update(cx, |klio, cx| {
            let limits = klio.limits();
            klio.set_view(limits.zoom(0.5, 0.5, limits), cx);
            klio.toggle_kind(Kind::Crash, cx);
        })
    });
    cx.simulate_keystrokes("ctrl-f");
    cx.simulate_input("beta");
    cx.simulate_keystrokes("down");
    cx.run_until_parked();
    let state = |cx: &VisualTestContext| {
        view.read_with(cx, |klio, cx| {
            let searching = !klio.search.read(cx).value().is_empty();
            let zoomed = klio.preset.is_none();
            [
                searching,
                klio.picked.is_some(),
                klio.kind.is_some(),
                zoomed,
            ]
        })
    };
    assert_eq!(state(&cx), [true, true, true, true]);
    for left in [
        [false, true, true, true],
        [false, false, true, true],
        [false, false, false, true],
        [false, false, false, false],
    ] {
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert_eq!(state(&cx), left);
    }
    view.read_with(&cx, |klio, _| assert_eq!(titles(klio).len(), 4));
}

#[gpui::test]
fn dragging_across_the_chart_zooms_both_lists(cx: &mut TestAppContext) {
    let (view, mut cx) = start(cx);
    let from = spot(&view, Kind::Stop, hours(40), &cx);
    let to = spot(&view, Kind::Hardware, hours(60), &cx);
    drag(from, to, &mut cx);
    view.read_with(&cx, |klio, _| {
        assert_eq!(klio.preset, None);
        assert_eq!(titles(klio).len(), 2);
        let span = klio.view.span().as_hours();
        assert!((19..=20).contains(&span), "{span}");
        let rows = klio.listed.as_ref().unwrap().rows.len();
        assert!((21..=23).contains(&rows), "{rows}");
    });
}

#[gpui::test]
fn a_drag_can_end_outside_the_chart(cx: &mut TestAppContext) {
    let (view, mut cx) = start(cx);
    let from = spot(&view, Kind::Crash, hours(80), &cx);
    drag(from, point(px(4000.), px(500.)), &mut cx);
    view.read_with(&cx, |klio, _| {
        assert!(klio.drag.is_none());
        assert_eq!(klio.view.to, hours(100));
        assert_eq!(titles(klio), ["alpha.exe"]);
    });
}

#[gpui::test]
fn clicking_a_mark_opens_that_incident(cx: &mut TestAppContext) {
    let (view, mut cx) = start(cx);
    cx.simulate_keystrokes("ctrl-2");
    // 差几个像素也算点中。
    let time = hours(50) + SignedDuration::from_mins(5);
    let mut at = spot(&view, Kind::Crash, time, &cx);
    at.x += px(6.);
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    view.read_with(&cx, |klio, _| {
        assert_eq!(klio.mode, Mode::Issues);
        assert_eq!(picked(klio), Some(1002));
        assert!(klio.preset.is_some(), "点一下不该改变时间范围");
        assert!(matches!(klio.current(), Some(Current::Incident(_))));
        assert!(!klio.near.is_empty());
    });
    // 同一时刻的另一行是另一个问题。
    let hang = spot(&view, Kind::Hang, time, &cx);
    cx.simulate_click(hang, Modifiers::none());
    view.read_with(&cx, |klio, _| assert_eq!(picked(klio), Some(1004)));
}

#[gpui::test]
fn the_wheel_zooms_around_the_cursor(cx: &mut TestAppContext) {
    let (view, mut cx) = start(cx);
    let position = spot(&view, Kind::Crash, hours(25), &cx);
    let scroll = |lines: f32| ScrollEvent {
        position,
        delta: ScrollDelta::Lines(point(0., lines)),
        ..Default::default()
    };
    for _ in 0..5 {
        cx.simulate_event(scroll(3.));
    }
    cx.run_until_parked();
    view.read_with(&cx, |klio, _| {
        assert!(klio.view.span().as_hours() < 50);
        let off = klio.view.fraction(hours(25)) - 0.25;
        assert!(off.abs() < 0.01, "{off}");
    });
    for _ in 0..20 {
        cx.simulate_event(scroll(-3.));
    }
    cx.run_until_parked();
    view.read_with(&cx, |klio, _| {
        assert_eq!((klio.view.from, klio.view.to), (hours(0), hours(100)));
    });
}

#[gpui::test]
fn switching_lists_keeps_the_selection(cx: &mut TestAppContext) {
    let (view, mut cx) = start(cx);
    cx.simulate_keystrokes("down ctrl-2");
    view.read_with(&cx, |klio, _| {
        assert_eq!((klio.mode, picked(klio)), (Mode::Records, Some(1003)));
        assert!(matches!(klio.current(), Some(Current::Record(e)) if e.id == 1000));
    });
    cx.simulate_keystrokes("down");
    view.read_with(&cx, |klio, _| assert_eq!(picked(klio), Some(90)));
    cx.simulate_keystrokes("up ctrl-1");
    view.read_with(&cx, |klio, _| {
        assert!(matches!(klio.current(), Some(Current::Incident(_))));
    });
}

#[gpui::test]
fn reveal_clears_whatever_hides_the_record(cx: &mut TestAppContext) {
    let (view, mut cx) = start(cx);
    cx.simulate_keystrokes("ctrl-f");
    cx.simulate_input("beta");
    cx.update(|window, cx| {
        view.update(cx, |klio, cx| {
            let limits = klio.limits();
            klio.set_view(limits.zoom(1., 0.1, limits), cx);
            klio.toggle_level(klio_core::Level::Error, cx);
            let events = &klio.data.as_ref().unwrap().events;
            let source = source_of(events.iter().find(|e| e.record == 3).unwrap());
            klio.reveal(source, window, cx);
        })
    });
    cx.run_until_parked();
    view.read_with(&cx, |klio, cx| {
        assert!(klio.search.read(cx).value().is_empty());
        assert_eq!((klio.mode, picked(klio)), (Mode::Records, Some(3)));
        assert_eq!(klio.listed.as_ref().unwrap().rows.len(), 105);
        assert!(klio.view.contains(hours(3)));
    });
}

#[gpui::test]
fn copy_takes_the_report_but_leaves_the_search_box_alone(cx: &mut TestAppContext) {
    let (_view, mut cx) = start(cx);
    cx.simulate_keystrokes("down ctrl-c");
    let copied = |cx: &VisualTestContext| cx.read_from_clipboard().and_then(|c| c.text());
    let text = copied(&cx).unwrap();
    assert!(text.starts_with("alpha.exe（程序崩溃）"), "{text}");

    cx.simulate_keystrokes("ctrl-f");
    cx.simulate_input("beta");
    cx.simulate_keystrokes("ctrl-a ctrl-c");
    assert_eq!(copied(&cx).as_deref(), Some("beta"));
}

#[gpui::test]
fn new_records_do_not_disturb_the_selection(cx: &mut TestAppContext) {
    let (view, mut cx) = start(cx);
    cx.simulate_keystrokes("down down");
    let before = view.read_with(&cx, |klio, _| picked(klio));
    let more = view.read_with(&cx, |klio, _| {
        let fresh = vec![crash(hours(101), 2001, "gamma.exe")];
        let data = klio.data.as_ref().unwrap();
        data.extended(fresh, &klio.tz).unwrap()
    });
    install(&view, more, &mut cx);
    view.read_with(&cx, |klio, _| {
        assert_eq!(titles(klio)[0], "gamma.exe");
        assert_eq!(picked(klio), before);
        assert_eq!(klio.counts[Kind::Crash as usize], 4);
        assert_eq!(klio.view.to, hours(101));
    });
}

#[gpui::test]
fn a_different_log_starts_fresh(cx: &mut TestAppContext) {
    let (view, mut cx) = start(cx);
    cx.simulate_keystrokes("down ctrl-f");
    cx.simulate_input("alpha");
    let other = Loaded::build(
        Origin::File(std::path::Path::new("D:\\other.evtx").into()),
        vec![crash(hours(1), 7, "delta.exe")],
        vec![],
        &TimeZone::system(),
    );
    install(&view, other, &mut cx);
    view.read_with(&cx, |klio, cx| {
        assert!(klio.search.read(cx).value().is_empty());
        assert!(klio.picked.is_none() && klio.raws.is_empty());
        assert_eq!(titles(klio), ["delta.exe"]);
    });
}

#[gpui::test]
fn a_file_that_will_not_open_leaves_the_choice_open(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let window = cx.add_window(Klio::new);
    let missing = Origin::File(std::path::Path::new("Z:/没有/这个.evtx").into());
    window
        .update(cx, |klio, window, cx| {
            klio.open(missing.clone(), window, cx);
            assert_eq!(klio.origin(), Some(&missing));
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |klio, _, _| {
            assert!(klio.notice.is_some());
            // 顶栏上不能有选中项，否则“本机”点了没有反应。
            assert_eq!(klio.origin(), None);
        })
        .unwrap();
}

#[gpui::test]
fn an_empty_file_is_not_a_crash(cx: &mut TestAppContext) {
    let (view, mut cx) = start(cx);
    install(&view, load(vec![]), &mut cx);
    cx.simulate_keystrokes("down up ctrl-2 down ctrl-c escape");
    let at = view.read_with(&cx, |klio, _| klio.chart.get().center());
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_click(at, Modifiers::none());
    view.read_with(&cx, |klio, _| {
        assert!(klio.rows.is_empty() && klio.picked.is_none())
    });
}
