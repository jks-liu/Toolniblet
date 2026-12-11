import { t } from './i18n.js';

function feedback(element, text, error = false) {
  element.textContent = text;
  element.classList.toggle('is-error', error);
}

function escapeCloses(close, isBusy) {
  window.addEventListener('keydown', event => {
    if (event.key === 'Escape' && !event.isComposing && !isBusy()) close();
  });
}

export function renderEditor(root, invoke, close, listen) {
  root.innerHTML = `
    <main class="dialog-shell editor-shell">
      <header class="dialog-header"><div class="page-kicker"><span class="utility-icon window-icon" aria-hidden="true"></span> ${t('窗米酱', 'WinNymio')}</div>
        <h1>${t('窗口标题', 'Window title')}</h1><p id="target-window" class="target-window"></p></header>
      <form id="title-form" class="dialog-form">
        <label class="field-label" for="window-title">${t('自定义标题', 'Custom title')}</label>
        <input class="text-input" id="window-title" placeholder="${t('例如：项目资料', 'Example: Project files')}" maxlength="160" autocomplete="off" disabled>
        <p id="title-status" class="feedback" role="status"></p>
        <footer class="dialog-footer"><button type="button" class="button danger" id="remove-title" hidden>${t('移除标记', 'Remove mark')}</button>
          <div class="dialog-actions"><button type="button" class="button" id="cancel-title">${t('取消', 'Cancel')}</button>
            <button type="submit" class="button primary" id="apply-title" disabled>${t('应用标题', 'Apply title')}</button></div></footer>
      </form>
    </main>`;

  const input = root.querySelector('#window-title');
  const target = root.querySelector('#target-window');
  const status = root.querySelector('#title-status');
  const apply = root.querySelector('#apply-title');
  const remove = root.querySelector('#remove-title');
  let draft;
  let pending = false;
  let refresh = 0;

  function update() {
    input.disabled = !draft || pending;
    remove.disabled = !draft || pending;
    apply.disabled = !draft || pending || !input.value.trim() || [...input.value.trim()].length > 80;
    remove.hidden = !draft?.title;
  }

  async function load() {
    const request = ++refresh;
    try {
      const editor = await invoke('get_editor');
      if (request !== refresh) return;
      draft = editor;
      input.value = draft.title ?? '';
      target.textContent = draft.windowTitle || t('未命名窗口', 'Untitled window');
      target.title = draft.windowTitle;
      feedback(status, '');
      update();
      input.focus();
      input.select();
    } catch {
      if (request !== refresh) return;
      draft = undefined;
      target.textContent = t('目标窗口已关闭', 'The target window has closed');
      update();
    }
  }

  async function submit(title) {
    if (!draft || pending) return;
    const id = draft.id;
    pending = true;
    update();
    feedback(status, '');
    try {
      await invoke('set_window_title', { id, title });
      if (draft?.id === id) await close();
    } catch (error) {
      feedback(status, `${t("无法更新窗口标记。", "Could not update window mark. ")}${error}`, true);
    } finally {
      pending = false;
      update();
    }
  }

  input.addEventListener('input', () => {
    feedback(status, [...input.value.trim()].length > 80 ? t('标题最多可输入 80 个字符。', 'Titles can contain up to 80 characters.') : '', true);
    update();
  });
  root.querySelector('#title-form').addEventListener('submit', event => {
    event.preventDefault();
    if (!apply.disabled) submit(input.value.trim());
  });
  remove.addEventListener('click', () => submit(null));
  root.querySelector('#cancel-title').addEventListener('click', close);
  escapeCloses(close, () => pending);
  listen('title-target-changed', load).then(load).catch(load);
}

