// Frequency suggestions per band and mode, after the IARU Region 1 band plan and the dial
// frequencies the digital-mode programs use. The first one is preselected; kHz throughout.

export type FreqKind = 'call' | 'activity' | 'qrp' | 'dial';
export interface FreqSuggestion {
  khz: number;
  kind: FreqKind;
}

type Table = Record<string, Record<string, FreqSuggestion[]>>;

const s = (khz: number, kind: FreqKind): FreqSuggestion => ({ khz, kind });

// Keys: band → mode label (as on the mode buttons).
const TABLE: Table = {
  '160m': {
    CW: [s(1830, 'activity'), s(1836, 'qrp')],
    SSB: [s(1850, 'activity'), s(1910, 'qrp')],
    FT8: [s(1840, 'dial')],
    FT4: [s(1840, 'dial')],
  },
  '80m': {
    CW: [s(3530, 'activity'), s(3560, 'qrp'), s(3555, 'call')],
    SSB: [s(3700, 'activity'), s(3690, 'qrp'), s(3760, 'call')],
    FT8: [s(3573, 'dial')],
    FT4: [s(3575, 'dial')],
    RTTY: [s(3590, 'activity')],
    PSK31: [s(3580, 'activity')],
    JS8: [s(3578, 'dial')],
    AM: [s(3625, 'activity')],
  },
  '60m': {
    CW: [s(5354, 'activity')],
    SSB: [s(5363, 'activity')],
    FT8: [s(5357, 'dial')],
  },
  '40m': {
    CW: [s(7020, 'activity'), s(7030, 'qrp')],
    SSB: [s(7150, 'activity'), s(7090, 'qrp'), s(7110, 'call')],
    FT8: [s(7074, 'dial')],
    FT4: [s(7047.5, 'dial')],
    RTTY: [s(7040, 'activity')],
    PSK31: [s(7040, 'activity')],
    JS8: [s(7078, 'dial')],
    SSTV: [s(7165, 'activity')],
    AM: [s(7175, 'activity')],
  },
  '30m': {
    CW: [s(10120, 'activity'), s(10116, 'qrp')],
    FT8: [s(10136, 'dial')],
    FT4: [s(10140, 'dial')],
    RTTY: [s(10142, 'activity')],
    PSK31: [s(10142, 'activity')],
    JS8: [s(10130, 'dial')],
  },
  '20m': {
    CW: [s(14040, 'activity'), s(14060, 'qrp')],
    SSB: [s(14200, 'activity'), s(14285, 'qrp'), s(14300, 'call')],
    FT8: [s(14074, 'dial')],
    FT4: [s(14080, 'dial')],
    RTTY: [s(14085, 'activity')],
    PSK31: [s(14070, 'activity')],
    JS8: [s(14078, 'dial')],
    SSTV: [s(14230, 'activity')],
  },
  '17m': {
    CW: [s(18080, 'activity'), s(18086, 'qrp')],
    SSB: [s(18130, 'activity'), s(18130, 'qrp')],
    FT8: [s(18100, 'dial')],
    FT4: [s(18104, 'dial')],
    PSK31: [s(18100, 'activity')],
  },
  '15m': {
    CW: [s(21040, 'activity'), s(21060, 'qrp')],
    SSB: [s(21200, 'activity'), s(21285, 'qrp'), s(21360, 'call')],
    FT8: [s(21074, 'dial')],
    FT4: [s(21140, 'dial')],
    RTTY: [s(21085, 'activity')],
    PSK31: [s(21070, 'activity')],
    JS8: [s(21078, 'dial')],
    SSTV: [s(21340, 'activity')],
  },
  '12m': {
    CW: [s(24900, 'activity'), s(24906, 'qrp')],
    SSB: [s(24950, 'activity'), s(24950, 'qrp')],
    FT8: [s(24915, 'dial')],
    FT4: [s(24919, 'dial')],
  },
  '10m': {
    CW: [s(28040, 'activity'), s(28060, 'qrp')],
    SSB: [s(28500, 'activity'), s(28360, 'qrp')],
    FT8: [s(28074, 'dial')],
    FT4: [s(28180, 'dial')],
    RTTY: [s(28085, 'activity')],
    PSK31: [s(28120, 'activity')],
    JS8: [s(28078, 'dial')],
    FM: [s(29600, 'call')],
    AM: [s(29000, 'activity')],
    SSTV: [s(28680, 'activity')],
  },
  '6m': {
    CW: [s(50090, 'call'), s(50060, 'activity')],
    SSB: [s(50150, 'call'), s(50200, 'activity')],
    FT8: [s(50313, 'dial')],
    FT4: [s(50318, 'dial')],
    FM: [s(51510, 'call')],
    MSK144: [s(50280, 'dial')],
  },
  '2m': {
    CW: [s(144050, 'call')],
    SSB: [s(144300, 'call'), s(144285, 'qrp')],
    FT8: [s(144174, 'dial')],
    FT4: [s(144170, 'dial')],
    FM: [s(145500, 'call')],
    MSK144: [s(144360, 'dial')],
    Q65: [s(144116, 'dial')],
    'D-STAR': [s(145375, 'call')],
    C4FM: [s(145375, 'call')],
    DMR: [s(145375, 'call')],
  },
  '70cm': {
    CW: [s(432050, 'call')],
    SSB: [s(432200, 'call')],
    FT8: [s(432174, 'dial')],
    FM: [s(433500, 'call')],
    'D-STAR': [s(438625, 'call')],
    C4FM: [s(438625, 'call')],
    DMR: [s(438625, 'call')],
  },
};

/** Up to three suggestions for a band and a mode label (`SSB`, `FT8`, …). */
export function suggestFreqs(band: string | null, modeLabel: string | null): FreqSuggestion[] {
  if (!band || !modeLabel) return [];
  const list = TABLE[band]?.[modeLabel] ?? [];
  const seen = new Set<number>();
  return list.filter((f) => !seen.has(f.khz) && seen.add(f.khz)).slice(0, 3);
}

/** kHz as the user types it: `14,074` in German, `14.074` in English (MHz). */
export function khzToInput(khz: number, lang: string): string {
  const mhz = khz / 1000;
  const text = mhz.toFixed(khz % 1 === 0 ? 3 : 4);
  return lang === 'de' ? text.replace('.', ',') : text;
}

/** The usual sideband: LSB below 10 MHz (except 60 m), USB above. */
export function usualSideband(band: string | null, freqHz: number | null): 'USB' | 'LSB' {
  if (freqHz) return freqHz < 10_000_000 && !(freqHz >= 5_000_000 && freqHz < 5_500_000) ? 'LSB' : 'USB';
  return band === '160m' || band === '80m' || band === '40m' ? 'LSB' : 'USB';
}
