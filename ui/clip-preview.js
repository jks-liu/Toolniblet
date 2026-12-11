import { t } from './i18n.js';

export async function renderClipPreview(root, invoke, close) {
  const main = document.createElement('main');
  main.className = 'clip-document';
  main.setAttribute('aria-label', t('Markdown 预览', 'Markdown preview'));
  const status = document.createElement('p');
  status.className = 'clip-notice';
  status.setAttribute('role', 'status');
  status.textContent = t('正在读取剪贴板…', 'Reading clipboard…');
  main.append(status);
  root.append(main);

  window.addEventListener('keydown', event => {
    if (event.key === 'Escape') close();
  });
  try {
    const preview = await invoke('get_clip_preview');
    if (preview.kind === 'html') {
      const article = document.createElement('article');
      article.className = 'markdown-content';
      // The backend escapes raw HTML and removes link and image destinations.
      article.innerHTML = preview.value;
      main.replaceChildren(article);
    } else {
      status.textContent = preview.value;
    }
  } catch (error) {
    status.textContent = String(error);
  }
}
