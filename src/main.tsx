import React from 'react';
import ReactDOM from 'react-dom/client';
import App from './App';
import { I18nProvider } from './i18n/I18nProvider';
import { NetworkApp } from './network/NetworkApp';
import { isNetworkWindow } from './services/tauriClient';
import './styles.css';

// ネットワーク図のウインドウも同じページを読み込むので、ウインドウのラベルで画面を分ける
const Root = isNetworkWindow() ? NetworkApp : App;

ReactDOM.createRoot(document.getElementById('root') as HTMLElement).render(
  <React.StrictMode>
    <I18nProvider>
      <Root />
    </I18nProvider>
  </React.StrictMode>,
);
