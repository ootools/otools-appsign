import { ref } from 'vue';

type Dict = Record<string, string>;

const modules = import.meta.glob('../i18n/*.json', { eager: true, import: 'default' }) as Record<string, Dict>;
const locales: Record<string, Dict> = {};
for (const [path, dict] of Object.entries(modules)) {
  const name = path.split('/').pop()?.replace(/\.json$/, '');
  if (name) locales[name] = dict;
}

export const supportedLocales = Object.keys(locales).sort();

function initialLocale(): string {
  if (typeof document !== 'undefined') {
    const fromDocument = document.documentElement.lang;
    if (fromDocument && locales[fromDocument]) return fromDocument;
  }
  const stored = typeof localStorage !== 'undefined' ? localStorage.getItem('otools:locale') : null;
  if (stored && locales[stored]) return stored;
  const nav = typeof navigator !== 'undefined' ? navigator.language : '';
  if (locales[nav]) return nav;
  const short = nav.split('-')[0];
  const match = supportedLocales.find((item) => item.startsWith(`${short}-`));
  return match ?? 'en-US';
}

let currentLocale = initialLocale();
export const localeRef = ref(currentLocale);

const listeners = new Set<() => void>();

export function locale(): string {
  return localeRef.value;
}

export function setLocale(next: string): void {
  if (!locales[next]) return;
  currentLocale = next;
  localeRef.value = next;
  try {
    localStorage.setItem('otools:locale', next);
  } catch {
    /* storage may be unavailable */
  }
  listeners.forEach((listener) => listener());
}

export function t(key: string, params?: Record<string, string | number>): string {
  const value = locales[localeRef.value]?.[key] ?? locales['en-US']?.[key] ?? locales['zh-CN']?.[key] ?? key;
  if (!params) return value;
  return value.replace(/\{(\w+)\}/g, (_match, name: string) => String(params[name] ?? ''));
}

listeners.add(() => {
  if (typeof document !== 'undefined') {
    document.documentElement.lang = currentLocale;
    document.documentElement.dir = currentLocale === 'ar-SA' ? 'rtl' : 'ltr';
  }
});

export function onLocaleChanged(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function useI18n() {
  return { t, locale, setLocale, onLocaleChanged, supportedLocales };
}

