use crate::registry::{missing, read_string, wide, win_result, write_values};
use serde::Serialize;
use std::{ffi::OsString, io, os::windows::ffi::OsStrExt, ptr};
use windows_sys::Win32::{
    System::Registry::{HKEY_CURRENT_USER, RegDeleteTreeW},
    UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify},
};

const VERBS: [&str; 2] = [
    r"Software\Classes\*\shell\Toolniblet.NameDecodex",
    r"Software\Classes\Directory\shell\Toolniblet.NameDecodex",
];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MenuStatus {
    enabled: bool,
    other_install: bool,
}

pub fn status() -> Result<MenuStatus, String> {
    let (_, command) = executable_values()?;
    let commands: Vec<_> = VERBS
        .iter()
        .map(|verb| registered_command(verb))
        .collect::<io::Result<_>>()
        .map_err(|error| error.to_string())?;
    Ok(MenuStatus {
        enabled: commands
            .iter()
            .all(|value| value.as_ref() == Some(&command)),
        other_install: commands.iter().flatten().any(|value| value != &command),
    })
}

pub fn set_enabled(enabled: bool) -> Result<MenuStatus, String> {
    let (icon, command) = executable_values()?;
    let result = VERBS.into_iter().try_for_each(|verb| -> io::Result<()> {
        if enabled {
            write_values(
                verb,
                &[
                    ("MUIVerb", &menu_label()),
                    ("Icon", &icon),
                    ("MultiSelectModel", &wide("Single")),
                ],
            )?;
            write_values(&format!(r"{verb}\command"), &[("", &command)])?;
        } else if registered_command(verb)?.as_ref() == Some(&command) {
            let code = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(verb).as_ptr()) };
            if !missing(code) {
                win_result(code)?;
            }
        }
        Ok(())
    });
    notify_shell();
    result.map_err(|error| error.to_string())?;
    status()
}

pub fn refresh_menu_label() -> Result<(), String> {
    let (_, command) = executable_values()?;
    let label = menu_label();
    let mut updated = false;
    for verb in VERBS {
        let needs_update = || -> io::Result<bool> {
            Ok(registered_command(verb)?.as_ref() == Some(&command)
                && read_string(verb, "MUIVerb")?.as_ref() != Some(&label))
        };
        if needs_update().map_err(|error| error.to_string())? {
            write_values(verb, &[("MUIVerb", &label)]).map_err(|error| error.to_string())?;
            updated = true;
        }
    }
    if updated {
        notify_shell();
    }
    Ok(())
}

fn menu_label() -> Vec<u16> {
    wide(crate::i18n::t("名码复原 · NameDecodex", "NameDecodex"))
}

fn notify_shell() {
    unsafe {
        SHChangeNotify(
            SHCNE_ASSOCCHANGED as i32,
            SHCNF_IDLIST,
            ptr::null(),
            ptr::null(),
        )
    };
}

fn executable_values() -> Result<(Vec<u16>, Vec<u16>), String> {
    let path = std::env::current_exe().map_err(|error| error.to_string())?;
    let mut quoted = OsString::from("\"");
    quoted.push(path);
    quoted.push("\"");
    let mut icon = quoted.clone();
    icon.push(",0");
    quoted.push(" --decode \"%1\"");
    Ok((
        icon.encode_wide().chain([0]).collect(),
        quoted.encode_wide().chain([0]).collect(),
    ))
}

fn registered_command(verb: &str) -> io::Result<Option<Vec<u16>>> {
    read_string(&format!(r"{verb}\command"), "")
}

pub enum Launch {
    Settings,
    Decode(std::path::PathBuf),
    InstallMenu,
    RemoveMenu,
}

pub fn parse_launch(mut args: impl Iterator<Item = OsString>) -> Launch {
    match args.next().as_deref().and_then(|arg| arg.to_str()) {
        Some("--decode") => args
            .next()
            .map(|arg| Launch::Decode(arg.into()))
            .unwrap_or(Launch::Settings),
        Some("--install-explorer-menu") => Launch::InstallMenu,
        Some("--remove-explorer-menu") => Launch::RemoveMenu,
        _ => Launch::Settings,
    }
}
