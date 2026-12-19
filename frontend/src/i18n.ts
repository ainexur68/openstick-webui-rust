import { useSyncExternalStore } from "react";
import zhCN from "./locales/zh-CN";

export type Lang = "en" | "zh-CN";

const storageKey = "openstick-lang";
const listeners = new Set<() => void>();

export function detectLang(): Lang {
  try {
    const stored = localStorage.getItem(storageKey);
    if (stored === "en" || stored === "zh-CN") return stored;
  } catch {}
  if (typeof navigator !== "undefined") {
    const primary = (
      navigator.languages?.[0] ||
      navigator.language ||
      ""
    ).toLowerCase();
    if (primary.startsWith("zh") && !/-(tw|hk|mo|hant)\b/.test(primary)) {
      return "zh-CN";
    }
  }
  return "en";
}

let currentLang: Lang = detectLang();

function applyLang(lang: Lang) {
  if (typeof document !== "undefined") {
    document.documentElement.lang = lang;
  }
}

applyLang(currentLang);

export function getLang(): Lang {
  return currentLang;
}

export function setLang(lang: Lang) {
  if (lang === currentLang) return;
  currentLang = lang;
  try {
    localStorage.setItem(storageKey, lang);
  } catch {}
  applyLang(lang);
  listeners.forEach((listener) => listener());
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function useLang(): Lang {
  return useSyncExternalStore(subscribe, getLang, () => "en");
}

function interpolate(
  template: string,
  vars?: Record<string, string | number>,
): string {
  if (!vars) return template;
  return template.replace(/\{(\w+)\}/g, (_, key) =>
    key in vars ? String(vars[key]) : `{${key}}`,
  );
}

export function t(
  text: string,
  vars?: Record<string, string | number>,
  lang: Lang = currentLang,
): string {
  const template = lang === "zh-CN" ? (zhCN[text] ?? text) : text;
  return interpolate(template, vars);
}

/** Context-specific translation where English reuses the same word across contexts. */
export function tc(
  key: string,
  fallback: string,
  vars?: Record<string, string | number>,
  lang: Lang = currentLang,
): string {
  const template =
    lang === "zh-CN" ? (zhCN[key] ?? zhCN[fallback] ?? fallback) : fallback;
  return interpolate(template, vars);
}

export function useI18n() {
  const lang = useLang();
  return {
    lang,
    setLang,
    t: (text: string, vars?: Record<string, string | number>) =>
      t(text, vars, lang),
    tc: (
      key: string,
      fallback: string,
      vars?: Record<string, string | number>,
    ) => tc(key, fallback, vars, lang),
  };
}

export function formatDateTime(
  value: string | number | Date,
  lang: Lang = currentLang,
) {
  return new Date(value).toLocaleString(lang === "zh-CN" ? "zh-CN" : undefined);
}

export function formatTime(
  value: string | number | Date,
  options?: Intl.DateTimeFormatOptions,
  lang: Lang = currentLang,
) {
  return new Date(value).toLocaleTimeString(
    lang === "zh-CN" ? "zh-CN" : undefined,
    options,
  );
}
