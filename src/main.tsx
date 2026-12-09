import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import '@fontsource-variable/geist';
import '@fontsource-variable/jetbrains-mono';
import '@/styles/index.css';
import { App } from '@/App';

const rootEl = document.getElementById('root');
if (!rootEl) {
  throw new Error('MyEnv root container #root was not found.');
}

createRoot(rootEl).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
