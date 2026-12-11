import { t } from './i18n.js';

export function renderWindowList(root, invoke, close, listen) {
  root.innerHTML = `
    <main class="dialog-shell picker-shell">
      <header class="dialog-header"><div class="page-kicker"><span class="utility-icon window-icon" aria-hidden="true"></span> ${t('窗米酱', 'WinNymio')}</div>
        <h1>${t('已标记窗口', 'Marked windows')}</h1><p>${t('选择一个窗口，或将同标题的窗口一起调到前面。', 'Select a window or bring a group forward.')}</p></header>
      <div id="window-groups" class="picker-list" aria-label="${t('按标题分组的窗口', 'Windows grouped by title')}"></div>
      <p id="picker-status" class="feedback" role="status">${t('正在读取窗口…', 'Loading windows…')}</p>
      <footer class="dialog-footer"><div class="dialog-actions"><button type="button" class="button" id="close-picker">${t('关闭', 'Close')}</button></div></footer>
    </main>`;

  const list = root.querySelector('#window-groups');
  const status = root.querySelector('#picker-status');
  const cancel = root.querySelector('#close-picker');
  let busy = false;
  let refresh = 0;

  function report(text, error = false) {
    status.textContent = text;
    status.classList.toggle('is-error', error);
  }

  async function select(command, args) {
    if (busy) return;
    busy = true;
    list.inert = true;
    try {
      await invoke(command, args);
      await close();
    } catch (error) {
      busy = false;
      list.inert = false;
      await load(`${t("无法切换到该窗口。", "Could not switch windows. ")}${error}`);
    }
  }

  function groupCard(group) {
    const section = document.createElement('section');
    section.className = 'picker-group';
    section.innerHTML = `<div class="picker-group-header"><h2></h2>
      <button type="button" class="button compact picker-group-action">${t('唤出整组', 'Bring group forward')}</button></div><ul></ul>`;
    const heading = section.querySelector('h2');
    heading.textContent = group.title;
    const groupButton = section.querySelector('button');
    groupButton.setAttribute('aria-label', t(`唤出「${group.title}」整组窗口`, `Bring group ${group.title} forward`));
    groupButton.disabled = !group.windows.some(window => window.available);
    groupButton.addEventListener('click', () => select('select_marked_group', { title: group.title }));

    const windows = group.windows.map(window => {
      const entry = document.createElement('li');
      entry.innerHTML = `<button type="button" class="picker-row"><span class="utility-icon window-icon" aria-hidden="true"></span>
        <span class="picker-name"></span><span class="picker-state"></span></button>`;
      const button = entry.querySelector('button');
      const name = window.windowTitle || t('未命名窗口', 'Untitled window');
      button.title = name;
      button.disabled = !window.available;
      entry.querySelector('.picker-name').textContent = name;
      entry.querySelector('.picker-state').textContent = window.available ? (window.minimized ? t('已最小化', 'Minimized') : '') : t('暂不可用', 'Unavailable');
      button.addEventListener('click', () => select('select_marked_window', { id: window.id }));
      return entry;
    });
    section.querySelector('ul').replaceChildren(...windows);
    return section;
  }

  async function load(selectionError = '') {
    if (busy) return;
    const request = ++refresh;
    try {
      const groups = await invoke('get_window_groups');
      if (request !== refresh || busy) return;
      list.replaceChildren(...groups.map(groupCard));
      report(selectionError || (groups.length ? '' : t('还没有已标记的窗口。使用「编辑窗口标题」快捷键添加标记。', 'No marked windows yet. Use the edit-title shortcut to mark one.')), Boolean(selectionError));
      (list.querySelector('.picker-row:enabled') ?? cancel).focus();
    } catch (error) {
      if (request === refresh) report(`${t("无法读取窗口列表。", "Could not read window list. ")}${error}`, true);
    }
  }

  cancel.addEventListener('click', close);
  window.addEventListener('keydown', event => {
    if (event.isComposing || busy) return;
    if (event.key === 'Escape') {
      close();
      return;
    }
    if (!['ArrowUp', 'ArrowDown', 'Home', 'End'].includes(event.key)) return;
    const buttons = [...list.querySelectorAll('button:enabled')];
    if (buttons.length === 0) return;
    event.preventDefault();
    const current = buttons.indexOf(document.activeElement);
    const next = {
      Home: 0,
      End: buttons.length - 1,
      ArrowUp: current <= 0 ? buttons.length - 1 : current - 1,
      ArrowDown: (current + 1) % buttons.length,
    }[event.key];
    buttons[next].focus();
  });

  const refreshList = () => load();
  window.addEventListener('focus', refreshList);
  listen('window-list-opened', refreshList).then(refreshList).catch(refreshList);
}
