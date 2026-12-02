<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import { fmtDate, fmtDateTime, fmtKm, fmtRelative, compass, localTimeAt, sourceName } from '../lib/format';
  import type { Activity, LookupView, Novelty } from '../lib/types';
  import { api } from '../lib/api';
  import { toast } from '../lib/state.svelte';

  let {
    view,
    loading,
    call,
    novelties = [],
  }: { view: LookupView | null; loading: boolean; call: string; novelties?: Novelty[] } = $props();

  // Own note about the station: shown on top, edited in place.
  let note = $state('');
  let savedNote = $state<string | null>(null);
  let editingNote = $state(false);
  $effect(() => {
    savedNote = view?.note ?? null;
    note = savedNote ?? '';
    editingNote = false;
  });
  async function saveNote() {
    if (!view) return;
    try {
      await api.setCallNote(view.r360.base_call || view.r360.call, note);
      savedNote = note.trim() || null;
    } catch (e) {
      toast(String((e as Error).message), 'error');
    }
    editingNote = false;
  }

  function noveltyText(n: Novelty) {
    const [first, second] = n.detail.split(' · ');
    const cat = n.kind === 'dxcc_mode' && second ? t(`mode.cat.${second}`) : second;
    return t(`new.${n.kind}`, { what: first, extra: cat ?? '' });
  }

  let expanded = $state(false);
  let showAll = $state(false);

  $effect(() => {
    // New station → collapse again (minimal by default).
    void view?.r360.base_call;
    expanded = false;
    showAll = false;
  });

  const p = $derived(view?.r360.profile);
  const timeline = $derived(view?.r360.timeline ?? []);
  const last = $derived(timeline[0] as Activity | undefined);
  const shown = $derived(showAll ? timeline : timeline.slice(0, 3));
  const history = $derived(view?.history);
  const connections = $derived(
    view ? view.neighbors.length + (view.same_dok.length ? 1 : 0) + (view.heard_by_known.length ? 1 : 0) : 0,
  );

  function kindLabel(a: Activity) {
    return t(`act.${a.kind}`);
  }

  const summary = $derived.by(() => {
    if (!view || !p) return '';
    const parts = [view.r360.call, p.name, p.qth, p.country].filter(Boolean);
    if (history?.qso_count) parts.push(t(history.qso_count === 1 ? 'om.qso_count' : 'om.qso_count_plural', { n: history.qso_count, date: fmtDate(history.last) }));
    else parts.push(t('om.first_qso'));
    if (last) parts.push(`${t('om.last_activity')}: ${fmtDateTime(last.at, last.date_only)}`);
    return parts.join('. ');
  });
</script>

