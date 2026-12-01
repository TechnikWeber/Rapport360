<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '../lib/api';
  import { t } from '../lib/i18n.svelte';
  import { app, refreshRecent, refreshInfo, toast } from '../lib/state.svelte';
  import RecentList from './RecentList.svelte';
  import type { Qso } from '../lib/types';

  let filter = $state('');

  onMount(refreshRecent);

  const shown = $derived(
    filter.trim()
      ? app.recent.filter((q) =>
          [q.call, q.name, q.qth, q.band, q.mode, q.comment].some((v) => v?.toLowerCase().includes(filter.trim().toLowerCase())),
        )
      : app.recent,
  );

  async function remove(q: Qso) {
    await api.deleteQso(q.id);
    toast(t('book.deleted'), 'info', {
      label: t('toast.undo'),
      run: async () => {
        await api.undo();
        refreshRecent();
        refreshInfo();
      },
    });
    refreshRecent();
    refreshInfo();
  }
</script>

<section aria-labelledby="book-title" class="book">
  <div class="head">
    <h1 id="book-title">{t('book.title')}</h1>
    <span class="muted">{app.info?.qso_count ?? 0} QSOs</span>
    <input class="input filter" type="search" bind:value={filter} placeholder="🔍" aria-label="Filter" />
  </div>
  <RecentList qsos={shown} ondelete={remove} />
</section>

<style>
  .book {
    display: grid;
    gap: 0.75rem;
  }
  .head {
    display: flex;
    align-items: baseline;
    gap: 0.75rem;
    flex-wrap: wrap;
  }
  h1 {
    font-size: 1.3rem;
  }
  .filter {
    margin-left: auto;
    max-width: 16rem;
  }
</style>
