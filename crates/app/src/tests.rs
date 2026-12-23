//! 用真正的按键和鼠标事件检查界面操作。不读取本机日志，也不显示窗口。

use std::time::Duration;

use gpui::{
    AppContext as _, Entity, Modifiers, MouseButton, Pixels, Point, ScrollDelta, ScrollEvent,
    TestAppContext, VisualTestContext, point, px,
};
use jiff::{SignedDuration, Timestamp, tz::TimeZone};
use klio_core::{Event, Kind, Origin};

use crate::app::{Current, Klio, Mode, Row};
use crate::autopsy::Examined;
use crate::data::tests::{at, crash, event, file, install as installed};
use crate::data::{Lane, Loaded, Range, source_of};
use crate::settings::Look;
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

/// 过去一帧的时间并画出来，返回有多少处请求了这一帧。
fn frame(cx: &mut VisualTestContext) -> usize {
    cx.executor().advance_clock(Duration::from_millis(16));
    let asked = cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    asked
}

/// 一直画到动画停下，返回画了多少帧。停不下来说明空闲时也在白白重画。
fn settle(cx: &mut VisualTestContext) -> usize {
    let frames = (0..200).take_while(|_| frame(cx) > 0).count();
    assert!(frames < 200, "动画没有停下");
    frames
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
    lane_spot(view, Lane::Kind(kind), time, cx)
}

