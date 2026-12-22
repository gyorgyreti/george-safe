<script lang="ts">
  import { api } from '../lib/api';

  let { password }: { password: string } = $props();
  let bits = $state(0);
  let label = $state('');

  $effect(() => {
    const p = password;
    if (!p) {
      bits = 0;
      label = '';
      return;
    }
    api.strength(p).then(([b, l]) => {
      if (p === password) {
        bits = b;
        label = l;
      }
    });
  });

  const pct = $derived(Math.min(100, (bits / 100) * 100));
  const color = $derived(bits < 40 ? 'var(--danger)' : bits < 60 ? '#b45309' : 'var(--accent-line)');
</script>

{#if password}
  <div class="s" aria-live="polite">
    <div class="bar"><div style="width:{pct}%;background:{color}"></div></div>
    <span style="color:{color}">{label} · {Math.round(bits)} bit</span>
  </div>
{/if}

<style>
  .s {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    font-weight: 600;
  }
  .bar {
    width: 120px;
    height: 6px;
    border-radius: 3px;
    background: var(--border);
    overflow: hidden;
  }
  .bar div {
    height: 100%;
    border-radius: 3px;
  }
</style>
