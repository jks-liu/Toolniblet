use crate::{
    clip_popup::{self, ClipPopup},
    overlay::{self, Overlay},
    settings::{self, Binding, Settings, SettingsView},
};
use serde::Serialize;
use std::{cell::Cell, collections::BTreeMap, io, path::PathBuf, ptr, sync::mpsc, thread};
use windows_sys::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM},
        Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
            HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext},
            Input::KeyboardAndMouse::{MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey},
            WindowsAndMessaging::*,
        },
    },
    w,
};

const HOST_CLASS: *const u16 = w!("Toolniblet.Shortcuts");
const WM_REQUEST: u32 = WM_APP + 1;
const WM_TARGET_DESTROYED: u32 = WM_APP + 2;
const REFRESH_TIMER: usize = 1;

thread_local! { static EVENT_HOST: Cell<HWND> = const { Cell::new(ptr::null_mut()) }; }

type Request = Box<dyn FnOnce(&mut Runtime) + Send>;

pub struct Native {
    host: usize,
    requests: mpsc::Sender<Request>,
}

pub enum OpenPanel {
    Editor,
    WindowList,
    Clipboard,
}

impl Native {
    pub fn start(
        settings_path: PathBuf,
        open: impl Fn(OpenPanel) + Send + 'static,
    ) -> Result<Self, String> {
        let (requests, receiver) = mpsc::channel();
        let (ready, initialized) = mpsc::sync_channel(1);
        thread::Builder::new()
            .name("toolniblet-win32".into())
            .spawn(move || run(settings_path, receiver, ready, open))
            .map_err(|error| error.to_string())?;
        let host = initialized.recv().map_err(|error| error.to_string())??;
        Ok(Self { host, requests })
    }

    fn request<T: Send + 'static>(
        &self,
        request: impl FnOnce(&mut Runtime) -> T + Send + 'static,
    ) -> Result<T, String> {
        let (answer, receiver) = mpsc::sync_channel(1);
        let offline = crate::i18n::t(
            "Windows 快捷键服务不可用。",
            "The Windows shortcut service is unavailable.",
        );
        self.requests
            .send(Box::new(move |runtime| {
                let _ = answer.send(request(runtime));
            }))
            .map_err(|_| offline.to_string())?;
        if unsafe { PostMessageW(self.host as HWND, WM_REQUEST, 0, 0) } == 0 {
            return Err(offline.into());
        }
        receiver
            .recv_timeout(std::time::Duration::from_secs(5))
            .map_err(|_| offline.into())
    }

    pub fn settings(&self) -> Result<SettingsView, String> {
        self.request(|runtime| runtime.view.clone())
    }

    pub fn save_settings(&self, settings: Settings) -> Result<SettingsView, String> {
        self.request(move |runtime| runtime.save(settings))?
    }

    pub fn editor(&self) -> Result<Editor, String> {
        self.request(|runtime| runtime.editor())?
    }

    pub fn set_title(&self, id: u64, title: Option<String>) -> Result<(), String> {
        self.request(move |runtime| runtime.set_title(id, title))?
    }

    pub fn window_groups(&self) -> Result<Vec<WindowGroup>, String> {
        self.request(|runtime| runtime.window_groups())
    }

    pub fn select_window(&self, id: u64) -> Result<(), String> {
        self.request(move |runtime| runtime.select_window(id))?
    }

    pub fn select_group(&self, title: String) -> Result<(), String> {
        self.request(move |runtime| runtime.select_group(&title))?
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Target {
    hwnd: HWND,
    process: u32,
    thread: u32,
}

impl Target {
    fn foreground() -> Option<Self> {
        let hwnd = unsafe { GetForegroundWindow() };
        let target = Self::new(hwnd)?;
        if target.process == std::process::id()
            || !visible(hwnd)
            || hwnd == unsafe { GetShellWindow() }
            || hwnd == unsafe { GetDesktopWindow() }
        {
            return None;
        }
        let mut class = [0; 80];
        let len = unsafe { GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32) }.max(0);
        if matches!(
            String::from_utf16_lossy(&class[..len as usize]).as_str(),
            "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Progman" | "WorkerW"
        ) {
            return None;
        }
        Some(target)
    }

    fn new(hwnd: HWND) -> Option<Self> {
        let mut process = 0;
        let thread = unsafe { GetWindowThreadProcessId(hwnd, &mut process) };
        (thread != 0).then_some(Self {
            hwnd,
            process,
            thread,
        })
    }

    fn exists(self) -> bool {
        Self::new(self.hwnd) == Some(self)
    }
}

