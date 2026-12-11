use crate::registry::{read_string, wide, write_values};
use std::sync::OnceLock;
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;

const KEY: &str = r"Software\Toolniblet";
const VALUE: &str = "DisplayLanguage";
static ACTIVE_LANGUAGE: OnceLock<&str> = OnceLock::new();

#[tauri::command]
pub fn ui_language() -> &'static str {
    ACTIVE_LANGUAGE.get_or_init(|| match language_preference().as_str() {
        "zh-CN" => "zh-CN",
        "en" => "en",
        _ => {
            let language_id = unsafe { GetUserDefaultUILanguage() };
            if language_id & 0x03ff == 0x04 {
                "zh-CN"
            } else {
                "en"
            }
        }
    })
}

#[tauri::command]
pub fn language_preference() -> String {
    read_string(KEY, VALUE)
        .ok()
        .flatten()
        .and_then(|value| {
            value
                .strip_suffix(&[0])
                .and_then(|value| String::from_utf16(value).ok())
        })
        .filter(|value| matches!(value.as_str(), "zh-CN" | "en"))
        .unwrap_or_else(|| "system".into())
}

pub fn save_preference(language: &str) -> Result<(), String> {
    if !matches!(language, "system" | "zh-CN" | "en") {
        return Err(t("不支持该界面语言。", "Unsupported display language.").into());
    }
    write_values(KEY, &[(VALUE, &wide(language))]).map_err(|error| error.to_string())
}

pub fn t(chinese: &'static str, english: &'static str) -> &'static str {
    if ui_language() == "en" {
        english
    } else {
        chinese
    }
}
