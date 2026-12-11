#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod clip_popup;
mod clip_preview;
mod decoder;
mod explorer;
mod i18n;
mod native;
mod overlay;
mod registry;
mod settings;

use explorer::Launch;
use native::{Native, OpenPanel};
use std::{
    collections::HashMap,
    ffi::OsString,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
};
use tauri::{
    AppHandle, Emitter, Manager, RunEvent, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowEvent,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_dialog::DialogExt;
use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};

#[derive(Default)]
struct DecodeWindows {
    next: AtomicU64,
    paths: Mutex<HashMap<String, PathBuf>>,
}

fn main() {
    let launch = explorer::parse_launch(std::env::args_os().skip(1));
    let menu_action = match launch {
        Launch::InstallMenu => Some(true),
        Launch::RemoveMenu => Some(false),
        _ => None,
    };
    if let Some(enabled) = menu_action {
        if let Err(error) = explorer::set_enabled(enabled) {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }

    let application = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
            let launch = explorer::parse_launch(args.into_iter().skip(1).map(OsString::from));
            let directory = PathBuf::from(cwd);
            on_main(app, move |app| handle_launch(app, launch, &directory));
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .manage(DecodeWindows::default())
        .manage(clip_preview::ClipPreviews::default())
        .setup(move |app| {
            let handle = app.handle().clone();
            let settings_path = app.path().app_config_dir()?.join("settings.json");
            let native = Native::start(settings_path, move |panel| match panel {
                OpenPanel::Editor => on_main(&handle, show_editor),
                OpenPanel::WindowList => on_main(&handle, show_window_list),
                OpenPanel::Clipboard => clip_preview::open(&handle),
            })?;
            app.manage(native);
            build_tray(app.handle())?;
            if let Err(error) = explorer::refresh_menu_label() {
                eprintln!("{error}");
            }
            handle_launch(app.handle(), launch, &std::env::current_dir()?)
                .unwrap_or_else(|error| show_error(&error.to_string()));
            Ok(())
        })
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { api, .. } if window.label() == "main" => {
                api.prevent_close();
                let _ = window.hide();
            }
            WindowEvent::Destroyed if window.label().starts_with("decode-") => {
                if let Ok(mut paths) = window.state::<DecodeWindows>().paths.lock() {
                    paths.remove(window.label());
                }
            }
            WindowEvent::Destroyed if window.label().starts_with(clip_preview::WINDOW_PREFIX) => {
                window
                    .state::<clip_preview::ClipPreviews>()
                    .remove(window.label());
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            i18n::ui_language,
            i18n::language_preference,
            set_language_preference,
            get_settings,
            save_settings,
            get_editor,
            set_window_title,
            get_window_groups,
            select_marked_window,
            select_marked_group,
            get_menu_status,
            set_menu_enabled,
            pick_item,
            get_decode_preview,
            clip_preview::get_clip_preview,
            copy_name,
            rename_item,
        ])
        .build(tauri::generate_context!());

    match application {
        Ok(app) => app.run(|_, event| {
            if let RunEvent::ExitRequested {
                code: None, api, ..
            } = event
            {
                api.prevent_exit();
            }
        }),
        Err(error) => {
            show_error(&error.to_string());
            std::process::exit(1);
        }
    }
}

fn on_main(app: &AppHandle, action: impl FnOnce(&AppHandle) -> tauri::Result<()> + Send + 'static) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Err(error) = action(&handle) {
            show_error(&error.to_string());
        }
    });
}

