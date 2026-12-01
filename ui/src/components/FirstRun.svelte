<script lang="ts">
  // First start: callsign (or SWL) and locator, with suggestions from the BNetzA
  // list, callbooks, POTA, a place search or – roughly – the internet connection.
  import { onMount, tick } from 'svelte';
  import { api } from '../lib/api';
  import { t, i18n } from '../lib/i18n.svelte';
  import { app, toast, refreshInfo } from '../lib/state.svelte';
  import type { LocatorSuggestion, Place, StationSuggestions } from '../lib/types';

  let call = $state('');
  let swl = $state(false);
  let swlId = $state('');
  let locator = $state('');
  let locatorLabel = $state('');
  let dok = $state('');
  let loadBnetza = $state(true);
  let found = $state<StationSuggestions | null>(null);
  let searching = $state(false);
  let query = $state('');
  let places = $state<Place[]>([]);
  let locating = $state(false);
  let saving = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let seq = 0;
  let callInput: HTMLInputElement | undefined = $state();

  onMount(() => {
    tick().then(() => callInput?.focus());
  });

  const validLocator = $derived(/^[A-R]{2}(\d{2}([A-X]{2}(\d{2})?)?)?$/i.test(locator.trim()));
  const canFinish = $derived((swl || call.trim().length >= 3) && (locator.trim() === '' || validLocator));

  function onCall() {
    call = call.toUpperCase().replace(/\s+/g, '');
    clearTimeout(timer);
    found = null;
    if (call.length < 3 || !/\d/.test(call)) return;
    const my = ++seq;
    timer = setTimeout(async () => {
      try {
        const s = await api.stationSuggestions(call);
        if (my !== seq) return;
        found = s;
        if (!locator && s.locators[0]) use(s.locators[0]);
      } catch {
        /* suggestions are optional */
      }
    }, 700);
  }

  function use(l: LocatorSuggestion | Place) {
    locator = l.locator;
    locatorLabel = 'source' in l ? t(`setup.from.${l.source}`) : t('setup.from.search');
  }

  async function locate() {
    locating = true;
    try {
      const g = await api.geolocateIp();
      locator = g.locator;
      locatorLabel = `${t('setup.from.ip')}${g.city ? ` (${g.city})` : ''}`;
    } catch (e) {
      toast(String((e as Error).message), 'error');
    } finally {
      locating = false;
    }
  }

  async function search(e?: Event) {
    e?.preventDefault();
    if (query.trim().length < 3) return;
    searching = true;
    try {
      places = await api.geocode(query);
    } catch (err) {
      toast(String((err as Error).message), 'error');
    } finally {
      searching = false;
    }
  }

  async function finish(e?: Event) {
    e?.preventDefault();
    if (!canFinish) return;
    saving = true;
    try {
      await api.saveStation({
        id: '00000000-0000-0000-0000-000000000000',
        name: i18n.lang === 'de' ? 'Heimatstation' : 'Home',
        station_callsign: swl ? swlId.trim() || 'SWL' : call.trim(),
        my_gridsquare: locator.trim() || null,
        my_dok: dok.trim().toUpperCase() || null,
        swl,
      });
      if (found?.german && !found.bnetza_loaded && loadBnetza && !swl) {
        toast(t('setup.bnetza.loading'));
        api.updateBnetza().then(
          (s) => s.meta && toast(t('bnetza.loaded', { n: s.meta.entries.toLocaleString(), date: s.meta.list_date ?? '' }), 'success'),
          (err) => toast(String((err as Error).message), 'error'),
        );
      }
      await refreshInfo();
      app.setupOpen = false;
    } catch (err) {
      toast(String((err as Error).message), 'error');
    } finally {
      saving = false;
    }
  }

  function later() {
    try {
      localStorage.setItem('r360-setup-skipped', '1');
    } catch {
      /* ignore */
    }
    app.setupOpen = false;
  }
</script>

