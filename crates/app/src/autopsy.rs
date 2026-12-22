//! 蓝屏转储：找到、读出并分析，结果放在对应的问题旁边。

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{AppContext as _, Context};
use klio_core::dump::{self, Dump, Found, Verdict};
use klio_core::{DumpWindow, Origin, Source};

use crate::app::Klio;

/// 一份分析好的转储。
pub struct Autopsy {
    /// None 表示内容是由管理员一方读来的，那边不会说文件在哪里。
    pub path: Option<PathBuf>,
    pub dump: Dump,
    pub verdict: Verdict,
}

impl Autopsy {
    fn new(path: Option<PathBuf>, bytes: &[u8]) -> anyhow::Result<Self> {
        let dump = dump::parse(bytes)?;
        let verdict = dump::judge(&dump, dump::maker);
        Ok(Self {
            path,
            dump,
            verdict,
        })
    }

    pub fn open(path: &Path) -> anyhow::Result<Self> {
        Self::new(Some(path.to_owned()), &dump::read(path)?)
    }
}

#[derive(Clone)]
pub enum Examined {
    Reading,
    /// 系统正在问用户是否允许。
    Asking,
    Done(Arc<Autopsy>),
    Missing,
    /// 只有管理员能看。
    Denied,
    Failed(String),
}

impl Examined {
    fn from(result: anyhow::Result<Autopsy>) -> Self {
        match result {
            Ok(autopsy) => Self::Done(Arc::new(autopsy)),
            Err(err) => Self::Failed(format!("{err:#}")),
        }
    }

    pub fn done(&self) -> Option<&Autopsy> {
        match self {
            Self::Done(autopsy) => Some(autopsy),
            _ => None,
        }
    }
}

/// 找到并分析这段时间里的转储。要读文件，不要在界面线程上调用。
pub fn examine(window: DumpWindow) -> Examined {
    match dump::locate(window.from, window.to) {
        Found::File(path) => Examined::from(Autopsy::open(&path)),
        Found::Nothing => Examined::Missing,
        Found::Denied => Examined::Denied,
    }
}

/// 直接打开的转储文件，占用右侧阅读区。
pub struct OpenedDump {
    pub path: Arc<Path>,
    pub state: Examined,
}

pub fn is_dump(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("dmp"))
}

impl Klio {
    /// 转储留在出事的那台电脑上，所以只有看本机日志时才找。
    pub fn seek_dump(&mut self, cx: &mut Context<Self>) {
        let local = self
            .data
            .as_ref()
            .is_some_and(|d| d.origin == Origin::Local);
        let Some((source, window)) = self.picked_window().filter(|_| local) else {
            return;
        };
        if self.dumps.contains_key(&source) {
            return;
        }
        self.dumps.insert(source, Examined::Reading);
        self.examine_with(source, move || examine(window), cx);
    }

    /// 用户点了“以管理员身份读取”，系统会弹窗确认。
    pub fn seek_dump_as_admin(&mut self, cx: &mut Context<Self>) {
        let Some((source, window)) = self.picked_window() else {
            return;
        };
        self.dumps.insert(source, Examined::Asking);
        let ask = move || {
            let reply = std::env::current_exe()
                .map_err(anyhow::Error::from)
                .and_then(|exe| dump::admin::read_elevated(&exe, window.from, window.to));
            match reply {
                Ok(Some(bytes)) => Examined::from(Autopsy::new(None, &bytes)),
                Ok(None) => Examined::Missing,
                Err(err) => Examined::Failed(format!("{err:#}")),
            }
        };
        self.examine_with(source, ask, cx);
        cx.notify();
    }

    fn examine_with(
        &self,
        source: Source,
        work: impl FnOnce() -> Examined + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |this, cx| {
            let state = cx.background_spawn(async move { work() }).await;
            this.update(cx, |this, cx| {
                this.dumps.insert(source, state);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn picked_window(&self) -> Option<(Source, DumpWindow)> {
        let incident = self.incident(*self.linked.get(&self.picked?)?)?;
        Some((*incident.sources.first()?, incident.dump?))
    }

    pub fn open_dump(&mut self, path: &Path, cx: &mut Context<Self>) {
        let path: Arc<Path> = path.into();
        self.pick(None, cx);
        self.turn_page(cx);
        self.opened_dump = Some(OpenedDump {
            path: path.clone(),
            state: Examined::Reading,
        });
        cx.notify();
        cx.spawn(async move |this, cx| {
            let from = path.clone();
            let state = cx
                .background_spawn(async move { Examined::from(Autopsy::open(&from)) })
                .await;
            this.update(cx, |this, cx| {
                // 读取期间可能已经换成了别的内容。
                if let Some(opened) = &mut this.opened_dump
                    && opened.path == path
                {
                    opened.state = state;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }
}
