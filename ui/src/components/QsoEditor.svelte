<script lang="ts">
  import { SERVICE_FIELDS } from '../lib/qslstatus';
  import type { ServiceId } from '../lib/types';
  // Edit one QSO. Times are UTC; the change can be undone with Ctrl+Z.
  import { onMount, tick, untrack } from 'svelte';
  import { api, ApiError } from '../lib/api';
  import { t, hasKey } from '../lib/i18n.svelte';
  import { toast } from '../lib/state.svelte';
  import type { Issue, Qso } from '../lib/types';

  let { qso, onclose }: { qso: Qso; onclose: (changed: boolean) => void } = $props();

  // Editable copy (the editor is created anew for every QSO); start/end split
  // into date and time inputs (UTC).
  const initial = untrack(() => structuredClone($state.snapshot(qso)) as Qso);
  let q = $state<Qso>(initial);
  const iso = (s: string | null | undefined) => (s ? new Date(s).toISOString() : '');
  let date = $state(iso(initial.start).slice(0, 10));
  let timeOn = $state(iso(initial.start).slice(11, 19));
  let timeOff = $state(initial.end ? iso(initial.end).slice(11, 19) : '');
  let freqText = $state(initial.freq_hz ? (initial.freq_hz / 1e6).toString() : '');
  let issues = $state<Issue[]>([]);
  let saving = $state(false);
  let dialog: HTMLDivElement | undefined = $state();

  const QSL_FIELDS: [string, string][] = [
    ['LoTW', 'LOTW_QSL_SENT'],
    ['LoTW ✓', 'LOTW_QSL_RCVD'],
    ['eQSL', 'EQSL_QSL_SENT'],
    ['eQSL ✓', 'EQSL_QSL_RCVD'],
    ['QRZ.com', 'QRZCOM_QSO_UPLOAD_STATUS'],
    ['Club Log', 'CLUBLOG_QSO_UPLOAD_STATUS'],
    ['DCL', 'DCL_QSL_SENT'],
    ['DCL ✓', 'DCL_QSL_RCVD'],
    ['QSL', 'QSL_SENT'],
    ['QSL ✓', 'QSL_RCVD'],
  ];

  onMount(() => {
    tick().then(() => dialog?.querySelector<HTMLInputElement>('input')?.focus());
  });

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      onclose(false);
    }
  }

  async function save(e: Event) {
    e.preventDefault();
    saving = true;
    issues = [];
    try {
      const start = new Date(`${date}T${timeOn.length === 5 ? `${timeOn}:00` : timeOn}Z`);
      let end: Date | null = null;
      if (timeOff) {
        end = new Date(`${date}T${timeOff.length === 5 ? `${timeOff}:00` : timeOff}Z`);
        if (end < start) end = new Date(end.getTime() + 86_400_000);
      }
      const hz = freqText.trim() ? Math.round(parseFloat(freqText.replace(',', '.')) * 1e6) : null;
      const updated: Qso = {
        ...$state.snapshot(q),
        call: q.call.toUpperCase().trim(),
        start: start.toISOString(),
        end: end ? end.toISOString() : null,
        freq_hz: hz && Number.isFinite(hz) ? hz : null,
      };
      await api.updateQso(updated);
      toast(t('edit.saved'), 'success');
      onclose(true);
    } catch (err) {
      issues = err instanceof ApiError ? err.issues : [];
      if (!issues.length) toast(String((err as Error).message), 'error');
    } finally {
      saving = false;
    }
  }

  function issueText(i: Issue) {
    const key = `issue.${i.code}`;
    return hasKey(key) ? t(key) : `${i.code} ${i.detail}`;
  }

  const text = (v: string | null | undefined) => v ?? '';
  const set = (field: keyof Qso) => (e: Event) => {
    const v = (e.currentTarget as HTMLInputElement).value;
    (q as unknown as Record<string, unknown>)[field] = v.trim() === '' ? null : v;
  };
</script>

<svelte:window onkeydown={onKey} />