fn lane_spot(
    view: &Entity<Klio>,
    lane: Lane,
    time: Timestamp,
    cx: &VisualTestContext,
) -> Point<Pixels> {
    view.read_with(cx, |klio, _| {
        let chart = klio.chart.get();
        point(
            chart.left() + chart.size.width * klio.view.fraction(time),
            chart.top() + theme::LANE_H * (lane.row() as f32 + 0.5),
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
        assert_eq!(klio.counts, [0, 3, 1, 0, 0, 0]);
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
        assert_eq!(klio.counts, [0, 2, 0, 0, 0, 0]);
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
fn changes_can_be_looked_up_from_the_chart(cx: &mut TestAppContext) {
    let (view, mut cx) = start(cx);
    let mut events = sample();
    events.push(installed(hours(30), 3001, "First Tool"));
    events.push(installed(hours(70), 3002, "Second Tool"));
    install(&view, load(events), &mut cx);
    view.read_with(&cx, |klio, _| {
        assert_eq!((klio.altered, klio.only()), (2, None));
        assert_eq!(titles(klio).len(), 4, "改动不是问题");
    });
    // 点标记：打开那条记录，不离开问题列表。
    let at = lane_spot(&view, Lane::Changes, hours(30), &cx);
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    view.read_with(&cx, |klio, _| {
        assert_eq!((klio.mode, picked(klio)), (Mode::Issues, Some(3001)));
        assert!(matches!(klio.current(), Some(Current::Record(e)) if e.record == 3001));
    });
    // 点行首：记录列表里只留改动，之前隐藏了“信息”级别也照样列出来。
    let toggle = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| view.update(cx, |klio, cx| klio.toggle_lane(Lane::Changes, cx)));
        cx.run_until_parked();
    };
    let rows = |cx: &VisualTestContext| {
        view.read_with(cx, |klio, _| klio.listed.as_ref().unwrap().rows.len())
    };
    cx.update(|_, cx| {
        view.update(cx, |klio, cx| {
            klio.toggle_kind(Kind::Crash, cx);
            klio.toggle_level(klio_core::Level::Error, cx);
        })
    });
    toggle(&mut cx);
    view.read_with(&cx, |klio, _| {
        assert_eq!((klio.mode, klio.kind), (Mode::Records, None));
        assert_eq!(klio.only(), Some(Lane::Changes));
    });
    assert_eq!(rows(&cx), 2);
    cx.simulate_keystrokes("ctrl-f");
    cx.simulate_input("second");
    cx.run_until_parked();
    assert_eq!(rows(&cx), 1);
    view.read_with(&cx, |klio, _| assert_eq!(klio.altered, 1));
    // Esc 依次取消搜索、选中和筛选。
    cx.simulate_keystrokes("escape escape escape");
    cx.run_until_parked();
    assert_eq!(rows(&cx), 107);
    // “全部记录”就是全部。
    toggle(&mut cx);
    assert_eq!(rows(&cx), 2);
    cx.simulate_keystrokes("ctrl-2");
    cx.run_until_parked();
    assert_eq!(rows(&cx), 107);
    // 点问题的标记也会离开。
    toggle(&mut cx);
    let crash = spot(
        &view,
        Kind::Crash,
        hours(10) + SignedDuration::from_mins(5),
        &cx,
    );
    cx.simulate_click(crash, Modifiers::none());
    cx.run_until_parked();
    view.read_with(&cx, |klio, _| {
        assert_eq!((klio.mode, picked(klio)), (Mode::Issues, Some(1001)));
        assert_eq!(klio.only(), None);
    });
    settle(&mut cx);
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

#[gpui::test]
fn every_animation_comes_to_rest(cx: &mut TestAppContext) {
    let (view, mut cx) = start(cx);
    assert!(settle(&mut cx) > 10, "打开日志时应当有动画");
    // 展开、收起、换选、切换列表、筛选、缩放，每一步之后都要能停下来。
    for keys in ["down", "down", "ctrl-2", "up", "ctrl-1", "escape"] {
        cx.simulate_keystrokes(keys);
        assert!(settle(&mut cx) > 0, "{keys} 没有动画");
    }
    type Act = fn(&mut Klio, &mut gpui::Context<Klio>);
    let acts: [(&str, Act); 6] = [
        ("筛选", |k, cx| k.toggle_kind(Kind::Crash, cx)),
        ("范围", |k, cx| k.set_range(Range::Day, cx)),
        ("选中", |k, cx| k.pick_incident(0, cx)),
        ("收起", |k, cx| k.toggle_record(k.picked.unwrap(), cx)),
        ("展开", |k, cx| k.toggle_record(k.picked.unwrap(), cx)),
        ("更多", |k, cx| k.unfold((hours(0), hours(100)), cx)),
    ];
    for (name, act) in acts {
        cx.update(|_, cx| view.update(cx, act));
        cx.run_until_parked();
        assert!(settle(&mut cx) > 0, "{name}没有动画");
        view.read_with(&cx, |klio, _| {
            assert_eq!(klio.motion.seen, klio.view);
            assert!(klio.motion.reveal(klio.picked.unwrap_or(FAR)).is_none());
        });
    }
}

const FAR: klio_core::Source = klio_core::Source {
    channel: klio_core::Channel::SYSTEM,
    record: 0,
};

#[gpui::test]
fn clicks_land_on_what_is_drawn_while_zooming(cx: &mut TestAppContext) {
    let (view, mut cx) = start(cx);
    settle(&mut cx);
    let from = spot(&view, Kind::Stop, hours(40), &cx);
    let to = spot(&view, Kind::Stop, hours(60), &cx);
    drag(from, to, &mut cx);
    for _ in 0..4 {
        frame(&mut cx);
    }
    // 结果已经生效，画面还在半路。
    let crash = hours(50) + SignedDuration::from_mins(5);
    let at = view.read_with(&cx, |klio, _| {
        assert_eq!(titles(klio).len(), 2);
        let (seen, target) = (klio.motion.seen, klio.view);
        assert!(seen.span() < SignedDuration::from_hours(100) && seen.span() > target.span());
        let chart = klio.chart.get();
        point(
            chart.left() + chart.size.width * seen.fraction(crash),
            chart.top() + theme::LANE_H * (Kind::Crash as usize as f32 + 0.5),
        )
    });
    cx.simulate_click(at, Modifiers::none());
    view.read_with(&cx, |klio, _| assert_eq!(picked(klio), Some(1002)));
}

#[gpui::test]
fn without_motion_everything_is_immediate(cx: &mut TestAppContext) {
    let (view, mut cx) = start(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    cx.run_until_parked();
    settle(&mut cx);
    cx.simulate_keystrokes("down ctrl-2 up ctrl-1");
    cx.update(|_, cx| {
        view.update(cx, |klio, cx| {
            klio.set_range(Range::Day, cx);
            klio.toggle_record(klio.picked.unwrap(), cx);
            klio.toggle_kind(Kind::Crash, cx);
        })
    });
    cx.run_until_parked();
    assert_eq!(frame(&mut cx), 0, "关掉动画后不该请求新的帧");
    view.read_with(&cx, |klio, _| assert_eq!(klio.motion.seen, klio.view));
}

#[gpui::test]
fn holding_an_arrow_key_does_not_blink_the_page(cx: &mut TestAppContext) {
    let (view, mut cx) = start(cx);
    settle(&mut cx);
    let page = |cx: &VisualTestContext| view.read_with(cx, |klio, _| klio.motion.page);
    let before = page(&cx);
    for _ in 0..4 {
        cx.simulate_keystrokes("down");
        frame(&mut cx);
    }
    assert_eq!(page(&cx), before + 1);
    cx.executor().advance_clock(Duration::from_millis(400));
    cx.simulate_keystrokes("up");
    assert_eq!(page(&cx), before + 2);
}

#[gpui::test]
fn the_list_slides_to_a_row_unless_the_user_takes_over(cx: &mut TestAppContext) {
    let (view, mut cx) = start(cx);
    // 每 30 小时一次，每一次都单独占一天，列表比窗口长得多。
    let many = (0..60)
        .map(|n| crash(hours(n * 30), n as u64, &format!("app{n}.exe")))
        .collect();
    install(&view, load(many), &mut cx);
    settle(&mut cx);
    let offset = |cx: &VisualTestContext| {
        view.read_with(cx, |klio, _| f32::from(klio.issues_scroll.offset().y))
    };
    let show = |n: usize, cx: &mut VisualTestContext| {
        cx.update(|_, cx| view.update(cx, |klio, cx| klio.pick_incident(n, cx)));
        cx.run_until_parked();
    };
    assert_eq!(offset(&cx), 0.);
    show(12, &mut cx);
    for _ in 0..4 {
        frame(&mut cx);
    }
    let halfway = offset(&cx);
    assert!(halfway < 0.);
    settle(&mut cx);
    let there = offset(&cx);
    assert!(there < halfway, "{there} {halfway}");
    // 那一行现在完整地看得见。
    view.read_with(&cx, |klio, _| {
        let row = klio.picked_row().unwrap();
        let bottom: f32 = klio.row_sizes[..=row]
            .iter()
            .map(|r| f32::from(r.height))
            .sum();
        let height = f32::from(klio.issues_scroll.bounds().size.height);
        assert!(
            (bottom - height + there).abs() < 1.,
            "{bottom} {height} {there}"
        );
    });
    show(0, &mut cx);
    frame(&mut cx);
    view.read_with(&cx, |klio, _| {
        klio.issues_scroll.set_offset(point(px(0.), px(-500.)));
    });
    settle(&mut cx);
    assert_eq!(offset(&cx), -500.);
}

#[gpui::test]
fn new_records_glow_for_a_moment(cx: &mut TestAppContext) {
    let (view, mut cx) = start(cx);
    settle(&mut cx);
    let more = view.read_with(&cx, |klio, _| {
        let fresh = vec![crash(hours(101), 2000, "gamma.exe")];
        let data = klio.data.as_ref().unwrap();
        data.extended(fresh, &klio.tz).unwrap()
    });
    install(&view, more, &mut cx);
    cx.update(|_, cx| view.update(cx, |klio, cx| klio.note_arrival(cx)));
    let glow = |cx: &VisualTestContext| {
        view.read_with(cx, |klio, cx| {
            let fresh = &klio.data.as_ref().unwrap().fresh;
            assert_eq!(fresh.len(), 1);
            klio.glow(*fresh.iter().next().unwrap(), cx)
        })
    };
    assert_eq!(glow(&cx), Some(1.));
    for _ in 0..60 {
        frame(&mut cx);
    }
    assert!(glow(&cx).is_some_and(|alpha| alpha > 0. && alpha < 1.));
    for _ in 0..100 {
        frame(&mut cx);
    }
    assert_eq!(glow(&cx), None);
    assert_eq!(settle(&mut cx), 0, "淡去之后不该再重画");
}

#[gpui::test]
fn settings_cover_the_page_and_escape_goes_back(cx: &mut TestAppContext) {
    let (view, mut cx) = start(cx);
    cx.simulate_keystrokes("down");
    let before = view.read_with(&cx, |klio, _| picked(klio));
    assert!(before.is_some());
    cx.simulate_keystrokes("ctrl-,");
    settle(&mut cx);
    // 看不见的列表不该跟着按键动。
    cx.simulate_keystrokes("down down ctrl-c");
    view.read_with(&cx, |klio, _| {
        assert!(klio.settings.is_some());
        assert_eq!(picked(klio), before);
        assert_eq!(klio.copied, None);
    });
    cx.simulate_keystrokes("escape");
    view.read_with(&cx, |klio, _| {
        assert!(klio.settings.is_none());
        assert_eq!(picked(klio), before, "只离开设置，不取消选中");
    });
}

#[gpui::test]
fn crash_reports_are_shown_until_deleted(cx: &mut TestAppContext) {
    let (view, mut cx) = start(cx);
    cx.simulate_keystrokes("ctrl-,");
    let shown = |klio: &Klio| klio.settings.as_ref().unwrap().crashes.clone();
    view.read_with(&cx, |klio, _| assert_eq!(shown(klio), None));
    view.update(&mut cx, |klio, cx| {
        klio.settings.as_mut().unwrap().crashes = Some("=== 1\nthread main panicked".into());
        cx.notify();
    });
    settle(&mut cx);
    view.update(&mut cx, |klio, cx| klio.forget_crashes(cx));
    settle(&mut cx);
    view.read_with(&cx, |klio, _| {
        assert_eq!((shown(klio), klio.notice.clone()), (None, None));
    });
}

/// 被点的按钮随页面一起消失时，键盘不能跟着失灵。
#[gpui::test]
fn keys_still_work_after_the_clicked_button_is_gone(cx: &mut TestAppContext) {
    let (view, mut cx) = start(cx);
    settle(&mut cx);
    // 齿轮在窗口按钮左边。
    let gear = cx.update(|window, _| point(window.viewport_size().width - px(162.), px(24.)));
    cx.simulate_click(gear, Modifiers::none());
    settle(&mut cx);
    view.read_with(&cx, |klio, _| assert!(klio.settings.is_some()));
    cx.simulate_keystrokes("escape");
    settle(&mut cx);
    view.read_with(&cx, |klio, _| assert!(klio.settings.is_none()));
    cx.simulate_keystrokes("down");
    view.read_with(&cx, |klio, _| assert_eq!(picked(klio), Some(1003)));
}

#[gpui::test]
fn settings_take_effect_at_once(cx: &mut TestAppContext) {
    let (view, mut cx) = start(cx);
    let dark = |cx: &mut VisualTestContext| cx.update(|_, cx| theme::Palette::get(cx).dark);
    for (look, expected) in [(Look::Dark, true), (Look::Light, false)] {
        cx.update(|window, cx| {
            view.update(cx, |klio, cx| {
                klio.change_settings(|s| s.look = look, window, cx)
            })
        });
        assert_eq!(dark(&mut cx), expected);
    }
    cx.update(|window, cx| {
        view.update(cx, |klio, cx| {
            klio.change_settings(|s| (s.motion, s.range) = (false, Range::Week), window, cx)
        })
    });
    assert!(cx.update(|_, cx| cx.reduce_motion()));
    // 时间范围从下次打开本机日志开始用，眼前的不变。
    view.read_with(&cx, |klio, _| assert_eq!(klio.preset, Some(Range::All)));
    let local = Loaded::build(Origin::Local, sample(), vec![], &TimeZone::system());
    install(&view, local, &mut cx);
    view.read_with(&cx, |klio, _| assert_eq!(klio.preset, Some(Range::Week)));
}

#[gpui::test]
fn an_opened_dump_takes_the_page_until_something_is_picked(cx: &mut TestAppContext) {
    let (view, mut cx) = start(cx);
    cx.simulate_keystrokes("down");
    let missing = std::env::temp_dir().join("klio-no-such-file.dmp");
    cx.update(|window, cx| {
        view.update(cx, |klio, cx| klio.open_path(&missing, window, cx));
    });
    cx.run_until_parked();
    view.read_with(&cx, |klio, _| {
        let Some(Current::Dump(opened)) = klio.current() else {
            panic!("应当显示转储");
        };
        assert!(matches!(opened.state, Examined::Failed(_)));
        assert!(klio.data.is_some(), "日志还在");
    });
    settle(&mut cx);
    cx.simulate_keystrokes("down");
    view.read_with(&cx, |klio, _| {
        assert!(matches!(klio.current(), Some(Current::Incident(_))));
    });
}
