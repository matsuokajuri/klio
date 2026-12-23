//! Klio 的核心：读取 Windows 事件日志，找出其中的问题。不依赖任何界面库。

#[macro_use]
pub mod lang;

pub mod codes;
pub mod diagnose;
pub mod dump;
pub mod evt;
pub mod model;

pub use diagnose::{
    Change, Day, DumpWindow, Group, Incident, Kind, Remark, Source, between, by_day, changes,
    diagnose, remark, span,
};
pub use model::{Channel, Event, Level, Origin};