struct Mark {
    id: u64,
    target: Target,
    title: String,
    wide_title: Vec<u16>,
    overlay: Overlay,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Editor {
    id: u64,
    window_title: String,
    title: Option<String>,
}

#[derive(Serialize)]
pub struct WindowGroup {
    title: String,
    windows: Vec<MarkedWindow>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MarkedWindow {
    id: u64,
    window_title: String,
    minimized: bool,
    available: bool,
}

struct Runtime {
    instance: HINSTANCE,
    host: HWND,
    file: PathBuf,
    view: SettingsView,
    registered: Vec<Binding>,
    marks: Vec<Mark>,
    draft: Option<(u64, Target)>,
    sequence: u64,
    timer: bool,
    clip_popup: Option<ClipPopup>,
}

fn run(
    file: PathBuf,
    receiver: mpsc::Receiver<Request>,
    ready: mpsc::SyncSender<Result<usize, String>>,
    open: impl Fn(OpenPanel),
) {
    let mut runtime = match Runtime::create(file) {
        Ok(runtime) => runtime,
        Err(error) => {
            let _ = ready.send(Err(error.to_string()));
            return;
        }
    };
    let host = runtime.host;
    EVENT_HOST.set(host);
    let hook = unsafe {
        SetWinEventHook(
            EVENT_OBJECT_DESTROY,
            EVENT_OBJECT_DESTROY,
            ptr::null_mut(),
            Some(target_event),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        )
    };
    if ready.send(Ok(host as usize)).is_ok() {
        let mut message = MSG::default();
        while unsafe { GetMessageW(&mut message, ptr::null_mut(), 0, 0) } > 0 {
            if message.hwnd == host {
                match message.message {
                    WM_REQUEST => {
                        for request in receiver.try_iter() {
                            request(&mut runtime);
                        }
                        continue;
                    }
                    WM_HOTKEY => {
                        if let Some(panel) = runtime.hotkey(message.wParam as i32) {
                            open(panel);
                        }
                        continue;
                    }
                    WM_CLIPBOARDUPDATE => {
                        if let Some(popup) = &mut runtime.clip_popup {
                            popup.clipboard_changed();
                        }
                        continue;
                    }
                    WM_TIMER if message.wParam == clip_popup::TIMER => {
                        if let Some(popup) = &mut runtime.clip_popup {
                            popup.tick();
                        }
                        continue;
                    }
                    WM_TIMER if message.wParam == REFRESH_TIMER => {
                        runtime.sync();
                        continue;
                    }
                    WM_TARGET_DESTROYED => {
                        runtime.destroyed(message.wParam as HWND);
                        continue;
                    }
                    _ => {}
                }
            }
            if runtime
                .clip_popup
                .as_mut()
                .is_some_and(|popup| popup.clicked(message.hwnd, message.message))
            {
                open(OpenPanel::Clipboard);
                continue;
            }
            unsafe {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
    if !hook.is_null() {
        unsafe { UnhookWinEvent(hook) };
    }
    drop(runtime);
    unsafe { DestroyWindow(host) };
}

extern "system" fn target_event(
    _: HWINEVENTHOOK,
    _: u32,
    hwnd: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    if object == OBJID_WINDOW && child == 0 && !hwnd.is_null() {
        EVENT_HOST.with(|host| unsafe {
            PostMessageW(host.get(), WM_TARGET_DESTROYED, hwnd as usize, 0)
        });
    }
}

extern "system" fn host_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

impl Runtime {
    fn create(file: PathBuf) -> io::Result<Self> {
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        let instance = unsafe { GetModuleHandleW(ptr::null()) };
        overlay::register_class(instance)?;
        let class = WNDCLASSW {
            hInstance: instance,
            lpfnWndProc: Some(host_proc),
            lpszClassName: HOST_CLASS,
            ..Default::default()
        };
        if unsafe { RegisterClassW(&class) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let host = unsafe {
            CreateWindowExW(
                0,
                HOST_CLASS,
                w!(""),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                ptr::null_mut(),
                instance,
                ptr::null(),
            )
        };
        if host.is_null() {
            return Err(io::Error::last_os_error());
        }

        let (settings, storage_error) = settings::load(&file);
        let mut registered = Vec::new();
        let mut register = |shortcut: &settings::Shortcut| {
            let binding = shortcut.binding()?;
            register_shortcut(host, binding)?;
            registered.push(binding);
            Ok::<_, String>(())
        };
        let edit_error = register(&settings.edit_shortcut).err();
        let group_error = register(&settings.group_shortcut).err();
        let list_error = register(&settings.list_shortcut).err();
        let clip_error = register(&settings.clip_shortcut).err();
        let clip_popup = match ClipPopup::new(instance, host) {
            Ok(popup) => Some(popup),
            Err(error) => {
                eprintln!("Could not initialize the clipboard popup: {error}");
                None
            }
        };
        Ok(Self {
            instance,
            host,
            file,
            view: SettingsView {
                settings,
                edit_error,
                group_error,
                list_error,
                clip_error,
                storage_error,
            },
            registered,
            marks: Vec::new(),
            draft: None,
            sequence: 0,
            timer: false,
            clip_popup,
        })
    }

    fn save(&mut self, settings: Settings) -> Result<SettingsView, String> {
        let desired = settings.bindings()?;
        let mut added = Vec::new();
        let preparation = (|| {
            for (binding, action) in desired.into_iter().zip([
                "Edit title",
                "Bring group forward",
                "Open window list",
                "Render clipboard",
            ]) {
                if self.registered.contains(&binding) {
                    continue;
                }
                register_shortcut(self.host, binding)
                    .map_err(|error| format!("{action}: {error}"))?;
                added.push(binding);
            }
            settings::save(&self.file, &settings)
        })();
        if let Err(error) = preparation {
            for binding in added {
                unregister_shortcut(self.host, binding);
            }
            return Err(error);
        }
        for &binding in &self.registered {
            if !desired.contains(&binding) {
                unregister_shortcut(self.host, binding);
            }
        }
        self.registered = desired.to_vec();
        self.view = SettingsView {
            settings,
            edit_error: None,
            group_error: None,
            list_error: None,
            clip_error: None,
            storage_error: None,
        };
        self.sync();
        Ok(self.view.clone())
    }

    fn hotkey(&mut self, id: i32) -> Option<OpenPanel> {
        let binding = *self.registered.iter().find(|binding| binding.id() == id)?;
        if self.view.settings.clip_shortcut.binding().ok() == Some(binding) {
            if let Some(popup) = &mut self.clip_popup {
                popup.hide();
            }
            return Some(OpenPanel::Clipboard);
        }
        if self.view.settings.list_shortcut.binding().ok() == Some(binding) {
            return Some(OpenPanel::WindowList);
        }
        let target = Target::foreground()?;
        if self.view.settings.edit_shortcut.binding().ok() == Some(binding) {
            self.sequence += 1;
            self.draft = Some((self.sequence, target));
            return Some(OpenPanel::Editor);
        }
        if self.view.settings.group_shortcut.binding().ok() == Some(binding) {
            self.bring_group_forward(target);
        }
        None
    }

    fn editor(&self) -> Result<Editor, String> {
        let (id, target) =
            self.draft
                .filter(|(_, target)| target.exists())
                .ok_or(crate::i18n::t(
                    "选中的窗口已关闭。",
                    "The selected window is no longer open.",
                ))?;
        Ok(Editor {
            id,
            window_title: window_title(target.hwnd),
            title: self
                .marks
                .iter()
                .find(|mark| mark.target == target)
                .map(|mark| mark.title.clone()),
        })
    }

    fn set_title(&mut self, id: u64, title: Option<String>) -> Result<(), String> {
        let (_, target) = self
            .draft
            .filter(|(current, target)| *current == id && target.exists())
            .ok_or(crate::i18n::t(
                "选中的窗口已更改或关闭。",
                "The selected window changed or is no longer open.",
            ))?;
        let index = self.marks.iter().position(|mark| mark.target == target);
        if let Some(title) = title {
            let title = title.trim().to_string();
            if title.is_empty() || title.chars().count() > 80 || title.chars().any(char::is_control)
            {
                return Err(crate::i18n::t(
                    "请输入 1 至 80 个字符的单行标题。",
                    "Enter a title with 1–80 characters on one line.",
                )
                .into());
            }
            let wide_title = title.encode_utf16().collect();
            if let Some(index) = index {
                self.marks[index].title = title;
                self.marks[index].wide_title = wide_title;
            } else {
                let overlay =
                    Overlay::new(self.instance, target.hwnd).map_err(|error| error.to_string())?;
                self.marks.push(Mark {
                    id,
                    target,
                    title,
                    wide_title,
                    overlay,
                });
            }
        } else if let Some(index) = index {
            self.marks.remove(index);
        }
        self.draft = None;
        self.sync();
        unsafe { SetForegroundWindow(target.hwnd) };
        Ok(())
    }

    fn window_groups(&self) -> Vec<WindowGroup> {
        let mut groups: BTreeMap<&str, Vec<MarkedWindow>> = BTreeMap::new();
        for mark in self.marks.iter().filter(|mark| mark.target.exists()) {
            groups.entry(&mark.title).or_default().push(MarkedWindow {
                id: mark.id,
                window_title: window_title(mark.target.hwnd),
                minimized: unsafe { IsIconic(mark.target.hwnd) } != 0,
                available: visible(mark.target.hwnd),
            });
        }
        groups
            .into_iter()
            .map(|(title, windows)| WindowGroup {
                title: title.into(),
                windows,
            })
            .collect()
    }

    fn select_window(&self, id: u64) -> Result<(), String> {
        let target = self
            .marks
            .iter()
            .find(|mark| mark.id == id)
            .map(|mark| mark.target)
            .filter(|target| can_activate(*target))
            .ok_or(crate::i18n::t(
                "选中的窗口已不可用。",
                "The selected window is no longer available.",
            ))?;
        activate(target)
    }

    fn select_group(&mut self, title: &str) -> Result<(), String> {
        let target = self
            .marks
            .iter()
            .filter(|mark| mark.title == title && can_activate(mark.target))
            .map(|mark| mark.target)
            .min_by_key(|target| unsafe { IsIconic(target.hwnd) } != 0)
            .ok_or(crate::i18n::t(
                "此组没有可用窗口。",
                "This group has no available windows.",
            ))?;
        self.bring_group_forward(target);
        activate(target)
    }

    fn bring_group_forward(&mut self, source: Target) {
        let Some(title) = self
            .marks
            .iter()
            .find(|mark| mark.target == source)
            .map(|mark| &mark.title)
        else {
            return;
        };
        for mark in self
            .marks
            .iter()
            .rev()
            .filter(|mark| mark.target != source && &mark.title == title)
        {
            let target = mark.target;
            if !target.exists() || !visible(target.hwnd) {
                continue;
            }
            unsafe {
                if IsIconic(target.hwnd) != 0 {
                    ShowWindowAsync(target.hwnd, SW_SHOWNOACTIVATE);
                }
                SetWindowPos(
                    target.hwnd,
                    HWND_TOP,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_ASYNCWINDOWPOS,
                );
            }
        }
        unsafe {
            SetWindowPos(
                source.hwnd,
                HWND_TOP,
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_ASYNCWINDOWPOS,
            );
        }
        self.sync();
    }

    fn destroyed(&mut self, hwnd: HWND) {
        self.marks.retain(|mark| mark.target.hwnd != hwnd);
        if self.draft.is_some_and(|(_, target)| target.hwnd == hwnd) {
            self.draft = None;
        }
        self.update_timer();
    }

    fn sync(&mut self) {
        self.marks.retain(|mark| mark.target.exists());
        let mut cursor = POINT::default();
        let cursor =
            (!self.marks.is_empty() && unsafe { GetCursorPos(&mut cursor) } != 0).then_some(cursor);
        for mark in &mut self.marks {
            let hwnd = mark.target.hwnd;
            if visible(hwnd) && unsafe { IsIconic(hwnd) } == 0 {
                mark.overlay
                    .sync(hwnd, &mark.wide_title, &self.view.settings, cursor);
            } else {
                mark.overlay.hide();
            }
        }
        self.update_timer();
    }

    fn update_timer(&mut self) {
        if self.marks.is_empty() && self.timer {
            unsafe { KillTimer(self.host, REFRESH_TIMER) };
            self.timer = false;
        } else if !self.marks.is_empty() && !self.timer {
            self.timer = unsafe { SetTimer(self.host, REFRESH_TIMER, 64, None) } != 0;
        }
    }
}

fn window_title(hwnd: HWND) -> String {
    let mut name = [0u16; 512];
    let length = unsafe { GetWindowTextW(hwnd, name.as_mut_ptr(), name.len() as i32) }.max(0);
    String::from_utf16_lossy(&name[..length as usize])
}

fn can_activate(target: Target) -> bool {
    target.exists() && visible(target.hwnd)
}

fn activate(target: Target) -> Result<(), String> {
    let accepted = unsafe {
        let restoring = IsIconic(target.hwnd) != 0 && ShowWindowAsync(target.hwnd, SW_RESTORE) != 0;
        SetForegroundWindow(target.hwnd) != 0 || restoring
    };
    if accepted {
        Ok(())
    } else {
        Err(crate::i18n::t(
            "Windows 无法激活选中的窗口。",
            "Windows could not activate the selected window.",
        )
        .into())
    }
}

fn visible(hwnd: HWND) -> bool {
    let mut cloaked = 0u32;
    unsafe {
        IsWindowVisible(hwnd) != 0
            && (DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED as u32,
                (&mut cloaked as *mut u32).cast(),
                size_of::<u32>() as u32,
            ) < 0
                || cloaked == 0)
    }
}

fn register_shortcut(host: HWND, binding: Binding) -> Result<(), String> {
    if unsafe {
        RegisterHotKey(
            host,
            binding.id(),
            binding.modifiers | MOD_NOREPEAT,
            binding.key,
        )
    } == 0
    {
        return Err(format!(
            "Windows could not register this shortcut ({})",
            io::Error::last_os_error()
        ));
    }
    Ok(())
}

fn unregister_shortcut(host: HWND, binding: Binding) {
    unsafe { UnregisterHotKey(host, binding.id()) };
}