<div class="card om" aria-busy={loading}>
  <p class="sr-only" aria-live="polite">{loading ? t('om.loading') : summary}</p>

  {#if !view && !loading}
    <div class="empty">
      <svg viewBox="0 0 48 48" aria-hidden="true"><circle cx="24" cy="24" r="17" /><path d="M24 7v34M7 24h34M12 12c7 6 17 6 24 0M12 36c7-6 17-6 24 0" /></svg>
      <p class="muted">{call ? t('om.loading') : t('om.unknown')}</p>
    </div>
  {:else if loading && !view}
    <div class="skeleton" aria-hidden="true">
      <div class="sk w60"></div>
      <div class="sk w80"></div>
      <div class="sk w40"></div>
    </div>
  {:else if view && p}
    <header>
      <div class="title">
        <h2 class="mono">{view.r360.call}</h2>
        {#if p.name}<span class="name">{p.name}</span>{/if}
      </div>
      <p class="where">
        {[p.qth, p.gridsquare, p.country].filter(Boolean).join(' · ')}
      </p>
      <p class="facts muted">
        {#if view.path}
          <span title={t('om.approx')}>
            {fmtKm(view.path.distance_km)} · {Math.round(view.path.bearing_deg)}° {compass(view.path.bearing_deg)}{#if p.position_is_approximate}&nbsp;≈{/if}
          </span>
        {/if}
        {#if p.utc_offset != null}<span>{t('om.local_time', { time: localTimeAt(p.utc_offset) })}</span>{/if}
        {#if p.cq_zone}<span>CQ {p.cq_zone} · ITU {p.itu_zone}</span>{/if}
      </p>
      {#if novelties.length}
        <div class="novelties" role="status">
          {#each novelties as n (n.kind)}<span class="new-badge">{noveltyText(n)}</span>{/each}
        </div>
      {/if}
      {#if editingNote}
        <div class="note-edit">
          <textarea class="input" rows="2" bind:value={note} placeholder={t('note.placeholder')} aria-label={t('note.label')}
            onkeydown={(e) => {
              if (e.key === 'Enter' && !e.shiftKey) {
                e.preventDefault();
                saveNote();
              } else if (e.key === 'Escape') {
                e.stopPropagation();
                note = savedNote ?? '';
                editingNote = false;
              }
            }}
          ></textarea>
          <button class="btn primary note-save" onclick={saveNote}>{t('settings.save')}</button>
        </div>
      {:else if savedNote}
        <button class="note" onclick={() => (editingNote = true)} title={t('note.edit')}>{savedNote}</button>
      {:else}
        <button class="note-add" onclick={() => (editingNote = true)}>+ {t('note.add')}</button>
      {/if}
      <div class="badges">
        {#if p.lotw_last_upload}
          <span class="chip accent" title={fmtDateTime(p.lotw_last_upload)}>{t('om.lotw_upload', { date: fmtDate(p.lotw_last_upload) })}</span>
        {:else if p.lotw_user}
          <span class="chip accent">{t('om.lotw')}</span>
        {/if}
        {#if p.eqsl_ag}<span class="chip accent">{t('om.eqsl_ag')}</span>{/if}
        {#if p.qsl_via}<span class="chip warm">{t('om.qsl_via', { via: p.qsl_via })}</span>{/if}
        {#if p.paper_qsl}<span class="chip">{t('om.paper')}</span>{/if}
        {#if p.pota_activations}<span class="chip">{t('om.pota', { n: p.pota_activations })}</span>{/if}
      </div>
    </header>

    <section class="block" aria-labelledby="last-activity">
      <h3 id="last-activity">{t('om.last_activity')}</h3>
      {#if last}
        <p class="last">
          <strong>{fmtRelative(last.at)}</strong>
          <span class="muted">· {fmtDateTime(last.at, last.date_only)} · {sourceName(last.source)}</span>
          <br /><span>{kindLabel(last)}{last.reference && last.kind !== 'heard' ? ` ${last.reference}` : ''}{last.band ? ` · ${last.band}` : ''}{last.mode ? ` ${last.mode}` : ''}</span>
        </p>
        {#if timeline.length > 1}
          <button class="link" aria-expanded={expanded} onclick={() => (expanded = !expanded)}>
            {expanded ? t('om.less') : t('om.more')} ({timeline.length})
          </button>
        {/if}
        {#if expanded}
          <ol class="timeline">
            {#each shown as a (a.at + a.source + a.title)}
              <li>
                <time class="mono" datetime={a.at}>{fmtDateTime(a.at, a.date_only)}</time>
                <span class="src">{sourceName(a.source)}</span>
                <span class="what">{a.title}</span>
              </li>
            {/each}
          </ol>
          {#if !showAll && timeline.length > 3}
            <button class="link" onclick={() => (showAll = true)}>{t('om.show_all', { n: timeline.length })}</button>
          {/if}
        {/if}
      {:else}
        <p class="muted">{t('om.no_activity')}</p>
      {/if}
    </section>

    <section class="block" aria-labelledby="history">
      <h3 id="history">{t('om.history')}</h3>
      {#if history && history.qso_count > 0}
        <p>
          {t(history.qso_count === 1 ? 'om.qso_count' : 'om.qso_count_plural', { n: history.qso_count, date: fmtDate(history.last) })}
        </p>
        <p class="muted slots">{history.slots.join(' · ')}</p>
        <ul class="qsos">
          {#each history.qsos.slice(0, 3) as q (q.id)}
            <li class="mono">
              <span>{fmtDate(q.start)}</span><span>{q.band ?? ''}</span><span>{q.submode ?? q.mode}</span><span>{q.rst_sent ?? ''}/{q.rst_rcvd ?? ''}</span>
              {#if q.comment}<span class="c">{q.comment}</span>{/if}
            </li>
          {/each}
        </ul>
      {:else}
        <p class="first">{t('om.first_qso')}</p>
      {/if}
    </section>

    {#if connections > 0}
      <section class="block" aria-labelledby="connections">
        <h3 id="connections">{t('om.connections')}</h3>
        <ul class="conn">
          {#each view.neighbors.slice(0, 3) as n (n.call)}
            <li>{t('om.neighbor', { call: n.call, grid: n.gridsquare ? ` (${n.gridsquare})` : '', km: fmtKm(n.distance_km) })}</li>
          {/each}
          {#if view.same_dok.length && view.history.qsos[0]?.dok}
            <li>{t('om.same_dok', { dok: view.history.qsos[0].dok ?? '', calls: view.same_dok.slice(0, 4).join(', ') })}</li>
          {/if}
          {#if view.heard_by_known.length}
            <li>{t('om.heard_by', { calls: view.heard_by_known.slice(0, 4).join(', ') })}</li>
          {/if}
        </ul>
      </section>
    {/if}

    <footer>
      <span class="muted">{t('om.sources')}:</span>
      {#each view.r360.sources as s (s.source)}
        <span
          class="src-state {s.state}"
          title={s.message ?? (s.fetched_at ? fmtDateTime(s.fetched_at) : '')}
        >
          {sourceName(s.source)}{#if s.state === 'not_configured'}&nbsp;({t('om.source_not_configured')}){:else if s.state === 'failed'}&nbsp;({t('om.source_failed')}){:else if s.state === 'stale'}&nbsp;({t('om.source_stale')}){:else if s.state === 'throttled'}&nbsp;({s.fetched_at ? t('om.source_throttled_at', { time: fmtDateTime(s.fetched_at).split(' ')[1] ?? '' }) : t('om.source_throttled')}){/if}
        </span>
      {/each}
    </footer>
  {/if}
</div>

<style>
  .novelties {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
    margin: 0.3rem 0;
  }
  .new-badge {
    background: var(--warm);
    color: #fff;
    font-weight: 700;
    font-size: 0.78rem;
    border-radius: 999px;
    padding: 0.15rem 0.6rem;
  }
  .note {
    display: block;
    width: 100%;
    text-align: left;
    background: color-mix(in srgb, var(--warm) 12%, var(--surface));
    border: 1px solid color-mix(in srgb, var(--warm) 35%, transparent);
    border-radius: var(--radius-sm);
    padding: 0.4rem 0.6rem;
    margin: 0.35rem 0;
    font-size: 0.88rem;
    cursor: text;
    white-space: pre-wrap;
  }
  .note-add {
    background: none;
    border: none;
    padding: 0;
    margin: 0.2rem 0;
    color: var(--text-muted);
    font-size: 0.78rem;
    cursor: pointer;
  }
  .note-add:hover {
    color: var(--accent-strong);
  }
  .note-edit {
    display: grid;
    gap: 0.35rem;
    margin: 0.35rem 0;
  }
  .note-save {
    justify-self: end;
    min-height: 2rem;
  }
  .om {
    padding: 1.1rem;
    display: flex;
    flex-direction: column;
    gap: 0.9rem;
    min-height: 14rem;
  }
  .empty {
    display: grid;
    place-items: center;
    text-align: center;
    padding: 2rem 0;
    gap: 0.5rem;
  }
  .empty svg {
    width: 56px;
    height: 56px;
    fill: none;
    stroke: var(--border);
    stroke-width: 1.5;
  }
  .skeleton {
    display: grid;
    gap: 0.6rem;
  }
  .sk {
    height: 1rem;
    border-radius: 4px;
    background: linear-gradient(90deg, var(--surface-2), var(--border), var(--surface-2));
    background-size: 200% 100%;
    animation: shimmer 1.2s infinite linear;
  }
  .w40 { width: 40%; }
  .w60 { width: 60%; height: 1.6rem; }
  .w80 { width: 80%; }
  @keyframes shimmer {
    to { background-position: -200% 0; }
  }
  .title {
    display: flex;
    align-items: baseline;
    gap: 0.6rem;
    flex-wrap: wrap;
  }
  h2 {
    font-size: 1.6rem;
    letter-spacing: 0.04em;
  }
  .name {
    font-size: 1.15rem;
    font-weight: 600;
  }
  .where {
    margin: 0.15rem 0 0;
  }
  .facts {
    margin: 0.2rem 0 0;
    display: flex;
    flex-wrap: wrap;
    gap: 0.2rem 0.9rem;
    font-size: 0.85rem;
  }
  .badges {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
    margin-top: 0.6rem;
  }
  .block {
    border-top: 1px solid var(--border);
    padding-top: 0.7rem;
  }
  h3 {
    font-size: 0.75rem;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--text-muted);
    margin-bottom: 0.35rem;
  }
  .block p {
    margin: 0 0 0.25rem;
  }
  .first {
    color: var(--accent);
    font-weight: 600;
  }
  .link {
    background: none;
    border: none;
    padding: 0.2rem 0;
    color: var(--accent);
    cursor: pointer;
    font-size: 0.85rem;
  }
  .timeline {
    list-style: none;
    margin: 0.3rem 0 0;
    padding: 0 0 0 0.75rem;
    border-left: 2px solid var(--accent-soft);
    display: grid;
    gap: 0.35rem;
    font-size: 0.85rem;
  }
  .timeline li {
    display: grid;
    grid-template-columns: auto auto 1fr;
    gap: 0.5rem;
    align-items: baseline;
  }
  .timeline time {
    color: var(--text-muted);
    font-size: 0.78rem;
  }
  .src {
    font-size: 0.72rem;
    color: var(--accent);
  }
  .slots {
    font-size: 0.82rem;
  }
  .qsos,
  .conn {
    list-style: none;
    margin: 0.3rem 0 0;
    padding: 0;
    display: grid;
    gap: 0.25rem;
    font-size: 0.85rem;
  }
  .qsos li {
    display: flex;
    gap: 0.8rem;
    flex-wrap: wrap;
  }
  .qsos .c {
    font-family: var(--font-ui);
    color: var(--text-muted);
  }
  footer {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem 0.6rem;
    font-size: 0.72rem;
    border-top: 1px solid var(--border);
    padding-top: 0.6rem;
  }
  .src-state.fresh,
  .src-state.cached {
    color: var(--good);
  }
  .src-state.throttled,
  .src-state.stale {
    color: var(--warn);
  }
  .src-state.failed {
    color: var(--bad);
  }
  .src-state.not_configured,
  .src-state.not_found {
    color: var(--text-muted);
  }
</style>
