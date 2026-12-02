<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import { fmtDateTime } from '../lib/format';
  import type { Qso } from '../lib/types';

  let {
    qsos,
    compact = false,
    ondelete,
    onselect,
  }: { qsos: Qso[]; compact?: boolean; ondelete?: (q: Qso) => void; onselect?: (q: Qso) => void } = $props();
</script>

{#if qsos.length === 0}
  <p class="muted empty">{t('book.empty')}</p>
{:else}
  <div class="wrap card" class:compact>
    <table>
      <caption class="sr-only">{t('book.title')}</caption>
      <thead>
        <tr>
          <th scope="col">{t('book.col.time')}</th>
          <th scope="col">{t('book.col.call')}</th>
          <th scope="col">{t('book.col.band')}</th>
          <th scope="col">{t('book.col.mode')}</th>
          <th scope="col">{t('book.col.rst')}</th>
          <th scope="col">{t('book.col.name')}</th>
          {#if ondelete}<th scope="col"><span class="sr-only">{t('book.delete')}</span></th>{/if}
        </tr>
      </thead>
      <tbody>
        {#each qsos as q (q.id)}
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
          <tr class:clickable={!!onselect} onclick={() => onselect?.(q)}>
            <td class="mono muted">{fmtDateTime(q.start)}</td>
            <td class="mono call">
              {#if onselect}<button class="call-btn mono" onclick={(e) => { e.stopPropagation(); onselect(q); }}>{q.call}</button>{:else}{q.call}{/if}
            </td>
            <td class="mono">{q.band ?? ''}</td>
            <td class="mono">{q.submode ?? q.mode}</td>
            <td class="mono">{q.rst_sent ?? ''}/{q.rst_rcvd ?? ''}</td>
            <td>{q.name ?? ''}</td>
            {#if ondelete}
              <td class="act">
                <button class="btn ghost" aria-label={`${t('book.delete')} ${q.call}`} onclick={(e) => { e.stopPropagation(); ondelete(q); }}>✕</button>
              </td>
            {/if}
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
{/if}

<style>
  .empty {
    padding: 1rem 0.25rem;
  }
  .wrap {
    overflow-x: auto;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 0.88rem;
  }
  th {
    text-align: left;
    font-size: 0.72rem;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-muted);
    font-weight: 600;
    padding: 0.55rem 0.7rem;
    border-bottom: 1px solid var(--border);
    white-space: nowrap;
  }
  td {
    padding: 0.45rem 0.7rem;
    border-bottom: 1px solid var(--border);
    white-space: nowrap;
  }
  tr:last-child td {
    border-bottom: none;
  }
  .call {
    font-weight: 700;
  }
  tr.clickable {
    cursor: pointer;
  }
  tr.clickable:hover td {
    background: color-mix(in srgb, var(--accent) 6%, transparent);
  }
  .call-btn {
    background: none;
    border: none;
    padding: 0;
    font-weight: 700;
    color: var(--accent-strong);
    cursor: pointer;
    text-decoration: underline;
    text-decoration-color: color-mix(in srgb, var(--accent) 40%, transparent);
    text-underline-offset: 3px;
  }
  .compact td,
  .compact th {
    padding: 0.35rem 0.6rem;
  }
  .act {
    text-align: right;
    width: 1%;
  }
  .act .btn {
    min-height: 1.8rem;
    padding: 0 0.5rem;
  }
</style>
