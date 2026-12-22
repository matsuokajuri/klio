//! Klio 的核心：读取 Windows 事件日志，找出其中的问题。不依赖任何界面库。

pub mod codes;
pub mod diagnose;
pub mod evt;
pub mod model;

pub use diagnose::{Day, Group, Incident, Kind, Source, between, by_day, diagnose, span};
pub use model::{Channel, Event, Level, Origin};