<div class="backdrop">
  <div class="dialog card" role="dialog" aria-modal="true" aria-labelledby="setup-title">
    <form onsubmit={finish}>
      <header>
        <img src="/logo.svg" alt="" width="40" height="40" />
        <div>
          <h1 id="setup-title">{t('setup.title')}</h1>
          <p class="muted">{t('setup.intro')}</p>
        </div>
      </header>

      <div class="field">
        <label for="setup-call">{t('setup.call')}</label>
        {#if !swl}
          <input id="setup-call" bind:this={callInput} class="input big mono" bind:value={call} oninput={onCall} autocomplete="off" autocapitalize="characters" spellcheck="false" placeholder="DL1ABC" />
        {:else}
          <input id="setup-call" class="input mono" bind:value={swlId} placeholder={t('setup.swl_id')} aria-label={t('setup.swl_id')} />
        {/if}
        <label class="check"><input type="checkbox" bind:checked={swl} /> {t('setup.swl')}</label>
        {#if found && (found.name || found.city)}
          <p class="found" aria-live="polite">
            {t('setup.found', { name: found.name ?? '', city: found.city ? `, ${found.city}` : '' })}
            {#if found.class}<span class="chip">{t('setup.class', { class: found.class })}</span>{/if}
          </p>
        {/if}
      </div>

      <div class="field">
        <label for="setup-loc">{t('setup.locator')}</label>
        <input id="setup-loc" class="input mono" bind:value={locator} oninput={() => (locatorLabel = '')} placeholder="JO62QM" aria-invalid={locator && !validLocator ? 'true' : undefined} aria-describedby="setup-loc-hint" />
        <span id="setup-loc-hint" class="muted small">{locatorLabel || t('setup.locator.hint')}</span>
        {#if found?.locators.length}
          <div class="chips" aria-label={t('setup.suggested')}>
            {#each found.locators as l (l.locator + l.source)}
              <button type="button" class="chip pick" onclick={() => use(l)}>
                <span class="mono">{l.locator}</span> · {t(`setup.from.${l.source}`)}
              </button>
            {/each}
          </div>
        {/if}
        <div class="row">
          <button type="button" class="btn" onclick={locate} disabled={locating} title={t('setup.auto.hint')}>{t('setup.auto')}</button>
        </div>
        <div class="search">
          <input class="input" bind:value={query} placeholder={t('setup.search')} aria-label={t('setup.search')} onkeydown={(e) => e.key === 'Enter' && search(e)} />
          <button type="button" class="btn" onclick={search} disabled={searching}>{t('setup.search.button')}</button>
        </div>
        {#if places.length}
          <ul class="places">
            {#each places as p (p.label)}
              <li><button type="button" class="link" onclick={() => use(p)}><span class="mono">{p.locator}</span> {p.label}</button></li>
            {/each}
          </ul>
        {/if}
        <span class="muted small">{t('setup.search.hint')}</span>
      </div>

      {#if found?.german && !swl}
        <div class="field">
          <label for="setup-dok">{t('setup.dok')}</label>
          <input id="setup-dok" class="input mono short" bind:value={dok} placeholder="D01" />
        </div>
        {#if !found.bnetza_loaded}
          <label class="check"><input type="checkbox" bind:checked={loadBnetza} /> {t('setup.bnetza')}</label>
        {/if}
      {/if}

      <div class="actions">
        <button type="button" class="btn ghost" onclick={later}>{t('setup.later')}</button>
        <button type="submit" class="btn primary" disabled={!canFinish || saving}>{t('setup.done')}</button>
      </div>
    </form>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 60;
    background: color-mix(in srgb, var(--bg) 70%, transparent);
    backdrop-filter: blur(6px);
    display: grid;
    place-items: center;
    padding: 1rem;
    overflow-y: auto;
  }
  .dialog {
    width: min(36rem, 100%);
    padding: 1.4rem;
  }
  form {
    display: grid;
    gap: 1.1rem;
  }
  header {
    display: flex;
    gap: 0.9rem;
    align-items: center;
  }
  h1 {
    font-size: 1.35rem;
  }
  header p {
    margin: 0.2rem 0 0;
    font-size: 0.9rem;
  }
  .big {
    font-size: 1.6rem;
    font-weight: 700;
    letter-spacing: 0.05em;
    min-height: 3rem;
  }
  .short {
    max-width: 8rem;
  }
  .check {
    display: flex;
    gap: 0.45rem;
    align-items: center;
    font-size: 0.88rem;
  }
  .found {
    margin: 0.2rem 0 0;
    color: var(--accent);
    font-weight: 600;
    display: flex;
    gap: 0.5rem;
    align-items: center;
    flex-wrap: wrap;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 0.35rem;
  }
  .pick {
    cursor: pointer;
    border: 1px solid var(--border);
  }
  .pick:hover {
    border-color: var(--accent);
  }
  .row,
  .search {
    display: flex;
    gap: 0.5rem;
    flex-wrap: wrap;
  }
  .search .input {
    flex: 1;
    min-width: 10rem;
  }
  .places {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 0.2rem;
  }
  .link {
    background: none;
    border: none;
    text-align: left;
    padding: 0.25rem 0;
    color: var(--text);
    cursor: pointer;
  }
  .link:hover {
    color: var(--accent);
  }
  .small {
    font-size: 0.78rem;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
  }
</style>
