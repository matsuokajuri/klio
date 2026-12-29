#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[macro_use]
extern crate klio_core;

mod app;
mod autopsy;
mod crash;
mod data;
mod mcp;
mod motion;
mod settings;
mod theme;
mod view;

#[cfg(test)]
mod tests;

use std::sync::OnceLock;

use gpui::{
    App, AppContext as _, Bounds, KeyBinding, TaskExt as _, TitlebarOptions,
    WindowBackgroundAppearance, WindowBounds, WindowOptions, px, size,
};

use app::*;
use klio_core::dump::admin;
use klio_core::{Origin, lang};
use settings::Settings;

/// 云母材质从 Windows 11 22H2 起才有公开接口，更早的系统用纯色背景。
pub fn has_mica() -> bool {
    static MICA: OnceLock<bool> = OnceLock::new();
    *MICA.get_or_init(|| windows_version::OsVersion::current().build >= 22621)
}

/// 组件库和快捷键。测试也从这里开始，保证测的是真正的按键。
fn init(cx: &mut App) {
    gpui_component::init(cx);
    // 测试不受这台电脑上的设置影响。语言是整个程序共用的，各个测试又同时在跑，
    // 所以固定用一种，免得改设置的测试把别的测试也换成系统的语言。
    cx.set_global(if cfg!(test) {
        Settings {
            language: Some("zh-CN".into()),
            ..Settings::default()
        }
    } else {
        Settings::load()
    });
    if !cfg!(test) {
        lang::set(Settings::get(cx).lang());
    }
    theme::follow_language(cx);
    let (scope, in_search) = (Some("Klio"), Some("Klio > Input"));
    cx.bind_keys([
        KeyBinding::new("ctrl-f", FocusSearch, scope),
        KeyBinding::new("escape", Dismiss, scope),
        KeyBinding::new("down", SelectNext, scope),
        KeyBinding::new("up", SelectPrev, scope),
        // 输入框自己也用这几个键，这里要盖过它：搜索时可以直接上下挑选结果。
        KeyBinding::new("escape", Dismiss, in_search),
        KeyBinding::new("down", SelectNext, in_search),
        KeyBinding::new("up", SelectPrev, in_search),
        KeyBinding::new("ctrl-1", ShowIssues, scope),
        KeyBinding::new("ctrl-2", ShowRecords, scope),
        KeyBinding::new("ctrl-o", OpenFile, scope),
        KeyBinding::new("ctrl-c", Copy, scope),
        KeyBinding::new("f5", Reload, scope),
        KeyBinding::new("ctrl-,", OpenSettings, scope),
    ]);
}

fn main() {
    let arguments: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    match arguments.first().map(String::as_str) {
        Some(mcp::FLAG) => {
            crash::watch("mcp");
            return mcp::run();
        }
        // 出错时对方会收到管道关闭，这里没有窗口可以显示。
        // 也不留出错记录：这个进程有管理员权限，不该往用户的文件夹里写东西。
        Some(admin::FLAG) => return drop(admin::serve(&arguments[1..])),
        _ => crash::watch("window"),
    }
    // “打开方式”和命令行都会把文件路径作为第一个参数传进来。
    let path = std::env::args_os()
        .nth(1)
        .map(|path| std::path::absolute(&path).unwrap_or_else(|_| path.into()));
    let app = gpui_platform::application().with_assets(gpui_kit_assets::AllAssets);
    app.run(|cx: &mut App| {
        init(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let place = Settings::get(cx).place.and_then(|place| place.restore(cx));
        let (bounds, display_id) = match place {
            Some((bounds, display)) => (bounds, Some(display)),
            None => {
                let bounds = Bounds::centered(None, size(px(1280.), px(820.)), cx);
                (WindowBounds::Windowed(bounds), None)
            }
        };
        let options = WindowOptions {
            window_bounds: Some(bounds),
            display_id,
            window_min_size: Some(size(px(960.), px(600.))),
            titlebar: Some(TitlebarOptions {
                title: Some("Klio".into()),
                appears_transparent: true,
                traffic_light_position: None,
            }),
            window_background: if has_mica() {
                WindowBackgroundAppearance::MicaBackdrop
            } else {
                WindowBackgroundAppearance::Opaque
            },
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            window.on_window_should_close(cx, |window, cx| {
                Settings::remember_place(window, cx);
                true
            });
            let view = cx.new(|cx| {
                let mut klio = Klio::new(window, cx);
                match path {
                    Some(path) if autopsy::is_dump(&path) => {
                        // 转储只占阅读区，旁边照常是本机的日志。
                        klio.open(Origin::Local, window, cx);
                        klio.open_dump(&path, cx);
                    }
                    Some(path) => klio.open(Origin::File(path.into()), window, cx),
                    None => klio.open(Origin::Local, window, cx),
                }
                // 这个设置没有通用的变更通知，所以在切回窗口时再看一次。
                theme::follow_motion_setting(cx);
                cx.observe_window_activation(window, |_, _, cx| {
                    theme::follow_motion_setting(cx);
                })
                .detach();
                klio
            });
            cx.new(|cx| gpui_component::Root::new(view, window, cx))
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
