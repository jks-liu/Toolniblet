const systemLanguage = await window.__TAURI__?.core.invoke('ui_language')
  .catch(() => navigator.language) ?? navigator.language;
const chinese = /^zh(?:-|$)/i.test(systemLanguage);
document.documentElement.lang = chinese ? 'zh-CN' : 'en';
document.title = chinese ? 'Toolniblet 微械匣' : 'Toolniblet';

export function t(chineseText, englishText) {
  return chinese ? chineseText : englishText;
}
