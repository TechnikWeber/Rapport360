<script lang="ts">
  // Radio (Hamlib rigctld / flrig) and WSJT-X/JTDX settings with live status.
  import { onMount } from 'svelte';
  import { api } from '../lib/api';
  import { t } from '../lib/i18n.svelte';
  import { app, toast } from '../lib/state.svelte';
  import { fmtFreq } from '../lib/format';
  import type { RigSettings, WsjtxSettings } from '../lib/types';

  let rig = $state<RigSettings | null>(null);
  let wsjtx = $state<WsjtxSettings | null>(null);
  let models = $state<[number, string, string][]>([]);

  onMount(async () => {
    try {
      [rig, wsjtx] = await Promise.all([api.rigSettings(), api.wsjtxSettings()]);
    } catch (e) {
      toast(String((e as Error).message), 'error');
    }
  });

  async function loadModels() {
    if (!models.length) models = await api.rigModels().catch(() => []);
  }

  $effect(() => {
    if (rig?.start_rigctld) loadModels();
  });

  function setBackend(b: RigSettings['backend']) {
    if (!rig) return;
    rig.backend = b;
    rig.port = b === 'flrig' ? 12345 : 4532;
  }

  async function saveRig(e: Event) {
    e.preventDefault();
    if (!rig) return;
    try {
      await api.saveRigSettings($state.snapshot(rig) as RigSettings);
      toast(t('settings.saved'), 'success');
    } catch (err) {
      toast(String((err as Error).message), 'error');
    }
  }

  async function saveWsjtx(e: Event) {
    e.preventDefault();
    if (!wsjtx) return;
    try {
      await api.saveWsjtxSettings($state.snapshot(wsjtx) as WsjtxSettings);
      toast(t('settings.saved'), 'success');
    } catch (err) {
      toast(String((err as Error).message), 'error');
    }
  }

  const live = $derived(app.live?.rig);
  const w = $derived(app.live?.wsjtx);
</script>

{#if rig}
  <form onsubmit={saveRig} class="panel">
    <div class="status" aria-live="polite">
      {#if rig.backend === 'none'}
        <span class="muted">{t('rig.none')}</span>
      {:else if live?.connected}
        <span class="dot good"></span> {live.name ?? 'Rig'} {t('rig.connected')} · <span class="mono">{fmtFreq(live.freq_hz)} {live.radio_mode ?? ''}</span>
      {:else}
        <span class="dot bad"></span> {t('rig.disconnected')}{#if live?.error} – {live.error}{/if}
      {/if}
    </div>
    <div class="toggle-group" role="group" aria-label={t('rig.backend')}>
      <button type="button" aria-pressed={rig.backend === 'none'} onclick={() => setBackend('none')}>{t('rig.none')}</button>
      <button type="button" aria-pressed={rig.backend === 'rigctld'} onclick={() => setBackend('rigctld')}>Hamlib</button>
      <button type="button" aria-pressed={rig.backend === 'flrig'} onclick={() => setBackend('flrig')}>flrig</button>
    </div>
    {#if rig.backend !== 'none'}
      <div class="grid">
        <label class="field">{t('rig.host')}<input class="input mono" bind:value={rig.host} /></label>
        <label class="field">{t('rig.port')}<input class="input mono" type="number" bind:value={rig.port} /></label>
      </div>
      {#if rig.backend === 'rigctld'}
        <label class="check"><input type="checkbox" bind:checked={rig.start_rigctld} /> {t('rig.start')}</label>
        {#if rig.start_rigctld}
          <div class="grid">
            <label class="field">{t('rig.model')}
              <select class="input" bind:value={rig.model}>
                <option value={null}>–</option>
                {#each models as [num, maker, model] (num)}<option value={num}>{maker} {model} ({num})</option>{/each}
              </select>
            </label>
            <label class="field">{t('rig.device')}<input class="input mono" bind:value={rig.device} placeholder="/dev/ttyUSB0 · COM3" /></label>
            <label class="field">{t('rig.baud')}<input class="input mono" type="number" bind:value={rig.baud} placeholder="19200" /></label>
          </div>
        {/if}
      {/if}
    {/if}
    <div><button class="btn primary" type="submit">{t('settings.save')}</button></div>
  </form>
{/if}

{#if wsjtx}
  <form onsubmit={saveWsjtx} class="panel">
    <h3>{t('wsjtx.title')}</h3>
    <label class="check"><input type="checkbox" bind:checked={wsjtx.enabled} /> {t('wsjtx.enabled')}</label>
    {#if wsjtx.enabled}
      <div class="status" aria-live="polite">
        {#if w?.error}<span class="dot bad"></span> {w.error}
        {:else if w?.program}<span class="dot good"></span> {t('wsjtx.listening', { program: w.program })}{#if w.status} · <span class="mono">{fmtFreq(w.status.dial_freq_hz)} {w.status.mode}</span>{/if}
        {:else}<span class="dot"></span> {t('wsjtx.waiting')}{/if}
      </div>
      <div class="grid">
        <label class="field">{t('wsjtx.address')}<input class="input mono" bind:value={wsjtx.address} /><span class="muted small">{t('wsjtx.address.hint')}</span></label>
        <label class="field">{t('wsjtx.port')}<input class="input mono" type="number" bind:value={wsjtx.port} /></label>
      </div>
      <label class="check"><input type="checkbox" bind:checked={wsjtx.auto_log} /> {t('wsjtx.auto')}</label>
    {/if}
    <div><button class="btn primary" type="submit">{t('settings.save')}</button></div>
  </form>
{/if}

<style>
  .panel {
    display: grid;
    gap: 0.7rem;
  }
  .panel + .panel {
    border-top: 1px solid var(--border);
    padding-top: 0.9rem;
  }
  h3 {
    font-size: 0.95rem;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(11rem, 1fr));
    gap: 0.6rem;
  }
  .field {
    display: grid;
    gap: 0.25rem;
    font-size: 0.82rem;
    color: var(--text-muted);
  }
  .check {
    display: flex;
    gap: 0.45rem;
    align-items: center;
    font-size: 0.88rem;
  }
  .status {
    font-size: 0.88rem;
    display: flex;
    gap: 0.35rem;
    align-items: center;
    flex-wrap: wrap;
  }
  .dot {
    width: 0.6rem;
    height: 0.6rem;
    border-radius: 50%;
    background: var(--text-muted);
    display: inline-block;
  }
  .dot.good {
    background: var(--good);
  }
  .dot.bad {
    background: var(--bad);
  }
  .small {
    font-size: 0.75rem;
  }
</style>
