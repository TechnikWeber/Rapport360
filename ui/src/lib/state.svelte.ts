import { api } from './api';
import type { AppInfo, Qso, TimeStatus } from './types';

export interface Toast {
  id: number;
  message: string;
  kind: 'info' | 'success' | 'error';
  action?: { label: string; run: () => void };
}

export const app = $state({
  info: null as AppInfo | null,
  recent: [] as Qso[],
  online: typeof navigator === 'undefined' ? true : navigator.onLine,
  time: null as TimeStatus | null,
  toasts: [] as Toast[],
  tab: 'log' as 'log' | 'map' | 'book' | 'settings',
});

let toastId = 0;

export function toast(message: string, kind: Toast['kind'] = 'info', action?: Toast['action'], ms = 6000) {
  const id = ++toastId;
  app.toasts = [...app.toasts.slice(-2), { id, message, kind, action }];
  setTimeout(() => {
    app.toasts = app.toasts.filter((t) => t.id !== id);
  }, ms);
}

export async function refreshInfo() {
  try {
    app.info = await api.appInfo();
  } catch (e) {
    toast(String((e as Error).message), 'error');
  }
}

export async function refreshRecent() {
  try {
    app.recent = await api.recent(100);
  } catch (e) {
    toast(String((e as Error).message), 'error');
  }
}

export async function refreshTime() {
  try {
    app.time = await api.timeStatus();
  } catch {
    app.time = null;
  }
}

export function watchOnline() {
  const update = () => (app.online = navigator.onLine);
  window.addEventListener('online', update);
  window.addEventListener('offline', update);
  return () => {
    window.removeEventListener('online', update);
    window.removeEventListener('offline', update);
  };
}

export type Theme = 'system' | 'light' | 'dark' | 'contrast';

export function applyTheme(theme: Theme) {
  const root = document.documentElement;
  if (theme === 'system') root.removeAttribute('data-theme');
  else root.setAttribute('data-theme', theme);
  try {
    localStorage.setItem('r360-theme', theme);
  } catch {
    /* ignore */
  }
}

export function savedTheme(): Theme {
  try {
    const t = localStorage.getItem('r360-theme');
    if (t === 'light' || t === 'dark' || t === 'contrast' || t === 'system') return t;
  } catch {
    /* ignore */
  }
  return 'system';
}
