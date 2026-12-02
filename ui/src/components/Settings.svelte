<script lang="ts">
  import { api, transport } from '../lib/api';
  import { t, i18n, type Lang } from '../lib/i18n.svelte';
  import { app, refreshInfo, refreshRecent, toast, applyTheme, savedTheme, type Theme } from '../lib/state.svelte';
  import type { LanInfo, StationProfile } from '../lib/types';
  import { onMount, tick, untrack } from 'svelte';
  import ServicesPanel from './ServicesPanel.svelte';
  import RadioPanel from './RadioPanel.svelte';
  import type { BnetzaStatus, ImportReport, ServiceId } from '../lib/types';
  import { SERVICE_FIELDS } from '../lib/qslstatus';

  let profile = $state<StationProfile>({
    id: '',
    name: 'Heimatstation',
    station_callsign: '',
    my_gridsquare: '',
    my_dok: '',
    tx_pwr: '',
  });
  let theme = $state<Theme>(savedTheme());
  let creds = $state({ qrz: { username: '', password: '' }, hamqth: { username: '', password: '' } });
  let lan = $state<LanInfo | null>(null);
  let lanBusy = $state(false);

  let bnetza = $state<BnetzaStatus | null>(null);
  let freqSuggest = $state(true);
  try {
    freqSuggest = localStorage.getItem('r360-freq-suggest') !== '0';
  } catch {
    /* ignore */
  }

  async function loadBnetza() {
    bnetza = await api.bnetzaStatus().catch(() => null);
  }

  async function updateBnetza() {
    if (!bnetza) return;
    bnetza = { ...bnetza, running: true, error: null };
    try {
      bnetza = await api.updateBnetza(true);
      if (bnetza.meta) toast(t('bnetza.loaded', { n: bnetza.meta.entries.toLocaleString(), date: bnetza.meta.list_date ?? '' }), 'success');
    } catch (e) {
      toast(String((e as Error).message), 'error');
      await loadBnetza();
    }
  }

  onMount(() => {
    loadBnetza();
    if (new URLSearchParams(location.search).has('import')) api.importAdif('demo.adi').then((r) => (importReport = r));
    if (app.settingsSection) {
      const id = app.settingsSection;
      app.settingsSection = null;
      tick().then(() => document.getElementById(id)?.scrollIntoView({ behavior: 'smooth', block: 'start' }));
    }
  });

  onMount(async () => {
    if (transport === 'tauri') lan = await api.lanStatus().catch(() => null);
  });

  async function toggleLan() {
    lanBusy = true;
    try {
      if (lan) {
        await api.lanStop();
        lan = null;
      } else {
        lan = await api.lanStart();
      }
    } catch (e) {
      toast(String((e as Error).message), 'error');
    } finally {
      lanBusy = false;
    }
  }

  // Station profiles: the active one is edited here; saving makes a profile the active one.
  let profiles = $state<StationProfile[]>([]);
  async function loadProfiles() {
    profiles = await api.stations().catch(() => []);
  }
  // Follows the active profile (after saving or switching) without looping on its own writes.
  $effect(() => {
    const st = app.info?.station;
    untrack(() => {
      if (st && (!profile.id || profile.id === st.id)) profile = { ...st, kind: st.kind ?? 'home' };
    });
  });
  onMount(loadProfiles);

  async function saveStation(e: Event) {
    e.preventDefault();
    try {
      await api.saveStation({ ...profile, station_callsign: profile.station_callsign.toUpperCase() });
      toast(t('settings.saved'), 'success');
      profile.id = '';
      await refreshInfo();
      await loadProfiles();
    } catch (err) {
      toast(String((err as Error).message), 'error');
    }
  }

  async function switchProfile(id: string) {
    if (id === 'new') {
      const base = app.info?.station;
      profile = {
        id: '00000000-0000-0000-0000-000000000000',
        name: '',
        station_callsign: '',
        my_gridsquare: base?.my_gridsquare ?? '',
        my_dok: base?.my_dok ?? '',
        licence_class: base?.licence_class ?? null,
        kind: 'portable',
      };
      return;
    }
    await api.useStation(id);
    profile.id = '';
    await refreshInfo();
    await loadProfiles();
  }

  async function deleteProfile() {
    if (!profile.id || profiles.length < 2) return;
    await api.deleteStation(profile.id);
    profile.id = '';
    await refreshInfo();
    await loadProfiles();
  }

  let aprsKey = $state('');
  async function saveAprs() {
    try {
      await api.setCredentials('aprsfi', 'aprs.fi', aprsKey.trim());
      aprsKey = '';
      toast(t('settings.saved'), 'success');
      refreshInfo();
    } catch (e) {
      toast(String((e as Error).message), 'error');
    }
  }

  async function saveCreds(service: 'qrz' | 'hamqth') {
    const c = creds[service];
    try {
      await api.setCredentials(service, c.username, c.password);
      c.password = '';
      toast(t('settings.saved'), 'success');
      refreshInfo();
    } catch (e) {
      toast(String((e as Error).message), 'error');
    }
  }

  async function clearCreds(service: 'qrz' | 'hamqth' | 'aprsfi') {
    await api.clearCredentials(service);
    refreshInfo();
  }

  let importReport = $state<ImportReport | null>(null);
  let importing = $state(false);

  async function importFile() {
    if (transport !== 'tauri') return;
    const { open } = await import('@tauri-apps/plugin-dialog');
    const path = await open({ multiple: false, filters: [{ name: 'ADIF', extensions: ['adi', 'adif', 'ADI', 'ADIF'] }] });
    if (typeof path !== 'string') return;
    importing = true;
    try {
      importReport = await api.importAdif(path);
    } catch (e) {
      toast(String((e as Error).message), 'error');
    } finally {
      importing = false;
    }
    refreshRecent();
    refreshInfo();
  }

  // Per service: how many of the imported QSOs are there already; the rest can be queued.
  const importServices = $derived(
    importReport
      ? (Object.keys(SERVICE_FIELDS) as ServiceId[]).map((id) => ({
          id,
          name: SERVICE_FIELDS[id].name,
          there: importReport!.already_uploaded[SERVICE_FIELDS[id].sent] ?? 0,
          enabled: app.live?.uploads.enabled.includes(id) ?? false,
        }))
      : [],
  );

  async function uploadRest(id: ServiceId) {
    try {
      const n = await api.uploadBacklog(id);
      toast(t('up.backlog.done', { n }), 'success');
    } catch (e) {
      toast(String((e as Error).message), 'error');
    }
  }

  async function exportFile(charset: string) {
    if (transport !== 'tauri') return;
    const { save } = await import('@tauri-apps/plugin-dialog');
    const path = await save({ defaultPath: `rapport360-${new Date().toISOString().slice(0, 10)}.adi`, filters: [{ name: 'ADIF', extensions: ['adi'] }] });
    if (!path) return;
    const n = await api.exportAdif(path, charset);
    toast(t('settings.exported', { n }), 'success');
  }
