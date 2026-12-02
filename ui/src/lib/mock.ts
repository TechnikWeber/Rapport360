// In-memory backend for `pnpm dev` in a plain browser (no Rust needed) and for
// the README screenshots. All callsigns and names here are made up.
import type {
  QsoUploadState,
  LiveState,
  LookupView,
  MapData,
  Prefill,
  Qso,
  QsoDraft,
  ServiceStatus,
  StationProfile,
  Suggestions,
  TimeStatus,
} from './types';

const params = new URLSearchParams(typeof location === 'undefined' ? '' : location.search);
const firstRun = params.has('setup');

let station: StationProfile | null = firstRun
  ? null
  : { id: 'mock-station', name: 'Home', station_callsign: 'DK9XX', my_gridsquare: 'JO62QM', my_dok: 'D01' };
let stations: StationProfile[] = [
  ...(station ? [station] : []),
  { id: 'mock-club', name: 'Club DL0XYZ', station_callsign: 'DL0XYZ', my_gridsquare: 'JO62QM', my_dok: 'D01', kind: 'club', licence_class: 'A' },
  { id: 'mock-training', name: 'Ausbildung DN1XYZ', station_callsign: 'DN1XYZ', my_gridsquare: 'JO62QM', kind: 'training', licence_class: 'N' },
];
// `?profile=mock-training` starts with another profile (screenshots)
if (params.get('profile')) station = stations.find((x) => x.id === params.get('profile')) ?? station;

const now = Date.now();
const iso = (msAgo: number) => new Date(now - msAgo).toISOString();
const H = 3600e3;
const D = 24 * H;
const qsos: Qso[] = [
  { id: '1', call: 'OE3XYZ', start: iso(1 * H), band: '40m', freq_hz: 7_142_000, mode: 'SSB', submode: 'LSB', rst_sent: '59', rst_rcvd: '57', name: 'Franz', qth: 'St. Pölten', gridsquare: 'JN78', my_gridsquare: 'JO62QM', extra: { LOTW_QSL_SENT: 'Y', EQSL_QSL_SENT: 'Y', DCL_QSL_SENT: 'Y' } },
  { id: '2', call: 'DL1ABC', start: iso(1 * D), band: '80m', freq_hz: 3_650_000, mode: 'SSB', submode: 'LSB', rst_sent: '59', rst_rcvd: '59', name: 'Hans', qth: 'Bühl', gridsquare: 'JN48KG', dok: 'A01', my_gridsquare: 'JO62QM', extra: { LOTW_QSL_SENT: 'Y', EQSL_QSL_SENT: 'Y', CLUBLOG_QSO_UPLOAD_STATUS: 'Y', DCL_QSL_SENT: 'Y' } },
  { id: '3', call: 'W1AW', start: iso(5 * D), band: '20m', freq_hz: 14_025_000, mode: 'CW', rst_sent: '599', rst_rcvd: '579', gridsquare: 'FN31PR', my_gridsquare: 'JO62QM', extra: { LOTW_QSL_SENT: 'Y', LOTW_QSL_RCVD: 'Y', EQSL_QSL_SENT: 'Y', CLUBLOG_QSO_UPLOAD_STATUS: 'Y', DCL_QSL_SENT: 'Y' } },
  { id: '4', call: 'VK2XYZ', start: iso(40 * D), band: '20m', freq_hz: 14_074_000, mode: 'FT8', rst_sent: '-12', rst_rcvd: '-18', gridsquare: 'QF56', my_gridsquare: 'JO62QM', extra: { LOTW_QSL_SENT: 'N', EQSL_QSL_SENT: 'Y', CLUBLOG_QSO_UPLOAD_STATUS: 'Y', DCL_QSL_SENT: 'Y' , APP_RAPPORT360_CHANGED: 'lotw' } },
  { id: '5', call: 'JA1XYZ', start: iso(120 * D), band: '15m', freq_hz: 21_074_000, mode: 'FT8', rst_sent: '-08', rst_rcvd: '-15', gridsquare: 'PM95', my_gridsquare: 'JO62QM' },
  { id: '6', call: 'EA8XYZ', start: iso(200 * D), band: '10m', freq_hz: 28_400_000, mode: 'SSB', submode: 'USB', rst_sent: '59', rst_rcvd: '59', gridsquare: 'IL18', my_gridsquare: 'JO62QM' },
  { id: '7', call: 'DL1ABC', start: iso(300 * D), band: '40m', freq_hz: 7_030_000, mode: 'CW', rst_sent: '599', rst_rcvd: '599', name: 'Hans', gridsquare: 'JN48KG', dok: 'A01', my_gridsquare: 'JO62QM' },
];

