import React, { createContext, useContext } from 'react';
import type { Language } from '../types/tally';
import { en } from './en';
import { ru, type Dict } from './ru';

const Ctx = createContext<{ lang: Language; t: Dict }>({ lang: 'ru', t: ru });
export function I18nProvider({ lang, children }: { lang: Language; children: React.ReactNode }) {
  return <Ctx.Provider value={{ lang, t: lang === 'en' ? en : ru }}>{children}</Ctx.Provider>;
}
export function useI18n() { return useContext(Ctx); }
