//! 应用状态和操作。画面在 `view` 里。

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt as _;
use futures::channel::mpsc;
use gpui::{
    AppContext as _, Bounds, ClipboardItem, Context, Entity, FocusHandle, Pixels, Point,
    RenderImage, ScrollHandle, ScrollStrategy, Size, Subscription, Task, UniformListScrollHandle,
    Window, actions, px, size,
};
use gpui_component::VirtualListScrollHandle;
use gpui_component::input::{InputEvent, InputState};
use jiff::{Timestamp, civil::Date, tz::TimeZone};
use klio_core::evt::{self, Capacity, Raw};
use klio_core::{Channel, Event, Group, Incident, Kind, Level, Origin, Source, by_day, lang};

use crate::autopsy::{self, Examined, OpenedDump};
use crate::crash;
use crate::data::{self, Lane, Loaded, Matched, Nearby, Range, Rank, View, source_of};
use crate::motion::{MOVE, Motion, Thumb};
use crate::settings::Settings;
use crate::theme;

actions!(
    klio,
    [
        FocusSearch,
        Dismiss,
        SelectNext,
        SelectPrev,
        ShowIssues,
        ShowRecords,
        OpenFile,
        Reload,
        Copy,
        OpenSettings
    ]
);

/// 左侧列表列出什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Issues,
    Records,
}

/// 问题列表里的一行。
#[derive(Clone, Debug)]
pub enum Row {
    Day { date: Date, total: usize },
    Group(Group),
}

/// 记录列表。下标只对算出它时的那份数据有效，所以放在一起。
#[derive(Clone)]
pub struct Listed {
    pub data: Arc<Loaded>,
    pub rows: Vec<u32>,
}

/// 正在时间轴上拖选。坐标相对于时间轴左上角。
#[derive(Clone, Copy, Debug)]
pub struct Drag {
    pub start: Point<Pixels>,
    pub now: Pixels,
}

