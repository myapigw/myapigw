//! MyAPIGW Desktop —— 托盘常驻的桌面端。
//!
//! **托盘是 Broker 的控制面，不是它的旁门。**
//!
//! Broker 是 launchd 托管的服务（见 `myapigw_core::service`），所以托盘显示的
//! 状态是**问 launchd 要的**，不是自己记的 —— 自己记的东西会骗人。
//! 菜单里的每个动作也是真的：启动、停止、重启、看日志、装上开机自启。
//!
//! v0：托盘 + Broker 生命周期。拦截告警与策略通知随网关核心接入后落地。

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::time::Duration;

use myapigw_core::service::{self, Paths, State};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, Wry};

/// 托盘上要动的那几样。
struct Tray {
    status: MenuItem<Wry>,
    start: MenuItem<Wry>,
    stop: MenuItem<Wry>,
    install: MenuItem<Wry>,
    paths: Paths,
    port: u16,
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let paths = Paths::for_user()?;
            let port = 8410;

            // 状态那一行：不可点，就是给人看的。
            let status = MenuItem::with_id(app, "status", "…", false, None::<&str>)?;
            let open = MenuItem::with_id(app, "open", "打开控制台", true, None::<&str>)?;
            let start = MenuItem::with_id(app, "start", "启动服务", true, None::<&str>)?;
            let stop = MenuItem::with_id(app, "stop", "停止服务", true, None::<&str>)?;
            let restart = MenuItem::with_id(app, "restart", "重启服务", true, None::<&str>)?;
            let logs = MenuItem::with_id(app, "logs", "查看日志", true, None::<&str>)?;
            let install = MenuItem::with_id(app, "install", "安装开机自启…", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
            let rule = PredefinedMenuItem::separator(app)?;

            let menu = Menu::with_items(
                app,
                &[
                    &status, &open, &rule, &start, &stop, &restart, &logs, &install, &rule, &quit,
                ],
            )?;

            let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/icon.png"))?;
            TrayIconBuilder::new()
                .icon(icon)
                .menu(&menu)
                .tooltip(format!("MyAPIGW v{}", myapigw_core::VERSION))
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "open" => open_console(app),
                    "start" => with_state(app, |state| {
                        let _ = service::start(&state.paths);
                    }),
                    "stop" => with_state(app, |state| {
                        let _ = service::stop(&state.paths);
                    }),
                    "restart" => with_state(app, |state| {
                        let _ = service::restart(&state.paths);
                    }),
                    "logs" => with_state(app, |state| {
                        // 日志在系统日志查看器里看，比在托盘菜单里读几十行强。
                        let _ = std::process::Command::new("open")
                            .arg("-a")
                            .arg("Console")
                            .arg(&state.paths.err_log)
                            .spawn();
                    }),
                    "install" => with_state(app, |state| {
                        let _ = service::install(&state.paths, state.port);
                    }),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;

            app.manage(Tray {
                status,
                start,
                stop,
                install,
                paths,
                port,
            });

            // 状态是活的：过几秒就重新问一次 launchd。
            //
            // 用一条普通的线程 —— 这件事就是「每隔几秒跑一次 launchctl」，
            // 不值得为它引一个异步运行时。
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                loop {
                    refresh(&handle);
                    std::thread::sleep(Duration::from_secs(5));
                }
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            // 关窗口不是退出 —— 这是托盘常驻的应用。
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running MyAPIGW desktop");
}

/// 把控制台窗口叫出来。
fn open_console(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// 拿托盘的状态，动它，然后刷新。
fn with_state(app: &AppHandle, action: impl FnOnce(&Tray)) {
    let state = app.state::<Tray>();
    action(&state);
    refresh(app);
}

/// 把 launchd 告诉我们的状态，写到托盘上。
fn refresh(app: &AppHandle) {
    let state = app.state::<Tray>();
    let Ok(status) = service::status(&state.paths, state.port) else {
        return;
    };

    let text = match status.state {
        State::Running => format!("● 运行中 · 127.0.0.1:{}", status.port),
        State::Stopped => {
            if status.disabled {
                "○ 已停止（开机不会自己起来）".to_string()
            } else {
                "○ 已停止".to_string()
            }
        }
        State::NotInstalled => "○ 未安装".to_string(),
    };
    let _ = state.status.set_text(text);

    // 只有在对应的时候，那几项才有意义。
    let _ = state.start.set_enabled(status.state != State::Running);
    let _ = state.stop.set_enabled(status.state == State::Running);
    let _ = state.install.set_enabled(status.state == State::NotInstalled);
}
