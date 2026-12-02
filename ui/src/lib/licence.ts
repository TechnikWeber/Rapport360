// What the German licence classes allow, after AFuV Anlage 1 (as of 2024).
// Class A may use every band; the limits are the highest power in the band.

export type LicenceClass = 'A' | 'E' | 'N';

/** Highest permitted power per band in W (E: PEP; N: ERP/EIRP, compared with the output as a hint). */
const LIMITS: Record<'E' | 'N', Record<string, number>> = {
  E: { '160m': 100, '80m': 100, '15m': 100, '10m': 100, '2m': 75, '70cm': 75, '23cm': 75, '13cm': 5, '9cm': 5, '6cm': 5, '3cm': 5 },
  N: { '10m': 10, '2m': 6.1, '70cm': 6.1 },
};

const A_LIMITS: Record<string, number> = {
  '2200m': 1, '630m': 1, '60m': 9.14, '30m': 150, '4m': 25,
};

export interface LicenceCheck {
  /** The band is not allowed for the class at all. */
  band: boolean;
  /** Power above the limit (the limit in W). */
  power: number | null;
}

export function checkLicence(cls: string | null | undefined, band: string | null, powerW: number | null): LicenceCheck {
  const ok = { band: false, power: null };
  if (!band || !cls) return ok;
  if (cls === 'E' || cls === 'N') {
    const limit = LIMITS[cls][band];
    if (limit === undefined) return { band: true, power: null };
    return { band: false, power: powerW != null && powerW > limit ? limit : null };
  }
  if (cls === 'A') {
    const limit = A_LIMITS[band] ?? 750;
    return { band: false, power: powerW != null && powerW > limit ? limit : null };
  }
  return ok;
}

export const allowedBand = (cls: string | null | undefined, band: string) =>
  !cls || cls === 'A' || LIMITS[cls as 'E' | 'N']?.[band] !== undefined;

export function parsePower(text: string | null | undefined): number | null {
  if (!text) return null;
  const v = parseFloat(text.replace(',', '.'));
  return Number.isFinite(v) ? v : null;
}