/// 阅读区正在显示的内容。
pub enum Current<'a> {
    Incident(&'a Incident),
    Record(&'a Event),
    Dump(&'a OpenedDump),
}

/// 设置页打开期间的状态。各项设置本身在 [`Settings`] 里。
pub struct SettingsPage {
    /// 每排选项各有一个滑动的底色。
    pub thumbs: [Thumb; 4],
    pub capacity: Vec<(Channel, Result<Capacity, String>)>,
    /// 写进 MCP 配置的路径。
    pub exe: Option<String>,
    /// Klio 最近几次出错的记录。
    pub crashes: Option<String>,
    pub scroll: ScrollHandle,
}

pub struct Klio {
    pub tz: TimeZone,
    pub focus: FocusHandle,
    pub search: Entity<InputState>,
    pub mode: Mode,
    /// None 表示在时间轴上手动选了一段。
    pub preset: Option<Range>,
    last_preset: Range,
    pub view: View,
    pub kind: Option<Kind>,
    /// 记录列表里只留说明了改动的记录。
    pub only_changes: bool,
    pub levels: [bool; 4],

    /// None 表示首次载入还没完成。
    pub data: Option<Arc<Loaded>>,
    pub loading: Option<Origin>,
    /// 需要告诉用户的错误，显示在列表上方。
    pub notice: Option<String>,
    /// 符合搜索词的问题和改动，不限时间。
    pub matched: Arc<Matched>,
    /// 所选时间内每类问题的次数。
    pub counts: [usize; Kind::COUNT],
    /// 所选时间内有多少次改动。
    pub altered: usize,
    pub ranking: Vec<Rank>,
    pub rows: Vec<Row>,
    pub row_sizes: Rc<Vec<Size<Pixels>>>,
    pub listed: Option<Arc<Listed>>,
    /// 原始记录对应的诊断，值是 `incidents` 的下标。
    pub linked: HashMap<Source, usize>,

    /// 选中的问题或记录。记录来源而不是行号，刷新和筛选后仍然有效。
    pub picked: Option<Source>,
    /// 选中内容前后的记录，下标对应 `data`。
    pub near: Vec<Nearby>,
    opened: Vec<(Timestamp, Timestamp)>,
    pub expanded: HashSet<Source>,
    /// 系统原文，内层 None 表示正在读取。
    pub raws: HashMap<Source, Option<Result<Raw, String>>>,
    /// 各个问题的转储，以问题的第一条记录为准。
    pub dumps: HashMap<Source, Examined>,
    /// 单独打开的转储文件，盖在选中的内容上面。
    pub opened_dump: Option<OpenedDump>,
    /// None 表示没有打开设置页。
    pub settings: Option<SettingsPage>,
    pub copied: Option<&'static str>,

    /// 上一次绘制时时间轴的位置，用来把鼠标坐标换成时刻。
    pub chart: Rc<Cell<Bounds<Pixels>>>,
    pub hover: Option<Point<Pixels>>,
    pub drag: Option<Drag>,

    pub issues_scroll: VirtualListScrollHandle,
    pub records_scroll: UniformListScrollHandle,
    pub reader_scroll: ScrollHandle,
    pub motion: Motion,
    /// 左上角的标志，以及它是按多少像素画的。
    pub logo: Option<(i32, Arc<RenderImage>)>,
    pub origin_thumb: Thumb,
    pub range_thumb: Thumb,
    pub mode_thumb: Thumb,
    /// 记录列表算好后要滚动到的记录。
    seek: Option<Source>,

    load_task: Task<()>,
    live_task: Task<()>,
    filter_task: Task<()>,
    copied_task: Task<()>,
    _tick: Task<()>,
    _subscriptions: [Subscription; 3],
}

impl Klio {
    /// 建好空的界面。随后用 [`Self::open`] 载入日志。
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        theme::apply(window, cx);
        let search = cx.new(|cx| InputState::new(window, cx));
        let subscriptions = [
            cx.subscribe(&search, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.refilter(cx);
                }
            }),
            cx.observe_window_appearance(window, |_, window, cx| {
                theme::apply(window, cx);
                // 界面框架随后会按系统的深浅重设窗口边框，等它做完再改回来。
                window.on_next_frame(|window, cx| theme::tint_frame(window, cx));
                cx.notify();
            }),
            // 有焦点的按钮随页面消失后，快捷键要照样能用。
            cx.on_focus_lost(window, |this, window, cx| window.focus(&this.focus, cx)),
        ];
        // “现在”一直在往前走，时间轴和“今天”“昨天”要跟上。
        let tick = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(60))
                    .await;
                let alive = this.update(cx, |this, cx| {
                    let local = this
                        .data
                        .as_ref()
                        .is_some_and(|d| d.origin == Origin::Local);
                    if local && this.preset.is_some() && this.drag.is_none() {
                        this.refilter_keeping_place(cx);
                    }
                });
                if alive.is_err() {
                    return;
                }
            }
        });
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let now = Timestamp::now();
        let range = Settings::get(cx).range;
        Self {
            tz: TimeZone::system(),
            focus,
            search,
            mode: Mode::Issues,
            preset: Some(range),
            last_preset: range,
            view: View::new(now, now),
            kind: None,
            only_changes: false,
            levels: [true; 4],
            data: None,
            loading: None,
            notice: None,
            matched: Arc::default(),
            counts: [0; Kind::COUNT],
            altered: 0,
            ranking: Vec::new(),
            rows: Vec::new(),
            row_sizes: Rc::default(),
            listed: None,
            linked: HashMap::new(),
            picked: None,
            near: Vec::new(),
            opened: Vec::new(),
            expanded: HashSet::new(),
            raws: HashMap::new(),
            dumps: HashMap::new(),
            opened_dump: None,
            settings: None,
            copied: None,
            chart: Rc::default(),
            hover: None,
            drag: None,
            issues_scroll: VirtualListScrollHandle::new(),
            records_scroll: UniformListScrollHandle::new(),
            reader_scroll: ScrollHandle::new(),
            motion: Motion::new(View::new(now, now), cx.background_executor().now()),
            logo: None,
            origin_thumb: Thumb::default(),
            range_thumb: Thumb::default(),
            mode_thumb: Thumb::default(),
            seek: None,
            load_task: Task::ready(()),
            live_task: Task::ready(()),
            filter_task: Task::ready(()),
            copied_task: Task::ready(()),
            _tick: tick,
            _subscriptions: subscriptions,
        }
    }

    pub fn open_settings(&mut self, cx: &mut Context<Self>) {
        if self.settings.is_some() {
            return;
        }
        let read = |channel| evt::capacity(channel).map_err(|err| format!("{err:#}"));
        let exe = std::env::current_exe().ok();
        self.settings = Some(SettingsPage {
            thumbs: Default::default(),
            capacity: Channel::LOCAL.map(|c| (c, read(c))).into(),
            exe: exe.map(|path| path.to_string_lossy().into_owned()),
            crashes: crash::recent(),
            scroll: ScrollHandle::new(),
        });
        self.hover = None;
        cx.notify();
    }

    pub fn close_settings(&mut self, cx: &mut Context<Self>) {
        if self.settings.take().is_some() {
            cx.notify();
        }
    }

    /// 删掉 Klio 自己的出错记录。
    pub fn forget_crashes(&mut self, cx: &mut Context<Self>) {
        self.notice = match crash::clear() {
            Ok(()) => {
                if let Some(page) = &mut self.settings {
                    page.crashes = None;
                }
                None
            }
            Err(err) => Some(tf!("出错记录没能删除：{err}", err)),
        };
        cx.notify();
    }

    /// 改一项设置，立即生效并存下。
    pub fn change_settings(
        &mut self,
        change: impl FnOnce(&mut Settings),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.notice = Settings::change(cx, change).err();
        if lang::set(Settings::get(cx).lang()) {
            self.retell(window, cx);
        }
        theme::apply(window, cx);
        theme::follow_motion_setting(cx);
        cx.notify();
    }

    /// 换了语言：诊断文字是读日志时生成的，要重新生成。这时设置页正盖着，看不到旧的文字。
    fn retell(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        theme::follow_language(cx);
        let dump = self.opened_dump.as_ref().map(|d| d.path.clone());
        if self.origin().is_some() {
            self.reload(window, cx);
        }
        if let Some(path) = dump {
            self.open_dump(&path, cx);
        }
    }

    /// 载入一份日志。成功前保留现在的内容，打不开文件时什么都不会丢。
    pub fn open(&mut self, origin: Origin, window: &mut Window, cx: &mut Context<Self>) {
        self.loading = Some(origin.clone());
        self.notice = None;
        cx.notify();
        let tz = self.tz.clone();
        self.load_task = cx.spawn_in(window, async move |this, cx| {
            let (send, fresh) = mpsc::unbounded();
            let (loaded, watch) = cx
                .background_spawn(async move {
                    // 先订阅再读取，读取期间写入的记录才不会漏掉。
                    let watch = (origin == Origin::Local).then(|| {
                        evt::watch(move |batch| {
                            let _ = send.unbounded_send(batch);
                        })
                    });
                    (Loaded::read(origin, &tz), watch)
                })
                .await;
            this.update_in(cx, |this, window, cx| {
                this.loading = None;
                if loaded.events.is_empty() && !loaded.errors.is_empty() {
                    this.notice = Some(loaded.errors.join(tc!("分句", "；")));
                    cx.notify();
                    return;
                }
                this.notice =
                    (!loaded.errors.is_empty()).then(|| loaded.errors.join(tc!("分句", "；")));
                this.live_task = match watch {
                    None => Task::ready(()),
                    Some(Ok(watch)) => this.follow(watch, fresh, cx),
                    Some(Err(err)) => {
                        this.notice = Some(tf!(
                            "不能自动刷新，要按 F5 更新：{err}",
                            err = format!("{err:#}")
                        ));
                        Task::ready(())
                    }
                };
                this.install(loaded, window, cx);
            })
            .ok();
        });
    }

    /// 持续并入新写入的记录。返回的任务被丢弃时，订阅也随之结束。
    fn follow(
        &self,
        watch: evt::Watch,
        mut incoming: mpsc::UnboundedReceiver<Vec<Event>>,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        let tz = self.tz.clone();
        cx.spawn(async move |this, cx| {
            let _watch = watch;
            while let Some(mut fresh) = incoming.next().await {
                // 一件事常常连着写好几条，凑在一起再更新。
                cx.background_executor()
                    .timer(Duration::from_millis(600))
                    .await;
                while let Ok(more) = incoming.try_recv() {
                    fresh.extend(more);
                }
                let Ok(Some(data)) = this.read_with(cx, |this, _| this.data.clone()) else {
                    return;
                };
                let tz = tz.clone();
                let merged = cx
                    .background_spawn(async move { data.extended(fresh, &tz) })
                    .await;
                if let Some(merged) = merged {
                    let done = this.update(cx, |this, cx| {
                        this.adopt(merged);
                        this.note_arrival(cx);
                        this.refilter_keeping_place(cx);
                    });
                    if done.is_err() {
                        return;
                    }
                }
            }
        })
    }

    /// 换上新载入的数据。换了来源时，原来的筛选和选中都不再有意义。
    pub fn install(&mut self, loaded: Loaded, window: &mut Window, cx: &mut Context<Self>) {
        let same = self
            .data
            .as_ref()
            .is_some_and(|d| d.origin == loaded.origin);
        if !same {
            let range = match loaded.origin {
                Origin::Local => Settings::get(cx).range,
                // 别人发来的文件可能是很久以前的，先看全部。
                Origin::File(_) => Range::All,
            };
            (self.preset, self.last_preset) = (Some(range), range);
            self.kind = None;
            self.only_changes = false;
            self.levels = [true; 4];
            self.picked = None;
            self.raws.clear();
            self.expanded.clear();
            self.opened.clear();
            self.clear_search(window, cx);
            self.issues_scroll.scroll_to_item(0, ScrollStrategy::Top);
            self.records_scroll.scroll_to_item(0, ScrollStrategy::Top);
        }
        self.adopt(loaded);
        self.seek_dump(cx);
        self.refilter(cx);
        if !same {
            self.sweep(cx);
        }
    }

    fn adopt(&mut self, loaded: Loaded) {
        self.linked = loaded
            .incidents
            .iter()
            .enumerate()
            .flat_map(|(n, i)| i.sources.iter().map(move |&s| (s, n)))
            .collect();
        self.data = Some(Arc::new(loaded));
        self.refresh_near();
    }

    /// 顶栏上标为选中的来源。什么都没打开时没有选中项。
    pub fn origin(&self) -> Option<&Origin> {
        self.data
            .as_ref()
            .map(|d| &d.origin)
            .or(self.loading.as_ref())
    }

    pub fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let origin = self.data.as_ref().map(|d| d.origin.clone());
        // 刚开机时转储可能还没写好，重新读取时也重新找。
        self.dumps.clear();
        self.open(origin.unwrap_or(Origin::Local), window, cx);
    }

    /// 按扩展名决定是日志还是蓝屏转储。
    pub fn open_path(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        self.close_settings(cx);
        if autopsy::is_dump(path) {
            self.open_dump(path, cx);
        } else {
            self.open(Origin::File(path.into()), window, cx);
        }
    }

    pub fn choose_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dialog = rfd::AsyncFileDialog::new()
            .set_title(t!("打开事件日志或蓝屏转储"))
            .add_filter(t!("事件日志和蓝屏转储"), &["evtx", "dmp"])
            .set_parent(window)
            .pick_file();
        cx.spawn_in(window, async move |this, cx| {
            if let Some(file) = dialog.await {
                this.update_in(cx, |this, window, cx| {
                    this.open_path(file.path(), window, cx)
                })
                .ok();
            }
        })
        .detach();
    }

    fn needle(&self, cx: &Context<Self>) -> String {
        self.search.read(cx).value().trim().to_lowercase()
    }

    fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search
            .update(cx, |input, cx| input.set_value("", window, cx));
    }

    pub fn refilter(&mut self, cx: &mut Context<Self>) {
        self.recompute(false, cx);
    }

    /// 内容自己更新时用：正在看的那几行留在原处，不被新记录顶下去。
    fn refilter_keeping_place(&mut self, cx: &mut Context<Self>) {
        self.recompute(true, cx);
    }

    /// 按当前的时间、分类、级别和搜索词重新计算时间轴和两种列表。
    fn recompute(&mut self, keep_place: bool, cx: &mut Context<Self>) {
        let Some(data) = self.data.clone() else {
            return;
        };
        if let Some(range) = self.preset {
            self.view = range.view(data.start(), data.end(), &self.tz);
        }
        let (view, needle) = (self.view, self.needle(cx));
        let matched: Vec<usize> = (0..data.incidents.len())
            .filter(|&n| data.incidents[n].matches(&needle))
            .collect();
        self.counts = [0; Kind::COUNT];
        let mut picked = Vec::new();
        for &n in &matched {
            let incident = &data.incidents[n];
            if view.contains(incident.time) {
                self.counts[incident.kind as usize] += 1;
                if self.kind.is_none_or(|k| k == incident.kind) {
                    picked.push(n);
                }
            }
        }
        let changes: Vec<usize> = (0..data.changes.len())
            .filter(|&n| data.changes[n].matches(&needle))
            .collect();
        let altered = changes.iter().map(|&n| data.changes[n].time);
        self.altered = altered.filter(|&time| view.contains(time)).count();
        self.matched = Arc::new(Matched {
            incidents: matched,
            changes,
        });
        self.ranking = data::ranking(&data.incidents, &picked);

        let height = |rows: &[Size<Pixels>]| rows.iter().fold(px(0.), |sum, r| sum + r.height);
        let before = height(&self.row_sizes);
        self.rows = by_day(&data.incidents, &picked, &self.tz)
            .into_iter()
            .flat_map(|day| {
                let total = day.groups.iter().map(|g| g.members.len()).sum();
                let header = Row::Day {
                    date: day.date,
                    total,
                };
                std::iter::once(header).chain(day.groups.into_iter().map(Row::Group))
            })
            .collect();
        let sizes = self.rows.iter().map(|row| match row {
            Row::Day { .. } => size(px(0.), theme::DAY_H),
            Row::Group(_) => size(px(0.), theme::ISSUE_H),
        });
        self.row_sizes = Rc::new(sizes.collect());
        if keep_place {
            shift(&self.issues_scroll, height(&self.row_sizes) - before);
        }

        // 七万多条逐条比对要几十毫秒，放到后台，不挡住输入。
        let (levels, only_changes) = (self.levels, self.only_changes);
        self.filter_task = cx.spawn(async move |this, cx| {
            let listed = cx
                .background_spawn(async move {
                    let first = data.events.partition_point(|e| e.time > view.to);
                    let last = data.events.partition_point(|e| e.time >= view.from);
                    let rows = (first..last.max(first))
                        .filter(|&n| {
                            let event = &data.events[n];
                            let change = data.change(source_of(event));
                            levels[event.level as usize]
                                && (change.is_some() || !only_changes)
                                && (event.matches(&needle)
                                    || change.is_some_and(|c| c.matches(&needle)))
                        })
                        .map(|n| n as u32)
                        .collect();
                    Listed { data, rows }
                })
                .await;
            this.update(cx, |this, cx| {
                let top = this.record_at(0).map(source_of);
                this.listed = Some(Arc::new(listed));
                if keep_place && let Some(added) = top.and_then(|s| this.record_position(s)) {
                    let handle = this.records_scroll.0.borrow().base_handle.clone();
                    shift(&handle, theme::RECORD_H * added as f32);
                }
                if let Some(position) = this.seek.take().and_then(|s| this.record_position(s)) {
                    this.records_scroll
                        .scroll_to_item(position, ScrollStrategy::Center);
                }
                cx.notify();
            })
            .ok();
        });
        cx.notify();
    }

    pub fn incident(&self, index: usize) -> Option<&Incident> {
        self.data.as_ref()?.incidents.get(index)
    }

    pub fn record_at(&self, position: usize) -> Option<&Event> {
        let listed = self.listed.as_ref()?;
        listed.data.events.get(*listed.rows.get(position)? as usize)
    }

    fn record_position(&self, source: Source) -> Option<usize> {
        let count = self.listed.as_ref()?.rows.len();
        (0..count).find(|&p| self.record_at(p).is_some_and(|e| source_of(e) == source))
    }

    pub fn current(&self) -> Option<Current<'_>> {
        if let Some(opened) = &self.opened_dump {
            return Some(Current::Dump(opened));
        }
        let source = self.picked?;
        if self.mode == Mode::Issues
            && let Some(incident) = self.linked.get(&source).and_then(|&n| self.incident(n))
        {
            return Some(Current::Incident(incident));
        }
        let events = &self.data.as_ref()?.events;
        let shown = self.near.iter().find_map(|item| match item {
            Nearby::Record(n) if source_of(&events[*n]) == source => Some(&events[*n]),
            _ => None,
        });
        shown.map(Current::Record)
    }

    /// 选中的问题在列表里的行号。同一行里任何一次都算选中这一行。
    pub fn picked_row(&self) -> Option<usize> {
        let index = *self.linked.get(&self.picked?)?;
        self.rows
            .iter()
            .position(|r| matches!(r, Row::Group(g) if g.members.contains(&index)))
    }

    pub fn pick(&mut self, source: Option<Source>, cx: &mut Context<Self>) {
        if source != self.picked || self.opened_dump.is_some() {
            self.leave_picked(cx);
            self.turn_page(cx);
        }
        self.opened_dump = None;
        self.picked = source;
        self.opened.clear();
        self.expanded = source.into_iter().collect();
        self.reader_scroll.set_offset(Default::default());
        self.refresh_near();
        if let Some(source) = source {
            self.load_raw(source, cx);
        }
        self.seek_dump(cx);
        cx.notify();
    }

    /// 选中一个问题，并让列表滚动到它。
    pub fn pick_incident(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(incident) = self.incident(index) else {
            return;
        };
        let (source, kind) = (incident.sources.first().copied(), incident.kind);
        if self.mode != Mode::Issues {
            self.mode = Mode::Issues;
            self.turn_page(cx);
        }
        let hidden = self.kind.is_some_and(|k| k != kind);
        if hidden || self.only_changes {
            (self.kind, self.only_changes) = (self.kind.filter(|_| !hidden), false);
            self.refilter(cx);
        }
        self.pick(source, cx);
        if let Some(row) = self.picked_row() {
            self.show_row(row, cx);
        }
    }

    fn refresh_near(&mut self) {
        self.near = Vec::new();
        let (Some(source), Some(data)) = (self.picked, self.data.as_ref()) else {
            return;
        };
        let incident = self.linked.get(&source).map(|&n| &data.incidents[n]);
        let (anchors, moment) = match incident {
            Some(incident) => {
                // 记录本身排在最前，即使它只是这个问题的旁证。
                let mut anchors = incident.sources.clone();
                anchors.sort_by_key(|s| *s != source);
                (anchors, incident.time)
            }
            None => {
                let found = data.events.iter().find(|e| source_of(e) == source);
                let Some(event) = found else { return };
                (vec![source], event.time)
            }
        };
        self.near = data::nearby(&data.events, &anchors, moment, &self.opened);
    }

    pub fn unfold(&mut self, open: (Timestamp, Timestamp), cx: &mut Context<Self>) {
        self.fading_in(cx, |this| {
            this.opened.push(open);
            this.refresh_near();
        });
        cx.notify();
    }

    pub fn toggle_record(&mut self, source: Source, cx: &mut Context<Self>) {
        if !self.expanded.remove(&source) {
            self.expanded.insert(source);
            self.load_raw(source, cx);
        }
        self.unroll(source, cx);
        cx.notify();
    }

    /// 读取系统原文。每条约 35 毫秒，所以在后台进行。
    fn load_raw(&mut self, source: Source, cx: &mut Context<Self>) {
        let Some(origin) = self.data.as_ref().map(|d| d.origin.clone()) else {
            return;
        };
        if self.raws.contains_key(&source) {
            return;
        }
        self.raws.insert(source, None);
        cx.spawn(async move |this, cx| {
            let from = origin.clone();
            let raw = cx
                .background_spawn(async move { evt::read_raw(&from, source) })
                .await
                .map_err(|e| format!("{e:#}"));
            this.update(cx, |this, cx| {
                // 读取期间可能已经换了文件。
                if this.data.as_ref().is_some_and(|d| d.origin == origin) {
                    this.raws.insert(source, Some(raw));
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    pub fn set_mode(&mut self, mode: Mode, cx: &mut Context<Self>) {
        self.close_settings(cx);
        // 点“全部记录”就是要看全部。
        if std::mem::take(&mut self.only_changes) {
            self.refilter(cx);
        }
        if self.mode == mode {
            return;
        }
        self.mode = mode;
        if self.picked.is_some() {
            self.turn_page(cx);
        }
        // 切换后仍停在同一条上，这样可以在两种列表之间对照着看。
        match (mode, self.picked) {
            (Mode::Records, Some(source)) => {
                if let Some(position) = self.record_position(source) {
                    self.records_scroll
                        .scroll_to_item(position, ScrollStrategy::Center);
                }
            }
            (Mode::Issues, Some(_)) => {
                if let Some(row) = self.picked_row() {
                    self.issues_scroll
                        .scroll_to_item(row, ScrollStrategy::Nearest);
                }
            }
            _ => {}
        }
        cx.notify();
    }

    pub fn set_range(&mut self, range: Range, cx: &mut Context<Self>) {
        (self.preset, self.last_preset) = (Some(range), range);
        self.glide(MOVE, false, cx);
        self.refilter(cx);
    }

    /// 时间轴能到达的最大范围。
    pub fn limits(&self) -> View {
        match &self.data {
            Some(data) => View::new(data.start().min(self.view.from), data.end()),
            None => self.view,
        }
    }

    pub fn set_view(&mut self, view: View, cx: &mut Context<Self>) {
        if view != self.view {
            self.view = view;
            self.preset = None;
            self.refilter(cx);
        }
    }

    pub fn leave_zoom(&mut self, cx: &mut Context<Self>) {
        self.preset = Some(self.last_preset);
        self.glide(MOVE, false, cx);
        self.refilter(cx);
    }

    pub fn toggle_kind(&mut self, kind: Kind, cx: &mut Context<Self>) {
        // 从记录列表点过来是想看这一类，不该因为它之前选中过就变成取消。
        let off = self.mode == Mode::Issues && self.kind == Some(kind);
        self.kind = (!off).then_some(kind);
        self.only_changes = false;
        self.mode = Mode::Issues;
        self.issues_scroll.scroll_to_item(0, ScrollStrategy::Top);
        self.refilter(cx);
    }

    /// 点时间轴的行首：只看这一行，再点一次恢复。
    pub fn toggle_lane(&mut self, lane: Lane, cx: &mut Context<Self>) {
        let Lane::Kind(kind) = lane else {
            self.only_changes = !self.only_changes;
            if self.only_changes {
                self.kind = None;
                self.levels = [true; 4];
                self.mode = Mode::Records;
            }
            self.records_scroll.scroll_to_item(0, ScrollStrategy::Top);
            self.refilter(cx);
            return;
        };
        self.toggle_kind(kind, cx);
    }

    /// 只看的是哪一行。
    pub fn only(&self) -> Option<Lane> {
        let changes = self.only_changes.then_some(Lane::Changes);
        changes.or(self.kind.map(Lane::Kind))
    }

    /// 点了时间轴上的一个标记。
    pub fn pick_mark(&mut self, lane: Lane, index: usize, cx: &mut Context<Self>) {
        if let Lane::Kind(_) = lane {
            self.pick_incident(index, cx);
            return;
        }
        let change = self.data.as_ref().and_then(|d| d.changes.get(index));
        let Some(source) = change.map(|c| c.source) else {
            return;
        };
        self.pick(Some(source), cx);
        if self.mode == Mode::Records
            && let Some(position) = self.record_position(source)
        {
            self.records_scroll
                .scroll_to_item(position, ScrollStrategy::Nearest);
        }
    }

    pub fn toggle_level(&mut self, level: Level, cx: &mut Context<Self>) {
        let on = &mut self.levels[level as usize];
        *on = !*on;
        // 一个都不选等于看不到任何东西，当作重新全选。
        if self.levels == [false; 4] {
            self.levels = [true; 4];
        }
        self.refilter(cx);
    }

    /// 只看某个对象的问题，并打开它最近的一次。
    pub fn focus_subject(&mut self, rank: &Rank, window: &mut Window, cx: &mut Context<Self>) {
        let subject = rank.subject.clone();
        self.search
            .update(cx, |input, cx| input.set_value(subject, window, cx));
        self.refilter(cx);
        self.pick_incident(rank.newest, cx);
    }

    /// 在全部记录中定位这一条。会清掉可能挡住它的筛选条件。
    pub fn reveal(&mut self, source: Source, window: &mut Window, cx: &mut Context<Self>) {
        let time = self.data.as_ref().and_then(|d| {
            let found = d.events.iter().find(|e| source_of(e) == source);
            found.map(|e| e.time)
        });
        if time.is_some_and(|t| !self.view.contains(t)) {
            self.preset = Some(Range::All);
            self.glide(MOVE, false, cx);
        }
        self.mode = Mode::Records;
        self.only_changes = false;
        self.levels = [true; 4];
        self.clear_search(window, cx);
        self.pick(Some(source), cx);
        self.seek = Some(source);
        self.refilter(cx);
    }

    /// 方向键移动选中项，`step` 为 1 或 -1。
    pub fn step(&mut self, step: isize, cx: &mut Context<Self>) {
        if self.settings.is_some() {
            return;
        }
        match self.mode {
            Mode::Issues => {
                let mut row = match self.picked_row() {
                    Some(row) => row as isize + step,
                    None => 0,
                };
                while let Some(item) = usize::try_from(row).ok().and_then(|r| self.rows.get(r)) {
                    if let Row::Group(group) = item {
                        self.pick_incident(group.members[0], cx);
                        return;
                    }
                    row += step;
                }
            }
            Mode::Records => {
                let position = match self.picked.and_then(|s| self.record_position(s)) {
                    Some(position) => position as isize + step,
                    None => 0,
                };
                let Ok(position) = usize::try_from(position) else {
                    return;
                };
                if let Some(source) = self.record_at(position).map(source_of) {
                    self.records_scroll
                        .scroll_to_item(position, ScrollStrategy::Nearest);
                    self.pick(Some(source), cx);
                }
            }
        }
    }

    /// Esc：先离开设置，再依次取消搜索、选中、分类和缩放。
    pub fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.settings.is_some() {
            self.close_settings(cx);
        } else if self.drag.take().is_some() {
            cx.notify();
        } else if !self.search.read(cx).value().is_empty() {
            self.clear_search(window, cx);
            self.refilter(cx);
        } else if self.picked.is_some() || self.opened_dump.is_some() {
            self.pick(None, cx);
        } else if self.only().is_some() {
            (self.kind, self.only_changes) = (None, false);
            self.refilter(cx);
        } else if self.preset.is_none() {
            self.leave_zoom(cx);
        }
        window.focus(&self.focus, cx);
    }

    fn message(&self, source: Source) -> Option<&str> {
        let raw = self.raws.get(&source)?.as_ref()?.as_ref().ok()?;
        raw.message.as_deref().filter(|m| !m.is_empty())
    }

    /// Ctrl+C：选中问题时复制诊断，选中记录时复制原文。
    pub fn copy_current(&mut self, cx: &mut Context<Self>) {
        if self.settings.is_some() {
            return;
        }
        let text = match self.current() {
            Some(Current::Incident(incident)) => {
                let message = incident.sources.first().and_then(|&s| self.message(s));
                let verdict = incident.sources.first().and_then(|s| self.dumps.get(s));
                let verdict = verdict.and_then(|e| e.done()).map(|a| &a.verdict);
                Some(data::report(incident, verdict, message, &self.tz))
            }
            Some(Current::Record(event)) => self.message(source_of(event)).map(str::to_owned),
            Some(Current::Dump(opened)) => {
                let autopsy = opened.state.done();
                autopsy.map(|a| data::dump_report(&a.dump, &a.verdict, &self.tz))
            }
            None => None,
        };
        if let Some(text) = text {
            self.copy("report", text, cx);
        }
    }

    pub fn copy(&mut self, id: &'static str, text: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.copied = Some(id);
        self.copied_task = cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(1600))
                .await;
            this.update(cx, |this, cx| {
                this.copied = None;
                cx.notify();
            })
            .ok();
        });
        cx.notify();
    }
}

/// 列表上方多出 `added` 高的内容时，跟着移动，让眼前的行不动。停在顶端时不移动，好看到最新的。
fn shift(handle: &ScrollHandle, added: Pixels) {
    let mut offset = handle.offset();
    if offset.y < px(0.) {
        offset.y = (offset.y - added).min(px(0.));
        handle.set_offset(offset);
    }
}