const known: { call: string; name: string; qth: string; class?: string }[] = [
  { call: 'DL1ABC', name: 'Hans', qth: 'Bühl', class: 'A' },
  { call: 'DL1ABD', name: 'Doris Beispiel', qth: 'Leipzig', class: 'A' },
  { call: 'DL1ABE', name: 'Erik Probe', qth: 'Kiel', class: 'E' },
  { call: 'DL1ABF', name: 'Frank Muster', qth: 'Ulm', class: 'A' },
  { call: 'DL1ABK', name: 'Karin Test', qth: 'Trier', class: 'N' },
  { call: 'DK9XX', name: 'Max Mustermann', qth: 'Berlin', class: 'A' },
];

const notes: Record<string, string> = {};

const delay = (ms: number) => new Promise((r) => setTimeout(r, ms));

function prefill(freq: string | null, band: string | null, mode: string | null): Prefill {
  let hz: number | null = null;
  if (freq) {
    const f = freq.replace(',', '.');
    const v = parseFloat(f);
    hz = f.includes('.') ? Math.round(v * 1e6) : v >= 1000 ? Math.round(v * 1e3) : Math.round(v * 1e6);
  }
  const bandFor = (h: number) =>
    h >= 14e6 && h <= 14.35e6 ? '20m' : h >= 7e6 && h <= 7.3e6 ? '40m' : h >= 3.5e6 && h <= 4e6 ? '80m' : h >= 144e6 && h <= 148e6 ? '2m' : null;
  let m = mode;
  let reason: string | null = null;
  if (!m && hz && Math.abs(hz - 14_074_000) < 3000) {
    m = 'FT8';
    reason = 'digital_dial_frequency';
  }
  const report = !m ? null : m === 'CW' || m === 'RTTY' ? '599' : m === 'FT8' || m === 'FT4' ? '-10' : '59';
  return { freq_hz: hz, band: band ?? (hz ? bandFor(hz) : null), mode: m, submode: null, report, mode_reason: reason };
}

function suggestions(prefix: string): Suggestions {
  const p = prefix.toUpperCase();
  if (p.length < 2) return { completion: null, items: [] };
  const items = known
    .filter((k) => k.call.startsWith(p))
    .map((k) => {
      const mine = qsos.filter((q) => q.call === k.call);
      return {
        call: k.call,
        worked: mine.length,
        last_qso: mine[0]?.start ?? null,
        name: k.name,
        qth: k.qth,
        class: k.class ?? null,
        lotw: k.call !== 'DL1ABK',
        eqsl_ag: k.call === 'DL1ABD',
      };
    })
    .sort((a, b) => b.worked - a.worked || a.call.localeCompare(b.call));
  return { completion: items[0] && items[0].call !== p ? items[0].call : null, items };
}