fn handle_launch(app: &AppHandle, launch: Launch, directory: &Path) -> tauri::Result<()> {
    match launch {
        Launch::Settings => show_settings(app),
        Launch::Decode(path) => open_decode(app, directory.join(path)),
        _ => Ok(()),
    }
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let settings = MenuItem::with_id(
        app,
        "settings",
        crate::i18n::t("打开微械匣", "Open Toolniblet"),
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(
        app,
        "quit",
        crate::i18n::t("退出", "Quit"),
        true,
        None::<&str>,
    )?;
    let menu = Menu::with_items(app, &[&settings, &quit])?;
    let mut tray = TrayIconBuilder::with_id("toolniblet")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip(crate::i18n::t("Toolniblet 微械匣", "Toolniblet"))
        .on_menu_event(|app, event| match event.id().as_ref() {
            "settings" => on_main(app, show_settings),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                on_main(tray.app_handle(), show_settings);
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

fn show_settings(app: &AppHandle) -> tauri::Result<()> {
    let window = match app.get_webview_window("main") {
        Some(window) => window,
        None => builder(
            app,
            "main",
            crate::i18n::t("Toolniblet 微械匣", "Toolniblet"),
            "main",
        )
        .inner_size(1060.0, 675.0)
        .min_inner_size(700.0, 540.0)
        .build()?,
    };
    window.show()?;
    window.unminimize()?;
    window.set_focus()
}

fn show_editor(app: &AppHandle) -> tauri::Result<()> {
    let window = if let Some(window) = app.get_webview_window("title-editor") {
        window.emit("title-target-changed", ())?;
        window
    } else {
        builder(
            app,
            "title-editor",
            crate::i18n::t("窗米酱 · 编辑窗口标题", "WinNymio · Edit window title"),
            "editor",
        )
        .inner_size(480.0, 340.0)
        .min_inner_size(400.0, 325.0)
        .always_on_top(true)
        .build()?
    };
    window.show()?;
    window.unminimize()?;
    window.set_focus()
}

fn show_window_list(app: &AppHandle) -> tauri::Result<()> {
    let window = if let Some(window) = app.get_webview_window("window-list") {
        window.emit("window-list-opened", ())?;
        window
    } else {
        builder(
            app,
            "window-list",
            crate::i18n::t("窗米酱 · 已标记窗口", "WinNymio · Marked windows"),
            "window-list",
        )
        .inner_size(540.0, 490.0)
        .min_inner_size(395.0, 330.0)
        .always_on_top(true)
        .build()?
    };
    window.show()?;
    window.unminimize()?;
    window.set_focus()
}

fn open_decode(app: &AppHandle, path: PathBuf) -> tauri::Result<()> {
    let sessions = app.state::<DecodeWindows>();
    let label = format!("decode-{}", sessions.next.fetch_add(1, Ordering::Relaxed));
    if let Ok(mut paths) = sessions.paths.lock() {
        paths.insert(label.clone(), path);
    }
    let result = builder(
        app,
        &label,
        crate::i18n::t("名码复原 · 恢复文件名", "NameDecodex · Recover filename"),
        "decode",
    )
    .inner_size(650.0, 625.0)
    .min_inner_size(455.0, 490.0)
    .build();
    match result {
        Ok(window) => {
            window.show()?;
            window.set_focus()
        }
        Err(error) => {
            if let Ok(mut paths) = sessions.paths.lock() {
                paths.remove(&label);
            }
            Err(error)
        }
    }
}

fn builder<'a>(
    app: &'a AppHandle,
    label: &str,
    caption: &str,
    view: &str,
) -> WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
    WebviewWindowBuilder::new(
        app,
        label,
        WebviewUrl::App(format!("index.html?view={view}").into()),
    )
    .title(caption)
    .center()
    .visible(false)
}

fn show_error(error: &str) {
    let message: Vec<u16> = error.encode_utf16().chain([0]).collect();
    let title = registry::wide(i18n::t("Toolniblet 微械匣", "Toolniblet"));
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            message.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        )
    };
}

#[tauri::command]
fn set_language_preference(window: WebviewWindow, language: String) -> Result<(), String> {
    require_window(&window, "main")?;
    i18n::save_preference(&language)
}

#[tauri::command]
async fn get_settings(window: WebviewWindow) -> Result<settings::SettingsView, String> {
    window.state::<Native>().settings()
}

#[tauri::command]
async fn save_settings(
    window: WebviewWindow,
    settings: settings::Settings,
) -> Result<settings::SettingsView, String> {
    require_window(&window, "main")?;
    window.state::<Native>().save_settings(settings)
}

