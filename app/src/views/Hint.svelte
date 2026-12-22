<script lang="ts">
  import { onMount } from 'svelte';

  let { route = '' }: { route?: string } = $props();
  void route;

  onMount(() => {
    document.documentElement.style.background = 'transparent';
    document.body.style.background = 'transparent';
  });
</script>

<div class="hint" aria-hidden="true"></div>

<style>
  :global(html),
  :global(body) {
    overflow: hidden;
  }
  .hint {
    position: fixed;
    inset: 0;
    background: rgba(127, 169, 151, 0.85);
    box-shadow: 0 0 12px rgba(127, 169, 151, 0.9);
  }
</style>
