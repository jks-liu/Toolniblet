use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{MOD_ALT, MOD_CONTROL, MOD_SHIFT, MOD_WIN};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shortcut {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    pub key: String,
}

impl Shortcut {
    pub fn binding(&self) -> Result<Binding, String> {
        if !(self.ctrl || self.alt || self.win) {
            return Err(crate::i18n::t(
                "每个快捷键至少需要包含 Ctrl、Alt 或 Win 中的一项。",
                "Include Ctrl, Alt, or Win in each shortcut.",
            )
            .into());
        }
        let key = match self.key.as_str() {
            "F12" => {
                return Err(crate::i18n::t(
                    "Windows 保留 F12 用于调试。",
                    "Windows reserves F12 for debugging.",
                )
                .into());
            }
            "ArrowLeft" => 0x25,
            "ArrowUp" => 0x26,
            "ArrowRight" => 0x27,
            "ArrowDown" => 0x28,
            "Backspace" => 0x08,
            "Tab" => 0x09,
            "Enter" => 0x0D,
            "Escape" => 0x1B,
            "Space" => 0x20,
            "PageUp" => 0x21,
            "PageDown" => 0x22,
            "End" => 0x23,
            "Home" => 0x24,
            "Insert" => 0x2D,
            "Delete" => 0x2E,
            "NumpadMultiply" => 0x6A,
            "NumpadAdd" => 0x6B,
            "NumpadSubtract" => 0x6D,
            "NumpadDecimal" => 0x6E,
            "NumpadDivide" => 0x6F,
            "Semicolon" => 0xBA,
            "Equal" => 0xBB,
            "Comma" => 0xBC,
            "Minus" => 0xBD,
            "Period" => 0xBE,
            "Slash" => 0xBF,
            "Backquote" => 0xC0,
            "BracketLeft" => 0xDB,
            "Backslash" => 0xDC,
            "BracketRight" => 0xDD,
            "Quote" => 0xDE,
            key => match key.as_bytes() {
                [key @ (b'A'..=b'Z' | b'0'..=b'9')] => u32::from(*key),
                [b'N', b'u', b'm', b'p', b'a', b'd', digit @ b'0'..=b'9'] => {
                    0x60 + u32::from(digit - b'0')
                }
                _ => key
                    .strip_prefix('F')
                    .and_then(|number| number.parse::<u32>().ok())
                    .filter(|number| (1..=24).contains(number) && *number != 12)
                    .map(|number| 0x6F + number)
                    .ok_or(crate::i18n::t(
                        "此键无法注册为快捷键。",
                        "This key cannot be registered as a shortcut.",
                    ))?,
            },
        };
        let modifiers = (u32::from(self.ctrl) * MOD_CONTROL)
            | (u32::from(self.alt) * MOD_ALT)
            | (u32::from(self.shift) * MOD_SHIFT)
            | (u32::from(self.win) * MOD_WIN);
        Ok(Binding { key, modifiers })
    }

