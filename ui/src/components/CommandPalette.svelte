<script lang="ts">
  // Ctrl+K: one search field for everything that has no button of its own. Type a few
  // letters of what you want ("export", "karte europa", "club"); a callsign offers
  // logging it or searching the logbook.
  import { onMount, tick } from 'svelte';
  import { api } from '../lib/api';
  import { t, i18n } from '../lib/i18n.svelte';
  import { app, applyTheme, openSettings, refreshInfo, refreshRecent, refreshTime, toast } from '../lib/state.svelte';
  import type { ServiceId, StationProfile } from '../lib/types';

  let { onclose }: { onclose: () => void } = $props();

  interface Action {
    label: string;
    hint?: string;
    keywords?: string;
    run: () => unknown;
  }

  let query = $state('');
  let active = $state(0);
  let input: HTMLInputElement | undefined = $state();
  let profiles = $state<StationProfile[]>([]);

  onMount(() => {
    tick().then(() => input?.focus());
    api.stations().then(
      (p) => (profiles = p),
      () => {},
    );
  });

  const go = (tab: typeof app.tab) => () => (app.tab = tab);

  async function uploadAll() {
    const enabled = (app.live?.uploads.enabled ?? []) as ServiceId[];
    if (!enabled.length) {
      openSettings('uploads-section');
      return;
    }
    for (const id of enabled) await api.uploadNow(id).catch(() => {});
    toast(t('cmd.uploaded'), 'success');
  }

  const actions = $derived.by((): Action[] => {
    const list: Action[] = [
      { label: t('nav.log'), hint: 'Alt+1', run: go('log') },
      { label: t('nav.map'), hint: 'Alt+2', run: go('map') },
      { label: t('nav.book'), hint: 'Alt+3', run: go('book') },
      { label: t('nav.settings'), hint: 'Alt+4', run: go('settings') },
      { label: t('cmd.edit_last'), hint: 'Strg+E', keywords: 'qso bearbeiten edit korrigieren', run: () => ((app.tab = 'log'), (app.pending = { kind: 'edit-last' })) },
      { label: t('cmd.undo'), hint: 'Strg+Z', keywords: 'rückgängig undo', run: async () => {
        const u = await api.undo();
        toast(u ? t('toast.undone', { call: u.call }) : t('toast.nothing_to_undo'));
        refreshRecent();
        refreshInfo();
      } },
      { label: t('cmd.map.world'), keywords: 'karte map welt world', run: () => ((app.tab = 'map'), (app.pending = { kind: 'map', region: 'world' })) },
      { label: t('cmd.map.europe'), keywords: 'karte map europa europe', run: () => ((app.tab = 'map'), (app.pending = { kind: 'map', region: 'europe' })) },
      { label: t('cmd.map.country'), keywords: 'karte map land country deutschland germany', run: () => ((app.tab = 'map'), (app.pending = { kind: 'map', region: 'country' })) },
      { label: t('cmd.map.gc'), keywords: 'karte map großkreis great circle azimutal', run: () => ((app.tab = 'map'), (app.pending = { kind: 'map', region: 'gc' })) },
      { label: t('cmd.import'), keywords: 'adif import einlesen umstieg', run: () => openSettings('dt') },
      { label: t('cmd.export'), keywords: 'adif export sichern backup', run: () => openSettings('dt') },
      { label: t('cmd.upload'), keywords: 'upload lotw eqsl qrz club log dcl hochladen', run: uploadAll },
      { label: t('cmd.services'), keywords: 'dienste services lotw eqsl qrz clublog dcl zugang', run: () => openSettings('uploads-section') },
      { label: t('cmd.radio'), keywords: 'funkgerät rig hamlib flrig wsjt-x', run: () => openSettings('radio-section') },
      { label: t('cmd.bnetza'), keywords: 'bnetza rufzeichenliste aktualisieren', run: async () => {
        toast(t('setup.bnetza.loading'));
        await api.updateBnetza(true).catch((e) => toast(String(e.message), 'error'));
      } },
      { label: t('cmd.clock'), keywords: 'uhr zeit ntp clock', run: async () => {
        await refreshTime();
        toast(t('cmd.clock.done', { ms: app.time?.offset_ms != null ? Math.round(app.time.offset_ms) : '?' }));
      } },
      { label: t('cmd.new_profile'), keywords: 'profil station neu portabel club', run: () => openSettings('st') },
      { label: t('cmd.setup'), keywords: 'einrichtung setup erster start', run: () => (app.setupOpen = true) },
      { label: t('cmd.theme.light'), keywords: 'hell light theme', run: () => applyTheme('light') },
      { label: t('cmd.theme.dark'), keywords: 'dunkel dark theme nacht', run: () => applyTheme('dark') },
      { label: t('cmd.theme.contrast'), keywords: 'kontrast contrast barrierefrei', run: () => applyTheme('contrast') },
      { label: t('cmd.theme.system'), keywords: 'system theme', run: () => applyTheme('system') },
      { label: i18n.lang === 'de' ? 'English' : 'Deutsch', keywords: 'sprache language', run: () => (i18n.lang = i18n.lang === 'de' ? 'en' : 'de') },
      { label: t('cmd.keys'), keywords: 'tastenkürzel shortcuts hilfe help', run: () => toast(t('cmd.keys.text'), 'info', undefined, 15000) },
    ];
    for (const p of profiles) {
      list.push({
        label: t('cmd.profile', { name: p.name || p.station_callsign, call: p.station_callsign }),
        keywords: 'profil station wechseln switch',
        run: async () => {
          await api.useStation(p.id);
          await refreshInfo();
        },
      });
    }
    // A callsign: log it or look it up in the logbook.
    const call = query.trim().toUpperCase();
    if (/^[A-Z0-9/]{3,}$/.test(call) && /\d/.test(call) && /[A-Z]/.test(call)) {
      list.unshift(
        { label: t('cmd.log_call', { call }), keywords: call, run: () => ((app.tab = 'log'), (app.pending = { kind: 'call', call })) },
        { label: t('cmd.search_call', { call }), keywords: call, run: () => ((app.tab = 'book'), (app.pending = { kind: 'search', text: call })) },
      );
    }
    return list;
  });

  const shown = $derived.by(() => {
    const words = query.toLowerCase().split(/\s+/).filter(Boolean);
    if (!words.length) return actions;
    return actions.filter((a) => {
      const hay = `${a.label} ${a.keywords ?? ''}`.toLowerCase();
      return words.every((w) => hay.includes(w));
    });
  });

  $effect(() => {
    void query;
    active = 0;
  });

  async function run(a: Action) {
    onclose();
    try {
      await a.run();
    } catch (e) {
      toast(String((e as Error).message), 'error');
    }
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      onclose();
    } else if (e.key === 'ArrowDown') {
      e.preventDefault();
      active = Math.min(active + 1, shown.length - 1);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      active = Math.max(active - 1, 0);
    } else if (e.key === 'Enter' && shown[active]) {
      e.preventDefault();
      run(shown[active]);
    }
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="backdrop" onclick={onclose}>
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="palette card" role="dialog" tabindex="-1" aria-modal="true" aria-label={t('cmd.title')} onclick={(e) => e.stopPropagation()}>
    <input
      bind:this={input}
      bind:value={query}
      onkeydown={onKey}
      class="input"
      placeholder={t('cmd.placeholder')}
      role="combobox"
      aria-expanded="true"
      aria-controls="cmd-list"
      aria-activedescendant={shown[active] ? `cmd-${active}` : undefined}
      autocomplete="off"
      spellcheck="false"
    />
    <ul id="cmd-list" role="listbox">
      {#each shown as a, i (a.label)}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li id={`cmd-${i}`} role="option" aria-selected={i === active} class:active={i === active} onclick={() => run(a)} onpointermove={() => (active = i)}>
          <span>{a.label}</span>
          {#if a.hint}<kbd>{a.hint}</kbd>{/if}
        </li>
      {:else}
        <li class="muted none">{t('cmd.none')}</li>
      {/each}
    </ul>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 60;
    background: color-mix(in srgb, #000 30%, transparent);
    display: flex;
    justify-content: center;
    align-items: flex-start;
    padding: 12vh 1rem 1rem;
  }
  .palette {
    width: min(34rem, 100%);
    padding: 0.5rem;
    display: grid;
    gap: 0.4rem;
  }
  .palette .input {
    font-size: 1.05rem;
    padding: 0.6rem 0.75rem;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    max-height: 50vh;
    overflow-y: auto;
  }
  li {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 1rem;
    padding: 0.45rem 0.6rem;
    border-radius: var(--radius-sm);
    cursor: pointer;
    font-size: 0.92rem;
  }
  li.active {
    background: var(--accent-soft);
  }
  kbd {
    font-family: var(--font-mono);
    font-size: 0.72rem;
    color: var(--text-muted);
    border: 1px solid var(--border);
    border-radius: 4px;
    padding: 0 0.3rem;
  }
  .none {
    cursor: default;
  }
</style>
