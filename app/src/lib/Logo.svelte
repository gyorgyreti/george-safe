<script lang="ts">
  // A Perecix Safe felirata a lakattal, egy logóként. Minden mérete a betűmérethez igazodik (em), a színe a
  // környező szövegé; a lakat alja a betűk vonalán ül, a vonala olyan vastag, mint a vastag betűké.
  let { size = 16 }: { size?: number } = $props();
</script>

<span class="logo" style="font-size: {size}px">
  <svg viewBox="48 42 114 116" aria-hidden="true">
    <path d="M76 90V74a24 24 0 0 1 48 0V90H70a14 14 0 0 0-14 14V136a14 14 0 0 0 14 14H130a14 14 0 0 0 14-14V117" />
    <circle cx="149" cy="91" r="13" />
  </svg><span>Perecix <span class="app">Safe</span></span>
</span>

<style>
  .logo {
    display: inline-flex;
    align-items: baseline;
    gap: 0.375em;
    font-weight: 700;
    line-height: 1.3;
    white-space: nowrap;
  }
  svg {
    height: 1.094em;
    width: 1.075em;
    flex: none;
  }
  path {
    fill: none;
    stroke: currentColor;
    stroke-width: 16;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  circle {
    fill: var(--logo-dot);
  }
  .app {
    font-weight: 400;
  }
</style>