    fn default_key(key: &str) -> Self {
        Self {
            ctrl: true,
            alt: true,
            shift: false,
            win: false,
            key: key.into(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Binding {
    pub key: u32,
    pub modifiers: u32,
}

impl Binding {
    pub fn id(self) -> i32 {
        ((self.modifiers << 8) | self.key) as i32
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub edit_shortcut: Shortcut,
    pub group_shortcut: Shortcut,
    #[serde(default = "default_list_shortcut")]
    pub list_shortcut: Shortcut,
    #[serde(default = "default_clip_shortcut")]
    pub clip_shortcut: Shortcut,
    pub border_width: u32,
    pub rainbow: bool,
    pub color: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            edit_shortcut: Shortcut::default_key("T"),
            group_shortcut: Shortcut::default_key("G"),
            list_shortcut: default_list_shortcut(),
            clip_shortcut: default_clip_shortcut(),
            border_width: 4,
            rainbow: true,
            color: "#3B9877".into(),
        }
    }
}

fn default_list_shortcut() -> Shortcut {
    Shortcut::default_key("W")
}

fn default_clip_shortcut() -> Shortcut {
    Shortcut::default_key("M")
}

impl Settings {
    pub fn bindings(&self) -> Result<[Binding; 4], String> {
        let bindings = [
            self.edit_shortcut.binding()?,
            self.group_shortcut.binding()?,
            self.list_shortcut.binding()?,
            self.clip_shortcut.binding()?,
        ];
        if bindings
            .iter()
            .enumerate()
            .any(|(index, binding)| bindings[..index].contains(binding))
        {
            return Err(crate::i18n::t(
                "每个操作需要使用不同的快捷键。",
                "Each action must use a different shortcut.",
            )
            .into());
        }
        if !(1..=16).contains(&self.border_width) || self.rgb().is_none() {
            return Err(crate::i18n::t(
                "请输入 1 至 16 的边框宽度和六位十六进制颜色。",
                "Use a border width of 1–16 and a six-digit hexadecimal color.",
            )
            .into());
        }
        Ok(bindings)
    }

    pub fn rgb(&self) -> Option<[u8; 3]> {
        let hex = self.color.strip_prefix('#')?;
        if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        Some([
            u8::from_str_radix(&hex[..2], 16).ok()?,
            u8::from_str_radix(&hex[2..4], 16).ok()?,
            u8::from_str_radix(&hex[4..], 16).ok()?,
        ])
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    pub settings: Settings,
    pub edit_error: Option<String>,
    pub group_error: Option<String>,
    pub list_error: Option<String>,
    pub clip_error: Option<String>,
    pub storage_error: Option<String>,
}

pub fn load(path: &Path) -> (Settings, Option<String>) {
    let contents = match fs::read(path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return (Settings::default(), None);
        }
        Err(error) => return (Settings::default(), Some(error.to_string())),
    };
    match parse_saved_settings(&contents) {
        Ok(settings) => (settings, None),
        Err(error) => (Settings::default(), Some(error)),
    }
}

fn parse_saved_settings(contents: &[u8]) -> Result<Settings, String> {
    let value: serde_json::Value =
        serde_json::from_slice(contents).map_err(|error| error.to_string())?;
    let missing_list = value.get("listShortcut").is_none();
    let missing_clip = value.get("clipShortcut").is_none();
    let mut settings: Settings =
        serde_json::from_value(value).map_err(|error| error.to_string())?;
    if missing_list {
        let edit = settings.edit_shortcut.binding()?;
        let group = settings.group_shortcut.binding()?;
        settings.list_shortcut = ["W", "L", "B"]
            .into_iter()
            .map(Shortcut::default_key)
            .find(|shortcut| {
                shortcut
                    .binding()
                    .is_ok_and(|binding| binding != edit && binding != group)
            })
            .unwrap_or_else(default_list_shortcut);
    }
    if missing_clip {
        let used = [
            settings.edit_shortcut.binding()?,
            settings.group_shortcut.binding()?,
            settings.list_shortcut.binding()?,
        ];
        settings.clip_shortcut = ["M", "P", "R", "K"]
            .into_iter()
            .map(Shortcut::default_key)
            .find(|shortcut| {
                shortcut
                    .binding()
                    .is_ok_and(|binding| !used.contains(&binding))
            })
            .unwrap_or_else(default_clip_shortcut);
    }
    settings.bindings()?;
    Ok(settings)
}

pub fn save(path: &Path, settings: &Settings) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(settings).map_err(|error| error.to_string())?;
    let parent = path.parent().ok_or(crate::i18n::t(
        "设置路径没有上级目录。",
        "The settings path has no parent directory.",
    ))?;
    let temporary = PathBuf::from(path).with_extension("tmp");
    fs::create_dir_all(parent)
        .and_then(|()| fs::write(&temporary, bytes))
        .and_then(|()| fs::rename(&temporary, path))
        .map_err(|error| format!("Could not save settings: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adding_the_picker_shortcut_preserves_custom_settings() {
        let mut saved = serde_json::to_value(Settings {
            edit_shortcut: Shortcut::default_key("W"),
            border_width: 9,
            ..Settings::default()
        })
        .unwrap();
        saved.as_object_mut().unwrap().remove("listShortcut");
        let upgraded = parse_saved_settings(&serde_json::to_vec(&saved).unwrap()).unwrap();
        assert_eq!(upgraded.edit_shortcut.key, "W");
        assert_eq!(upgraded.group_shortcut.key, "G");
        assert_eq!(upgraded.list_shortcut.key, "L");
        assert_eq!(upgraded.border_width, 9);
    }

    #[test]
    fn adding_the_clipboard_shortcut_preserves_an_existing_binding() {
        let mut saved = serde_json::to_value(Settings {
            group_shortcut: Shortcut::default_key("M"),
            ..Settings::default()
        })
        .unwrap();
        saved.as_object_mut().unwrap().remove("clipShortcut");
        let upgraded = parse_saved_settings(&serde_json::to_vec(&saved).unwrap()).unwrap();
        assert_eq!(upgraded.group_shortcut.key, "M");
        assert_eq!(upgraded.clip_shortcut.key, "P");
    }
}
