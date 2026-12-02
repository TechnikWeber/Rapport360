<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { api, ApiError } from '../lib/api';
  import { t, hasKey } from '../lib/i18n.svelte';
  import { app, toast, refreshRecent, refreshInfo } from '../lib/state.svelte';
  import { fmtFreq, sourceName } from '../lib/format';
  import { i18n } from '../lib/i18n.svelte';
  import type { Issue, LookupView, QsoDraft } from '../lib/types';
  import OmCard from './OmCard.svelte';
  import RecentList from './RecentList.svelte';
  import CallField from './CallField.svelte';

  const BANDS = ['160m', '80m', '60m', '40m', '30m', '20m', '17m', '15m', '12m', '10m', '6m', '2m', '70cm'];
  const MODES: { label: string; mode: string; submode: string | null }[] = [
    { label: 'SSB', mode: 'SSB', submode: null },
    { label: 'CW', mode: 'CW', submode: null },
    { label: 'FT8', mode: 'FT8', submode: null },
    { label: 'FT4', mode: 'MFSK', submode: 'FT4' },
    { label: 'FM', mode: 'FM', submode: null },
    { label: 'RTTY', mode: 'RTTY', submode: null },
    { label: 'AM', mode: 'AM', submode: null },
    { label: 'DMR', mode: 'DIGITALVOICE', submode: 'DMR' },
  ];

  // Sticky between QSOs: where and how you operate.
  let freq = $state('');
  let band = $state<string | null>(null);
  let mode = $state<string | null>(null);
  let submode = $state<string | null>(null);
  let modeHint = $state<string | null>(null);
  let defaultReport = $state('59');
  let freqHz = $state<number | null>(null);

  // Per QSO.
  let call = $state('');
  let rstSent = $state('59');
  let rstRcvd = $state('59');
  let rstTouched = $state(false);
  let name = $state('');
  let qth = $state('');
  let grid = $state('');
  let comment = $state('');
  let more = $state(false);
  let dok = $state('');
  let potaRef = $state('');
  let sotaRef = $state('');
  let wwffRef = $state('');
  let power = $state('');
  let notes = $state('');
  let manualTime = $state(false);
  let timeValue = $state('');

  let issues = $state<Issue[]>([]);
  let busy = $state(false);
  let autofilled = $state<Record<string, string>>({});

  let lookupView = $state<LookupView | null>(null);
  let lookupLoading = $state(false);
  let lookupCall = $state('');
  let lookupTimer: ReturnType<typeof setTimeout> | undefined;
  let lookupSeq = 0;

  let callInput: HTMLInputElement | undefined = $state();
  let formEl: HTMLFormElement | undefined = $state();

  onMount(() => {
    try {
      const saved = JSON.parse(localStorage.getItem('r360-sticky') ?? 'null');
      if (saved) ({ freq, band, mode, submode } = saved);
    } catch {
      /* ignore */
    }
    updatePrefill();
    // `?call=DL1ABC` prefills the callsign (deep link from other programs or the LAN page).
    const preset = new URLSearchParams(location.search).get('call');
    if (preset) {
      call = preset;
      onCallInput();
    }
    callInput?.focus();
  });

  $effect(() => {
    try {
      localStorage.setItem('r360-sticky', JSON.stringify({ freq, band, mode, submode }));
    } catch {
      /* ignore */
    }
  });

  const modeLabel = $derived(MODES.find((m) => m.mode === mode && m.submode === submode)?.label ?? submode ?? mode ?? '');

  async function updatePrefill() {
    try {
      const p = await api.prefill(freq.trim() || null, band, mode, submode);
      freqHz = freq.trim() ? p.freq_hz : null;
      if (freq.trim() && p.band) band = p.band;
      if (!mode && p.mode) {
        mode = p.mode;
        submode = p.submode;
        modeHint = p.mode_reason ? t('form.mode_suggested') : null;
      }
      if (p.report) {
        defaultReport = p.report;
        if (!rstTouched) {
          rstSent = p.report;
          rstRcvd = p.report;
        }
      }
    } catch {
      /* the form still works without prefill */
    }
  }

  function chooseBand(b: string) {
    band = b;
    freq = '';
    updatePrefill();
  }

  function chooseMode(m: (typeof MODES)[number]) {
    mode = m.mode;
    submode = m.submode;
    modeHint = null;
    rstTouched = false;
    updatePrefill();
  }

  function plausible(c: string) {
    return /^[A-Z0-9/]{3,}$/.test(c) && /\d/.test(c) && /[A-Z]/.test(c);
  }

  /** Empties the fields that came from the lookup of another callsign. */
  function dropAutofilled() {
    if ('name' in autofilled) name = '';
    if ('qth' in autofilled) qth = '';
    if ('grid' in autofilled) grid = '';
    if ('dok' in autofilled) dok = '';
    autofilled = {};
  }

  function onCallInput() {
    call = call.toUpperCase().replace(/\s+/g, '').replace(/[ØΦ∅]/g, '0');
    issues = issues.filter((i) => i.field !== 'CALL');
    clearTimeout(lookupTimer);
    // Name, QTH and locator belong to the station that was looked up, not to the new callsign.
    if (call !== lookupCall) dropAutofilled();
    if (!plausible(call)) {
      lookupView = null;
      lookupLoading = false;
      return;
    }
    lookupTimer = setTimeout(() => runLookup(call), 450);
  }

  async function runLookup(c: string) {
    const seq = ++lookupSeq;
    lookupLoading = true;
    lookupCall = c;
    try {
      const view = await api.lookup(c);
      if (seq !== lookupSeq) return;
      lookupView = view;
      autofill(view);
    } catch (e) {
      if (seq === lookupSeq) toast(String((e as Error).message), 'error');
    } finally {
      if (seq === lookupSeq) lookupLoading = false;
    }
  }

  /** Fill empty fields from the lookup (or replace values that were auto-filled before). */
  function autofill(view: LookupView) {
    const p = view.r360.profile;
    const last = view.history.qsos[0];
    const candidates: [string, string | null | undefined, string | undefined][] = [
      ['name', p.name ?? last?.name, p.name ? p.field_sources.name : 'own_log'],
      ['qth', p.qth ?? last?.qth, p.qth ? p.field_sources.qth : 'own_log'],
      ['grid', p.gridsquare ?? last?.gridsquare, p.gridsquare ? p.field_sources.gridsquare : 'own_log'],
      ['dok', last?.dok, 'own_log'],
    ];
    dropAutofilled();
    const next: Record<string, string> = {};
    for (const [field, value, source] of candidates) {
      if (!value) continue;
      const current = { name, qth, grid, dok }[field as 'name' | 'qth' | 'grid' | 'dok'];
      if (current) continue; // the operator typed something
      if (field === 'name') name = value;
      if (field === 'qth') qth = value;
      if (field === 'grid') grid = value;
      if (field === 'dok') dok = value;
      next[field] = source ?? '';
    }
    autofilled = next;
  }

  function manual(field: string) {
    if (field in autofilled) {
      const { [field]: _, ...rest } = autofilled;
      autofilled = rest;
    }
  }

  function clearForm() {
    call = '';
    name = '';
    qth = '';
    grid = '';
    comment = '';
    dok = '';
    potaRef = '';
    sotaRef = '';
    wwffRef = '';
    notes = '';
    rstSent = defaultReport;
    rstRcvd = defaultReport;
    rstTouched = false;
    issues = [];
    autofilled = {};
    lookupView = null;
    lookupLoading = false;
    manualTime = false;
    clearTimeout(lookupTimer);
    lookupSeq++;
    // A frequency typed by hand counted for that QSO only; follow the radio again.
    if (!followRig) {
      lastRigFreq = 0;
      followRig = true;
    }
    tick().then(() => callInput?.focus());
  }

  async function submit(e?: Event) {
    e?.preventDefault();
    if (busy) return;
    busy = true;
    const draft: QsoDraft = {
      call,
      freq: freq.trim() || null,
      band,
      mode,
      submode,
      rst_sent: rstSent,
      rst_rcvd: rstRcvd,
      name,
      qth,
      gridsquare: grid,
      comment,
      dok,
      pota_ref: potaRef,
      sota_ref: sotaRef,
      wwff_ref: wwffRef,
      tx_pwr: power,
      notes,
      start: manualTime && timeValue ? new Date(`${timeValue}Z`).toISOString() : null,
    };
    try {
      const { qso } = await api.logQso(draft);
      toast(t('toast.logged', { call: qso.call }), 'success', { label: t('toast.undo'), run: undoLast });
      clearForm();
      refreshRecent();
      refreshInfo();
    } catch (err) {
      issues = err instanceof ApiError && err.issues.length ? err.issues : [];
      if (!issues.length) toast(String((err as Error).message), 'error');
    } finally {
      busy = false;
    }
  }

  async function undoLast() {
    const u = await api.undo();
    toast(u ? t('toast.undone', { call: u.call }) : t('toast.nothing_to_undo'));
    refreshRecent();
    refreshInfo();
  }

  function onWindowKey(e: KeyboardEvent) {
    if (e.key === 'Escape' && formEl?.contains(document.activeElement)) {
      e.preventDefault();
      clearForm();
      return;
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'z' && !e.shiftKey) {
      const el = document.activeElement as HTMLInputElement | null;
      const inField = el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA') && el.value !== '';
      if (!inField) {
        e.preventDefault();
        undoLast();
      }
    }
  }

  // Follow the radio: frequency, band and (for voice/CW) mode come from the rig, until a
  // frequency is typed by hand (for this QSO).
  let followRig = $state(true);
  let lastRigFreq = 0;
  $effect(() => {
    const rig = app.live?.rig;
    if (!followRig || !rig?.connected || !rig.freq_hz || rig.freq_hz === lastRigFreq) return;
    lastRigFreq = rig.freq_hz;
    const mhz = (rig.freq_hz / 1e6).toFixed(rig.freq_hz % 1000 === 0 ? 3 : 4);
    freq = i18n.lang === 'de' ? mhz.replace('.', ',') : mhz;
    if (rig.mode) {
      mode = rig.mode;
      submode = rig.submode;
      modeHint = null;
    }
    updatePrefill();
  });

  // WSJT-X: show the station being worked while the form is empty, report new logs.
  let lastWsjtxCall = '';
  let lastLoggedAt = '';
  $effect(() => {
    const w = app.live?.wsjtx;
    const dx = w?.status?.dx_call ?? '';
    if (dx && dx !== lastWsjtxCall && !call) {
      lastWsjtxCall = dx;
      runLookup(dx);
    }
    const logged = w?.last_logged;
    if (logged && logged[1] !== lastLoggedAt) {
      if (lastLoggedAt) toast(t('wsjtx.logged', { program: w?.program ?? 'WSJT-X', call: logged[0] }), 'success');
      lastLoggedAt = logged[1];
    }
  });

  function issueFor(field: string) {
    return issues.find((i) => i.field === field);
  }

  function issueText(i: Issue) {
    const key = `issue.${i.code}`;
    return hasKey(key) ? t(key) : `${i.code} ${i.detail}`;
  }

  const generalIssues = $derived(issues.filter((i) => !['CALL', 'FREQ', 'BAND', 'MODE'].includes(i.field ?? '')));
