<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errText, type Finding, type Breach } from '../lib/api';
  import Icon from '../lib/Icon.svelte';

  let { onOpen }: { onOpen: (id: string) => void } = $props();

  let findings = $state<Finding[]>([]);
  let breaches = $state<Breach[] | null>(null);
  let checking = $state(false);
  let error = $state('');

  const LABEL: Record<string, string> = { weak: 'Gyenge jelszó', reused: 'Ismételten használt', old: 'Régi jelszó', expired: 'Lejárt', expiring: 'Hamarosan lejár' };

  onMount(async () => {
    try {
      findings = await api.audit();
    } catch (e) {
      error = errText(e);
    }
  });

  async function check() {
    checking = true;
    error = '';
    try {
      breaches = await api.breaches();
    } catch (e) {
      error = errText(e);
    } finally {
      checking = false;
    }
  }

  const groups = $derived(['weak', 'reused', 'old', 'expired', 'expiring'].map((k) => ({ k, items: findings.filter((f) => f.kind === k) })).filter((g) => g.items.length));
</script>

<div class="page">
  <h1>Biztonsági ellenőrzés</h1>
  {#if error}<div class="error">{error}</div>{/if}

  <section class="card">
    <div class="ch">
      <div>
        <h2>Kiszivárgott jelszavak</h2>
        <p class="muted">A Have I Been Pwned adatbázisa alapján. A jelszavak nem hagyják el a gépet: csak a hash-ük első 5 karaktere megy ki.</p>
      </div>
      <button class="btn primary" onclick={check} disabled={checking}>{checking ? 'Ellenőrzés…' : 'Ellenőrzés most'}</button>
    </div>
    {#if breaches}
      {#if breaches.length === 0}
        <p class="ok"><Icon name="check" />Egyik jelszavad sem szerepel ismert adatszivárgásban.</p>
      {:else}
        {#each breaches as b}
          <button class="row" onclick={() => onOpen(b.entry_id)}><strong>{b.title}</strong><span class="bad">{b.count.toLocaleString('hu-HU')} szivárgásban szerepel – cseréld le</span></button>
        {/each}
      {/if}
    {/if}
  </section>

  {#if groups.length === 0}
    <section class="card"><p class="ok"><Icon name="check" />Nincs gyenge, ismételten használt, régi vagy lejárt jelszó.</p></section>
  {/if}
  {#each groups as g}
    <section class="card">
      <h2>{LABEL[g.k]} <span class="muted">({g.items.length})</span></h2>
      {#each g.items as f}
        <button class="row" onclick={() => onOpen(f.entry_id)}><strong>{f.title}</strong><span class="muted">{f.detail}</span></button>
      {/each}
    </section>
  {/each}
</div>

<style>
  .page {
    padding: 32px 40px;
    max-width: 820px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  h1 {
    margin: 0;
    font-size: 24px;
  }
  h2 {
    margin: 0 0 6px;
    font-size: 16px;
  }
  p {
    margin: 0;
  }
  .card {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .ch {
    display: flex;
    gap: 16px;
    align-items: flex-start;
    justify-content: space-between;
  }
  .row {
    display: flex;
    gap: 12px;
    align-items: baseline;
    justify-content: space-between;
    padding: 10px 8px;
    border: 0;
    border-top: 1px solid var(--border);
    background: none;
    text-align: left;
  }
  .row:hover {
    background: var(--surface-2);
  }
  .ok {
    display: flex;
    gap: 8px;
    align-items: center;
    color: var(--ok-ink);
    font-weight: 600;
  }
  .bad {
    color: var(--danger);
    font-weight: 600;
    font-size: 13px;
  }
</style>
