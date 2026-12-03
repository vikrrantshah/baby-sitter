mod gh;
mod icons;
mod model;
mod models;
mod notifications;
mod setup;
mod sitter;
mod store;
mod theme;
mod ui;
mod update;

use gpui_kit::*;
use sitter::{Registry, RepoLocks};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

actions!(
    baby_sitter,
    [
        Quit,
        OpenSettings,
        CheckForUpdates,
        Hide,
        HideOthers,
        ShowAll,
        Refresh,
        Find,
        Minimize,
        Zoom
    ]
);

fn alert(message: &str) {
    let _ = std::process::Command::new("/usr/bin/osascript")
        .args([
            "-e",
            "on run argv",
            "-e",
            "display alert (item 1 of argv) as warning",
            "-e",
            "end run",
            message,
        ])
        .status();
}

fn main() {
    if let Err(error) = run() {
        alert(&format!("baby-sitter could not start: {error:#}"));
    }
}

fn run() -> anyhow::Result<()> {
    let data = store::data_dir()?;
    let Some(_instance_lock) = store::lock_instance(&data)? else {
        alert("baby-sitter is already running");
        return Ok(());
    };
    let config = store::load(&data)?;
    let registry: Registry = Arc::new(Mutex::new(BTreeMap::new()));
    let locks: RepoLocks = Arc::new(Mutex::new(BTreeMap::new()));
    let signal_registry = registry.clone();
    let mut signals =
        signal_hook::iterator::Signals::new([libc::SIGINT, libc::SIGTERM, libc::SIGHUP])?;
    std::thread::spawn(move || {
        if signals.forever().next().is_some() {
            sitter::terminate_all(&signal_registry);
            std::process::exit(0);
        }
    });
    let env = gh::ChildEnv::new();
    application()
        .with_assets(icons::FilledAssets)
        .run(move |cx| {
            init(cx);
            theme::install(cx);
            set_dock_icon();
            let quit_registry = registry.clone();
            cx.on_app_quit(move |_| {
                sitter::terminate_all(&quit_registry);
                async {}
            })
            .detach();
            cx.on_window_closed(|cx, _| cx.quit()).detach();
            cx.on_action(|_: &Quit, cx| cx.quit());
            cx.on_action(|_: &Hide, cx| cx.hide());
            cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
            cx.on_action(|_: &ShowAll, cx| cx.unhide_other_apps());
            cx.bind_keys([
                KeyBinding::new("cmd-q", Quit, None),
                KeyBinding::new("cmd-,", OpenSettings, None),
                KeyBinding::new("cmd-h", Hide, None),
                KeyBinding::new("alt-cmd-h", HideOthers, None),
                KeyBinding::new("cmd-r", Refresh, None),
                KeyBinding::new("cmd-f", Find, None),
                KeyBinding::new("cmd-m", Minimize, None),
            ]);
            cx.set_menus([
                Menu {
                    name: "Baby Sitter".into(),
                    items: vec![
                        MenuItem::action("Settings…", OpenSettings),
                        MenuItem::action("Check for Updates…", CheckForUpdates),
                        MenuItem::separator(),
                        MenuItem::action("Hide Baby Sitter", Hide),
                        MenuItem::action("Hide Others", HideOthers),
                        MenuItem::action("Show All", ShowAll),
                        MenuItem::separator(),
                        MenuItem::action("Quit Baby Sitter", Quit),
                    ],
                    disabled: false,
                },
                Menu {
                    name: "Edit".into(),
                    items: vec![
                        MenuItem::action("Undo", component::input::Undo),
                        MenuItem::action("Redo", component::input::Redo),
                        MenuItem::separator(),
                        MenuItem::action("Cut", component::input::Cut),
                        MenuItem::action("Copy", component::input::Copy),
                        MenuItem::action("Paste", component::input::Paste),
                        MenuItem::action("Select All", component::input::SelectAll),
                        MenuItem::separator(),
                        MenuItem::action("Find…", Find),
                    ],
                    disabled: false,
                },
                Menu {
                    name: "View".into(),
                    items: vec![MenuItem::action("Refresh", Refresh)],
                    disabled: false,
                },
                Menu {
                    name: "Window".into(),
                    items: vec![
                        MenuItem::action("Minimize", Minimize),
                        MenuItem::action("Zoom", Zoom),
                    ],
                    disabled: false,
                },
            ]);
            let bounds = Bounds::centered(None, size(px(1080.0), px(760.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(760.0), px(480.0))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Baby Sitter".into()),
                    appears_transparent: true,
                    traffic_light_position: Some(point(px(16.0), px(18.0))),
                }),
                ..Default::default()
            };
            let (window, view) = open_window(options, cx, move |window, cx| {
                cx.new(|cx| ui::AppView::new(data, config, env, registry, locks, window, cx))
            })
            .expect("open baby-sitter window");
            let view = view.downgrade();
            let settings_view = view.clone();
            cx.on_action(move |_: &OpenSettings, cx| {
                let _ = settings_view.update(cx, |view, cx| view.open_settings(cx));
            });
            let updates_view = view.clone();
            cx.on_action(move |_: &CheckForUpdates, cx| {
                let _ = updates_view.update(cx, |view, cx| {
                    view.open_settings(cx);
                    view.check_for_updates(cx);
                });
            });
            // A key action arrives while its window is mid-update, so `window.update` fails
            // until that update ends. `defer` runs the window work after it.
            let with_view = move |cx: &mut App,
                                  f: fn(
                &mut ui::AppView,
                &mut Window,
                &mut Context<ui::AppView>,
            )| {
                let view = view.clone();
                cx.defer(move |cx| {
                    let _ = window.update(cx, |_, window, cx| {
                        let _ = view.update(cx, |view, cx| f(view, window, cx));
                    });
                });
            };
            let find = with_view.clone();
            cx.on_action(move |_: &Find, cx| find(cx, ui::AppView::focus_search));
            let refresh = with_view.clone();
            cx.on_action(move |_: &Refresh, cx| {
                refresh(cx, |view, window, cx| {
                    view.refresh(window, cx);
                    cx.notify();
                })
            });
            let minimize = with_view.clone();
            cx.on_action(move |_: &Minimize, cx| {
                minimize(cx, |_, window, _| window.minimize_window())
            });
            cx.on_action(move |_: &Zoom, cx| with_view(cx, |_, window, _| window.zoom_window()));
            notifications::init();
            cx.activate(true);
        });
    Ok(())
}

/// Sets the Dock and app switcher icon when the binary runs outside the app bundle,
/// such as from `cargo run`. The bundle gets the same icon from its Info.plist.
#[cfg(target_os = "macos")]
fn set_dock_icon() {
    use objc2::{AllocAnyThread, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::NSData;
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let data = NSData::with_bytes(include_bytes!("../assets/icon.svg"));
    let Some(image) = NSImage::initWithData(NSImage::alloc(), &data) else {
        return;
    };
    // SAFETY: called on the main thread with a valid image.
    unsafe { NSApplication::sharedApplication(mtm).setApplicationIconImage(Some(&image)) };
}
#[cfg(not(target_os = "macos"))]
fn set_dock_icon() {}
#[cfg(test)]
pub(crate) mod test_support {
    use std::{
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
        time::{SystemTime, UNIX_EPOCH},
    };

    /// Returns a temporary directory path no other test uses, even within the same nanosecond.
    pub(crate) fn unique_test_dir(prefix: &str) -> PathBuf {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        std::env::temp_dir().join(format!(
            "{prefix}-{}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ))
    }
}
