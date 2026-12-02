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
  operator?: string | null;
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
  swl?: boolean;
  licence_class?: 'A' | 'E' | 'N' | null;
  kind?: 'home' | 'portable' | 'club' | 'training' | null;
}

export interface Prefill {
  freq_hz: number | null;
  band: string | null;
  mode: string | null;
  submode: string | null;
  report: string | null;
  mode_reason: string | null;
}

export type Source = 'qrz' | 'ham_qth' | 'bnetza' | 'pota' | 'psk_reporter' | 'lotw' | 'eqsl' | 'country_file' | 'own_log' | 'wwff' | 'aprs';
export type ActivityKind = 'pota_activation' | 'heard' | 'lotw_upload' | 'pota_log_upload' | 'own_qso' | 'wwff_spot' | 'aprs_position';
export type SourceState = 'fresh' | 'cached' | 'stale' | 'not_found' | 'failed' | 'not_configured' | 'throttled';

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
  /** Your own note about the station. */
  note?: string | null;
}

export type NoveltyKind = 'dxcc' | 'dxcc_band' | 'dxcc_mode' | 'dok' | 'grid' | 'mode';
export interface Novelty {
  kind: NoveltyKind;
  detail: string;
}

export interface NoveltyArgs {
  call: string;
  band?: string | null;
  mode?: string | null;
  submode?: string | null;
  dok?: string | null;
  grid?: string | null;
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
  credentials: { qrz: boolean; hamqth: boolean; aprsfi?: boolean };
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
  merged: number;
  already_uploaded: Record<string, number>;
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

// ---- v0.2: suggestions, live state, uploads, rig, WSJT-X, first start

export interface Suggestion {
  call: string;
  worked: number;
  last_qso: string | null;
  name: string | null;
  qth: string | null;
  class: string | null;
  lotw: boolean;
  eqsl_ag: boolean;
}

export interface Suggestions {
  completion: string | null;
  items: Suggestion[];
}

export interface RigState {
  connected: boolean;
  freq_hz: number | null;
  mode: string | null;
  submode: string | null;
  radio_mode: string | null;
  transmitting: boolean | null;
  name: string | null;
  error: string | null;
  updated_at: string | null;
}

export interface WsjtxStatus {
  id: string;
  dial_freq_hz: number;
  mode: string;
  dx_call: string;
  report: string;
  tx_mode: string;
  tx_enabled: boolean;
  transmitting: boolean;
  decoding: boolean;
  de_call: string;
  de_grid: string;
  dx_grid: string;
}

export interface WsjtxLive {
  enabled: boolean;
  listening: boolean;
  error: string | null;
  program: string | null;
  last_seen: string | null;
  status: WsjtxStatus | null;
  last_logged: [string, string] | null;
}

export type ServiceId = 'lotw' | 'eqsl' | 'qrz' | 'clublog' | 'dcl';

export interface QsoUploadState {
  qso_id: string;
  service: ServiceId;
  state: 'pending' | 'sent' | 'failed';
  error: string | null;
}

export interface UploadSummary {
  enabled: ServiceId[];
  pending: number;
  failed: number;
  errors: [ServiceId, string][];
}

export interface LiveState {
  rig: RigState | null;
  wsjtx: WsjtxLive | null;
  uploads: UploadSummary;
  log_version: number;
}

export interface ServiceSettings {
  enabled: boolean;
  auto: boolean;
  tqsl_path: string | null;
  station_location: string | null;
  qth_nickname: string | null;
}

export interface QueueCounts {
  pending: number;
  retrying: number;
  sent: number;
  failed: number;
  last_error: string | null;
  last_sent: string | null;
  next_attempt: string | null;
}

export interface QueueFailure {
  qso_id: string;
  call: string;
  start: string | null;
  error: string;
}

export interface StationLocation {
  name: string;
  call: string | null;
  grid: string | null;
}

export interface ServiceStatus {
  service: ServiceId;
  settings: ServiceSettings;
  counts: QueueCounts;
  failures: QueueFailure[];
  account: { configured: boolean; username: string | null; has_api_key: boolean };
  error: string | null;
  tqsl: { path: string | null; locations: StationLocation[] } | null;
}

export interface ServiceCredentialsForm {
  username?: string | null;
  password?: string | null;
  api_key?: string | null;
  certificate_password?: string | null;
}

export interface ConfirmationReport {
  received: number;
  matched: number;
  new_confirmations: number;
}

export type RigBackend = 'none' | 'rigctld' | 'flrig';

export interface RigSettings {
  backend: RigBackend;
  host: string;
  port: number;
  start_rigctld: boolean;
  model: number | null;
  device: string | null;
  baud: number | null;
  poll_ms: number;
}

export interface WsjtxSettings {
  enabled: boolean;
  address: string;
  port: number;
  auto_log: boolean;
}

export interface BnetzaStatus {
  meta: { entries: number; list_date: string | null; updated_at: string | null } | null;
  running: boolean;
  error: string | null;
}

export interface LocatorSuggestion {
  locator: string;
  source: string;
  label: string;
  approximate: boolean;
}

export interface StationSuggestions {
  call: string;
  name: string | null;
  city: string | null;
  class: string | null;
  country: string | null;
  german: boolean;
  bnetza_loaded: boolean;
  locators: LocatorSuggestion[];
}

export interface LocationGuess {
  lat: number;
  lon: number;
  locator: string;
  city: string | null;
  country: string | null;
}

export interface Place {
  label: string;
  lat: number;
  lon: number;
  locator: string;
}
