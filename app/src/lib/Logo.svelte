<script lang="ts">
  // A Perecix Safe ikonja a felületen. A rajz a közös logóelemé (perecix-logo.js, a perecix tárolóból másolva).
  import './perecix-logo.js';

  let { size = 28 }: { size?: number } = $props();
</script>

<span class="tile" style="width: {size}px; height: {size}px"><perecix-logo variant="safe" theme="dark" aria-hidden="true"></perecix-logo></span>

<style>
  .tile {
    flex: none;
    display: block;
    border-radius: 23%;
    background: #141414;
    overflow: hidden;
  }
  /* Kis méretben a lakat nagyobb a táblán, mint a nagy ikonon, hogy jól látszódjon. */
  perecix-logo {
    display: block;
    width: 100%;
    transform: scale(1.3) translateX(-3%);
  }
</style>
