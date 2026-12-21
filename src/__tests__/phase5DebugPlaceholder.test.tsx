import { fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { RouteWorkspace } from '@/features/workspace/RouteWorkspace';
import { translate, type LocaleCode } from '@/lib/i18n';
import { useAppStore } from '@/stores/useAppStore';

describe('Phase 5 Debug placeholder', () => {
  afterEach(() => {
    useAppStore.setState({ activeRoute: 'dashboard', language: 'en' });
  });

  for (const locale of ['en', 'id'] as LocaleCode[]) {
    it(`reports unavailable features honestly in ${locale}`, () => {
      useAppStore.setState({ activeRoute: 'debug', language: locale });
      const { container } = render(<RouteWorkspace />);

      expect(screen.getByRole('status')).toHaveTextContent(
        translate(locale, 'routes.debugUnavailable.logs'),
      );
      fireEvent.click(screen.getByRole('tab', { name: 'Dumps & SQL N+1' }));
      expect(screen.getByRole('status')).toHaveTextContent(
        translate(locale, 'routes.debugUnavailable.dumps'),
      );
      fireEvent.click(screen.getByRole('tab', { name: 'Mailpit :8025' }));
      expect(screen.getByRole('status')).toHaveTextContent(
        translate(locale, 'routes.debugUnavailable.mailpit'),
      );
      expect(container.querySelector('iframe')).toBeNull();
    });
  }
});
