import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';
import { CommandPalette } from '@/features/command-palette/CommandPalette';
import { useAppStore } from '@/stores/useAppStore';

describe('command palette focus', () => {
  beforeEach(() => {
    useAppStore.setState({ activeDrawer: 'none', language: 'en' });
  });

  function openPalette() {
    render(
      <>
        <button type="button">Open palette</button>
        <CommandPalette />
      </>,
    );
    const opener = screen.getByRole('button', { name: 'Open palette' });
    opener.focus();
    act(() => useAppStore.getState().setActiveDrawer('commandPalette'));
    return { opener, dialog: screen.getByRole('dialog') };
  }

  it('focuses search, wraps Tab in both directions, and restores focus on Escape', () => {
    const { opener, dialog } = openPalette();
    const input = within(dialog).getByRole('searchbox');
    const buttons = within(dialog).getAllByRole('button');
    const last = buttons[buttons.length - 1]!;
    expect(input).toHaveFocus();

    fireEvent.keyDown(input, { key: 'Tab', shiftKey: true });
    expect(last).toHaveFocus();
    fireEvent.keyDown(last, { key: 'Tab' });
    expect(input).toHaveFocus();

    fireEvent.keyDown(input, { key: 'Escape' });
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(opener).toHaveFocus();
  });

  it('keeps the close button reachable and wraps after filtering to no results', () => {
    const { dialog } = openPalette();
    const input = within(dialog).getByRole('searchbox');
    fireEvent.change(input, { target: { value: 'no such command 12345' } });
    const close = within(dialog).getByRole('button');
    fireEvent.keyDown(input, { key: 'Tab', shiftKey: true });
    expect(close).toHaveFocus();
    fireEvent.keyDown(close, { key: 'Tab' });
    expect(input).toHaveFocus();
  });

  it('does not steal focus back when opening a different drawer', () => {
    const { opener, dialog } = openPalette();
    act(() => useAppStore.getState().setActiveDrawer('terminal'));
    expect(dialog).not.toBeInTheDocument();
    expect(opener).not.toHaveFocus();
  });
});
