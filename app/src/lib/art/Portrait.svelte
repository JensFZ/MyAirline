<script lang="ts">
  /*
   * A rival's face.
   *
   * The painted portraits are not in the repository; see portraits.ts for the
   * contract and docs/art-prompts.md for the eight prompts. Until a file is
   * dropped in, this falls back to VectorPortrait - the same eight characters
   * drawn by hand instead of painted, see portrait-art.ts - and only falls
   * back further, to the bare crest, for a name neither of them recognises:
   * today that is nobody but the player.
   *
   * There is no probe and no error state on purpose: the <img> either loads or
   * it does not, and `painted` only flips when it did.
   */
  import Crest from './Crest.svelte';
  import VectorPortrait from './VectorPortrait.svelte';
  import { portraitPath, slug } from './portraits';
  import { DRAWN_PORTRAITS } from './portrait-art';

  interface Props {
    name: string;
    size?: number;
    /** Dim the whole thing, for a rival that has gone under. */
    faded?: boolean;
  }

  let { name, size = 96, faded = false }: Props = $props();

  let painted = $state(false);
  const src = $derived(portraitPath(name));
  const drawn = $derived(DRAWN_PORTRAITS.includes(slug(name)));

  // A new name means a new file; the old one's success must not carry over.
  $effect(() => {
    void src;
    painted = false;
  });
</script>

<div class="portrait" class:faded style:width={`${size}px`} style:height={`${size}px`}>
  <img
    class:ready={painted}
    {src}
    alt={`Porträt ${name}`}
    loading="lazy"
    onload={() => (painted = true)}
  />
  {#if !painted}
    <div class="fallback">
      {#if drawn}
        <VectorPortrait {name} {size} />
      {:else}
        <Crest {name} size={Math.round(size * 0.62)} />
      {/if}
    </div>
  {/if}
</div>

<style>
  .portrait {
    position: relative;
    flex: none;
    overflow: hidden;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--bg-panel-alt);
  }

  .portrait.faded {
    opacity: 0.45;
    filter: grayscale(0.7);
  }

  img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    opacity: 0;
  }
  img.ready {
    opacity: 1;
  }

  .fallback {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
  }
</style>
