use crate::{builder, clip_popup, i18n::t, on_main};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd, html};
use serde::Serialize;
use std::{
    collections::HashMap,
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
};
use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_plugin_clipboard_manager::ClipboardExt;

const MAX_TEXT_BYTES: usize = 2 * 1024 * 1024;
pub const WINDOW_PREFIX: &str = "clip-preview-";

#[derive(Default)]
pub struct ClipPreviews {
    next: AtomicU64,
    windows: Mutex<HashMap<String, Preview>>,
}

impl ClipPreviews {
    pub fn remove(&self, label: &str) {
        self.windows
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(label);
    }
}

#[derive(Clone, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum Preview {
    Html(String),
    Notice(&'static str),
}

pub fn open(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let preview = read_clipboard(&app);
        on_main(&app, move |app| show(app, preview));
    });
}

fn show(app: &AppHandle, preview: Preview) -> tauri::Result<()> {
    let sessions = app.state::<ClipPreviews>();
    let label = format!(
        "{WINDOW_PREFIX}{}",
        sessions.next.fetch_add(1, Ordering::Relaxed)
    );
    sessions
        .windows
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(label.clone(), preview);
    let result = builder(
        app,
        &label,
        t("剪文渲 · Markdown 预览", "ClipMarkFlow · Markdown Preview"),
        "clip-preview",
    )
    .inner_size(820.0, 680.0)
    .min_inner_size(395.0, 320.0)
    .focused(true)
    .visible(true)
    .build();
    if let Err(error) = result {
        sessions.remove(&label);
        return Err(error);
    }
    Ok(())
}

#[tauri::command]
pub fn get_clip_preview(window: WebviewWindow) -> Result<Preview, &'static str> {
    window
        .state::<ClipPreviews>()
        .windows
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(window.label())
        .cloned()
        .ok_or(t("预览已关闭。", "This preview is no longer available."))
}

fn read_clipboard(app: &AppHandle) -> Preview {
    if !clip_popup::has_text() {
        return Preview::Notice(t(
            "剪贴板中没有可预览的文本。",
            "There is no text on the clipboard.",
        ));
    }
    match app.clipboard().read_text() {
        Ok(text) if text.len() > MAX_TEXT_BYTES => Preview::Notice(t(
            "剪贴板文本超过 2 MiB。可复制较短的片段后重试。",
            "The clipboard text exceeds 2 MiB. Copy a shorter excerpt and try again.",
        )),
        Ok(text) if !text.trim().is_empty() => Preview::Html(render(&text)),
        Ok(_) => Preview::Notice(t(
            "剪贴板中没有可预览的文本。",
            "There is no text on the clipboard.",
        )),
        Err(_) => Preview::Notice(t(
            "暂时无法读取剪贴板，请重试。",
            "The clipboard could not be read. Try again.",
        )),
    }
}

fn render(text: &str) -> String {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES;
    // Clipboard text is untrusted. Escape raw HTML and discard link and image destinations.
    let events = Parser::new_ext(text, options).filter_map(|event| match event {
        Event::Html(text) | Event::InlineHtml(text) => Some(Event::Text(text)),
        Event::Start(Tag::Link { .. } | Tag::Image { .. }) => None,
        Event::End(TagEnd::Link | TagEnd::Image) => None,
        event => Some(event),
    });
    let mut output = String::new();
    html::push_html(&mut output, events);
    output
}

#[cfg(test)]
mod tests {
    #[test]
    fn clipboard_markdown_keeps_text_without_executing_html_or_loading_urls() {
        let output = super::render(
            "# Topic\n\n**bold** [jump](javascript:alert%281%29) \
            ![description](https://example.invalid/image.png)\n\n<script>alert(1)</script>",
        );
        assert!(output.contains("<h1>Topic</h1>"));
        assert!(output.contains("<strong>bold</strong>"));
        assert!(output.contains("jump") && output.contains("description"));
        assert!(output.contains("&lt;script&gt;"));
        assert!(
            !output.contains("href") && !output.contains("src=") && !output.contains("<script>")
        );
    }
}