</script>

<svelte:window onkeydown={onWindowKey} />

<div class="layout">
  <section class="entry card" aria-labelledby="entry-title">
    <h1 id="entry-title" class="sr-only">{t('nav.log')}</h1>
    <form bind:this={formEl} onsubmit={submit} novalidate>
      <div class="call-row">
        <div class="field call-field">
          <label for="call">{t('form.call')}</label>
          <CallField
            bind:value={call}
            bind:input={callInput}
            invalid={!!issueFor('CALL')}
            describedby="call-hint call-error"
            oninput={onCallInput}
          />
          <span id="call-hint" class="hint muted">{t('form.call.hint')}</span>
          {#if issueFor('CALL')}<span id="call-error" class="error" role="alert">{issueText(issueFor('CALL')!)}</span>{/if}
        </div>
        <div class="field rst">
          <label for="rst-sent">{t('form.rst_sent')}</label>
          <input id="rst-sent" class="input mono" bind:value={rstSent} oninput={() => (rstTouched = true)} onfocus={(e) => (e.currentTarget as HTMLInputElement).select()} inputmode="numeric" />
        </div>
        <div class="field rst">
          <label for="rst-rcvd">{t('form.rst_rcvd')}</label>
          <input id="rst-rcvd" class="input mono" bind:value={rstRcvd} oninput={() => (rstTouched = true)} onfocus={(e) => (e.currentTarget as HTMLInputElement).select()} inputmode="numeric" />
        </div>
      </div>

      <div class="op-row">
        <div class="field freq">
          <label for="freq">{t('form.freq')}{#if app.live?.rig?.connected}<button type="button" class="rig-follow" aria-pressed={followRig} onclick={() => (followRig = !followRig)} title={t('rig.follow')}><svg viewBox="0 0 24 24" aria-hidden="true" class="ico"><path d="M4 12a8 8 0 0 1 14-5.3M20 12a8 8 0 0 1-14 5.3M18 3v4h-4M6 21v-4h4" /></svg>{app.live.rig.name ?? 'Rig'}</button>{/if}</label>
          <input id="freq" class="input mono" bind:value={freq} onchange={updatePrefill} oninput={() => (followRig = false)} placeholder={t('form.freq.placeholder')} inputmode="decimal" aria-invalid={issueFor('FREQ') ? 'true' : undefined} />
        </div>
        <div class="field grow">
          <span class="field-label" id="band-label">{t('form.band')}</span>
          <div class="toggle-group" role="group" aria-labelledby="band-label">
            {#each BANDS as b (b)}
              <button type="button" aria-pressed={band === b} onclick={() => chooseBand(b)}>{b}</button>
            {/each}
          </div>
        </div>
      </div>

      <div class="field">
        <span class="field-label" id="mode-label">
          {t('form.mode')}{#if modeHint}<span class="chip accent hint-chip">{modeHint}</span>{/if}
        </span>
        <div class="toggle-group" role="group" aria-labelledby="mode-label">
          {#each MODES as m (m.label)}
            <button type="button" aria-pressed={mode === m.mode && submode === m.submode} onclick={() => chooseMode(m)}>{m.label}</button>
          {/each}
        </div>
        {#if issueFor('MODE') || issueFor('BAND')}
          <span class="error" role="alert">{issueText((issueFor('MODE') ?? issueFor('BAND'))!)}</span>
        {/if}
      </div>

      <div class="grid3">
        <div class="field">
          <label for="name">{t('form.name')}{#if autofilled.name}<span class="from">{t('form.from', { source: sourceName(autofilled.name) })}</span>{/if}</label>
          <input id="name" class="input" bind:value={name} oninput={() => manual('name')} autocomplete="off" />
        </div>
        <div class="field">
          <label for="qth">{t('form.qth')}{#if autofilled.qth}<span class="from">{t('form.from', { source: sourceName(autofilled.qth) })}</span>{/if}</label>
          <input id="qth" class="input" bind:value={qth} oninput={() => manual('qth')} autocomplete="off" />
        </div>
        <div class="field">
          <label for="grid">{t('form.grid')}{#if autofilled.grid}<span class="from">{t('form.from', { source: sourceName(autofilled.grid) })}</span>{/if}</label>
          <input id="grid" class="input mono" bind:value={grid} oninput={() => manual('grid')} autocomplete="off" spellcheck="false" />
        </div>
      </div>

      <div class="field">
        <label for="comment">{t('form.comment')}</label>
        <input id="comment" class="input" bind:value={comment} autocomplete="off" />
      </div>

      {#if more}
        <div class="grid3 more" id="more-fields">
          <div class="field"><label for="dok">{t('form.dok')}{#if autofilled.dok}<span class="from">{t('form.from', { source: sourceName(autofilled.dok) })}</span>{/if}</label><input id="dok" class="input mono" bind:value={dok} oninput={() => manual('dok')} /></div>
          <div class="field"><label for="pota">{t('form.pota')}</label><input id="pota" class="input mono" bind:value={potaRef} placeholder="DE-0123" /></div>
          <div class="field"><label for="sota">{t('form.sota')}</label><input id="sota" class="input mono" bind:value={sotaRef} placeholder="DM/BW-001" /></div>
          <div class="field"><label for="wwff">{t('form.wwff')}</label><input id="wwff" class="input mono" bind:value={wwffRef} placeholder="DLFF-0123" /></div>
          <div class="field"><label for="power">{t('form.power')}</label><input id="power" class="input mono" bind:value={power} inputmode="decimal" /></div>
          <div class="field">
            <label for="time">{t('form.time')}</label>
            <div class="time-row">
              <input id="time" class="input mono" type="datetime-local" step="60" bind:value={timeValue} disabled={!manualTime} />
              <label class="inline"><input type="checkbox" checked={!manualTime} onchange={(e) => (manualTime = !(e.currentTarget as HTMLInputElement).checked)} /> {t('form.time.now')}</label>
            </div>
          </div>
          <div class="field span3"><label for="notes">{t('form.notes')}</label><textarea id="notes" class="input" rows="2" bind:value={notes}></textarea></div>
        </div>
      {/if}

      {#if generalIssues.length}
        <ul class="issues" role="alert">
          {#each generalIssues as i (i.code + i.field)}<li>{issueText(i)}</li>{/each}
        </ul>
      {/if}

      <div class="actions">
        <button type="button" class="btn ghost" aria-expanded={more} aria-controls="more-fields" onclick={() => (more = !more)}>
          {more ? t('form.less') : t('form.more')}
        </button>
        <span class="keys muted">{t('form.keys')}</span>
        <button type="button" class="btn" onclick={clearForm}>{t('form.clear')}</button>
        <button type="submit" class="btn primary" disabled={busy}>
          {t('form.log')}
          {#if band || modeLabel}<span class="mono summary">{band ?? ''} {modeLabel}{freqHz ? ` · ${fmtFreq(freqHz)}` : ''}</span>{/if}
        </button>
      </div>
    </form>
  </section>

  <aside class="om" aria-label={t('om.history')}>
    <OmCard view={lookupView} loading={lookupLoading} call={lookupCall || call} />
  </aside>

  <section class="recent" aria-label={t('book.title')}>
    <RecentList qsos={app.recent.slice(0, 8)} compact />
  </section>
</div>

<style>
  .layout {
    display: grid;
    grid-template-columns: minmax(0, 1.45fr) minmax(0, 1fr);
    grid-template-areas: 'entry om' 'recent om';
    gap: var(--gap);
    align-items: start;
  }
  .entry {
    grid-area: entry;
    padding: 1.1rem;
  }
  .om {
    grid-area: om;
    position: sticky;
    top: 4.5rem;
  }
  .recent {
    grid-area: recent;
  }
  form {
    display: flex;
    flex-direction: column;
    gap: 0.9rem;
  }
  .call-row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 6.5rem 6.5rem;
    gap: 0.75rem;
    align-items: start;
  }
  .rst input {
    font-size: 1.35rem;
    min-height: 3.4rem;
    text-align: center;
    font-weight: 600;
  }
  .hint {
    font-size: 0.78rem;
  }
  .op-row {
    display: grid;
    grid-template-columns: 9rem minmax(0, 1fr);
    gap: 0.75rem;
  }
  .grid3 {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 0.75rem;
  }
  .span3 {
    grid-column: 1 / -1;
  }
  .rig-follow {
    margin-left: 0.4rem;
    font-size: 0.7rem;
    border: 1px solid var(--border);
    border-radius: 999px;
    background: var(--surface);
    padding: 0 0.4rem;
    cursor: pointer;
    color: var(--text-muted);
  }
  .rig-follow .ico {
    width: 0.8rem;
    height: 0.8rem;
    vertical-align: -0.1rem;
    margin-right: 0.2rem;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .rig-follow[aria-pressed='true'] {
    background: var(--accent-soft);
    color: var(--accent-strong);
    border-color: transparent;
  }
  .from {
    margin-left: 0.4rem;
    font-size: 0.72rem;
    color: var(--accent);
  }
  .hint-chip {
    margin-left: 0.4rem;
    font-size: 0.7rem;
  }
  .time-row {
    display: flex;
    gap: 0.5rem;
    align-items: center;
  }
  .inline {
    display: inline-flex;
    gap: 0.3rem;
    align-items: center;
    font-size: 0.85rem;
    white-space: nowrap;
  }
  .error {
    color: var(--bad);
    font-size: 0.82rem;
  }
  .issues {
    margin: 0;
    padding: 0.5rem 0.75rem 0.5rem 1.5rem;
    border-radius: var(--radius-sm);
    background: color-mix(in srgb, var(--bad) 10%, transparent);
    color: var(--bad);
    font-size: 0.85rem;
  }
  .actions {
    display: flex;
    gap: 0.5rem;
    align-items: center;
    flex-wrap: wrap;
  }
  .keys {
    flex: 1;
    font-size: 0.75rem;
    min-width: 8rem;
  }
  .summary {
    font-weight: 400;
    opacity: 0.85;
    font-size: 0.8rem;
  }

  @media (max-width: 980px) {
    .layout {
      grid-template-columns: minmax(0, 1fr);
      grid-template-areas: 'entry' 'om' 'recent';
    }
    .om {
      position: static;
    }
  }
  @media (max-width: 640px) {
    .entry {
      padding: 0.8rem;
    }
    .call-row {
      grid-template-columns: minmax(0, 1fr) 4.5rem 4.5rem;
      gap: 0.5rem;
    }
    .op-row,
    .grid3 {
      grid-template-columns: minmax(0, 1fr);
    }
    .keys {
      display: none;
    }
  }
</style>
