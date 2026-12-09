import enBundle from '../../public/locales/en.json';
import idBundle from '../../public/locales/id.json';

export type LocaleCode = 'en' | 'id';

type TranslationDict = Record<string, unknown>;

const builtInLocales: Record<LocaleCode, TranslationDict> = {
  en: enBundle as TranslationDict,
  id: idBundle as TranslationDict,
};

const dropInOverrides: Partial<Record<LocaleCode, TranslationDict>> = {};

function lookupPath(dict: TranslationDict, key: string): string | undefined {
  const parts = key.split('.');
  let current: unknown = dict;

  for (const part of parts) {
    if (typeof current !== 'object' || current === null || !(part in current)) {
      return undefined;
    }
    current = (current as Record<string, unknown>)[part];
  }

  return typeof current === 'string' ? current : undefined;
}

export function registerLocaleOverride(locale: LocaleCode, overrides: TranslationDict): void {
  dropInOverrides[locale] = overrides;
}

export function clearLocaleOverrides(): void {
  delete dropInOverrides.en;
  delete dropInOverrides.id;
}

export function translate(
  locale: LocaleCode,
  key: string,
  params?: Record<string, string | number>,
): string {
  const override = dropInOverrides[locale];
  const raw =
    (override ? lookupPath(override, key) : undefined) ??
    lookupPath(builtInLocales[locale], key) ??
    lookupPath(builtInLocales.en, key) ??
    key;

  if (!params) {
    return raw;
  }

  return raw.replace(/\{(\w+)\}/g, (_match, token: string) => {
    const replacement = params[token];
    return replacement === undefined ? `{${token}}` : String(replacement);
  });
}

export function getLocaleDirection(locale: LocaleCode): 'ltr' | 'rtl' {
  void locale;
  return 'ltr';
}
