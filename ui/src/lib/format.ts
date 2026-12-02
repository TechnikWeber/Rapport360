import { i18n } from './i18n.svelte';

const locale = () => (i18n.lang === 'de' ? 'de-DE' : 'en-GB');

/** 01.12.2026 */
export function fmtDate(iso: string | null | undefined): string {
  if (!iso) return '';
  return new Date(iso).toLocaleDateString(locale(), { timeZone: 'UTC', day: '2-digit', month: '2-digit', year: 'numeric' });
}

/** 01.12.2026 14:05 (UTC) */
export function fmtDateTime(iso: string | null | undefined, dateOnly = false): string {
  if (!iso) return '';
  if (dateOnly) return fmtDate(iso);
  const d = new Date(iso);
  return `${fmtDate(iso)} ${d.toLocaleTimeString(locale(), { timeZone: 'UTC', hour: '2-digit', minute: '2-digit' })}`;
}

/** 14:05 */
export function fmtTimeUtc(d: Date): string {
  return d.toLocaleTimeString(locale(), { timeZone: 'UTC', hour: '2-digit', minute: '2-digit', second: '2-digit' });
}

/** "vor 3 Tagen" / "3 days ago" */
export function fmtRelative(iso: string): string {
  const diff = (new Date(iso).getTime() - Date.now()) / 1000;
  const rtf = new Intl.RelativeTimeFormat(locale(), { numeric: 'auto' });
  const abs = Math.abs(diff);
  if (abs < 60) return rtf.format(Math.round(diff), 'second');
  if (abs < 3600) return rtf.format(Math.round(diff / 60), 'minute');
  if (abs < 86400) return rtf.format(Math.round(diff / 3600), 'hour');
  if (abs < 86400 * 30) return rtf.format(Math.round(diff / 86400), 'day');
  if (abs < 86400 * 365) return rtf.format(Math.round(diff / (86400 * 30)), 'month');
  return rtf.format(Math.round(diff / (86400 * 365)), 'year');
}

/** 14.074 MHz */
export function fmtFreq(hz: number | null | undefined): string {
  if (!hz) return '';
  const mhz = hz / 1e6;
  const s = mhz.toFixed(6).replace(/0+$/, '');
  const [whole, frac = ''] = s.split('.');
  const shown = `${whole}.${frac.padEnd(3, '0')}`;
  return i18n.lang === 'de' ? shown.replace('.', ',') : shown;
}

export function fmtKm(km: number | null | undefined): string {
  if (km == null) return '';
  return `${Math.round(km).toLocaleString(locale())} km`;
}

const DIRS_DE = ['N', 'NNO', 'NO', 'ONO', 'O', 'OSO', 'SO', 'SSO', 'S', 'SSW', 'SW', 'WSW', 'W', 'WNW', 'NW', 'NNW'];
const DIRS_EN = ['N', 'NNE', 'NE', 'ENE', 'E', 'ESE', 'SE', 'SSE', 'S', 'SSW', 'SW', 'WSW', 'W', 'WNW', 'NW', 'NNW'];

export function compass(deg: number): string {
  const dirs = i18n.lang === 'de' ? DIRS_DE : DIRS_EN;
  return dirs[Math.round((((deg % 360) + 360) % 360) / 22.5) % 16];
}

/** Local time at an UTC offset (hours, east positive). */
export function localTimeAt(offsetHours: number): string {
  const d = new Date(Date.now() + offsetHours * 3600_000);
  return d.toLocaleTimeString(locale(), { timeZone: 'UTC', hour: '2-digit', minute: '2-digit' });
}

/** Display name for a source id. */
export function sourceName(s: string): string {
  return (
    {
      qrz: 'QRZ.com',
      ham_qth: 'HamQTH',
      bnetza: 'BNetzA',
      wwff: 'WWFF',
      aprs: 'aprs.fi',
      pota: 'POTA',
      psk_reporter: 'PSK Reporter',
      lotw: 'LoTW',
      eqsl: 'eQSL',
      country_file: i18n.lang === 'de' ? 'Länderdatei' : 'Country file',
      own_log: i18n.lang === 'de' ? 'Logbuch' : 'Log',
      lotw_site: 'LoTW',
    } as Record<string, string>
  )[s] ?? s;
}
