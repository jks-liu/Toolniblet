use serde::Serialize;
use std::{
    collections::HashMap,
    fs, io,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    ptr,
};
use windows_sys::Win32::{
    Globalization::{
        GetUserDefaultLocaleName, MB_ERR_INVALID_CHARS, MultiByteToWideChar, WC_NO_BEST_FIT_CHARS,
        WideCharToMultiByte,
    },
    Storage::FileSystem::MoveFileExW,
};

#[derive(Clone, Copy, PartialEq)]
struct CodePage(u32, &'static str);

const UTF8: CodePage = CodePage(65001, "UTF-8");
const DOS: CodePage = CodePage(437, "CP437");
const WESTERN: CodePage = CodePage(1252, "Windows-1252");
const GBK: CodePage = CodePage(936, "GBK");
const BIG5: CodePage = CodePage(950, "Big5");
const JAPANESE: CodePage = CodePage(932, "Shift_JIS");
const KOREAN: CodePage = CodePage(949, "CP949");
const CYRILLIC: CodePage = CodePage(1251, "Windows-1251");
const SOURCES: &[CodePage] = &[
    DOS,
    WESTERN,
    CodePage(28591, "ISO-8859-1"),
    CodePage(850, "CP850"),
    CodePage(852, "CP852"),
    CodePage(866, "CP866"),
    CYRILLIC,
    GBK,
    BIG5,
    JAPANESE,
    KOREAN,
];
const TARGETS: &[CodePage] = &[
    UTF8,
    GBK,
    BIG5,
    JAPANESE,
    KOREAN,
    WESTERN,
    CYRILLIC,
    CodePage(866, "CP866"),
];

#[derive(Clone, Debug, Serialize)]
pub struct Candidate {
    pub name: String,
    pub from: &'static str,
    pub to: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub name: String,
    pub parent: String,
    pub is_directory: bool,
    pub candidates: Vec<Candidate>,
}

pub fn preview(path: &Path) -> Result<Preview, String> {
    let name = path.file_name().ok_or(crate::i18n::t(
        "请选择有名称的文件或文件夹。",
        "Select a file or a folder with a name.",
    ))?;
    let metadata = fs::symlink_metadata(path).map_err(|error| error.to_string())?;
    Ok(Preview {
        name: name.to_string_lossy().into_owned(),
        parent: path
            .parent()
            .unwrap_or(Path::new(""))
            .to_string_lossy()
            .into_owned(),
        is_directory: metadata.is_dir(),
        candidates: name
            .to_str()
            .map(|name| recover(name, &user_locale()))
            .unwrap_or_default(),
    })
}

pub fn rename(path: &Path, name: &str) -> Result<PathBuf, String> {
    validate_name(name)?;
    let original = path.file_name().ok_or(crate::i18n::t(
        "请选择有名称的文件或文件夹。",
        "Select a file or a folder with a name.",
    ))?;
    if original == name {
        return Err(crate::i18n::t("请输入不同的名称。", "Enter a different name.").into());
    }
    let parent = path.parent().ok_or(crate::i18n::t(
        "选中的项目没有上级文件夹。",
        "The selected item has no parent folder.",
    ))?;
    let canonical_parent = fs::canonicalize(parent).map_err(|error| error.to_string())?;
    let source = wide_path(&canonical_parent.join(original));
    let destination = wide_path(&canonical_parent.join(name));
    // Omit MOVEFILE_REPLACE_EXISTING so a concurrent creation cannot be overwritten.
    if unsafe { MoveFileExW(source.as_ptr(), destination.as_ptr(), 0) } == 0 {
        return Err(io::Error::last_os_error().to_string());
    }
    Ok(parent.join(name))
}

fn wide_path(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

fn validate_name(name: &str) -> Result<(), &'static str> {
    if name.trim().is_empty()
        || name.ends_with([' ', '.'])
        || name.encode_utf16().count() > 255
        || name
            .chars()
            .any(|ch| ch.is_control() || "<>:\"/\\|?*".contains(ch))
    {
        return Err(crate::i18n::t(
            "请输入有效的 Windows 文件名，长度最多为 255 个 UTF-16 单元。",
            "Enter a valid Windows filename with at most 255 UTF-16 units.",
        ));
    }
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ["COM", "LPT"].iter().any(|prefix| {
        stem.strip_prefix(prefix).is_some_and(|suffix| {
            matches!(
                suffix,
                "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
    }) {
        return Err(crate::i18n::t(
            "这是 Windows 保留的名称。",
            "This name is reserved by Windows.",
        ));
    }
    Ok(())
}

fn recover(name: &str, locale: &str) -> Vec<Candidate> {
    if name.is_ascii() {
        return Vec::new();
    }
    let mut results: HashMap<String, (i32, Candidate)> = HashMap::new();
    for &source in SOURCES {
        let Some(bytes) = encode(source, name) else {
            continue;
        };
        if decode(source, &bytes).as_deref() != Some(name) {
            continue;
        }
        for &target in TARGETS.iter().filter(|&&target| target != source) {
            let Some(decoded) = decode(target, &bytes) else {
                continue;
            };
            if decoded == name
                || validate_name(&decoded).is_err()
                || encode(target, &decoded).as_deref() != Some(&bytes)
            {
                continue;
            }
            if let Some(score) = score(&decoded, source, target, locale) {
                let result = results.entry(decoded.clone()).or_insert_with(|| {
                    (
                        score,
                        Candidate {
                            name: decoded,
                            from: source.1,
                            to: target.1,
                        },
                    )
                });
                if score > result.0 {
                    *result = (
                        score,
                        Candidate {
                            name: result.1.name.clone(),
                            from: source.1,
                            to: target.1,
                        },
                    );
                }
            }
        }
    }
    let mut results: Vec<_> = results.into_values().collect();
    results.sort_by(|(left_score, left), (right_score, right)| {
        right_score
            .cmp(left_score)
            .then_with(|| left.name.cmp(&right.name))
    });
    results
        .into_iter()
        .take(18)
        .map(|(_, candidate)| candidate)
        .collect()
}

fn encode(CodePage(page, _): CodePage, text: &str) -> Option<Vec<u8>> {
    if page == UTF8.0 {
        return Some(text.as_bytes().to_vec());
    }
    let text: Vec<u16> = text.encode_utf16().collect();
    let mut output = vec![0; text.len() * 4];
    let mut substituted = 0;
    let count = unsafe {
        WideCharToMultiByte(
            page,
            WC_NO_BEST_FIT_CHARS,
            text.as_ptr(),
            text.len() as i32,
            output.as_mut_ptr(),
            output.len() as i32,
            ptr::null(),
            &mut substituted,
        )
    };
    (count > 0 && substituted == 0).then(|| {
        output.truncate(count as usize);
        output
    })
}

fn decode(CodePage(page, _): CodePage, bytes: &[u8]) -> Option<String> {
    let mut output = vec![0; bytes.len()];
    let count = unsafe {
        MultiByteToWideChar(
            page,
            MB_ERR_INVALID_CHARS,
            bytes.as_ptr(),
            bytes.len() as i32,
            output.as_mut_ptr(),
            output.len() as i32,
        )
    };
    (count > 0)
        .then(|| String::from_utf16(&output[..count as usize]).ok())
        .flatten()
}

fn score(text: &str, source: CodePage, target: CodePage, locale: &str) -> Option<i32> {
    const COMMON_HAN: &str = "的了是和在有不这那我你他她们一二三四五六七八九十上下大小中日月年文文件夹測测试試报告報圖图片圖像照片音乐樂视频視頻资料資料数据數據目录目錄新旧舊版说明說书書记录記錄学习學習工作项目項會会社日本語日本語漢字仮名新規保存設定表現東東京字幕映画漫画動畫動漫遊戏遊戲汉语中文简繁體传统傳統示例样樣本设计設計软件軟體开发開發安装安裝压壓缩縮包解字乱码亂碼名字工具读讀复制複製课課程指南系统系統世界方案历史歷史目标目標备份備份档案檔案说明文本内容內容使用手册冊更新修改程序练練習文件檔案音声音聲新闻新聞计划計劃結果结果";
    let mut han = 0;
    let mut common_han = 0;
    let mut kana = 0;
    let mut hangul = 0;
    let mut latin = 0;
    let mut cyrillic = 0;
    let mut symbols = 0;
    for ch in text.chars().filter(|ch| !ch.is_ascii()) {
        match ch {
            '\u{3400}'..='\u{9fff}' | '\u{20000}'..='\u{323af}' => {
                han += 1;
                common_han += i32::from(COMMON_HAN.contains(ch));
            }
            '\u{3041}'..='\u{3096}' | '\u{30a1}'..='\u{30fa}' => kana += 1,
            '\u{ac00}'..='\u{d7a3}' => hangul += 1,
            '\u{00c0}'..='\u{024f}' if ch.is_alphabetic() => latin += 1,
            '\u{0400}'..='\u{052f}' if ch.is_alphabetic() => cyrillic += 1,
            '\u{3000}'..='\u{303f}' | '–' | '—' | '…' | '’' | '“' | '”' | 'ー' => {}
            _ => symbols += 1,
        }
    }
    let source_score = match source.0 {
        437 | 1252 | 28591 => 12,
        850 | 852 | 866 => 7,
        _ => 0,
    };
    if target == UTF8 {
        return Some(105 + source_score - symbols.min(8));
    }
    let language_score = match target.0 {
        936 | 950 if han > 0 => 36 + 27 * common_han / han,
        932 if kana > 0 => 49 + (kana * 7).min(25) + 12 * common_han / han.max(1),
        932 if han > 0 => 33 + 23 * common_han / han,
        949 if hangul > 0 => 50 + (hangul * 5).min(20),
        1252 if latin > 0 => 33 + (latin * 3).min(10),
        1251 | 866 if cyrillic > 0 => 38 + (cyrillic * 3).min(18),
        _ => return None,
    };
    let locale_score = match target.0 {
        936 if locale.starts_with("zh") && !prefers_big5(locale) => 9,
        950 if prefers_big5(locale) => 9,
        932 if locale.starts_with("ja") => 10,
        949 if locale.starts_with("ko") => 10,
        1251 | 866
            if ["ru", "uk", "bg", "be"]
                .iter()
                .any(|prefix| locale.starts_with(prefix)) =>
        {
            10
        }
        1252 if ["en", "fr", "de", "es", "it", "pt", "nl"]
            .iter()
            .any(|prefix| locale.starts_with(prefix)) =>
        {
            8
        }
        _ => 0,
    };
    Some(language_score + source_score + locale_score - (symbols * 7).min(35))
}

fn prefers_big5(locale: &str) -> bool {
    ["zh-tw", "zh-hk", "zh-mo", "zh-hant"]
        .iter()
        .any(|prefix| locale.starts_with(prefix))
}

fn user_locale() -> String {
    let mut buffer = [0u16; 85];
    let length = unsafe { GetUserDefaultLocaleName(buffer.as_mut_ptr(), buffer.len() as i32) };
    String::from_utf16_lossy(&buffer[..length.saturating_sub(1).max(0) as usize])
        .to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranks_common_zip_corruptions_first() {
        for (name, target, source, locale) in [
            ("文件夹.zip", UTF8, WESTERN, "zh-cn"),
            ("日本語の写真.png", UTF8, DOS, "ja-jp"),
            ("测试文件.txt", GBK, DOS, "zh-cn"),
            ("測試檔案.txt", BIG5, DOS, "zh-tw"),
            ("日本語の読み方.txt", JAPANESE, DOS, "ja-jp"),
            ("한글파일.txt", KOREAN, DOS, "ko-kr"),
        ] {
            let mangled = decode(source, &encode(target, name).unwrap()).unwrap();
            let choices = recover(&mangled, locale);
            assert_eq!(
                choices.first().map(|choice| choice.name.as_str()),
                Some(name),
                "{mangled}: {choices:?}"
            );
        }
        assert!(recover("readme.txt", "en-us").is_empty());
    }

    #[test]
    fn rename_keeps_existing_entries_and_supports_both_item_types() {
        let root = std::env::temp_dir().join(format!("toolniblet-rename-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let source = root.join("file.txt");
        let existing = root.join("other.txt");
        fs::write(&source, "source").unwrap();
        fs::write(&existing, "existing").unwrap();
        for invalid in ["../escape.txt", "AUX.txt", "x:stream", "name.", "other.txt"] {
            assert!(rename(&source, invalid).is_err(), "{invalid}");
        }
        assert_eq!(fs::read_to_string(&existing).unwrap(), "existing");
        let renamed = rename(&source, "测试.txt").unwrap();
        assert_eq!(fs::read_to_string(&renamed).unwrap(), "source");
        assert!(!source.exists());
        let directory = root.join("folder");
        fs::create_dir(&directory).unwrap();
        let renamed_directory = rename(&directory, "目录").unwrap();
        assert!(renamed_directory.is_dir());
        fs::remove_dir_all(root).unwrap();
    }
}