#[tauri::command]
async fn get_editor(window: WebviewWindow) -> Result<native::Editor, String> {
    require_window(&window, "title-editor")?;
    window.state::<Native>().editor()
}

#[tauri::command]
async fn set_window_title(
    window: WebviewWindow,
    id: u64,
    title: Option<String>,
) -> Result<(), String> {
    require_window(&window, "title-editor")?;
    window.state::<Native>().set_title(id, title)
}

#[tauri::command]
async fn get_window_groups(window: WebviewWindow) -> Result<Vec<native::WindowGroup>, String> {
    require_window(&window, "window-list")?;
    window.state::<Native>().window_groups()
}

#[tauri::command]
async fn select_marked_window(window: WebviewWindow, id: u64) -> Result<(), String> {
    require_window(&window, "window-list")?;
    window.state::<Native>().select_window(id)
}

#[tauri::command]
async fn select_marked_group(window: WebviewWindow, title: String) -> Result<(), String> {
    require_window(&window, "window-list")?;
    window.state::<Native>().select_group(title)
}

#[tauri::command]
async fn get_menu_status(window: WebviewWindow) -> Result<explorer::MenuStatus, String> {
    require_window(&window, "main")?;
    explorer::status()
}

#[tauri::command]
async fn set_menu_enabled(
    window: WebviewWindow,
    enabled: bool,
) -> Result<explorer::MenuStatus, String> {
    require_window(&window, "main")?;
    explorer::set_enabled(enabled)
}

#[tauri::command]
fn pick_item(window: WebviewWindow, directory: bool) -> Result<(), String> {
    require_window(&window, "main")?;
    let handle = window.app_handle().clone();
    let dialog = handle
        .dialog()
        .file()
        .set_parent(&window)
        .set_title(if directory {
            crate::i18n::t("选择文件夹", "Choose folder")
        } else {
            crate::i18n::t("选择文件", "Choose file")
        });
    let open = move |item: Option<tauri_plugin_dialog::FilePath>| {
        if let Some(item) = item {
            match item.into_path() {
                Ok(path) => on_main(&handle, move |app| open_decode(app, path)),
                Err(error) => show_error(&error.to_string()),
            }
        }
    };
    if directory {
        dialog.pick_folder(open);
    } else {
        dialog.pick_file(open);
    }
    Ok(())
}

#[tauri::command]
async fn get_decode_preview(window: WebviewWindow) -> Result<decoder::Preview, String> {
    let path = window
        .state::<DecodeWindows>()
        .paths
        .lock()
        .map_err(|error| error.to_string())?
        .get(window.label())
        .cloned()
        .ok_or(crate::i18n::t(
            "选中的项目已不可用。",
            "The selected item is no longer available.",
        ))?;
    decoder::preview(&path)
}

#[tauri::command]
async fn copy_name(window: WebviewWindow, name: String) -> Result<(), String> {
    if !window.label().starts_with("decode-") {
        return Err(crate::i18n::t(
            "当前窗口无法复制文件名。",
            "This window cannot copy filenames.",
        )
        .into());
    }
    window
        .clipboard()
        .write_text(name)
        .map_err(|error| error.to_string())
}

#[tauri::command]
async fn rename_item(window: WebviewWindow, name: String) -> Result<String, String> {
    let sessions = window.state::<DecodeWindows>();
    let mut paths = sessions.paths.lock().map_err(|error| error.to_string())?;
    let path = paths.get(window.label()).ok_or(crate::i18n::t(
        "选中的项目已不可用。",
        "The selected item is no longer available.",
    ))?;
    decoder::rename(path, &name)?;
    paths.remove(window.label());
    Ok(name)
}

fn require_window(window: &WebviewWindow, label: &str) -> Result<(), String> {
    if window.label() == label {
        Ok(())
    } else {
        Err(crate::i18n::t(
            "当前窗口无法执行此操作。",
            "This action is unavailable in this window.",
        )
        .into())
    }
}
