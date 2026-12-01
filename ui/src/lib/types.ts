// Mirrors of the Rust types exchanged with the backend (serde JSON).

export type Severity = 'info' | 'warning' | 'error';

export interface Issue {
  severity: Severity;
  code: string;
  field: string | null;
  detail: string;
}

export interface Qso {
  id: string;
  call: string;
  start: string;
  end?: string | null;
  band?: string | null;
  freq_hz?: number | null;
  mode: string;
  submode?: string | null;
  rst_sent?: string | null;
  rst_rcvd?: string | null;
  name?: string | null;
  qth?: string | null;
  gridsquare?: string | null;
  country?: string | null;
  dxcc?: number | null;
  dok?: string | null;
  pota_ref?: string | null;
  sota_ref?: string | null;
  wwff_ref?: string | null;
  comment?: string | null;
  notes?: string | null;
  station_callsign?: string | null;
  my_gridsquare?: string | null;
  tx_pwr?: string | null;
  extra?: Record<string, string>;
}

export interface QsoDraft {
  call: string;
  start?: string | null;
  freq?: string | null;
  freq_hz?: number | null;
  band?: string | null;
  mode?: string | null;
  submode?: string | null;
  rst_sent?: string | null;
  rst_rcvd?: string | null;
  name?: string | null;
  qth?: string | null;
  gridsquare?: string | null;
  dok?: string | null;
  pota_ref?: string | null;
  sota_ref?: string | null;
  wwff_ref?: string | null;
  comment?: string | null;
  notes?: string | null;
  tx_pwr?: string | null;
}

export interface StationProfile {
  id: string;
  name: string;
  station_callsign: string;
  operator?: string | null;
  my_gridsquare?: string | null;
  my_dok?: string | null;
  my_city?: string | null;
  my_pota_ref?: string | null;
  my_sota_ref?: string | null;
  my_wwff_ref?: string | null;
  tx_pwr?: string | null;
  rig?: string | null;
  antenna?: string | null;
}

export interface Prefill {
  freq_hz: number | null;
  band: string | null;
  mode: string | null;
  submode: string | null;
  report: string | null;
  mode_reason: string | null;
}

export type Source = 'qrz' | 'ham_qth' | 'pota' | 'psk_reporter' | 'lotw' | 'eqsl' | 'country_file' | 'own_log';
export type ActivityKind = 'pota_activation' | 'heard' | 'lotw_upload' | 'pota_log_upload' | 'own_qso';
export type SourceState = 'fresh' | 'cached' | 'stale' | 'not_found' | 'failed' | 'not_configured';

export interface Activity {
  at: string;
  date_only: boolean;
  source: Source;
  kind: ActivityKind;
  title: string;
  band?: string | null;
  mode?: string | null;
  freq_hz?: number | null;
  reference?: string | null;
  url?: string | null;
}

export interface OmProfile {
  name?: string | null;
  qth?: string | null;
  address?: string | null;
  gridsquare?: string | null;
  country?: string | null;
  dxcc?: number | null;
  cq_zone?: number | null;
  itu_zone?: number | null;
  continent?: string | null;
  lat?: number | null;
  lon?: number | null;
  utc_offset?: number | null;
  qsl_via?: string | null;
  image_url?: string | null;
  license_class?: string | null;
  lotw_user?: boolean | null;
  lotw_last_upload?: string | null;
  eqsl_user?: boolean | null;
  eqsl_ag?: boolean | null;
  paper_qsl?: boolean | null;
  other_calls: string[];
  pota_activations?: number | null;
  pota_parks?: number | null;
  field_sources: Record<string, Source>;
  position_is_approximate: boolean;
}

export interface SourceStatus {
  source: Source;
  state: SourceState;
  message?: string | null;
  fetched_at?: string | null;
}

export interface Callsign360 {
  call: string;
  base_call: string;
  profile: OmProfile;
  timeline: Activity[];
  sources: SourceStatus[];
}

export interface SharedHistory {
  base_call: string;
  qso_count: number;
  first: string | null;
  last: string | null;
  slots: string[];
  qsos: Qso[];
}

export interface Neighbor {
  call: string;
  gridsquare: string | null;
  dok: string | null;
  distance_km: number;
  qso_count: number;
  last_qso: string;
}

export interface PathInfo {
  distance_km: number;
  bearing_deg: number;
  long_path_km: number;
}

export interface LookupView {
  r360: Callsign360;
  history: SharedHistory;
  neighbors: Neighbor[];
  same_dok: string[];
  /** Stations from your log that heard this station recently (PSK Reporter). */
  heard_by_known: string[];
  path: PathInfo | null;
}

export type TimeLevel = 'good' | 'warn' | 'bad' | 'unknown';

export interface TimeStatus {
  offset_ms: number | null;
  level: TimeLevel;
  samples: { server: string; address: string; offset_ms: number; delay_ms: number; stratum: number }[];
  errors: [string, string][];
  checked_at: string;
}

export interface FixStep {
  id: string;
  title_de: string;
  title_en: string;
  program: string;
  args: string[];
  needs_admin: boolean;
}

export interface FixOutcome {
  success: boolean;
  stdout: string;
  stderr: string;
}

export interface MapPoint {
  id: string;
  call: string;
  lat: number;
  lon: number;
  start: string;
  band: string | null;
  mode: string;
  distance_km: number | null;
}

export interface MapData {
  home: { lat: number; lon: number } | null;
  points: MapPoint[];
}

export interface AppInfo {
  version: string;
  qso_count: number;
  station: StationProfile | null;
  credentials: { qrz: boolean; hamqth: boolean };
  data_dir: string;
}

export interface LogResult {
  qso: Qso;
  issues: Issue[];
}

export interface ImportReport {
  records: number;
  imported: number;
  duplicates: number;
  rejected: [number, Issue[]][];
  adjusted: [number, Issue[]][];
  file_warnings: string[];
}

export interface Undone {
  op: string;
  qso_id: string;
  call: string;
}

export interface LanInfo {
  port: number;
  urls: string[];
  qr_svg: string | null;
}