function lookup(callsign: string): LookupView {
  const call = callsign.toUpperCase();
  const mine = qsos.filter((q) => q.call === call);
  const k = known.find((x) => x.call === call);
  return {
    r360: {
      call,
      base_call: call,
      profile: {
        name: k?.name ?? 'Hans',
        qth: k?.qth ?? 'Bühl',
        gridsquare: 'JN48KG',
        country: 'Fed. Rep. of Germany',
        dxcc: 230,
        cq_zone: 14,
        itu_zone: 28,
        continent: 'EU',
        utc_offset: 1,
        license_class: k?.class ?? 'A',
        lotw_user: true,
        lotw_last_upload: iso(2 * D),
        eqsl_ag: true,
        other_calls: [],
        pota_activations: 42,
        field_sources: { name: 'bnetza', qth: 'bnetza', gridsquare: 'pota', country: 'country_file' },
        position_is_approximate: false,
      },
      timeline: [
        { at: iso(5 * H), date_only: false, source: 'psk_reporter', kind: 'heard', title: 'heard by OE3XYZ JN78 (-12 dB)', band: '40m', mode: 'FT8', reference: 'OE3XYZ' },
        { at: iso(2 * D), date_only: false, source: 'lotw', kind: 'lotw_upload', title: 'LoTW upload' },
        { at: iso(9 * D), date_only: true, source: 'pota', kind: 'pota_activation', title: 'DE-0123 Schwarzwald – 61 QSOs', mode: 'CW/SSB', reference: 'DE-0123' },
        ...mine.map((q) => ({ at: q.start, date_only: false, source: 'own_log' as const, kind: 'own_qso' as const, title: `QSO ${q.band} ${q.submode ?? q.mode}`, band: q.band ?? null, mode: q.mode })),
      ],
      sources: [
        { source: 'qrz', state: 'not_configured' },
        { source: 'ham_qth', state: 'not_configured' },
        { source: 'bnetza', state: 'fresh' },
        { source: 'pota', state: 'fresh' },
        { source: 'psk_reporter', state: 'fresh' },
        { source: 'lotw', state: 'fresh' },
        { source: 'eqsl', state: 'fresh' },
        { source: 'country_file', state: 'fresh' },
      ],
    },
    history: {
      base_call: call,
      qso_count: mine.length,
      first: mine.at(-1)?.start ?? null,
      last: mine[0]?.start ?? null,
      slots: [...new Set(mine.map((q) => `${q.band} ${q.submode ?? q.mode}`))],
      qsos: mine,
    },
    neighbors: [{ call: 'DL1ABF', gridsquare: 'JN48KF', dok: 'A01', distance_km: 4.1, qso_count: 1, last_qso: iso(30 * D) }],
    same_dok: ['DL1ABF'],
    heard_by_known: ['OE3XYZ'],
    note: notes[call] ?? (call === 'DL1ABC' ? 'Sohn heißt Max, baut Magnetloop-Antennen' : null),
    path: { distance_km: 556, bearing_deg: 218, long_path_km: 39474 },
  };
}

const services: ServiceStatus[] = [
  {
    service: 'lotw',
    settings: { enabled: true, auto: true, tqsl_path: null, station_location: 'Home', qth_nickname: null },
    counts: { pending: 2, retrying: 0, sent: 1284, failed: 0, last_error: null, last_sent: iso(1 * H), next_attempt: null },
    failures: [],
    account: { configured: true, username: 'DK9XX', has_api_key: false },
    error: null,
    tqsl: { path: '/usr/bin/tqsl', locations: [{ name: 'Home', call: 'DK9XX', grid: 'JO62QM' }, { name: 'Portable', call: 'DK9XX/P', grid: null }] },
  },
  {
    service: 'eqsl',
    settings: { enabled: true, auto: true, tqsl_path: null, station_location: null, qth_nickname: null },
    counts: { pending: 0, retrying: 0, sent: 1190, failed: 1, last_error: 'Result: 0 out of 1 records added', last_sent: iso(1 * H), next_attempt: null },
    failures: [{ qso_id: '6', call: 'EA8XYZ', start: iso(200 * D), error: 'Bad record: date out of range' }],
    account: { configured: true, username: 'DK9XX', has_api_key: false },
    error: null,
    tqsl: null,
  },
  {
    service: 'qrz',
    settings: { enabled: false, auto: false, tqsl_path: null, station_location: null, qth_nickname: null },
    counts: { pending: 0, retrying: 0, sent: 0, failed: 0, last_error: null, last_sent: null, next_attempt: null },
    failures: [],
    account: { configured: false, username: null, has_api_key: false },
    error: null,
    tqsl: null,
  },
  {
    service: 'clublog',
    settings: { enabled: true, auto: true, tqsl_path: null, station_location: null, qth_nickname: null },
    counts: { pending: 3, retrying: 3, sent: 980, failed: 0, last_error: 'timeout', last_sent: iso(3 * H), next_attempt: new Date(now + 14 * 60e3).toISOString() },
    failures: [],
    account: { configured: true, username: 'dk9xx@example.org', has_api_key: true },
    error: null,
    tqsl: null,
  },
  {
    service: 'dcl',
    settings: { enabled: true, auto: true, tqsl_path: null, station_location: null, qth_nickname: null },
    counts: { pending: 0, retrying: 0, sent: 1250, failed: 0, last_error: null, last_sent: iso(1 * H), next_attempt: null },
    failures: [],
    account: { configured: true, username: null, has_api_key: false },
    error: null,
    tqsl: null,
  },
];

let logVersion = 1;