export function renderDecoder(root, invoke, close) {
  root.innerHTML = `
    <main class="dialog-shell decode-shell">
      <header class="dialog-header"><div class="page-kicker"><span class="utility-icon name-icon" aria-hidden="true">Aa</span> ${t('名码复原', 'NameDecodex')}</div>
        <h1>${t('恢复文件名', 'Recover filename')}</h1></header>
      <section class="source-box" id="original" aria-label="${t('原名称', 'Original name')}" hidden>
        <span class="source-kind" id="source-kind"></span><strong id="source-name"></strong><span class="source-path" id="source-path"></span>
      </section>
      <form class="dialog-form decode-form" id="decode-form">
        <fieldset id="candidate-section" class="candidate-section" hidden><legend>${t('候选名称', 'Suggested names')}</legend>
          <div id="candidate-list" class="candidate-list"></div></fieldset>
        <div id="rename-fields" class="rename-fields" hidden>
          <label class="field-label" for="new-name">${t('新名称', 'New name')}</label>
          <input type="text" class="text-input" id="new-name" autocomplete="off" spellcheck="false" maxlength="255">
        </div>
        <p id="decode-status" class="feedback" role="status">${t('正在读取文件名…', 'Reading filename…')}</p>
        <footer class="dialog-footer"><div class="dialog-actions"><button type="button" class="button" id="cancel-decode">${t('关闭', 'Close')}</button>
          <button type="submit" class="button primary" id="confirm-decode" hidden disabled>${t('确认改名', 'Confirm rename')}</button></div></footer>
      </form>
    </main>`;

  const status = root.querySelector('#decode-status');
  const input = root.querySelector('#new-name');
  const confirm = root.querySelector('#confirm-decode');
  const cancel = root.querySelector('#cancel-decode');
  const list = root.querySelector('#candidate-list');
  let original;
  let pending = false;
  let complete = false;

  function update() {
    confirm.disabled = !original || pending || complete || !input.value.trim() || input.value === original.name;
    input.disabled = pending || complete;
    for (const radio of list.querySelectorAll('input')) radio.checked = radio.value === input.value;
  }

  function candidateRow(candidate, index) {
    const row = document.createElement('div');
    row.className = 'candidate-row';
    row.innerHTML = `<label class="candidate-option"><input type="radio" name="candidate"><span><strong></strong><small></small></span></label>
      <button type="button" class="button compact copy-candidate">${t('复制', 'Copy')}</button>`;
    row.querySelector('strong').textContent = candidate.name;
    row.querySelector('small').textContent = `${index === 0 ? t('优先候选 · ', 'Best match · ') : ''}${candidate.from} → ${candidate.to}`;
    const radio = row.querySelector('input');
    radio.value = candidate.name;
    radio.addEventListener('change', () => {
      input.value = radio.value;
      feedback(status, '');
      update();
    });
    const copy = row.querySelector('button');
    copy.setAttribute('aria-label', `${t("复制", "Copy")} ${candidate.name}`);
    copy.addEventListener('click', async () => {
      try {
        await invoke('copy_name', { name: candidate.name });
        feedback(status, t('已复制候选名称', 'Name copied'));
      } catch (error) {
        feedback(status, `${t("复制失败。", "Copy failed. ")}${error}`, true);
      }
    });
    return row;
  }

  invoke('get_decode_preview').then(result => {
    original = result;
    root.querySelector('#source-kind').textContent = result.isDirectory ? t('原文件夹名', 'Original folder name') : t('原文件名', 'Original filename');
    root.querySelector('#source-name').textContent = result.name;
    const parent = root.querySelector('#source-path');
    parent.textContent = result.parent;
    parent.title = result.parent;
    root.querySelector('#original').hidden = false;
    root.querySelector('#candidate-section').hidden = result.candidates.length === 0;
    list.replaceChildren(...result.candidates.map(candidateRow));
    input.value = result.candidates[0]?.name ?? result.name;
    feedback(status, result.candidates.length ? '' : t('没有找到可可靠转换的候选。你可以手动输入新名称。', 'No reliable matches. Enter a new name manually.'));
    root.querySelector('#rename-fields').hidden = false;
    confirm.hidden = false;
    update();
  }).catch(error => feedback(status, `${t("无法打开所选项目。", "Could not open item. ")}${error}`, true));

  input.addEventListener('input', () => { feedback(status, ''); update(); });
  cancel.addEventListener('click', close);
  escapeCloses(close, () => pending);
  root.querySelector('#decode-form').addEventListener('submit', async event => {
    event.preventDefault();
    if (confirm.disabled) return;
    pending = true;
    update();
    feedback(status, t('正在改名…', 'Renaming…'));
    try {
      const name = await invoke('rename_item', { name: input.value });
      complete = true;
      root.querySelector('#candidate-section').hidden = true;
      root.querySelector('#rename-fields').hidden = true;
      confirm.hidden = true;
      feedback(status, t(`已改名为「${name}」`, `Renamed to “${name}”`));
      cancel.focus();
    } catch (error) {
      feedback(status, `${t("改名失败。", "Rename failed. ")}${error}`, true);
    } finally {
      pending = false;
      update();
    }
  });
}
