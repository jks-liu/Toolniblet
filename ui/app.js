import { renderSettings } from './settings.js';
import { t } from './i18n.js';
import { renderDecoder, renderEditor } from './dialogs.js';
import { renderWindowList } from './window-list.js';
import { renderClipPreview } from './clip-preview.js';

const root = document.querySelector('#app');
const surface = new URLSearchParams(location.search).get('view');
const tauri = window.__TAURI__;

if (!tauri) {
  root.innerHTML = `<main class="dialog-shell"><h1>Toolniblet</h1><p>${t('请在 Windows 桌面应用中打开。', 'Open the Windows desktop application.')}</p></main>`;
} else {
  const invoke = tauri.core.invoke;
  const close = () => tauri.window.getCurrentWindow().close();
  if (surface === 'editor') {
    renderEditor(root, invoke, close, tauri.event.listen);
  } else if (surface === 'window-list') {
    renderWindowList(root, invoke, close, tauri.event.listen);
  } else if (surface === 'decode') {
    renderDecoder(root, invoke, close);
  } else if (surface === 'clip-preview') {
    renderClipPreview(root, invoke, close);
  } else {
    renderSettings(root, invoke);
  }
}
