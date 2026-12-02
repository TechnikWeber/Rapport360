<script lang="ts">
  import { onMount } from 'svelte';
  import { t, i18n } from './lib/i18n.svelte';
  import { app, refreshInfo, refreshRecent, refreshTime, watchOnline, watchLive, applyTheme, savedTheme, openSettings } from './lib/state.svelte';
  import { fmtTimeUtc, fmtFreq } from './lib/format';
  import LogScreen from './components/LogScreen.svelte';
  import MapView from './components/MapView.svelte';
  import Logbook from './components/Logbook.svelte';
  import Settings from './components/Settings.svelte';
  import TimeGuard from './components/TimeGuard.svelte';
  import Toasts from './components/Toasts.svelte';
  import { api } from './lib/api';
  import type { StationProfile } from './lib/types';
  import FirstRun from './components/FirstRun.svelte';
  import CommandPalette from './components/CommandPalette.svelte';

  let now = $state(new Date());

  // Deep links: #map, #book, #settings open a screen directly (also used by the LAN page).
  const hashTab = location.hash.slice(1);
  if (hashTab === 'log' || hashTab === 'map' || hashTab === 'book' || hashTab === 'settings') app.tab = hashTab;
  $effect(() => {
    history.replaceState(null, '', `${location.pathname}${location.search}#${app.tab}`);
  });

  onMount(() => {
    const params = new URLSearchParams(location.search);
    const forcedTheme = params.get('theme');
    if (params.get('section')) app.settingsSection = params.get('section');
    if (params.has('palette')) app.paletteOpen = true;
    applyTheme(forcedTheme === 'dark' || forcedTheme === 'light' || forcedTheme === 'contrast' ? forcedTheme : savedTheme());
    document.documentElement.lang = i18n.lang;
    refreshInfo().then(() => {
      let skipped = false;
      try {
        skipped = localStorage.getItem('r360-setup-skipped') === '1';
      } catch {
        /* ignore */
      }
      if (app.info && !app.info.station && (!skipped || params.has('setup'))) app.setupOpen = true;
    });
    refreshRecent();
    refreshTime();
    const stopLive = watchLive();
    const clock = setInterval(() => (now = new Date()), 1000);
    const timeCheck = setInterval(refreshTime, 15 * 60 * 1000);
    const stopOnline = watchOnline();
    return () => {
      clearInterval(clock);
      clearInterval(timeCheck);
      stopOnline();
      stopLive();
    };
  });

  const tabs = [
    { id: 'log', key: 'nav.log', icon: 'M4 6h16M4 12h10M4 18h7' },
    { id: 'map', key: 'nav.map', icon: 'M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18zm-9 9h18M12 3c3 3.5 3 14.5 0 18M12 3c-3 3.5-3 14.5 0 18' },
    { id: 'book', key: 'nav.book', icon: 'M5 4h11a3 3 0 0 1 3 3v13H8a3 3 0 0 1-3-3zM5 17a3 3 0 0 1 3-3h11' },
    { id: 'settings', key: 'nav.settings', icon: 'M12 9a3 3 0 1 0 0 6a3 3 0 0 0 0-6zm8 3l2-1-1-3-2 .2-1.5-1.5L17.7 4l-3-1-1 2h-2l-1-2-3 1 .2 2.2L5.4 7.7 3.2 7.5l-1 3 2 1v2l-2 1 1 3 2.2-.2 1.5 1.5-.2 2.2 3 1 1-2h2l1 2 3-1-.2-2.2 1.5-1.5 2.2.2 1-3-2-1z' },
  ] as const;

  function onKey(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      app.paletteOpen = !app.paletteOpen;
      return;
    }
    // Alt+1..4 switches screens (also announced via aria-keyshortcuts).
    if (e.altKey && !e.ctrlKey && !e.metaKey && ['1', '2', '3', '4'].includes(e.key)) {
      app.tab = tabs[Number(e.key) - 1].id;
      e.preventDefault();
    }
  }

  // Station profiles from the header: one click to switch between home, portable, club …
  let profileMenu = $state(false);
  let profileList = $state<StationProfile[]>([]);
  async function openProfiles() {
    if (profileMenu) {
      profileMenu = false;
      return;
    }
    profileList = await api.stations().catch(() => []);
    profileMenu = true;
  }
  async function pickProfile(id: string) {
    profileMenu = false;
    await api.useStation(id);
    await refreshInfo();
  }
