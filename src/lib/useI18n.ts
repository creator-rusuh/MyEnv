import { useCallback } from 'react';
import { translate } from '@/lib/i18n';
import { useAppStore } from '@/stores/useAppStore';

export function useI18n() {
  const language = useAppStore((state) => state.language);

  const t = useCallback(
    (key: string, params?: Record<string, string | number>) => translate(language, key, params),
    [language],
  );

  return { t, language };
}
