<script lang="ts">
  import { api } from '../lib/api';
  import { t, i18n } from '../lib/i18n.svelte';
  import { app, refreshTime, toast } from '../lib/state.svelte';
  import type { FixStep } from '../lib/types';

  let open = $state(false);
  let steps = $state<FixStep[]>([]);
  let running = $state(false);
  let checking = $state(false);

  const level = $derived(app.time?.level ?? 'unknown');
  const offset = $derived(app.time?.offset_ms ?? null);

  async function toggle() {
    open = !open;
    if (open && steps.length === 0) {
      try {
        steps = await api.timeFixSteps();
      } catch {
        steps = [];
      }
    }
  }

  async function recheck() {
    checking = true;
    await refreshTime();
    checking = false;
  }

  async function fix(step: FixStep) {
    running = true;
    try {
      const out = await api.timeFix(step.id);
      if (out.success) {
        toast(t('time.fixed'), 'success');
        await recheck();
      } else {
        toast(t('time.fix_failed', { msg: out.stderr.trim() || '?' }), 'error');
      }
    } catch (e) {
      toast(t('time.fix_failed', { msg: String((e as Error).message) }), 'error');
    } finally {
      running = false;
    }
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape' && open) open = false;
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="tg">
  <button class="pill {level}" aria-expanded={open} aria-controls="timeguard-panel" onclick={toggle}>
    <span class="dot" aria-hidden="true"></span>
    <span>{t(`time.${level}`)}</span>
    {#if offset != null && level !== 'good'}<span class="mono">{Math.round(Math.abs(offset))} ms</span>{/if}
  </button>

  {#if open}
    <div id="timeguard-panel" class="panel card" role="dialog" aria-label={t('time.title')}>
      <h2>{t('time.title')}</h2>
      {#if offset != null}
        <p class="big">{t(offset > 0 ? 'time.offset_behind' : 'time.offset_ahead', { ms: Math.round(Math.abs(offset)) })}</p>
      {/if}
      <p>{t(`time.explain.${level}`)}</p>
      {#if app.time}
        <p class="muted small">{t('time.servers', { n: app.time.samples.length })} · {app.time.samples.map((s) => s.server).join(', ')}</p>
      {/if}
      <div class="row">
        <button class="btn" onclick={recheck} disabled={checking}>{t('time.check')}</button>
        {#each steps as step (step.id)}
          <button class="btn {level === 'good' ? '' : 'primary'}" onclick={() => fix(step)} disabled={running}>
            {i18n.lang === 'de' ? step.title_de : step.title_en}
          </button>
        {/each}
      </div>
      {#if steps.length}<p class="muted small">{t('time.fix_hint')}</p>{/if}
    </div>
  {/if}
</div>

<style>
  .tg {
    position: relative;
  }
  .pill {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    border: 1px solid var(--border);
    background: var(--surface);
    border-radius: 999px;
    padding: 0.2rem 0.65rem;
    font-size: 0.8rem;
    cursor: pointer;
    min-height: 2rem;
  }
  .dot {
    width: 0.6rem;
    height: 0.6rem;
    border-radius: 50%;
    background: var(--text-muted);
  }
  .good .dot { background: var(--good); }
  .warn .dot { background: var(--warn); }
  .bad .dot { background: var(--bad); }
  .bad {
    border-color: var(--bad);
    color: var(--bad);
  }
  .panel {
    position: absolute;
    right: 0;
    top: calc(100% + 0.4rem);
    width: min(24rem, calc(100vw - 2rem));
    padding: 1rem;
    z-index: 40;
    display: grid;
    gap: 0.5rem;
  }
  h2 {
    font-size: 1rem;
  }
  p {
    margin: 0;
  }
  .big {
    font-size: 1.1rem;
    font-weight: 600;
  }
  .small {
    font-size: 0.78rem;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    margin-top: 0.3rem;
  }
  @media (max-width: 640px) {
    .pill span:not(.dot):not(.mono) {
      display: none;
    }
  }
</style>