<div class="backdrop" role="presentation" onclick={(e) => e.target === e.currentTarget && onclose(false)}>
  <div class="dialog card" bind:this={dialog} role="dialog" aria-modal="true" aria-labelledby="edit-title">
    <form onsubmit={save}>
      <h2 id="edit-title">{t('edit.title')} <span class="mono">{initial.call}</span></h2>
      <div class="grid">
        <div class="field"><label for="e-call">{t('form.call')}</label><input id="e-call" class="input mono" bind:value={q.call} /></div>
        <div class="field"><label for="e-date">{t('edit.date')}</label><input id="e-date" class="input mono" type="date" bind:value={date} required /></div>
        <div class="field"><label for="e-on">{t('edit.time_on')}</label><input id="e-on" class="input mono" type="time" step="1" bind:value={timeOn} required /></div>
        <div class="field"><label for="e-off">{t('edit.time_off')}</label><input id="e-off" class="input mono" type="time" step="1" bind:value={timeOff} /></div>
        <div class="field"><label for="e-band">{t('form.band')}</label><input id="e-band" class="input mono" value={text(q.band)} oninput={set('band')} /></div>
        <div class="field"><label for="e-freq">{t('form.freq')} (MHz)</label><input id="e-freq" class="input mono" bind:value={freqText} inputmode="decimal" /></div>
        <div class="field"><label for="e-mode">{t('form.mode')}</label><input id="e-mode" class="input mono" bind:value={q.mode} /></div>
        <div class="field"><label for="e-sub">{t('edit.submode')}</label><input id="e-sub" class="input mono" value={text(q.submode)} oninput={set('submode')} /></div>
        <div class="field"><label for="e-rs">{t('form.rst_sent')}</label><input id="e-rs" class="input mono" value={text(q.rst_sent)} oninput={set('rst_sent')} /></div>
        <div class="field"><label for="e-rr">{t('form.rst_rcvd')}</label><input id="e-rr" class="input mono" value={text(q.rst_rcvd)} oninput={set('rst_rcvd')} /></div>
        <div class="field"><label for="e-name">{t('form.name')}</label><input id="e-name" class="input" value={text(q.name)} oninput={set('name')} /></div>
        <div class="field"><label for="e-qth">{t('form.qth')}</label><input id="e-qth" class="input" value={text(q.qth)} oninput={set('qth')} /></div>
        <div class="field"><label for="e-grid">{t('form.grid')}</label><input id="e-grid" class="input mono" value={text(q.gridsquare)} oninput={set('gridsquare')} /></div>
        <div class="field"><label for="e-dok">{t('form.dok')}</label><input id="e-dok" class="input mono" value={text(q.dok)} oninput={set('dok')} /></div>
        <div class="field"><label for="e-pota">{t('form.pota')}</label><input id="e-pota" class="input mono" value={text(q.pota_ref)} oninput={set('pota_ref')} /></div>
        <div class="field"><label for="e-wwff">{t('form.wwff')}</label><input id="e-wwff" class="input mono" value={text(q.wwff_ref)} oninput={set('wwff_ref')} /></div>
        <div class="field span"><label for="e-comment">{t('form.comment')}</label><input id="e-comment" class="input" value={text(q.comment)} oninput={set('comment')} /></div>
        <div class="field span"><label for="e-notes">{t('form.notes')}</label><textarea id="e-notes" class="input" rows="2" value={text(q.notes)} oninput={set('notes')}></textarea></div>
      </div>

      <section aria-labelledby="qsl-title">
        <h3 id="qsl-title">{t('edit.qsl')}</h3>
        <div class="qsl">
          {#each QSL_FIELDS as [label, field] (field)}
            {@const v = q.extra?.[field]}
            <span class="chip {v === 'Y' ? 'accent' : ''}">{label}: {v ?? '–'}</span>
          {/each}
        </div>
        {#if q.extra?.APP_RAPPORT360_CHANGED}
          <p class="changed small" role="note">
            {t('edit.changed', { services: q.extra.APP_RAPPORT360_CHANGED.split(',').map((id) => SERVICE_FIELDS[id as ServiceId]?.name ?? id).join(', ') })}
          </p>
        {:else}
          <p class="muted small">{t('edit.uploaded_note')}</p>
        {/if}
      </section>

      {#if issues.length}
        <ul class="issues" role="alert">{#each issues as i (i.code)}<li>{issueText(i)}</li>{/each}</ul>
      {/if}

      <div class="actions">
        <button type="button" class="btn ghost" onclick={() => onclose(false)}>{t('edit.cancel')}</button>
        <button type="submit" class="btn primary" disabled={saving}>{t('edit.save')}</button>
      </div>
    </form>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 55;
    background: color-mix(in srgb, var(--bg) 60%, transparent);
    backdrop-filter: blur(4px);
    display: grid;
    place-items: center;
    padding: 1rem;
    overflow-y: auto;
  }
  .dialog {
    width: min(48rem, 100%);
    padding: 1.2rem;
  }
  form {
    display: grid;
    gap: 1rem;
  }
  h2 {
    font-size: 1.15rem;
  }
  h3 {
    font-size: 0.75rem;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--text-muted);
    margin-bottom: 0.4rem;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 0.6rem;
  }
  .span {
    grid-column: span 2;
  }
  .changed {
    color: var(--warn);
    margin: 0.4rem 0 0;
  }
  .qsl {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
  }
  .small {
    font-size: 0.78rem;
    margin: 0.4rem 0 0;
  }
  .issues {
    margin: 0;
    padding: 0.5rem 0.75rem 0.5rem 1.5rem;
    border-radius: var(--radius-sm);
    background: color-mix(in srgb, var(--bad) 10%, transparent);
    color: var(--bad);
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
  }
  @media (max-width: 640px) {
    .grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
</style>
