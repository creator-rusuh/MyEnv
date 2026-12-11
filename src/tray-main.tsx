import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import '@fontsource-variable/geist';
import '@fontsource-variable/jetbrains-mono';
import '@/styles/index.css';
import { TrayPopover } from '@/features/tray/TrayPopover';

const rootEl = document.getElementById('tray-root') ?? document.getElementById('root');
if (!rootEl) {
  throw new Error('MyEnv tray container #tray-root was not found.');
}

createRoot(rootEl).render(
  <StrictMode>
    <TrayPopover />
  </StrictMode>,
);
