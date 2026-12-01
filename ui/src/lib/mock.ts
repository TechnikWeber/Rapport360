// In-memory backend for `vite dev` in a plain browser (no Rust needed).
// Behaves like the real commands closely enough to design and test the UI.
import type { LookupView, MapData, Prefill, Qso, QsoDraft, StationProfile, TimeStatus } from './types';

const station: StationProfile = {
  id: 'mock-station',
  name: 'Heimatstation',
  station_callsign: 'DK9XX',
  my_gridsquare: 'JO62QM',
  my_dok: 'D01',
};

const now = Date.now();
const iso = (msAgo: number) => new Date(now - msAgo).toISOString();
const qsos: Qso[] = [
  { id: '1', call: 'OK1RR', start: iso(3600e3), band: '40m', freq_hz: 7_055_000, mode: 'SSB', submode: 'LSB', rst_sent: '59', rst_rcvd: '57', name: 'Martin', gridsquare: 'JO70', my_gridsquare: 'JO62QM' },
  { id: '2', call: 'DL4XX', start: iso(86400e3), band: '80m', freq_hz: 3_650_000, mode: 'SSB', submode: 'LSB', rst_sent: '59', rst_rcvd: '59', name: 'Klaus', gridsquare: 'JN48KG', dok: 'P05', my_gridsquare: 'JO62QM' },
  { id: '3', call: 'W1AW', start: iso(5 * 86400e3), band: '20m', freq_hz: 14_025_000, mode: 'CW', rst_sent: '599', rst_rcvd: '579', gridsquare: 'FN31PR', my_gridsquare: 'JO62QM' },
  { id: '4', call: 'VK2ABC', start: iso(40 * 86400e3), band: '20m', freq_hz: 14_074_000, mode: 'FT8', rst_sent: '-12', rst_rcvd: '-18', gridsquare: 'QF56', my_gridsquare: 'JO62QM' },
  { id: '5', call: 'JA1XYZ', start: iso(120 * 86400e3), band: '15m', freq_hz: 21_074_000, mode: 'FT8', rst_sent: '-08', rst_rcvd: '-15', gridsquare: 'PM95', my_gridsquare: 'JO62QM' },
  { id: '6', call: 'EA8AB', start: iso(200 * 86400e3), band: '10m', freq_hz: 28_400_000, mode: 'SSB', submode: 'USB', rst_sent: '59', rst_rcvd: '59', gridsquare: 'IL18', my_gridsquare: 'JO62QM' },
];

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