</script>

<div class="settings">
  <h1>{t('settings.title')}</h1>

  <section class="card" aria-labelledby="st">
    <h2 id="st">{t('settings.station')}</h2>
    <div class="profile-row">
      <label for="s-profile">{t('station.profile')}</label>
      <select id="s-profile" class="input" value={profile.id && profiles.some((p) => p.id === profile.id) ? profile.id : 'new'} onchange={(e) => switchProfile((e.currentTarget as HTMLSelectElement).value)}>
        {#each profiles as p (p.id)}
          <option value={p.id}>{p.name || p.station_callsign} · {p.station_callsign}</option>
        {/each}
        <option value="new">{t('station.new')}</option>
      </select>
      <span class="muted small">{t('station.profile.hint')}</span>
    </div>
    <form onsubmit={saveStation} class="grid">
      <div class="field"><label for="s-call">{t('settings.station.call')}</label><input id="s-call" class="input mono" bind:value={profile.station_callsign} required autocapitalize="characters" /></div>
      <div class="field"><label for="s-grid">{t('settings.station.grid')}</label><input id="s-grid" class="input mono" bind:value={profile.my_gridsquare} placeholder="JO62QM" /></div>
      <div class="field"><label for="s-dok">{t('settings.station.dok')}</label><input id="s-dok" class="input mono" bind:value={profile.my_dok} placeholder="D01" /></div>
      <div class="field"><label for="s-pwr">{t('settings.station.power')}</label><input id="s-pwr" class="input mono" bind:value={profile.tx_pwr} inputmode="decimal" /></div>
      <div class="field"><label for="s-name">{t('settings.station.name')}</label><input id="s-name" class="input" bind:value={profile.name} placeholder={t('station.name.placeholder')} /></div>
      <div class="field">
        <label for="s-kind">{t('station.kind')}</label>
        <select id="s-kind" class="input" bind:value={profile.kind}>
          <option value="home">{t('station.kind.home')}</option>
          <option value="portable">{t('station.kind.portable')}</option>
          <option value="club">{t('station.kind.club')}</option>
          <option value="training">{t('station.kind.training')}</option>
        </select>
      </div>
      <div class="field">
        <label for="s-class">{t('station.class')}</label>
        <select id="s-class" class="input" bind:value={profile.licence_class}>
          <option value={null}>–</option>
          <option value="A">{t('station.class.a')}</option>
          <option value="E">{t('station.class.e')}</option>
          <option value="N">{t('station.class.n')}</option>
        </select>
      </div>
      <div class="field">
        <label for="s-op">{profile.kind === 'training' ? t('station.trainer') : t('station.operator')}</label>
        <input id="s-op" class="input mono" bind:value={profile.operator} placeholder={profile.kind === 'club' || profile.kind === 'training' ? 'DL1ABC' : t('station.operator.same')} autocapitalize="characters" />
      </div>
      {#if profile.kind === 'club' || profile.kind === 'training'}
        <p class="muted small span-all">{profile.kind === 'training' ? t('station.training.hint') : t('station.club.hint')}</p>
      {/if}
      <div class="form-actions">
        <button class="btn primary" type="submit">{t('settings.save')}</button>
        {#if profiles.length > 1 && profiles.some((p) => p.id === profile.id)}
          <button class="btn ghost" type="button" onclick={deleteProfile}>{t('station.delete')}</button>
        {/if}
        <button class="btn ghost" type="button" onclick={() => (app.setupOpen = true)}>{t('setup.rerun')}</button>
      </div>
    </form>
  </section>

  <section class="card" aria-labelledby="uploads" id="uploads-section">
    <h2 id="uploads">{t('up.title')}</h2>
    <ServicesPanel />
  </section>

  <section class="card" aria-labelledby="radio" id="radio-section">
    <h2 id="radio">{t('rig.title')}</h2>
    <RadioPanel />
  </section>

  <section class="card" aria-labelledby="bn">
    <h2 id="bn">{t('bnetza.title')}</h2>
    <p class="muted">{t('bnetza.hint')}</p>
    {#if bnetza}
      <p>
        {#if bnetza.running}{t('bnetza.running')}
        {:else if bnetza.meta}{t('bnetza.loaded', { n: bnetza.meta.entries.toLocaleString(), date: bnetza.meta.list_date ?? '' })}
        {:else}{t('bnetza.none')}{/if}
        {#if bnetza.error}<span class="err"> – {bnetza.error}</span>{/if}
      </p>
      <div class="row"><button class="btn" onclick={updateBnetza} disabled={bnetza.running}>{t('bnetza.update')}</button></div>
    {/if}
  </section>

  <section class="card" aria-labelledby="sv">
    <h2 id="sv">{t('settings.services')}</h2>
    <p class="muted">{t('settings.services.hint')}</p>
    {#each [['qrz', 'settings.qrz'], ['hamqth', 'settings.hamqth']] as const as [svc, label] (svc)}
      <fieldset>
        <legend>{t(label)} {#if app.info?.credentials[svc]}<span class="chip accent">{t('settings.connected')}</span>{/if}</legend>
        <div class="grid">
          <div class="field"><label for={`${svc}-u`}>{t('settings.username')}</label><input id={`${svc}-u`} class="input" autocomplete="username" bind:value={creds[svc].username} /></div>
          <div class="field"><label for={`${svc}-p`}>{t('settings.password')}</label><input id={`${svc}-p`} class="input" type="password" autocomplete="current-password" bind:value={creds[svc].password} /></div>
          <div class="field end row">
            <button class="btn" onclick={() => saveCreds(svc)} disabled={!creds[svc].username || !creds[svc].password}>{t('settings.save')}</button>
            {#if app.info?.credentials[svc]}<button class="btn ghost" onclick={() => clearCreds(svc)}>{t('settings.remove')}</button>{/if}
          </div>
        </div>
      </fieldset>
    {/each}
    <fieldset>
      <legend>aprs.fi {#if app.info?.credentials.aprsfi}<span class="chip accent">{t('settings.connected')}</span>{/if}</legend>
      <p class="muted small">{t('settings.aprs.hint')}</p>
      <div class="grid">
        <div class="field"><label for="aprs-k">{t('settings.aprs.key')}</label><input id="aprs-k" class="input mono" type="password" autocomplete="off" bind:value={aprsKey} /></div>
        <div class="field end row">
          <button class="btn" onclick={saveAprs} disabled={!aprsKey.trim()}>{t('settings.save')}</button>
          {#if app.info?.credentials.aprsfi}<button class="btn ghost" onclick={() => clearCreds('aprsfi')}>{t('settings.remove')}</button>{/if}
        </div>
      </div>
    </fieldset>
  </section>

  {#if transport === 'tauri'}
    <section class="card" aria-labelledby="dt">
      <h2 id="dt">{t('settings.data')}</h2>
      <div class="row">
        <button class="btn" onclick={importFile}>{t('settings.import')}</button>
        <button class="btn" onclick={() => exportFile('ascii')}>{t('settings.export')}</button>
      </div>
      {#if importing}<p class="muted">{t('import.running')}</p>{/if}
      {#if importReport}
        {@const r = importReport}
        <div class="import-report" role="status">
          <p>
            <strong>{t('import.done', { imported: r.imported.toLocaleString(), records: r.records.toLocaleString() })}</strong>
            {#if r.duplicates}· {t('import.duplicates', { n: r.duplicates })}{/if}
            {#if r.merged}· {t('import.merged', { n: r.merged })}{/if}
            {#if r.rejected.length}· <span class="err">{t('import.rejected', { n: r.rejected.length })}</span>{/if}
          </p>
          {#if r.imported}
            <table class="svc-table">
              <tbody>
                {#each importServices as svc (svc.id)}
                  <tr>
                    <th scope="row">{svc.name}</th>
                    <td>{t('import.there', { n: svc.there.toLocaleString() })}</td>
                    <td>{t('import.missing', { n: (r.imported - svc.there).toLocaleString() })}</td>
                    <td>
                      {#if svc.enabled && r.imported - svc.there > 0}
                        <button class="btn ghost small-btn" onclick={() => uploadRest(svc.id)}>{t('import.upload_rest')}</button>
                      {/if}
                    </td>
                  </tr>
                {/each}
              </tbody>
            </table>
            <p class="muted small">{t('import.hint')}</p>
          {/if}
          {#if r.rejected.length || r.file_warnings.length}
            <details>
              <summary>{t('import.details')}</summary>
              <ul class="small">
                {#each r.file_warnings as w (w)}<li>{w}</li>{/each}
                {#each r.rejected as [idx, iss] (idx)}<li>#{idx + 1}: {iss.map((i) => `${i.code} ${i.detail}`).join(', ')}</li>{/each}
              </ul>
            </details>
          {/if}
          <button class="btn ghost small-btn" onclick={() => (importReport = null)}>{t('import.close')}</button>
        </div>
      {/if}
      {#if app.info}<p class="muted small">{t('settings.datadir')}: <span class="mono">{app.info.data_dir}</span></p>{/if}
    </section>
  {/if}

  {#if transport === 'tauri'}
    <section class="card" aria-labelledby="lan">
      <h2 id="lan">{t('lan.title')}</h2>
      <p class="muted">{t('lan.hint')}</p>
      <div class="row">
        <button class="btn {lan ? '' : 'primary'}" onclick={toggleLan} disabled={lanBusy}>{lan ? t('lan.stop') : t('lan.start')}</button>
      </div>
      {#if lan}
        <div class="lan">
          {#if lan.qr_svg}
            <figure class="qr" aria-label={t('lan.scan')}>
              {@html lan.qr_svg}
              <figcaption class="muted small">{t('lan.scan')}</figcaption>
            </figure>
          {/if}
          <div>
            <p>{t('lan.running')}:</p>
            <ul class="urls">
              {#each lan.urls as u (u)}<li class="mono">{u}</li>{/each}
            </ul>
          </div>
        </div>
      {/if}
    </section>
  {/if}

  <section class="card" aria-labelledby="ap">
    <h2 id="ap">{t('settings.appearance')}</h2>
    <div class="grid">
      <div class="field">
        <label for="lang">{t('settings.language')}</label>
        <select id="lang" class="input" value={i18n.lang} onchange={(e) => (i18n.lang = (e.currentTarget as HTMLSelectElement).value as Lang)}>
          <option value="de">Deutsch</option>
          <option value="en">English</option>
        </select>
      </div>
      <label class="check span2">
        <input
          type="checkbox"
          checked={freqSuggest}
          onchange={(e) => {
            freqSuggest = (e.currentTarget as HTMLInputElement).checked;
            try {
              localStorage.setItem('r360-freq-suggest', freqSuggest ? '1' : '0');
            } catch {
              /* ignore */
            }
          }}
        />
        {t('settings.freqsuggest')}
      </label>
      <div class="field">
        <label for="theme">{t('settings.theme')}</label>
        <select id="theme" class="input" bind:value={theme} onchange={() => applyTheme(theme)}>
          <option value="system">{t('settings.theme.system')}</option>
          <option value="light">{t('settings.theme.light')}</option>
          <option value="dark">{t('settings.theme.dark')}</option>
          <option value="contrast">{t('settings.theme.contrast')}</option>
        </select>
      </div>
    </div>
    {#if app.info}<p class="muted small">Rapport360 {app.info.version} · MPL-2.0</p>{/if}
  </section>
</div>

<style>
  .settings {
    display: grid;
    gap: 1rem;
    max-width: 56rem;
  }
  h1 {
    font-size: 1.3rem;
  }
  section {
    padding: 1rem;
    display: grid;
    gap: 0.75rem;
  }
  h2 {
    font-size: 1rem;
  }
  p {
    margin: 0;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(12rem, 1fr));
    gap: 0.75rem;
    align-items: end;
  }
  .end {
    justify-content: flex-end;
  }
  .profile-row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem 0.75rem;
    align-items: center;
    margin-bottom: 0.75rem;
  }
  .profile-row .input {
    width: auto;
    min-width: 16rem;
  }
  .span-all {
    grid-column: 1 / -1;
    margin: 0;
  }
  .form-actions {
    grid-column: 1 / -1;
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    align-items: center;
  }
  .row {
    display: flex;
    gap: 0.5rem;
    flex-wrap: wrap;
  }
  fieldset {
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: 0.75rem;
    margin: 0;
  }
  legend {
    padding: 0 0.3rem;
    font-weight: 600;
  }
  .small {
    font-size: 0.8rem;
  }
  .check {
    display: flex;
    gap: 0.45rem;
    align-items: center;
    font-size: 0.9rem;
    grid-column: 1 / -1;
  }
  .import-report {
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: 0.7rem 0.8rem;
    display: grid;
    gap: 0.5rem;
    margin: 0.6rem 0;
  }
  .import-report p {
    margin: 0;
  }
  .svc-table {
    border-collapse: collapse;
    font-size: 0.88rem;
  }
  .svc-table th,
  .svc-table td {
    text-align: left;
    padding: 0.2rem 0.9rem 0.2rem 0;
    font-weight: normal;
  }
  .svc-table th {
    font-weight: 600;
  }
  .small-btn {
    padding: 0.15rem 0.6rem;
    font-size: 0.8rem;
  }
  .err {
    color: var(--bad);
  }
  .lan {
    display: flex;
    gap: 1rem;
    align-items: flex-start;
    flex-wrap: wrap;
  }
  .qr {
    margin: 0;
    background: #fff;
    padding: 0.5rem;
    border-radius: var(--radius-sm);
    width: 13rem;
  }
  .qr :global(svg) {
    width: 100%;
    height: auto;
  }
  .urls {
    margin: 0.3rem 0 0;
    padding-left: 1.1rem;
    word-break: break-all;
    font-size: 0.85rem;
  }
</style>
