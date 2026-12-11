import { t } from './i18n.js';

const actions = [
  { key: 'editShortcut', status: 'editError', backend: 'Edit title', title: t('编辑窗口标题', 'Edit window title'), detail: t('添加、修改或移除当前窗口的标记', 'Add, edit or remove a mark on the active window') },
  { key: 'groupShortcut', status: 'groupError', backend: 'Bring group forward', title: t('唤出同组窗口', 'Bring group forward'), detail: t('将与当前窗口标题相同的窗口调到前面', 'Bring windows with the same custom title forward') },
  { key: 'listShortcut', status: 'listError', backend: 'Open window list', title: t('打开窗口列表', 'Open window list'), detail: t('从已标记的窗口中选择单个窗口或整组', 'Choose a marked window or a group') },
  { key: 'clipShortcut', status: 'clipError', backend: 'Render clipboard', title: t('预览剪贴板', 'Preview clipboard'), detail: t('在独立窗口中渲染剪贴板文本', 'Render clipboard text in a separate window') },
];
const modifiers = [['ctrl', 'Ctrl'], ['alt', 'Alt'], ['shift', 'Shift'], ['win', 'Win']];
const groups = [
  [t('字母与数字', 'Letters and numbers'), [...'ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789']],
  [t('功能键', 'Function keys'), Array.from({ length: 24 }, (_, number) => `F${number + 1}`).filter(key => key !== 'F12')],
  [t('导航键', 'Navigation keys'), ['ArrowLeft', 'ArrowUp', 'ArrowRight', 'ArrowDown', 'Backspace', 'Tab', 'Enter', 'Escape', 'Space', 'PageUp', 'PageDown', 'End', 'Home', 'Insert', 'Delete']],
  [t('数字小键盘', 'Number pad'), [...'0123456789'].map(key => `Numpad${key}`).concat(['NumpadMultiply', 'NumpadAdd', 'NumpadSubtract', 'NumpadDecimal', 'NumpadDivide'])],
  [t('符号键', 'Punctuation'), ['Semicolon', 'Equal', 'Comma', 'Minus', 'Period', 'Slash', 'Backquote', 'BracketLeft', 'Backslash', 'BracketRight', 'Quote']],
];
const keyNames = {
  ArrowLeft: '←', ArrowUp: '↑', ArrowRight: '→', ArrowDown: '↓', Escape: 'Esc',
  Semicolon: ';', Equal: '=', Comma: ',', Minus: '−', Period: '.', Slash: '/', Backquote: '`',
  BracketLeft: '[', BracketRight: ']', Backslash: '\\', Quote: "'", NumpadMultiply: t('小键盘 *', 'Num *'),
  NumpadAdd: t('小键盘 +', 'Num +'), NumpadSubtract: t('小键盘 −', 'Num −'), NumpadDecimal: t('小键盘 .', 'Num .'), NumpadDivide: t('小键盘 /', 'Num /'),
};

function keyLabel(key) {
  return keyNames[key] ?? key.replace(/^Numpad/, t('小键盘 ', 'Num '));
}

function sameShortcut(left, right) {
  return left.key === right.key && modifiers.every(([key]) => left[key] === right[key]);
}

function sameSettings(left, right) {
  return left.borderWidth === right.borderWidth && left.rainbow === right.rainbow
    && left.color.toLowerCase() === right.color.toLowerCase()
    && actions.every(({ key }) => sameShortcut(left[key], right[key]));
}

function shortcutRow({ key, title, detail }) {
  return `
    <div class="shortcut-block" data-shortcut="${key}">
      <div class="shortcut-row">
        <div class="row-text"><strong>${title}</strong><span>${detail}</span></div>
        <button type="button" class="binding" aria-label="${t(`设置${title}快捷键`, `Set shortcut for ${title}`)}" aria-controls="${key}-editor" aria-expanded="false">
          <span class="key-list"></span><span class="chevron" aria-hidden="true"></span>
        </button>
      </div>
      <p class="field-error shortcut-error" hidden></p>
      <div class="shortcut-editor" id="${key}-editor" hidden>
        <div class="modifier-list" role="group" aria-label="${t('修饰键', 'Modifiers')}">
          ${modifiers.map(([modifier, label]) => `<label class="modifier"><input type="checkbox" name="${modifier}"><span>${label}</span></label>`).join('')}
        </div>
        <select aria-label="${t('主键', 'Key')}">
          ${groups.map(([label, keys]) => `<optgroup label="${label}">${keys.map(key => `<option value="${key}">${keyLabel(key)}</option>`).join('')}</optgroup>`).join('')}
        </select>
        <button type="button" class="button compact finish-binding">${t('完成', 'Done')}</button>
      </div>
    </div>`;
}

