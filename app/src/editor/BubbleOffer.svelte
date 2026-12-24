<script lang="ts">
  import { tr } from '../lib/i18n';
  import { onMount } from 'svelte';
  import { bubble, startBubble } from '../lib/bubble';

  // Android: the floating padlock is on by default, but only the user can allow it in the phone's settings. It is asked
  // here once; after "No, thanks" only the switch in the settings is left.
  let ask = $state(false);
  let tried = $state(false);
  let refused = $state(false); // came back from the phone's settings without the permission

  onMount(() => {
    startBubble().then((v) => (ask = v));
    const f = async () => {
      if (!ask || document.visibilityState !== 'visible') return;
      const s = await bubble.status().catch(() => null);
      if (s?.permission) {
        ask = false;
        bubble.show().catch(() => {});
      } else if (tried) refused = true;
    };
    document.addEventListener('visibilitychange', f);
    return () => document.removeEventListener('visibilitychange', f);
  });

  function allow() {
    tried = true;
    bubble.permit().catch(() => {});
  }
  function no() {
    ask = false;
    bubble.hide().catch(() => {});
  }
</script>

{#if ask}
  <div class="offer" role="status">
    <span>
      {#if refused}
        {tr('Még nincs engedélyezve. Ha a telefon nem hagyja bekapcsolni: Beállítások › Alkalmazások › Perecix Safe › ⋮ › Korlátozott beállítások engedélyezése, majd próbáld újra.', 'It is not allowed yet. If the phone does not let you turn it on: Settings › Apps › Perecix Safe › ⋮ › Allow restricted settings, then try again.')}
      {:else}
        {tr('A lebegő lakat bármelyik alkalmazás fölött előhozza a fülre tett jelszavaidat. Engedélyezd a telefon listájában: válaszd a Perecix Safe-et, és kapcsold be.', 'The floating padlock brings up the passwords on the tab above any app. Allow it in the phone\'s list: choose Perecix Safe and turn it on.')}
      {/if}
    </span>
    <div class="btns">
      <button class="btn small" onclick={no}>{tr('Nem kérem', 'No, thanks')}</button>
      <button class="btn small primary" onclick={allow}>{tr('Engedélyezés', 'Allow')}</button>
    </div>
  </div>
{/if}

<style>
  .offer {
    flex: none;
    padding: 12px 14px;
    background: var(--accent-soft);
    color: var(--accent-ink);
    font-size: 13px;
    line-height: 1.45;
  }
  .btns {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 8px;
  }
</style>