function lookup(callsign: string): LookupView {
  const call = callsign.toUpperCase();
  const known = qsos.filter((q) => q.call === call);
  return {
    r360: {
      call,
      base_call: call,
      profile: {
        name: call === 'DL4XX' ? 'Klaus' : 'Thomas',
        qth: call === 'DL4XX' ? 'Bühl' : 'Swannanoa, NC',
        gridsquare: call === 'DL4XX' ? 'JN48KG' : 'EM85',
        country: call.startsWith('D') ? 'Fed. Rep. of Germany' : 'United States',
        dxcc: call.startsWith('D') ? 230 : 291,
        cq_zone: call.startsWith('D') ? 14 : 5,
        itu_zone: call.startsWith('D') ? 28 : 8,
        continent: call.startsWith('D') ? 'EU' : 'NA',
        lat: 35.5,
        lon: -82.4,
        utc_offset: call.startsWith('D') ? 1 : -5,
        lotw_user: true,
        lotw_last_upload: iso(86400e3),
        eqsl_ag: true,
        other_calls: [],
        pota_activations: 653,
        field_sources: { name: 'pota', gridsquare: 'pota', country: 'country_file' },
        position_is_approximate: false,
      },
      timeline: [
        { at: iso(5 * 3600e3), date_only: false, source: 'psk_reporter', kind: 'heard', title: 'heard by DL4XX JN48kg (-12 dB)', band: '40m', mode: 'FT8', reference: 'DL4XX' },
        { at: iso(86400e3), date_only: false, source: 'lotw', kind: 'lotw_upload', title: 'LoTW upload' },
        { at: iso(10 * 86400e3), date_only: true, source: 'pota', kind: 'pota_activation', title: 'US-6856 Vance Birthplace – 151 QSOs', mode: 'CW/SSB', reference: 'US-6856' },
        { at: iso(12 * 86400e3), date_only: true, source: 'pota', kind: 'pota_activation', title: 'US-4510 Pisgah National Forest – 29 QSOs', mode: 'CW', reference: 'US-4510' },
      ],
      sources: [
        { source: 'qrz', state: 'not_configured' },
        { source: 'ham_qth', state: 'not_configured' },
        { source: 'pota', state: 'fresh' },
        { source: 'psk_reporter', state: 'fresh' },
        { source: 'lotw', state: 'fresh' },
        { source: 'eqsl', state: 'fresh' },
        { source: 'country_file', state: 'fresh' },
      ],
    },
    history: {
      base_call: call,
      qso_count: known.length,
      first: known.at(-1)?.start ?? null,
      last: known[0]?.start ?? null,
      slots: [...new Set(known.map((q) => `${q.band} ${q.submode ?? q.mode}`))],
      qsos: known,
    },
    neighbors: call === 'DL5YY' ? [{ call: 'DL4XX', gridsquare: 'JN48KG', dok: 'P05', distance_km: 3.2, qso_count: 1, last_qso: iso(86400e3) }] : [],
    same_dok: [],
    heard_by_known: ['DL4XX'],
    path: { distance_km: 6900, bearing_deg: 296, long_path_km: 33130 },
  };
}

export async function mock(command: string, args: Record<string, unknown>): Promise<unknown> {
  await delay(command === 'lookup' ? 500 : 60);
  switch (command) {
    case 'app_info':
      return { version: '0.1.0-dev', qso_count: qsos.length, station, credentials: { qrz: false, hamqth: false }, data_dir: '~/.local/share/rapport360' };
    case 'save_station':
      Object.assign(station, args.profile);
      return null;
    case 'prefill':
      return prefill(args.freq as string | null, args.band as string | null, args.mode as string | null);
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
      return { qso: q, issues: [] };
    }
    case 'recent':
      return qsos.slice(0, (args.limit as number) ?? 50);
    case 'delete_qso': {
      const i = qsos.findIndex((q) => q.id === args.id);
      if (i >= 0) qsos.splice(i, 1);
      return null;
    }
    case 'undo': {
      const q = qsos.shift();
      return q ? { op: 'insert', qso_id: q.id, call: q.call } : null;
    }
    case 'lookup':
      return lookup(String(args.callsign));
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
        JO70: [50.5, 15], JN48KG: [48.27, 8.88], FN31PR: [41.73, -72.71], QF56: [-33.5, 151], PM95: [35.5, 139], IL18: [28.5, -15],
      };
      return {
        home: { lat: 52.52, lon: 13.4 },
        points: qsos
          .filter((q) => q.gridsquare && pos[q.gridsquare])
          .map((q) => ({ id: q.id, call: q.call, lat: pos[q.gridsquare!][0], lon: pos[q.gridsquare!][1], start: q.start, band: q.band ?? null, mode: q.mode, distance_km: null })),
      } satisfies MapData;
    }
    case 'set_credentials':
    case 'clear_credentials':
      return null;
    case 'import_adif':
      return { records: 0, imported: 0, duplicates: 0, rejected: [], adjusted: [], file_warnings: [] };
    case 'export_adif':
      return qsos.length;
    case 'lan_start':
      return { port: 3600, urls: ['http://192.168.1.20:3600/?token=demo#log'], qr_svg: null };
    case 'lan_stop':
      return null;
    case 'lan_status':
      return null;
    default:
      throw { message: `mock: unknown command ${command}` };
  }
}
