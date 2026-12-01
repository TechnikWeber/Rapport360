<script lang="ts">
  // Upload centre: one compact card per service with status, switches and account.
  import { onMount } from 'svelte';
  import { api, openUrl } from '../lib/api';
  import { t } from '../lib/i18n.svelte';
  import { toast } from '../lib/state.svelte';
  import { fmtDateTime } from '../lib/format';
  import type { ServiceCredentialsForm, ServiceId, ServiceStatus } from '../lib/types';

  const NAMES: Record<ServiceId, string> = {
    lotw: 'Logbook of The World (LoTW)',
    eqsl: 'eQSL.cc',
    qrz: 'QRZ.com Logbook',
    clublog: 'Club Log',
    dcl: 'DARC Community Logbook (DCL)',
  };

  let services = $state<ServiceStatus[]>([]);
  let forms = $state<Record<ServiceId, ServiceCredentialsForm>>({ lotw: {}, eqsl: {}, qrz: {}, clublog: {}, dcl: {} });
  let busy = $state<Record<string, boolean>>({});
  let openAccount = $state<Record<string, boolean>>({});

  async function load() {
    try {
      services = await api.uploadStatus();
    } catch (e) {
      toast(String((e as Error).message), 'error');
    }
  }

  onMount(() => {
    load();
    const timer = setInterval(load, 5000);
    return () => clearInterval(timer);
  });

  async function run(id: ServiceId, fn: () => Promise<unknown>, done?: (r: unknown) => string | null) {
    busy[id] = true;
    try {
      const r = await fn();
      const msg = done?.(r);
      if (msg) toast(msg, 'success');
      await load();
    } catch (e) {
      toast(String((e as Error).message), 'error');
    } finally {
      busy[id] = false;
    }
  }

  function saveSettings(s: ServiceStatus) {
    run(s.service, () => api.saveServiceSettings(s.service, s.settings));
  }

  function saveAccount(id: ServiceId) {
    const form = $state.snapshot(forms[id]);
    run(id, () => api.setServiceCredentials(id, form), () => {
      forms[id] = {};
      openAccount[id] = false;
      return t('up.account.saved');
    });
  }

  async function dclConnect() {
    await run('dcl', async () => {
      const url = await api.dclConnect();
      await openUrl(url);
    });
  }

  function statusLine(s: ServiceStatus): string {
    const parts = [t('up.sent', { n: s.counts.sent })];
    if (s.counts.pending) parts.push(t('up.pending', { n: s.counts.pending }));
    if (s.counts.retrying && s.counts.next_attempt) parts.push(t('up.retrying', { time: fmtDateTime(s.counts.next_attempt).split(' ')[1] ?? '' }));
    if (s.counts.failed) parts.push(t('up.failed', { n: s.counts.failed }));
    return parts.join(' · ');
  }
</script>

<p class="muted">{t('up.hint')}</p>

