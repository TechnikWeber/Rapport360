<script lang="ts">
  import { app } from '../lib/state.svelte';
</script>

<div class="toasts" role="status" aria-live="polite">
  {#each app.toasts as toast (toast.id)}
    <div class="toast {toast.kind}">
      <span>{toast.message}</span>
      {#if toast.action}
        <button
          class="btn ghost"
          onclick={() => {
            toast.action?.run();
            app.toasts = app.toasts.filter((x) => x.id !== toast.id);
          }}>{toast.action.label}</button
        >
      {/if}
    </div>
  {/each}
</div>

<style>
  .toasts {
    position: fixed;
    right: 1rem;
    bottom: 1rem;
    z-index: 50;
    display: grid;
    gap: 0.5rem;
    max-width: min(26rem, calc(100vw - 2rem));
  }
  .toast {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    justify-content: space-between;
    padding: 0.55rem 0.6rem 0.55rem 0.9rem;
    border-radius: var(--radius);
    background: var(--text);
    color: var(--bg);
    box-shadow: var(--shadow);
    animation: up 0.18s ease-out;
  }
  .toast.error {
    background: var(--bad);
    color: #fff;
  }
  .toast .btn {
    color: inherit;
    min-height: 2rem;
    text-decoration: underline;
  }
  @keyframes up {
    from {
      transform: translateY(8px);
      opacity: 0;
    }
  }
  @media (max-width: 640px) {
    .toasts {
      left: 0.75rem;
      right: 0.75rem;
      bottom: 5rem;
    }
  }
</style>