export function renderSettings(root, invoke) {
  root.innerHTML = `
    <div class="desktop-shell">
      <aside class="sidebar">
        <div class="brand"><span class="brand-mark" aria-hidden="true"></span><div><strong>${t('微械匣', 'Toolniblet')}</strong>${t('<span>Toolniblet</span>', '')}</div></div>
        <nav aria-label="${t('桌面工具', 'Desktop tools')}">
          <button type="button" class="nav-item" data-page="windows" aria-current="page">
            <span class="utility-icon window-icon" aria-hidden="true"></span><span>${t('窗米酱', 'WinNymio')}</span><span class="nav-end" aria-hidden="true"></span>
          </button>
          <button type="button" class="nav-item" data-page="names">
            <span class="utility-icon name-icon" aria-hidden="true">Aa</span><span>${t('名码复原', 'NameDecodex')}</span><span class="nav-end" aria-hidden="true"></span>
          </button>
          <button type="button" class="nav-item" data-page="clipboard">
            <span class="utility-icon clipboard-icon" aria-hidden="true"></span><span>${t('剪文渲', 'ClipMarkFlow')}</span><span class="nav-end" aria-hidden="true"></span>
          </button>
        </nav>
        <div class="language-setting">
          <label for="display-language">${t('界面语言', 'Display language')}</label>
          <select id="display-language" disabled>
            <option value="system">${t('跟随系统', 'System default')}</option>
            <option value="zh-CN" lang="zh-CN">简体中文</option>
            <option value="en" lang="en">English</option>
          </select>
          <p class="feedback" id="language-status" role="status" hidden></p>
        </div>
        <div class="tray-note"><span class="status-dot" aria-hidden="true"></span><span>${t('关闭窗口后继续在托盘运行', 'Runs in the tray when closed')}</span></div>
      </aside>
      <main class="workspace">
        <section id="windows-page" aria-labelledby="windows-title">
          <header class="page-header">
            <div class="page-kicker"><span class="utility-icon window-icon" aria-hidden="true"></span> WinNymio</div>
            <h1 id="windows-title">${t('窗米酱', 'WinNymio')}</h1>
            <p>${t('为窗口添加标题和边框，把同一组窗口一起调到前面。', 'Label windows and bring a whole group forward.')}</p>
          </header>
          <div class="settings-grid">
            <div class="settings-stack">
              <section class="card" aria-labelledby="shortcut-heading">
                <h2 id="shortcut-heading">${t('全局快捷键', 'Global shortcuts')}</h2>
                ${actions.slice(0, 3).map(shortcutRow).join('')}
              </section>
              <section class="card" aria-labelledby="appearance-heading">
                <h2 id="appearance-heading">${t('边框样式', 'Border style')}</h2>
                <div class="appearance-row width-row">
                  <label for="border-width">${t('粗细', 'Width')}</label>
                  <input type="range" id="border-width" min="1" max="16" value="4">
                  <output id="width-value" for="border-width">4</output>
                </div>
                <div class="appearance-row color-row">
                  <span id="color-mode-label">${t('颜色', 'Color')}</span>
                  <fieldset class="segmented" aria-labelledby="color-mode-label">
                    <label><input type="radio" name="border-mode" value="rainbow" checked><span><i class="rainbow-dot" aria-hidden="true"></i>${t('彩虹', 'Rainbow')}</span></label>
                    <label><input type="radio" name="border-mode" value="solid"><span>${t('纯色', 'Solid')}</span></label>
                  </fieldset>
                  <input type="color" id="border-color" aria-label="${t('边框颜色', 'Border color')}" value="#3b9877" hidden>
                </div>
              </section>
            </div>
            <section class="preview-card" aria-labelledby="preview-heading">
              <h2 id="preview-heading">${t('边框预览', 'Border preview')}</h2>
              <div class="preview-stage" aria-hidden="true">
                <div class="preview-window preview-background"><div class="mock-toolbar"><i></i><i></i><i></i></div><div class="mock-lines"></div></div>
                <div class="preview-window preview-foreground" id="preview-border">
                  <div class="preview-paper"><div class="mock-toolbar"><i></i><i></i><i></i></div><div class="mock-lines"></div></div>
                  <span class="mock-title">${t('项目资料', 'Project files')}</span>
                </div>
              </div>
              <p>${t('切换到目标窗口后，按编辑标题快捷键添加标记。使用相同标题即可分组。', 'Focus a window and use the edit-title shortcut to mark it. Use the same title to group windows.')}</p>
            </section>
          </div>
        </section>
        <section id="names-page" aria-labelledby="names-title" hidden>
          <header class="page-header">
            <div class="page-kicker"><span class="utility-icon name-icon" aria-hidden="true">Aa</span> NameDecodex</div>
            <h1 id="names-title">${t('名码复原', 'NameDecodex')}</h1>
            <p>${t('恢复解压缩时因编码不同而变成乱码的文件名和文件夹名。', 'Recover file and folder names garbled during archive extraction.')}</p>
          </header>
          <div class="settings-stack name-settings">
            <section class="card name-action" aria-labelledby="menu-heading">
              <div class="row-text"><h2 id="menu-heading">${t('资源管理器右键菜单', 'Explorer context menu')}</h2>
                <p>${t('右键单个项目后选择「名码复原」。在 Windows 11 中，先打开「显示更多选项」。', 'Right-click an item and choose NameDecodex. On Windows 11, open Show more options first.')}</p>
                <div class="menu-status" id="menu-status" role="status">${t('正在读取菜单状态…', 'Checking menu…')}</div>
              </div>
              <button type="button" id="toggle-menu" class="button" disabled>${t('启用菜单', 'Enable menu')}</button>
            </section>
            <section class="card name-action pick-card" aria-labelledby="pick-heading">
              <div class="row-text"><h2 id="pick-heading">${t('在这里选择项目', 'Choose an item')}</h2><p>${t('查看可恢复的候选名称，复制或确认改名。', 'Review suggested names, copy one or confirm a rename.')}</p></div>
              <div class="pick-actions"><button type="button" data-pick="file" class="button">${t('选择文件', 'Choose file')}</button>
                <button type="button" data-pick="directory" class="button">${t('选择文件夹', 'Choose folder')}</button></div>
            </section>
            <p id="names-status" class="feedback" role="status"></p>
          </div>
        </section>
        <section id="clipboard-page" aria-labelledby="clipboard-title" hidden>
          <header class="page-header">
            <div class="page-kicker"><span class="utility-icon clipboard-icon" aria-hidden="true"></span>${t('ClipMarkFlow', 'Markdown')}</div>
            <h1 id="clipboard-title">${t('剪文渲', 'ClipMarkFlow')}</h1>
            <p>${t('复制文本后，可用快捷键或点击鼠标旁的剪贴板图标打开 Markdown 预览。', 'Copy text, then use the shortcut or click the clipboard icon by the pointer to open a Markdown preview.')}</p>
          </header>
          <section class="card" aria-labelledby="clipboard-shortcut">
            <h2 id="clipboard-shortcut">${t('全局快捷键', 'Global shortcut')}</h2>
            ${shortcutRow(actions.find(action => action.key === 'clipShortcut'))}
          </section>
        </section>
        <footer class="settings-footer">
          <p id="settings-status" class="feedback" role="status"></p>
          <button type="button" id="reset" class="button ghost" hidden>${t('撤销更改', 'Discard changes')}</button>
          <button type="button" id="save" class="button primary" disabled>${t('保存设置', 'Save settings')}</button>
        </footer>
      </main>
    </div>`;

  const language = root.querySelector('#display-language');
  const languageStatus = root.querySelector('#language-status');
  let savedLanguage;
  invoke('language_preference').then(preference => {
    savedLanguage = preference;
    language.value = preference;
    language.disabled = false;
  }).catch(error => {
    languageStatus.hidden = false;
    report(languageStatus, String(error), true);
  });
  language.addEventListener('change', async () => {
    language.disabled = true;
    languageStatus.hidden = false;
    try {
      await invoke('set_language_preference', { language: language.value });
      savedLanguage = language.value;
      report(languageStatus, t('退出并重新打开后生效。', 'Quit and reopen to apply.'));
    } catch (error) {
      language.value = savedLanguage;
      report(languageStatus, String(error), true);
    } finally {
      language.disabled = false;
    }
  });

  for (const nav of root.querySelectorAll('[data-page]')) {
    nav.addEventListener('click', () => {
      for (const button of root.querySelectorAll('[data-page]')) {
        const active = button === nav;
        if (active) button.setAttribute('aria-current', 'page');
        else button.removeAttribute('aria-current');
        root.querySelector(`#${button.dataset.page}-page`).hidden = !active;
      }
      root.querySelector('.settings-footer').hidden = nav.dataset.page === 'names';
      if (nav.dataset.page === 'names') loadMenu();
    });
  }

  const width = root.querySelector('#border-width');
  const widthValue = root.querySelector('#width-value');
  const color = root.querySelector('#border-color');
  const preview = root.querySelector('#preview-border');
  const save = root.querySelector('#save');
  const reset = root.querySelector('#reset');
  const status = root.querySelector('#settings-status');
  let snapshot;
  let draft;
  let busy = false;

  function report(element, text, error = false) {
    element.textContent = text;
    element.removeAttribute('title');
    element.classList.toggle('is-error', error);
  }

  function updateSaveState() {
    const dirty = draft && !sameSettings(draft, snapshot.settings);
    reset.hidden = !dirty;
    reset.disabled = busy;
    save.disabled = !draft || busy || (!dirty && !snapshot.storageError && !actions.some(action => snapshot[action.status]));
  }

  function renderDraft() {
    for (const action of actions) {
      const row = root.querySelector(`[data-shortcut="${action.key}"]`);
      const binding = draft[action.key];
      const keys = modifiers.filter(([modifier]) => binding[modifier]).map(([, label]) => label);
      const caps = [...keys, keyLabel(binding.key)].map(label => {
        const cap = document.createElement('kbd');
        cap.textContent = label;
        return cap;
      });
      row.querySelector('.key-list').replaceChildren(...caps);
      for (const [modifier] of modifiers) row.querySelector(`[name="${modifier}"]`).checked = binding[modifier];
      row.querySelector('select').value = binding.key;
      const note = row.querySelector('.shortcut-error');
      note.hidden = !snapshot[action.status];
      note.textContent = snapshot[action.status] ? t('未能注册当前快捷键。请修改后重试。', 'Registration failed. Try another shortcut.') : '';
      note.title = snapshot[action.status] ?? '';
    }
    width.value = draft.borderWidth;
    widthValue.value = `${draft.borderWidth} px`;
    root.querySelector(`input[name="border-mode"][value="${draft.rainbow ? 'rainbow' : 'solid'}"]`).checked = true;
    color.hidden = draft.rainbow;
    color.value = draft.color;
    preview.style.setProperty('--frame-width', `${draft.borderWidth}px`);
    preview.style.setProperty('--frame-color', draft.color);
    preview.classList.toggle('solid-frame', !draft.rainbow);
    updateSaveState();
  }

  function changed() {
    report(status, '');
    renderDraft();
  }

  function setExpanded(row, expanded) {
    row.querySelector('.binding').setAttribute('aria-expanded', String(expanded));
    row.querySelector('.shortcut-editor').hidden = !expanded;
  }

  for (const action of actions) {
    const row = root.querySelector(`[data-shortcut="${action.key}"]`);
    row.querySelector('.binding').addEventListener('click', event => {
      if (!draft) return;
      const expand = event.currentTarget.getAttribute('aria-expanded') === 'false';
      for (const block of root.querySelectorAll('.shortcut-block')) setExpanded(block, false);
      setExpanded(row, expand);
      if (expand) row.querySelector('select').focus();
    });
    row.querySelector('.finish-binding').addEventListener('click', () => {
      setExpanded(row, false);
      row.querySelector('.binding').focus();
    });
    row.querySelector('.shortcut-editor').addEventListener('change', () => {
      draft[action.key] = Object.fromEntries(modifiers.map(([modifier]) => [modifier, row.querySelector(`[name="${modifier}"]`).checked]));
      draft[action.key].key = row.querySelector('select').value;
      changed();
    });
  }
  width.addEventListener('input', () => { if (draft) { draft.borderWidth = Number(width.value); changed(); } });
  color.addEventListener('input', () => { if (draft) { draft.color = color.value; changed(); } });
  for (const radio of root.querySelectorAll('input[name="border-mode"]')) {
    radio.addEventListener('change', () => { if (draft) { draft.rainbow = radio.value === 'rainbow'; changed(); } });
  }
  reset.addEventListener('click', () => { draft = structuredClone(snapshot.settings); changed(); });
  save.addEventListener('click', async () => {
    if (save.disabled) return;
    for (const action of actions) {
      const binding = draft[action.key];
      if (!binding.ctrl && !binding.alt && !binding.win) {
        report(status, t('每个快捷键至少需要 Ctrl、Alt 或 Win 中的一项。', 'Include Ctrl, Alt or Win in each shortcut.'), true);
        return;
      }
    }
    if (actions.some((action, index) => actions.slice(index + 1).some(other => sameShortcut(draft[action.key], draft[other.key])))) {
      report(status, t('每个操作需要使用不同的快捷键。', 'Each action needs a different shortcut.'), true);
      return;
    }
    busy = true;
    updateSaveState();
    const submitted = structuredClone(draft);
    try {
      snapshot = await invoke('save_settings', { settings: submitted });
      if (sameSettings(draft, submitted)) draft = structuredClone(snapshot.settings);
      report(status, t('设置已保存', 'Settings saved'));
      renderDraft();
    } catch (error) {
      const detail = String(error);
      const action = actions.find(action => detail.startsWith(`${action.backend}:`));
      report(status, action ? t(`「${action.title}」的快捷键被占用或由 Windows 保留。`, `Shortcut unavailable for ${action.title}.`) : `${t("保存失败。", "Save failed. ")}${detail}`, true);
      status.title = detail;
    } finally {
      busy = false;
      updateSaveState();
    }
  });

  const menuLabel = root.querySelector('#menu-status');
  const toggleMenu = root.querySelector('#toggle-menu');
  const namesStatus = root.querySelector('#names-status');
  let menu;
  let menuBusy = false;

  function renderMenu() {
    menuLabel.textContent = menu.enabled ? t('已启用', 'Enabled') : menu.otherInstall ? t('另一份微械匣已注册菜单', 'Registered by another installation') : t('未启用', 'Disabled');
    menuLabel.classList.toggle('enabled', menu.enabled);
    toggleMenu.textContent = menu.enabled ? t('移除菜单', 'Remove menu') : menu.otherInstall ? t('改用此版本', 'Use this installation') : t('启用菜单', 'Enable menu');
    toggleMenu.disabled = false;
  }

  async function loadMenu() {
    if (menuBusy) return;
    menuBusy = true;
    try {
      menu = await invoke('get_menu_status');
      renderMenu();
    } catch (error) {
      menuLabel.textContent = t('状态读取失败', 'Could not read menu status');
      report(namesStatus, String(error), true);
    } finally {
      menuBusy = false;
    }
  }

  toggleMenu.addEventListener('click', async () => {
    if (!menu || menuBusy) return;
    menuBusy = true;
    toggleMenu.disabled = true;
    report(namesStatus, '');
    try {
      menu = await invoke('set_menu_enabled', { enabled: !menu.enabled });
      renderMenu();
    } catch (error) {
      report(namesStatus, `${t("无法更新右键菜单。", "Could not update context menu. ")}${error}`, true);
      toggleMenu.disabled = false;
    } finally {
      menuBusy = false;
    }
  });

  for (const button of root.querySelectorAll('[data-pick]')) {
    button.addEventListener('click', async () => {
      report(namesStatus, '');
      try { await invoke('pick_item', { directory: button.dataset.pick === 'directory' }); }
      catch (error) { report(namesStatus, `${t("无法打开选择窗口。", "Could not open picker. ")}${error}`, true); }
    });
  }

  invoke('get_settings').then(result => {
    snapshot = result;
    draft = structuredClone(result.settings);
    renderDraft();
    if (result.storageError) report(status, `${t("无法读取已保存的设置，已载入默认值。", "Loaded default settings because saved settings could not be read. ")}${result.storageError}`, true);
  }).catch(error => report(status, `${t("无法读取设置。", "Could not read settings. ")}${error}`, true));
}
