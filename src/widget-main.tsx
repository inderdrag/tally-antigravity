import React from 'react';
import ReactDOM from 'react-dom/client';
import './styles/theme.css';
import { MiniWidgetApp } from './windows/MiniWidgetApp';

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode><MiniWidgetApp /></React.StrictMode>,
);
