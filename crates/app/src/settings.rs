//! 用户的选择，存在 `%APPDATA%\\Klio\\settings.json`。

use std::path::{Path, PathBuf};

use gpui::{App, Bounds, DisplayId, Global, Window, WindowBounds, point, px, size};
use serde::{Deserialize, Serialize};

use crate::data::Range;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Look {
    #[default]
    System,
    Light,
    Dark,
}

impl Look {
    pub const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "跟随系统",
            Self::Light => "浅色",
            Self::Dark => "深色",
        }
    }
}

/// 窗口上次的位置，单位是逻辑像素。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub maximized: bool,
}

impl Place {
    fn of(window: &Window) -> Self {
        let (bounds, maximized) = match window.window_bounds() {
            WindowBounds::Windowed(bounds) => (bounds, false),
            WindowBounds::Maximized(bounds) => (bounds, true),
            // 下次不该一打开就全屏。
            WindowBounds::Fullscreen(bounds) => (bounds, false),
        };
        Self {
            x: bounds.left().into(),
            y: bounds.top().into(),
            width: bounds.size.width.into(),
            height: bounds.size.height.into(),
            maximized,
        }
    }

    /// 换算成打开窗口用的参数。那块屏幕已经不在时得 None。
    pub fn restore(self, cx: &App) -> Option<(WindowBounds, DisplayId)> {
        let whole = [self.x, self.y, self.width, self.height];
        if !whole.iter().all(|n| n.is_finite()) || self.width < 1. || self.height < 1. {
            return None;
        }
        let bounds = Bounds::new(
            point(px(self.x), px(self.y)),
            size(px(self.width), px(self.height)),
        );
        let mut screens = cx.displays().into_iter();
        let screen = screens.find(|d| d.bounds().contains(&bounds.center()))?;
        let bounds = if self.maximized {
            WindowBounds::Maximized(bounds)
        } else {
            WindowBounds::Windowed(bounds)
        };
        Some((bounds, screen.id()))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub look: Look,
    /// 关掉后不管系统怎么设，都没有动画。
    pub motion: bool,
    /// 打开时先看多长一段时间。
    pub range: Range,
    /// 允许 Agent 通过 MCP 读取。
    pub agent: bool,
    pub place: Option<Place>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            look: Look::System,
            motion: true,
            range: Range::Month,
            agent: true,
            place: None,
        }
    }
}

impl Global for Settings {}

fn file() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("Klio\\settings.json"))
}

impl Settings {
    /// 没有存过或文件坏了时用默认值，不打扰用户。
    pub fn load() -> Self {
        file().map_or_else(Self::default, |path| Self::read(&path))
    }

    fn read(path: &Path) -> Self {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        serde_json::from_str(&text).unwrap_or_default()
    }

    /// 先写到旁边再换过去，中途断电也不会留下半个文件。
    fn write(&self, path: &Path) -> std::io::Result<()> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let draft = path.with_extension("tmp");
        std::fs::write(&draft, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(draft, path)
    }

    pub fn get(cx: &App) -> &Self {
        cx.global()
    }

    /// 关窗口时记下位置，下次还在原处打开。存不下也不妨碍关闭。
    pub fn remember_place(window: &Window, cx: &mut App) {
        let place = Place::of(window);
        let _ = Self::change(cx, |s| s.place = Some(place));
    }

    /// 修改并立即存下。返回没能存下的原因。
    pub fn change(cx: &mut App, change: impl FnOnce(&mut Self)) -> Result<(), String> {
        let settings = cx.global_mut::<Self>();
        let before = settings.clone();
        change(settings);
        if *settings == before {
            return Ok(());
        }
        let settings = settings.clone();
        // 测试只改内存里的，不碰用户的文件。
        if cfg!(test) {
            return Ok(());
        }
        let path = file().ok_or("找不到存放设置的文件夹")?;
        settings
            .write(&path)
            .map_err(|err| format!("设置没能存下来：{err}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_a_round_trip_and_bad_files() {
        let folder = std::env::temp_dir().join(format!("klio-settings-{}", std::process::id()));
        let path = folder.join("Klio\\settings.json");
        assert_eq!(Settings::read(&path), Settings::default());
        let settings = Settings {
            look: Look::Dark,
            range: Range::Week,
            agent: false,
            place: Some(Place {
                x: -8.,
                y: 20.5,
                width: 1280.,
                height: 820.,
                maximized: true,
            }),
            ..Settings::default()
        };
        settings.write(&path).unwrap();
        settings.write(&path).unwrap();
        assert_eq!(Settings::read(&path), settings);
        // 旧版本存的文件缺几项，新版本多几项，都照样能读。
        std::fs::write(&path, r#"{"look":"light","later":1}"#).unwrap();
        let read = Settings::read(&path);
        assert_eq!((read.look, read.agent), (Look::Light, true));
        std::fs::write(&path, "{").unwrap();
        assert_eq!(Settings::read(&path), Settings::default());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