</script>

<svelte:window onkeydown={onKey} />

<a class="skip-link" href="#main">{t('app.skip')}</a>

<header class="topbar">
  <div class="brand">
    <img src="/logo.svg" alt="" width="28" height="28" />
    <span class="name">Rapport<span class="accent">360</span></span>
  </div>

  {#if app.info?.station}
    <div class="station-switch">
      <button class="chip station mono" title={`${app.info.station.name} – ${t('station.switch')}`} aria-haspopup="menu" aria-expanded={profileMenu} onclick={openProfiles}>
        {app.info.station.station_callsign}{#if app.info.station.my_gridsquare}&nbsp;· {app.info.station.my_gridsquare}{/if}
        {#if app.info.station.kind === 'club' || app.info.station.kind === 'training'}&nbsp;· {t(`station.kind.${app.info.station.kind}`)}{/if}
      </button>
      {#if profileMenu}
        <div class="menu card" role="menu">
          {#each profileList as p (p.id)}
            <button role="menuitemradio" aria-checked={p.id === app.info.station.id} onclick={() => pickProfile(p.id)}>
              <span class="mono">{p.station_callsign}</span> <span class="muted">{p.name}</span>
            </button>
          {/each}
          <button role="menuitem" class="muted" onclick={() => { profileMenu = false; openSettings('st'); }}>{t('station.new')}</button>
        </div>
      {/if}
    </div>
  {/if}

  <div class="spacer"></div>

  {#if !app.online}
    <span class="chip warm" role="status">{t('status.offline')}</span>
  {/if}
  {#if app.live?.rig}
    <button class="pill" class:bad={!app.live.rig.connected} onclick={() => openSettings('radio-section')} title={app.live.rig.error ?? ''}>
      <span class="dot" class:good={app.live.rig.connected}></span>
      {#if app.live.rig.connected}<span class="mono">{fmtFreq(app.live.rig.freq_hz)}</span> <span class="hide-sm">{app.live.rig.submode ?? app.live.rig.mode ?? app.live.rig.radio_mode ?? ''}</span>{:else}<span class="hide-sm">{t('rig.disconnected')}</span>{/if}
    </button>
  {/if}
  {#if app.live?.wsjtx}
    <button class="pill hide-sm" onclick={() => openSettings('radio-section')} title={app.live.wsjtx.error ?? ''}>
      <span class="dot" class:good={!!app.live.wsjtx.program && !app.live.wsjtx.error}></span>
      {app.live.wsjtx.program ?? 'WSJT-X'}{#if app.live.wsjtx.status?.dx_call}&nbsp;→ <span class="mono">{app.live.wsjtx.status.dx_call}</span>{/if}
    </button>
  {/if}
  {#if app.live && (app.live.uploads.pending || app.live.uploads.failed || app.live.uploads.errors.length)}
    <button class="pill" class:bad={app.live.uploads.failed > 0 || app.live.uploads.errors.length > 0} onclick={() => openSettings('uploads-section')}>
      <span aria-hidden="true">⇡</span>
      {#if app.live.uploads.failed || app.live.uploads.errors.length}<span class="hide-sm">{t('up.chip.failed')}</span>{:else}<span>{app.live.uploads.pending}</span>{/if}
      <span class="sr-only">{t('up.chip.pending', { n: app.live.uploads.pending })}</span>
    </button>
  {/if}
  <TimeGuard />
  <time class="utc mono" datetime={now.toISOString()} aria-label="UTC">
    {fmtTimeUtc(now)}<small>&nbsp;UTC</small>
  </time>
</header>

<nav class="tabs" aria-label="Rapport360">
  {#each tabs as tab, i (tab.id)}
    <button
      class:active={app.tab === tab.id}
      aria-current={app.tab === tab.id ? 'page' : undefined}
      aria-keyshortcuts={`Alt+${i + 1}`}
      onclick={() => (app.tab = tab.id)}
    >
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d={tab.icon} /></svg>
      <span>{t(tab.key)}</span>
    </button>
  {/each}
</nav>

<main id="main" tabindex="-1">
  {#if app.tab === 'log'}
    <LogScreen />
  {:else if app.tab === 'map'}
    <MapView />
  {:else if app.tab === 'book'}
    <Logbook />
  {:else}
    <Settings />
  {/if}
</main>

<Toasts />

{#if app.paletteOpen}
  <CommandPalette onclose={() => (app.paletteOpen = false)} />
{/if}

{#if app.setupOpen}
  <FirstRun />
{/if}

<style>
  .topbar {
    position: sticky;
    top: 0;
    z-index: 20;
    display: flex;
    align-items: center;
    gap: 0.75rem;
    padding: calc(0.5rem + env(safe-area-inset-top, 0px)) 1rem 0.5rem;
    background: color-mix(in srgb, var(--bg) 88%, transparent);
    backdrop-filter: blur(8px);
    border-bottom: 1px solid var(--border);
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    font-weight: 700;
    letter-spacing: 0.01em;
  }
  .brand .accent {
    color: var(--accent);
  }
  .spacer {
    flex: 1;
  }
  .station-switch {
    position: relative;
  }
  .station-switch .chip {
    cursor: pointer;
    border: 1px solid transparent;
  }
  .station-switch .chip:hover {
    border-color: var(--border);
  }
  .menu {
    position: absolute;
    top: calc(100% + 0.3rem);
    left: 0;
    z-index: 30;
    display: grid;
    min-width: 14rem;
    padding: 0.3rem;
  }
  .menu button {
    background: none;
    border: none;
    text-align: left;
    padding: 0.4rem 0.6rem;
    border-radius: var(--radius-sm);
    cursor: pointer;
    font-size: 0.88rem;
    display: flex;
    gap: 0.5rem;
  }
  .menu button:hover,
  .menu button[aria-checked='true'] {
    background: color-mix(in srgb, var(--accent) 10%, transparent);
  }
  .pill {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    border: 1px solid var(--border);
    background: var(--surface);
    border-radius: 999px;
    padding: 0.2rem 0.65rem;
    font-size: 0.8rem;
    cursor: pointer;
    min-height: 2rem;
    white-space: nowrap;
  }
  .pill.bad {
    border-color: var(--bad);
    color: var(--bad);
  }
  .pill .dot {
    width: 0.55rem;
    height: 0.55rem;
    border-radius: 50%;
    background: var(--text-muted);
  }
  .pill .dot.good {
    background: var(--good);
  }
  .utc {
    font-size: 1.05rem;
    font-weight: 600;
  }
  .utc small {
    font-size: 0.7rem;
    color: var(--text-muted);
    font-weight: 500;
  }
  .tabs {
    display: flex;
    gap: 0.25rem;
    padding: 0.4rem 1rem 0;
    max-width: 1280px;
    margin: 0 auto;
  }
  .tabs button {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    border: none;
    background: none;
    padding: 0.5rem 0.8rem;
    border-radius: var(--radius-sm) var(--radius-sm) 0 0;
    color: var(--text-muted);
    cursor: pointer;
    border-bottom: 2px solid transparent;
  }
  .tabs button.active {
    color: var(--text);
    border-bottom-color: var(--accent);
    font-weight: 600;
  }
  .tabs svg {
    width: 18px;
    height: 18px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  main {
    max-width: 1280px;
    margin: 0 auto;
    padding: 1rem;
    outline: none;
  }

  /* Phones (e.g. the LAN logging page): tabs become a bottom bar for thumbs. */
  @media (max-width: 640px) {
    .station,
    .hide-sm {
      display: none;
    }
    .tabs {
      position: fixed;
      bottom: 0;
      left: 0;
      right: 0;
      z-index: 30;
      justify-content: space-around;
      padding: 0.25rem 0.25rem calc(0.25rem + env(safe-area-inset-bottom, 0px));
      background: var(--surface);
      border-top: 1px solid var(--border);
    }
    .tabs button {
      flex-direction: column;
      gap: 0.1rem;
      font-size: 0.72rem;
      border-radius: var(--radius-sm);
      border-bottom: none;
      padding: 0.35rem 0.5rem;
    }
    .tabs button.active {
      background: var(--accent-soft);
    }
    main {
      padding: 0.75rem 0.75rem 5.5rem;
    }
  }
</style>
