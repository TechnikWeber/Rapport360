<script lang="ts">
  // The callsign field with instant suggestions: the best match appears greyed
  // after the cursor (Tab or → takes it), more matches in a small list below
  // (↓/↑ and Enter). Typing is never slowed down: suggestions come from an
  // in-memory index and stale answers are dropped.
  import { api } from '../lib/api';
  import { t } from '../lib/i18n.svelte';
  import { fmtDate } from '../lib/format';
  import type { Suggestion } from '../lib/types';

  let {
    value = $bindable(''),
    input = $bindable<HTMLInputElement | undefined>(undefined),
    invalid = false,
    describedby = '',
    oninput,
    onaccept,
  }: {
    value: string;
    input?: HTMLInputElement;
    invalid?: boolean;
    describedby?: string;
    oninput?: () => void;
    onaccept?: (call: string) => void;
  } = $props();

  let items = $state<Suggestion[]>([]);
  let completion = $state<string | null>(null);
  let active = $state(-1);
  let open = $state(false);
  let seq = 0;

  // `?suggest=DL1AB` shows the suggestions for a prefix (screenshots, demos).
  $effect(() => {
    const preset = new URLSearchParams(location.search).get('suggest');
    if (preset && !value) {
      value = preset;
      update();
    }
  });

  const ghost = $derived(completion && completion.startsWith(value) && value.length >= 2 ? completion.slice(value.length) : '');

  async function update() {
    const prefix = value;
    const my = ++seq;
    if (prefix.length < 2) {
      items = [];
      completion = null;
      open = false;
      return;
    }
    try {
      const s = await api.suggestCalls(prefix, 6);
      if (my !== seq) return; // typed on meanwhile
      items = s.items.filter((i) => i.call !== prefix || s.items.length > 1);
      completion = s.completion;
      active = -1;
      open = items.length > 0;
    } catch {
      /* suggestions are optional */
    }
  }

  function onInput() {
    value = value.toUpperCase().replace(/\s+/g, '').replace(/[ØΦ∅]/g, '0');
    oninput?.();
    update();
  }

  function accept(call: string) {
    value = call;
    items = [];
    completion = null;
    open = false;
    active = -1;
    onaccept?.(call);
    oninput?.();
  }

  function onKey(e: KeyboardEvent) {
    if ((e.key === 'Tab' && !e.shiftKey) || (e.key === 'ArrowRight' && input?.selectionStart === value.length)) {
      if (ghost && completion) {
        e.preventDefault();
        accept(completion);
      }
      return;
    }
    if (!open) return;
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      active = (active + 1) % items.length;
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      active = active <= 0 ? items.length - 1 : active - 1;
    } else if (e.key === 'Enter' && active >= 0) {
      e.preventDefault();
      e.stopPropagation();
      accept(items[active].call);
    } else if (e.key === 'Escape') {
      open = false;
    }
  }
</script>

<div class="wrap">
  <div class="field-box">
    <span class="ghost mono" aria-hidden="true"><span class="typed">{value}</span>{ghost}</span>
    <input
      id="call"
      bind:this={input}
      class="input call mono"
      bind:value
      oninput={onInput}
      onkeydown={onKey}
      onblur={() => setTimeout(() => (open = false), 150)}
      autocomplete="off"
      autocapitalize="characters"
      spellcheck="false"
      role="combobox"
      aria-expanded={open}
      aria-controls="call-suggestions"
      aria-autocomplete="both"
      aria-activedescendant={active >= 0 ? `call-sugg-${active}` : undefined}
      aria-describedby={describedby}
      aria-invalid={invalid ? 'true' : undefined}
      placeholder="DL1ABC"
    />
  </div>
  {#if open}
    <ul id="call-suggestions" class="list card" role="listbox" aria-label={t('suggest.hint')}>
      {#each items as s, i (s.call)}
        <li
          id={`call-sugg-${i}`}
          role="option"
          aria-selected={i === active}
          class:active={i === active}
          onmousedown={(e) => {
            e.preventDefault();
            accept(s.call);
          }}
        >
          <span class="mono call-s">{s.call}</span>
          <span class="who">{[s.name, s.qth].filter(Boolean).join(', ')}</span>
          <span class="meta">
            {#if s.worked}<span class="chip accent">{t('suggest.worked', { n: s.worked })}</span>{:else}<span class="chip">{t('suggest.new')}</span>{/if}
            {#if s.class}<span class="chip">{s.class}</span>{/if}
            {#if s.lotw}<span class="chip">LoTW</span>{/if}
            {#if s.last_qso}<span class="muted when">{fmtDate(s.last_qso)}</span>{/if}
          </span>
        </li>
      {/each}
      <li class="hint muted" role="presentation">{t('suggest.hint')}</li>
    </ul>
  {/if}
</div>

<style>
  .wrap {
    position: relative;
  }
  .field-box {
    position: relative;
    isolation: isolate;
  }
  .ghost {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    padding: 0.45rem 0.65rem;
    border: 1px solid transparent;
    font-size: 2rem;
    font-weight: 700;
    letter-spacing: 0.06em;
    color: var(--text-muted);
    opacity: 0.55;
    pointer-events: none;
    white-space: pre;
    overflow: hidden;
  }
  .ghost .typed {
    visibility: hidden;
  }
  .call {
    position: relative;
    background: transparent;
    font-size: 2rem;
    font-weight: 700;
    letter-spacing: 0.06em;
    min-height: 3.4rem;
    text-transform: uppercase;
  }
  .field-box::before {
    content: '';
    position: absolute;
    inset: 0;
    background: var(--surface);
    border-radius: var(--radius-sm);
    z-index: -1;
  }
  .list {
    position: absolute;
    z-index: 25;
    left: 0;
    right: 0;
    top: calc(100% + 0.25rem);
    margin: 0;
    padding: 0.25rem;
    list-style: none;
    max-height: 22rem;
    overflow-y: auto;
  }
  li[role='option'] {
    display: grid;
    grid-template-columns: auto 1fr auto;
    gap: 0.6rem;
    align-items: center;
    padding: 0.45rem 0.55rem;
    border-radius: var(--radius-sm);
    cursor: pointer;
  }
  li[role='option']:hover,
  li.active {
    background: var(--accent-soft);
  }
  .call-s {
    font-weight: 700;
  }
  .who {
    font-size: 0.85rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .meta {
    display: flex;
    gap: 0.25rem;
    align-items: center;
    font-size: 0.75rem;
  }
  .when {
    font-size: 0.72rem;
  }
  .hint {
    font-size: 0.72rem;
    padding: 0.3rem 0.55rem 0.15rem;
  }
  @media (max-width: 640px) {
    .ghost,
    .call {
      font-size: 1.6rem;
    }
    .meta .chip:not(.accent) {
      display: none;
    }
  }
</style>
