<script lang="ts">
  import { tr, locale } from '../lib/i18n';
  import { onMount } from 'svelte';
  import { api, errText, type Finding, type Breach } from '../lib/api';
  import Icon from '../lib/Icon.svelte';

  let { onOpen }: { onOpen: (id: string) => void } = $props();

  let findings = $state<Finding[]>([]);
  let breaches = $state<Breach[] | null>(null);
  let checking = $state(false);
  let error = $state('');

  const LABEL: Record<string, string> = { weak: tr('Gyenge jelszó', 'Weak password'), reused: tr('Ismételten használt', 'Reused'), old: tr('Régi jelszó', 'Old password'), expired: tr('Lejárt', 'Expired'), expiring: tr('Hamarosan lejár', 'Expires soon') };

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
  <h1>{tr('Biztonsági ellenőrzés', 'Security check')}</h1>
  {#if error}<div class="error">{error}</div>{/if}

  <section class="card">
    <div class="ch">
      <div>
        <h2>{tr('Kiszivárgott jelszavak', 'Leaked passwords')}</h2>
        <p class="muted">{tr('A Have I Been Pwned adatbázisa alapján. A jelszavak nem hagyják el a gépet: csak a hash-ük első 5 karaktere megy ki.', 'Based on the Have I Been Pwned database. Your passwords never leave this computer: only the first 5 characters of their hashes are sent.')}</p>
      </div>
      <button class="btn primary" onclick={check} disabled={checking}>{checking ? tr('Ellenőrzés…', 'Checking…') : tr('Ellenőrzés most', 'Check now')}</button>
    </div>
    {#if breaches}
      {#if breaches.length === 0}
        <p class="ok"><Icon name="check" />{tr('Egyik jelszavad sem szerepel ismert adatszivárgásban.', 'None of your passwords appear in a known data breach.')}</p>
      {:else}
        {#each breaches as b}
          <button class="row" onclick={() => onOpen(b.entry_id)}><strong>{b.title}</strong><span class="bad">{tr(`${b.count.toLocaleString(locale)} szivárgásban szerepel – cseréld le`, `Seen ${b.count.toLocaleString(locale)} times in data breaches – change it`)}</span></button>
        {/each}
      {/if}
    {/if}
  </section>

  {#if groups.length === 0}
    <section class="card"><p class="ok"><Icon name="check" />{tr('Nincs gyenge, ismételten használt, régi vagy lejárt jelszó.', 'No weak, reused, old or expired passwords.')}</p></section>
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
