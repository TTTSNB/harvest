import '@fontsource/federo/latin-400.css';
import '@fontsource/inter/latin-400.css';
import '@fontsource/inter/latin-500.css';
import '@fontsource/inter/latin-600.css';
import '@fontsource/inter/latin-700.css';
import '@fontsource/ibm-plex-mono/latin-400.css';
import '@fontsource/ibm-plex-mono/latin-600.css';
import './theme.css';
import './print.css';
import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import App from './App';
import { Clock, today } from './clock';

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <Clock.Provider value={today}>
      <App />
    </Clock.Provider>
  </StrictMode>,
);
