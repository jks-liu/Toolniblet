# Toolniblet 微械匣

一组用于 Windows 10/11 的桌面工具，支持窗口分组、文件名乱码恢复和剪贴板 Markdown 预览。

## 使用方法

| 工具 | 操作 |
| --- | --- |
| **窗米酱 WinNymio** | 切换到目标窗口，按 `Ctrl` + `Alt` + `T` 添加、编辑或移除标题。标题相同的窗口会自动分组。按 `Ctrl` + `Alt` + `W` 打开列表，可切换到单个窗口或唤出整组。也可在已标记的窗口中按 `Ctrl` + `Alt` + `G` 直接唤出同组。 |
| **名码复原 NameDecodex** | 在资源管理器中右键单个文件或文件夹，选择「名码复原 · NameDecodex」。Windows 11 中先选择「显示更多选项」。可以复制候选名称、选择候选或手动修改新名称，最后点「确认改名」。 |
| **剪文渲 ClipMarkFlow** | 按 `Ctrl` + `Alt` + `M`，或复制文本后点击鼠标旁的剪贴板图标。每次打开都会在独立窗口中预览当前剪贴板的 Markdown。 |

- 窗米酱默认使用彩虹色边框。设置界面可修改快捷键、粗细和颜色，保存时会检测快捷键冲突。标记随窗口关闭而结束。调出分组时保留各窗口原有的常驻置顶状态。
- 普通窗口优先把标题显示在边框外。最大化窗口或边框外空间不足时，标题显示在边框内。将鼠标移到边框内的标题上，标题会让到另一个角。
- 使用安装程序会为当前 Windows 用户注册右键菜单。直接运行可执行文件时，可以在「名码复原」设置页启用菜单，也可以直接选择文件或文件夹进行恢复。
- 候选根据可逆编码转换和 Windows 区域设置排序。首选仍需核对，解压时如果已把原始字符替换成 `?` 或 `�`，丢失的字节无法还原。改名只作用于选定的项目，遇到同名项目时会报错并保留现有项目。
- 关闭设置窗口后程序会留在托盘，快捷键继续生效。右键托盘图标可退出。
- 可在剪文渲设置页编辑预览快捷键。复制文本后，图标会在 3 秒后或鼠标移远时淡出。预览保留链接文字和图片替代文字，原始 HTML 按文本显示。
- 界面支持简体中文和英语，默认跟随 Windows 显示语言。可在设置侧栏指定语言，再从托盘退出并重新打开应用。

## 本地开发

需要 Node.js、Rust MSVC 工具链、Visual Studio C++ Build Tools、Windows SDK 和 WebView2 Runtime。

```powershell
npm ci
npm run dev
cargo test --locked --manifest-path src-tauri/Cargo.toml
npm run build
```

NSIS 安装程序输出到 `src-tauri/target/release/bundle/nsis/`，可执行文件位于 `src-tauri/target/release/toolniblet.exe`。

## 发布

用 `npm run version:bump` 更新版本，提交版本文件和锁文件，再将对应标签推送到 GitHub。GitHub Actions 会校验标签与项目版本一致，测试并构建 Windows x64 NSIS 安装包，再将安装包挂到 GitHub Release。

```powershell
npm run version:bump
$version = node tools/version.mjs current
# Commit the release changes before tagging.
git tag "releases/v$version"
git push origin "releases/v$version"
```

其他版本命令见 [辅助工具说明](tools/README.md)。

开发记录见 [关键修改](docs/changes.md)、[问题](docs/issues/) 和 [经验](docs/lessons/)。

---

A Windows 10/11 desktop toolkit for grouping windows, recovering garbled filenames, and previewing clipboard text as Markdown.

## Usage

| Tool | Operation |
| --- | --- |
| **WinNymio** | Switch to a window and press `Ctrl` + `Alt` + `T` to add, edit, or remove its custom title. Windows with the same title form a group. Press `Ctrl` + `Alt` + `W` to switch to one marked window or bring a group forward from the list. Press `Ctrl` + `Alt` + `G` from a marked window to bring its group forward directly. |
| **NameDecodex** | Right-click one file or folder in Explorer and select **NameDecodex**. On Windows 11, open **Show more options** first. Copy a candidate, select one or edit the proposed filename, then confirm the rename. |
| **ClipMarkFlow** | Press `Ctrl` + `Alt` + `M`, or copy text and click the clipboard icon by the pointer. Each action opens a separate Markdown preview of the current clipboard text. |

- WinNymio uses a rainbow border by default. Change the shortcuts, thickness, and color in settings. Saving checks whether Windows can register both shortcuts. Marks last until their windows close. Bringing a group forward preserves its windows’ existing always-on-top settings.
- On restored windows, the title appears outside the border when space allows. Maximized windows show the title inside the frame. Hover over an inside title to move it to another corner.
- The installer registers the Explorer menu for the current Windows user. When running the executable directly, use NameDecodex settings to enable the menu or choose a file or folder.
- Candidate ranking uses reversible encoding conversions and the Windows locale. Verify the filename before confirming. Bytes lost to replacement characters such as `?` and `�` cannot be recovered. Renames affect the selected item and preserve any existing item with the same name.
- Closing settings leaves Toolniblet and its shortcuts running in the tray. Right-click its tray icon to quit.
- Edit the preview shortcut in ClipMarkFlow settings. The clipboard icon fades after three seconds or when the pointer moves away. The preview shows link labels, image alt text, and raw HTML as text.
- Toolniblet supports Simplified Chinese and English. It follows the Windows display language by default. You can choose a language in the settings sidebar, then quit from the tray and reopen the app.

## Development

Install Node.js, the Rust MSVC toolchain, Visual Studio C++ Build Tools, the Windows SDK, and the WebView2 Runtime. Run `npm ci`, then `npm run dev` for development. Run `cargo test --locked --manifest-path src-tauri/Cargo.toml` to test and `npm run build` to create the Windows installer.

The installer is written to `src-tauri/target/release/bundle/nsis/` and the executable to `src-tauri/target/release/toolniblet.exe`.

## Releases

Run `npm run version:bump`, commit the updated version and lock files, and push a matching tag such as `releases/v0.1.1`. GitHub Actions checks the tag against the project version, runs tests, builds the Windows x64 NSIS installer, and attaches it to the GitHub Release. Use `npm run version:bump -- current` to check the version or add `--build` when bumping to build locally.
