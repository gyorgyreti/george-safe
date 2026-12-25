<script lang="ts">
  import Logo from 'perecix-common/Logo.svelte';

  let { size = 16 }: { size?: number } = $props();
</script>

<Logo app="Safe" {size} view="48 42 114 116" dot={[149, 91]} path="M76 90V74a24 24 0 0 1 48 0V90H70a14 14 0 0 0-14 14V136a14 14 0 0 0 14 14H130a14 14 0 0 0 14-14V117" />
