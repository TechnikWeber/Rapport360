// One API for three environments:
//  * inside the Tauri app  → `invoke` (in-process Rust)
//  * the built-in LAN page → HTTP JSON to the same commands (`/api/<command>`)
//  * plain `vite dev`      → an in-memory mock, so the UI can be developed without Rust
import type {
  AppInfo,
  BnetzaStatus,
  ConfirmationReport,
  LiveState,
  LocationGuess,
  Place,
  RigSettings,
  ServiceCredentialsForm,
  ServiceId,
  ServiceSettings,
  ServiceStatus,
  QsoUploadState,
  Novelty,
  NoveltyArgs,
  StationSuggestions,
  Suggestions,
  WsjtxSettings,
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
  stations: () => call<StationProfile[]>('stations'),
  novelty: (args: NoveltyArgs) => call<Novelty[]>('novelty', { args }),
  setCallNote: (callsign: string, note: string) => call<void>('set_call_note', { callsign, note }),
  useStation: (id: string) => call<void>('use_station', { id }),
  deleteStation: (id: string) => call<void>('delete_station', { id }),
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
  setCredentials: (service: 'qrz' | 'hamqth' | 'aprsfi', username: string, password: string) =>
    call<void>('set_credentials', { service, username, password }),
  clearCredentials: (service: 'qrz' | 'hamqth' | 'aprsfi') => call<void>('clear_credentials', { service }),
  importAdif: (path: string) => call<ImportReport>('import_adif', { path }),
  exportAdif: (path: string, charset: string) => call<number>('export_adif', { path, charset }),
  lanStart: (port?: number) => call<LanInfo>('lan_start', { port: port ?? null }),
  lanStop: () => call<void>('lan_stop'),
  lanStatus: () => call<LanInfo | null>('lan_status'),
  suggestCalls: (prefix: string, limit = 8) => call<Suggestions>('suggest_calls', { prefix, limit }),
  getQso: (id: string) => call<Qso | null>('get_qso', { id }),
  updateQso: (qso: Qso) => call<Qso>('update_qso', { qso }),
  liveState: () => call<LiveState>('live_state'),
  bnetzaStatus: () => call<BnetzaStatus>('bnetza_status'),
  updateBnetza: (force = false) => call<BnetzaStatus>('update_bnetza', { force }),
  stationSuggestions: (callsign: string) => call<StationSuggestions>('station_suggestions', { callsign }),
  geolocateIp: () => call<LocationGuess>('geolocate_ip'),
  geocode: (query: string) => call<Place[]>('geocode', { query }),
  uploadStatus: () => call<ServiceStatus[]>('upload_status'),
  uploadStates: (ids: string[]) => call<QsoUploadState[]>('upload_states', { ids }),
  saveServiceSettings: (service: ServiceId, settings: ServiceSettings) => call<void>('save_service_settings', { service, settings }),
  setServiceCredentials: (service: ServiceId, form: ServiceCredentialsForm) => call<void>('set_service_credentials', { service, form }),
  clearServiceCredentials: (service: ServiceId) => call<void>('clear_service_credentials', { service }),
  uploadBacklog: (service: ServiceId) => call<number>('upload_backlog', { service }),
  retryUploads: (service: ServiceId) => call<number>('retry_uploads', { service }),
  uploadNow: (service: ServiceId) => call<ServiceStatus[]>('upload_now', { service }),
  lotwDownload: () => call<ConfirmationReport>('lotw_download_confirmations'),
  dclConnect: () => call<string>('dcl_connect'),
  dclCheck: () => call<{ callsigns: string[] }>('dcl_check'),
  qrzCheck: () => call<string>('qrz_check'),
  rigSettings: () => call<RigSettings>('rig_settings'),
  saveRigSettings: (settings: RigSettings) => call<void>('save_rig_settings', { settings }),
  rigModels: () => call<[number, string, string][]>('rig_models'),
  wsjtxSettings: () => call<WsjtxSettings>('wsjtx_settings'),
  saveWsjtxSettings: (settings: WsjtxSettings) => call<void>('save_wsjtx_settings', { settings }),
};

/** Opens a web address in the system browser (or a new tab on the LAN page). */
export async function openUrl(url: string) {
  if (transport === 'tauri') {
    const { openUrl: open } = await import('@tauri-apps/plugin-opener');
    await open(url);
  } else {
    window.open(url, '_blank', 'noopener');
  }
}
