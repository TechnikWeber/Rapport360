// The status mark of a QSO in the lists, like a messenger's ticks:
// ✓ saved · ✓✓ at every service switched on · ✓✓ green confirmed · ⚠ rejected or changed.
import type { Qso, QsoUploadState, ServiceId } from './types';

export const SERVICE_FIELDS: Record<ServiceId, { name: string; sent: string; rcvd: string | null }> = {
  lotw: { name: 'LoTW', sent: 'LOTW_QSL_SENT', rcvd: 'LOTW_QSL_RCVD' },
  eqsl: { name: 'eQSL', sent: 'EQSL_QSL_SENT', rcvd: 'EQSL_QSL_RCVD' },
  qrz: { name: 'QRZ.com', sent: 'QRZCOM_QSO_UPLOAD_STATUS', rcvd: null },
  clublog: { name: 'Club Log', sent: 'CLUBLOG_QSO_UPLOAD_STATUS', rcvd: null },
  dcl: { name: 'DCL', sent: 'DCL_QSL_SENT', rcvd: 'DCL_QSL_RCVD' },
};

export type MarkLevel = 'saved' | 'sent' | 'confirmed' | 'problem' | 'changed';
export interface Mark {
  level: MarkLevel;
  /** One line per service, for the tooltip: [service, state key]. */
  lines: [string, string][];
}

export function qsoMark(q: Qso, enabled: ServiceId[], states: QsoUploadState[]): Mark {
  const x = q.extra ?? {};
  const lines: [string, string][] = [];
  let allSent = enabled.length > 0;
  let problem = false;
  for (const id of enabled) {
    const f = SERVICE_FIELDS[id];
    const st = states.find((s) => s.service === id);
    let key: string;
    if (f.rcvd && x[f.rcvd] === 'Y') key = 'confirmed';
    else if (x[f.sent] === 'Y') key = 'sent';
    else if (st?.state === 'failed') {
      key = 'failed';
      problem = true;
    } else if (st?.state === 'pending') key = 'pending';
    else key = 'not_queued';
    if (key !== 'sent' && key !== 'confirmed') allSent = false;
    lines.push([f.name, key]);
  }
  const confirmed = x.LOTW_QSL_RCVD === 'Y' || x.EQSL_QSL_RCVD === 'Y' || x.DCL_QSL_RCVD === 'Y' || x.QSL_RCVD === 'Y';
  if (x.QSL_RCVD === 'Y') lines.push(['QSL', 'confirmed']);
  const level: MarkLevel = problem
    ? 'problem'
    : x.APP_RAPPORT360_CHANGED && !allSent
      ? 'changed'
      : confirmed
        ? 'confirmed'
        : allSent
          ? 'sent'
          : 'saved';
  return { level, lines };
}
