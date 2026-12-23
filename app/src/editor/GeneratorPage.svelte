<script lang="ts">
  import { tr } from '../lib/i18n';
  import Generator from './Generator.svelte';
</script>

<div class="page">
  <h1>{tr('Jelszógenerátor', 'Password generator')}</h1>
  <p class="muted">{tr('A beállítások alapértelmezésként mentődnek, és minden gépeden ugyanezek lesznek.', 'These settings are saved as the defaults and are the same on all your devices.')}</p>
  <div class="card"><Generator saveDefaults /></div>
</div>

<style>
  .page {
    padding: 32px 40px;
    max-width: 640px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  h1 {
    margin: 0;
    font-size: 24px;
  }
  p {
    margin: 0 0 8px;
  }
  .card {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 20px;
  }
</style>