<div class="services">
  {#each services as s (s.service)}
    {@const id = s.service}
    <article class="svc" class:off={!s.settings.enabled} aria-labelledby={`svc-${id}`}>
      <header>
        <label class="switch">
          <input type="checkbox" bind:checked={s.settings.enabled} onchange={() => saveSettings(s)} />
          <span id={`svc-${id}`} class="name">{NAMES[id]}</span>
        </label>
        {#if s.settings.enabled}<span class="status muted">{statusLine(s)}</span>{/if}
      </header>

      {#if s.settings.enabled}
        {#if s.error}<p class="error" role="alert">{t('up.error', { msg: s.error })}</p>{/if}

        <div class="opts">
          <label class="check"><input type="checkbox" bind:checked={s.settings.auto} onchange={() => saveSettings(s)} /> {t('up.auto')}</label>

          {#if id === 'lotw'}
            {#if s.tqsl?.path}
              <label class="inline-field">
                {t('up.lotw.location')}
                <select class="input" bind:value={s.settings.station_location} onchange={() => saveSettings(s)}>
                  <option value={null}>–</option>
                  {#each s.tqsl.locations as l (l.name)}<option value={l.name}>{l.name}{l.call ? ` (${l.call})` : ''}</option>{/each}
                </select>
              </label>
            {:else}
              <p class="warn">{t('up.lotw.tqsl_missing')}</p>
            {/if}
          {/if}
          {#if id === 'eqsl'}
            <label class="inline-field">{t('up.eqsl.nickname')}<input class="input" bind:value={s.settings.qth_nickname} onchange={() => saveSettings(s)} /></label>
          {/if}
        </div>

        {#if s.failures.length}
          <ul class="failures">
            {#each s.failures as f (f.qso_id)}<li><span class="mono">{f.call}</span> {f.start ? fmtDateTime(f.start) : ''} – {f.error}</li>{/each}
          </ul>
        {/if}

        <div class="row">
          <button class="btn" disabled={busy[id]} onclick={() => run(id, () => api.uploadNow(id))}>{t('up.now')}</button>
          <button class="btn ghost" disabled={busy[id]} onclick={() => run(id, () => api.uploadBacklog(id), (n) => t('up.backlog.done', { n: Number(n) }))}>{t('up.backlog')}</button>
          {#if s.counts.failed || s.error}
            <button class="btn ghost" disabled={busy[id]} onclick={() => run(id, () => api.retryUploads(id))}>{t('up.retry')}</button>
          {/if}
          {#if id === 'lotw'}
            <button class="btn ghost" disabled={busy[id]} onclick={() => run(id, () => api.lotwDownload(), (r) => { const x = r as { new_confirmations: number; matched: number }; return t('up.lotw.downloaded', { n: x.new_confirmations, m: x.matched }); })}>{t('up.lotw.download')}</button>
          {/if}
          {#if id === 'dcl'}
            <button class="btn {s.account.configured ? 'ghost' : 'primary'}" disabled={busy[id]} onclick={dclConnect} title={t('up.dcl.hint')}>{t('up.dcl.connect')}</button>
            {#if s.account.configured}<span class="chip accent">{t('up.dcl.connected')}</span>{/if}
          {:else}
            <button class="btn ghost" aria-expanded={!!openAccount[id]} onclick={() => (openAccount[id] = !openAccount[id])}>
              {t('up.account')}{#if s.account.configured}&nbsp;✓{/if}
            </button>
          {/if}
        </div>

        {#if openAccount[id] && id !== 'dcl'}
          <div class="account">
            {#if id === 'qrz'}
              <label class="field">{t('up.qrz.key')}<input class="input mono" type="password" autocomplete="off" bind:value={forms[id].password} /></label>
            {:else if id === 'clublog'}
              <label class="field">{t('up.email')}<input class="input" autocomplete="username" bind:value={forms[id].username} placeholder={s.account.username ?? ''} /></label>
              <label class="field">{t('up.app_password')}<input class="input" type="password" autocomplete="current-password" bind:value={forms[id].password} /></label>
              <label class="field">{t('up.api_key')}<input class="input mono" type="password" autocomplete="off" bind:value={forms[id].api_key} /></label>
              <p class="muted small span">{t('up.clublog.key_hint')}</p>
            {:else if id === 'lotw'}
              <p class="muted small span">{t('up.lotw.web')}</p>
              <label class="field">{t('up.username')}<input class="input" autocomplete="username" bind:value={forms[id].username} placeholder={s.account.username ?? ''} /></label>
              <label class="field">{t('up.password')}<input class="input" type="password" autocomplete="current-password" bind:value={forms[id].password} /></label>
              <label class="field">{t('up.cert_password')}<input class="input" type="password" autocomplete="off" bind:value={forms[id].certificate_password} /></label>
            {:else}
              <label class="field">{t('up.username')}<input class="input" autocomplete="username" bind:value={forms[id].username} placeholder={s.account.username ?? ''} /></label>
              <label class="field">{t('up.password')}<input class="input" type="password" autocomplete="current-password" bind:value={forms[id].password} /></label>
            {/if}
            <div class="row span">
              <button class="btn primary" disabled={busy[id]} onclick={() => saveAccount(id)}>{t('settings.save')}</button>
              {#if id === 'qrz' && s.account.configured}
                <button class="btn ghost" onclick={() => run(id, () => api.qrzCheck(), (c) => `QRZ.com: ${String(c)}`)}>{t('up.qrz.check')}</button>
              {/if}
              {#if s.account.configured}
                <button class="btn ghost" onclick={() => run(id, () => api.clearServiceCredentials(id))}>{t('settings.remove')}</button>
              {/if}
            </div>
          </div>
        {/if}
      {/if}
    </article>
  {/each}
</div>

<style>
  .services {
    display: grid;
    gap: 0.6rem;
  }
  .svc {
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: 0.7rem 0.8rem;
    display: grid;
    gap: 0.55rem;
  }
  .svc.off {
    background: var(--surface-2);
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0.3rem 0.9rem;
  }
  .switch {
    display: flex;
    gap: 0.5rem;
    align-items: center;
  }
  .name {
    font-weight: 600;
  }
  .status {
    font-size: 0.82rem;
  }
  .opts {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 1.2rem;
    align-items: center;
  }
  .check,
  .inline-field {
    display: flex;
    gap: 0.45rem;
    align-items: center;
    font-size: 0.88rem;
  }
  .inline-field .input {
    width: auto;
    min-width: 10rem;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    align-items: center;
  }
  .account {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(13rem, 1fr));
    gap: 0.6rem;
    padding-top: 0.3rem;
  }
  .field {
    display: grid;
    gap: 0.25rem;
    font-size: 0.82rem;
    color: var(--text-muted);
  }
  .span {
    grid-column: 1 / -1;
  }
  .small {
    font-size: 0.78rem;
    margin: 0;
  }
  .error {
    margin: 0;
    color: var(--bad);
    font-size: 0.85rem;
  }
  .warn {
    margin: 0;
    color: var(--warn);
    font-size: 0.85rem;
  }
  .failures {
    margin: 0;
    padding-left: 1.2rem;
    font-size: 0.82rem;
    color: var(--bad);
  }
</style>