export async function mock(command: string, args: Record<string, unknown>): Promise<unknown> {
  await delay(command === 'lookup' || command === 'station_suggestions' ? 400 : command === 'suggest_calls' ? 5 : 60);
  switch (command) {
    case 'app_info':
      return { version: '0.2.0-dev', qso_count: qsos.length, station, credentials: { qrz: false, hamqth: false }, data_dir: '~/.local/share/rapport360' };
    case 'save_station': {
      const p = args.profile as StationProfile;
      const saved = { ...p, id: p.id && p.id !== '00000000-0000-0000-0000-000000000000' ? p.id : `mock-${Date.now()}` };
      stations = [saved, ...stations.filter((x) => x.id !== saved.id)];
      station = saved;
      return null;
    }
    case 'novelty': {
      const a = args.args as { call: string; band?: string; mode?: string };
      const c = String(a.call).toUpperCase();
      if (c.startsWith('JA')) return [{ kind: 'dxcc_band', detail: `Japan · ${a.band ?? '20m'}` }];
      if (c.startsWith('ZL')) return [{ kind: 'dxcc', detail: 'New Zealand' }];
      if (c === 'DL1ABC') return [{ kind: 'dxcc_mode', detail: 'Fed. Rep. of Germany · Digital' }];
      return [];
    }
    case 'set_call_note':
      notes[String(args.callsign).toUpperCase()] = String(args.note);
      return null;
    case 'stations':
      return station ? [station, ...stations.filter((x) => x.id !== station!.id)] : stations;
    case 'use_station':
      station = stations.find((x) => x.id === args.id) ?? station;
      return null;
    case 'delete_station':
      stations = stations.filter((x) => x.id !== args.id);
      if (station?.id === args.id) station = stations[0] ?? null;
      return null;
    case 'prefill':
      return prefill(args.freq as string | null, args.band as string | null, args.mode as string | null);
    case 'suggest_calls':
      return suggestions(String(args.prefix ?? ''));
    case 'log_qso': {
      const d = args.draft as QsoDraft;
      if (!d.call) throw { message: 'invalid', issues: [{ severity: 'error', code: 'missing_call', field: 'CALL', detail: '' }] };
      const p = prefill(d.freq ?? null, d.band ?? null, d.mode ?? null);
      const q: Qso = {
        id: String(Date.now()),
        call: d.call.toUpperCase(),
        start: d.start ?? new Date().toISOString(),
        band: p.band,
        freq_hz: p.freq_hz,
        mode: p.mode ?? 'SSB',
        rst_sent: d.rst_sent || p.report,
        rst_rcvd: d.rst_rcvd || p.report,
        name: d.name,
        gridsquare: d.gridsquare,
        comment: d.comment,
      };
      qsos.unshift(q);
      logVersion++;
      return { qso: q, issues: [] };
    }
    case 'recent':
      return qsos.slice(0, (args.limit as number) ?? 50);
    case 'get_qso':
      return qsos.find((q) => q.id === args.id) ?? null;
    case 'update_qso': {
      const q = args.qso as Qso;
      const i = qsos.findIndex((x) => x.id === q.id);
      if (i >= 0) qsos[i] = q;
      logVersion++;
      return q;
    }
    case 'delete_qso': {
      const i = qsos.findIndex((q) => q.id === args.id);
      if (i >= 0) qsos.splice(i, 1);
      logVersion++;
      return null;
    }
    case 'undo': {
      const q = qsos.shift();
      logVersion++;
      return q ? { op: 'insert', qso_id: q.id, call: q.call } : null;
    }
    case 'lookup':
      return lookup(String(args.callsign));
    case 'upload_states':
      // the newest QSO waits for Club Log, EA8XYZ was rejected by eQSL
      return qsos.flatMap((q, i): QsoUploadState[] =>
        i === 0
          ? [{ qso_id: q.id, service: 'clublog', state: 'pending', error: null }]
          : q.call === 'EA8XYZ'
            ? [{ qso_id: q.id, service: 'eqsl', state: 'failed', error: 'Bad record: date out of range' }]
            : [],
      );
    case 'live_state':
      return {
        rig: { connected: true, freq_hz: 14_250_000, mode: 'SSB', submode: 'USB', radio_mode: 'USB', transmitting: false, name: 'IC-7300', error: null, updated_at: new Date().toISOString() },
        wsjtx: null,
        uploads: { enabled: ['lotw', 'eqsl', 'clublog', 'dcl'], pending: 5, failed: 1, errors: [] },
        log_version: logVersion,
      } satisfies LiveState;
    case 'time_status':
      return {
        offset_ms: 3.4,
        level: 'good',
        samples: [{ server: 'ptbtime1.ptb.de', address: '192.53.103.108:123', offset_ms: 3.4, delay_ms: 21, stratum: 1 }],
        errors: [],
        checked_at: new Date().toISOString(),
      } satisfies TimeStatus;
    case 'time_fix_steps':
      return [{ id: 'sync_now', title_de: 'Uhr jetzt stellen (chrony)', title_en: 'Set the clock now (chrony)', program: 'pkexec', args: [], needs_admin: true }];
    case 'time_fix':
      return { success: true, stdout: '', stderr: '' };
    case 'map_data': {
      const pos: Record<string, [number, number]> = {
        JN78: [48.5, 15], JN48KG: [48.27, 8.88], FN31PR: [41.73, -72.71], QF56: [-33.5, 151], PM95: [35.5, 139], IL18: [28.5, -15],
      };
      return {
        home: { lat: 52.52, lon: 13.4 },
        points: qsos
          .filter((q) => q.gridsquare && pos[q.gridsquare])
          .map((q) => ({ id: q.id, call: q.call, lat: pos[q.gridsquare!][0], lon: pos[q.gridsquare!][1], start: q.start, band: q.band ?? null, mode: q.mode, distance_km: null })),
      } satisfies MapData;
    }
    case 'upload_status':
    case 'upload_now':
      return services;
    case 'save_service_settings': {
      const s = services.find((x) => x.service === args.service);
      if (s) s.settings = args.settings as ServiceStatus['settings'];
      return null;
    }
    case 'set_service_credentials':
    case 'clear_service_credentials':
    case 'set_credentials':
    case 'clear_credentials':
      return null;
    case 'upload_backlog':
    case 'retry_uploads':
      return 3;
    case 'lotw_download_confirmations':
      return { received: 12, matched: 12, new_confirmations: 4 };
    case 'dcl_connect':
      return 'https://api.dcl.darc.de/api/v1/get-token';
    case 'dcl_check':
      return { callsigns: ['DK9XX'] };
    case 'qrz_check':
      return 'DK9XX';
    case 'bnetza_status':
      return { meta: { entries: 70020, list_date: '23. November 2026', updated_at: iso(2 * D) }, running: false, error: null };
    case 'update_bnetza':
      return { meta: { entries: 70020, list_date: '23. November 2026', updated_at: new Date().toISOString() }, running: false, error: null };
    case 'station_suggestions':
      return {
        call: String(args.callsign).toUpperCase(),
        name: 'Max Mustermann',
        city: 'Berlin',
        class: 'A',
        country: 'Fed. Rep. of Germany',
        german: true,
        bnetza_loaded: true,
        locators: [{ locator: 'JO62qm', source: 'bnetza', label: 'Musterstraße 1, 10115 Berlin', approximate: false }],
      };
    case 'geolocate_ip':
      return { lat: 52.52, lon: 13.4, locator: 'JO62qm', city: 'Berlin', country: 'Germany' };
    case 'geocode':
      return [{ label: 'Berlin, Deutschland', lat: 52.517, lon: 13.389, locator: 'JO62qm' }];
    case 'rig_settings':
      return { backend: 'rigctld', host: '127.0.0.1', port: 4532, start_rigctld: true, model: 3073, device: '/dev/ttyUSB0', baud: 19200, poll_ms: 700 };
    case 'rig_models':
      return [[1, 'Hamlib', 'Dummy'], [3073, 'Icom', 'IC-7300'], [3085, 'Icom', 'IC-705'], [1035, 'Yaesu', 'FT-991'], [2014, 'Kenwood', 'TS-590S']];
    case 'wsjtx_settings':
      return { enabled: true, address: '127.0.0.1', port: 2237, auto_log: true };
    case 'save_rig_settings':
    case 'save_wsjtx_settings':
      return null;
    case 'import_adif':
      return {
        records: 3218,
        imported: 3204,
        duplicates: 12,
        merged: 9,
        rejected: [[812, [{ severity: 'error', code: 'InvalidDate', field: 'QSO_DATE', detail: '20260231' }]]],
        adjusted: [],
        file_warnings: ['Windows-1252 erkannt, Umlaute umgewandelt'],
        already_uploaded: { LOTW_QSL_SENT: 3110, EQSL_QSL_SENT: 2950, CLUBLOG_QSO_UPLOAD_STATUS: 3180 },
      };
    case 'export_adif':
      return qsos.length;
    case 'lan_start':
      return { port: 3600, urls: ['http://192.168.1.20:3600/?token=demo#log'], qr_svg: null };
    case 'lan_stop':
    case 'lan_status':
      return null;
    default:
      throw { message: `mock: unknown command ${command}` };
  }
}
