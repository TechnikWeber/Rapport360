// One API for three environments:
//  * inside the Tauri app  → `invoke` (in-process Rust)
//  * the built-in LAN page → HTTP JSON to the same commands (`/api/<command>`)
//  * plain `vite dev`      → an in-memory mock, so the UI can be developed without Rust
import type {
  AppInfo,
  FixOutcome,
  FixStep,
  ImportReport,
  LanInfo,
  LogResult,
  LookupView,
  MapData,
  Prefill,
  Qso,
  QsoDraft,
  StationProfile,
  TimeStatus,
  Undone,
} from './types';

type Transport = 'tauri' | 'http' | 'mock';

function detectTransport(): Transport {
  if (typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window) return 'tauri';
  if (import.meta.env.DEV && !import.meta.env.VITE_API) return 'mock';
  return 'http';
}

export const transport: Transport = detectTransport();

/** Errors from the backend: either a message or a list of validation issues. */
export class ApiError extends Error {
  issues: import('./types').Issue[];
  constructor(message: string, issues: import('./types').Issue[] = []) {
    super(message);
    this.issues = issues;
  }
}

function toError(e: unknown): ApiError {
  if (e instanceof ApiError) return e;
  if (typeof e === 'object' && e !== null && 'issues' in e) {
    const obj = e as { message?: string; issues: import('./types').Issue[] };
    return new ApiError(obj.message ?? 'invalid', obj.issues);
  }
  if (typeof e === 'object' && e !== null && 'message' in e) {
    return new ApiError(String((e as { message: unknown }).message));
  }
  return new ApiError(String(e));
}

async function call<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  try {
    if (transport === 'tauri') {
      const { invoke } = await import('@tauri-apps/api/core');
      return await invoke<T>(command, args);
    }
    if (transport === 'mock') {
      const { mock } = await import('./mock');
      return (await mock(command, args)) as T;
    }
    const token = new URLSearchParams(location.search).get('token') ?? sessionStorage.getItem('r360-token') ?? '';
    if (token) sessionStorage.setItem('r360-token', token);
    const res = await fetch(`/api/${command}`, {
      method: 'POST',
      headers: { 'content-type': 'application/json', authorization: `Bearer ${token}` },
      body: JSON.stringify(args),
    });
    const body = await res.json().catch(() => ({}));
    if (!res.ok) throw body;
    return body as T;
  } catch (e) {
    throw toError(e);
  }
}

export const api = {
  appInfo: () => call<AppInfo>('app_info'),
  saveStation: (profile: StationProfile) => call<void>('save_station', { profile }),
  prefill: (freq: string | null, band: string | null, mode: string | null, submode: string | null) =>
    call<Prefill>('prefill', { freq, band, mode, submode }),
  logQso: (draft: QsoDraft) => call<LogResult>('log_qso', { draft }),
  recent: (limit = 50) => call<Qso[]>('recent', { limit }),
  deleteQso: (id: string) => call<void>('delete_qso', { id }),
  undo: () => call<Undone | null>('undo'),
  lookup: (callsign: string) => call<LookupView>('lookup', { callsign }),
  timeStatus: () => call<TimeStatus>('time_status'),
  timeFixSteps: () => call<FixStep[]>('time_fix_steps'),
  timeFix: (stepId: string) => call<FixOutcome>('time_fix', { stepId }),
  mapData: () => call<MapData>('map_data'),
  setCredentials: (service: 'qrz' | 'hamqth', username: string, password: string) =>
    call<void>('set_credentials', { service, username, password }),
  clearCredentials: (service: 'qrz' | 'hamqth') => call<void>('clear_credentials', { service }),
  importAdif: (path: string) => call<ImportReport>('import_adif', { path }),
  exportAdif: (path: string, charset: string) => call<number>('export_adif', { path, charset }),
  lanStart: (port?: number) => call<LanInfo>('lan_start', { port: port ?? null }),
  lanStop: () => call<void>('lan_stop'),
  lanStatus: () => call<LanInfo | null>('lan_status'),
};
