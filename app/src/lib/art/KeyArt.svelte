<script lang="ts">
  /*
   * The boot screen's picture.
   *
   * There are two of these. The painted one is a raster asset that does not
   * ship in this repository - docs/art-prompts.md holds the prompt for it and
   * the path to drop it at. Until it exists, and if it never does, this draws
   * the scene instead.
   *
   * That is deliberate rather than a placeholder. A broken-image box on the
   * first screen a player ever sees would be the worst possible place for one,
   * and building the fallback from the game's own aircraft geometry means it
   * is the same hand as everything behind it.
   *
   * The whole thing is one SVG: aircraft placed with CSS on top of an SVG
   * scene have no fixed relationship to it, so the apron and the aircraft
   * parked on it drifted apart at every window size. Inside one viewBox the
   * composition holds from a square window to an ultrawide one.
   *
   * Flat bands rather than a gradient, two values per surface: the rule the
   * rest of the art follows.
   */
  import { drawingFor } from './aircraft-art';

  interface Props {
    /** Where a painted version would live, if one has been dropped in. */
    src?: string;
    /** The dark variant, for a loading screen. */
    night?: boolean;
  }

  let { src = '/art/keyart/title.webp', night = false }: Props = $props();

  // No network probe and no error UI: if the file is not there the <img>
  // never loads and the drawn scene simply stays.
  let painted = $state(false);

  const palette = $derived(
    night
      ? {
          sky: ['#161d29', '#1d2735', '#27354a'],
          sun: '#f2b705',
          sunAlpha: 0.45,
          apron: '#10151d',
          apronLit: '#1a2230',
          built: '#232e3e',
          builtLit: '#2f3d51',
          glass: '#f2b705',
          body: '#c9cdd4',
          shade: '#8d939d',
          ink: '#0b0f16',
          markings: '#f2b705',
        }
      : {
          sky: ['#f3ddaf', '#f4c98c', '#eaae7f'],
          sun: '#fbeec4',
          sunAlpha: 0.9,
          apron: '#4a555f',
          apronLit: '#5b6771',
          built: '#3d4854',
          builtLit: '#4d5966',
          glass: '#9fb0c4',
          body: '#f2f0ea',
          shade: '#cfccc3',
          ink: '#22222a',
          markings: '#f7f5ef',
        },
  );

  const ACCENT = '#c1272d';

  /** Places one aircraft drawing in the scene. */
  function plane(typeId: string, x: number, y: number, scale: number) {
    const art = drawingFor(typeId);
    return { art, transform: `translate(${x} ${y}) scale(${scale})` };
  }

  // Two in the air and one on the apron. The parked one is the subject, so it
  // is the only one drawn at hero detail.
  //
  // Placement is constrained by `slice`: on a tall window the 16:9 viewBox is
  // cropped to a narrow centre band (roughly x 100-380 on a square one), and
  // the form covers the left of it. Everything that has to be seen therefore
  // lives between x 120 and x 380, and the wide-window extras sit outside.
  const far = plane('wb-380', 292, 26, 0.42);
  const mid = plane('nb-190', 112, 64, 0.3);
  const hero = plane('nb-150', 120, 170, 1.3);
</script>

<div class="keyart" class:night>
  <img
    class="painted"
    class:ready={painted}
    {src}
    alt=""
    aria-hidden="true"
    loading="lazy"
    onload={() => (painted = true)}
  />

  {#if !painted}
    <svg
      class="scene"
      viewBox="0 0 480 270"
      preserveAspectRatio="xMidYMax slice"
      aria-hidden="true"
    >
      <!-- Sky: three flat bands and a low sun. -->
      <rect x="0" y="0" width="480" height="128" fill={palette.sky[0]} />
      <rect x="0" y="128" width="480" height="40" fill={palette.sky[1]} />
      <rect x="0" y="168" width="480" height="30" fill={palette.sky[2]} />
      <circle cx="404" cy="148" r="28" fill={palette.sun} opacity={palette.sunAlpha} />

      <!-- Contrails, thin and fading, so the sky is not empty. -->
      <g stroke={palette.sky[0]} stroke-width="1.6" opacity="0.55" stroke-linecap="round">
        <path d="M288 44 H188" />
        <path d="M108 80 H44" />
      </g>

      <!-- The built horizon: terminal, jet bridges, tower. Kept small; the
           aircraft is the subject. -->
      <g fill={palette.built}>
        <rect x="0" y="176" width="140" height="22" />
        <rect x="236" y="180" width="86" height="18" />
        <rect x="398" y="182" width="82" height="16" />
      </g>
      <g fill={palette.builtLit}>
        <rect x="0" y="176" width="140" height="3" />
        <rect x="236" y="180" width="86" height="2.5" />
        <rect x="398" y="182" width="82" height="2.5" />
      </g>
      <g fill={palette.glass} opacity="0.55">
        <rect x="10" y="183" width="120" height="5" />
        <rect x="244" y="186" width="70" height="4.5" />
      </g>

      <!-- Control tower, built from the same shapes as the airport icon. -->
      <g>
        <rect x="334" y="150" width="26" height="14" fill={palette.built} />
        <rect x="337" y="153" width="20" height="5" fill={palette.glass} opacity="0.7" />
        <path d="M342 164 L340 198 H354 L352 164 Z" fill={palette.built} />
        <rect x="346" y="138" width="2.4" height="12" fill={palette.built} />
      </g>

      <!-- Apron. -->
      <rect x="0" y="198" width="480" height="72" fill={palette.apron} />
      <rect x="0" y="198" width="480" height="2.5" fill={palette.apronLit} />
      <g stroke={palette.markings} stroke-width="1.5" opacity="0.28" stroke-linecap="round">
        <path d="M0 244 H120" />
        <path d="M150 244 H270" />
        <path d="M300 244 H420" />
        <path d="M450 244 H480" />
      </g>

      <!-- Aircraft in the air: silhouette only, pale with distance. -->
      {#each [far, mid] as p, i}
        <g transform={p.transform} opacity={i === 0 ? 0.45 : 0.65}>
          <g fill={palette.body}>
            <path d={p.art.wing} />
            {#if p.art.winglet}<path d={p.art.winglet} />{/if}
            <path d={p.art.stab} />
            <path d={p.art.fin} />
            <path d={p.art.fuselage} />
          </g>
        </g>
      {/each}

      <!-- The parked aircraft, drawn the way the fleet inspector draws it. -->
      <g transform={hero.transform}>
        <path d={hero.art.wing} fill={palette.shade} />
        {#if hero.art.winglet}<path d={hero.art.winglet} fill={ACCENT} />{/if}
        <path d={hero.art.stab} fill={palette.shade} />
        <path d={hero.art.fin} fill={ACCENT} />
        <path d={hero.art.fuselage} fill={palette.body} />
        <path d={hero.art.cheatline} fill={ACCENT} />
        {#each hero.art.engines as d}<path {d} fill={palette.shade} />{/each}
        {#each hero.art.windows as d}<path {d} fill={palette.glass} />{/each}
        <path d={hero.art.cockpit} fill={palette.glass} />
        {#each hero.art.gear as d}<path {d} fill={palette.ink} />{/each}
        <g fill="none" stroke={palette.ink} stroke-width="1" stroke-linejoin="round">
          <path d={hero.art.fuselage} />
          <path d={hero.art.fin} />
          <path d={hero.art.wing} />
          <path d={hero.art.stab} />
          {#each hero.art.engines as d}<path {d} />{/each}
        </g>
      </g>

      <!-- A baggage cart and a fuel truck, for the sense that something is
           happening rather than a model on a shelf. -->
      <g fill={palette.built}>
        <rect x="196" y="238" width="30" height="10" rx="2" />
        <rect x="230" y="241" width="16" height="7" rx="1.5" />
        <rect x="250" y="241" width="16" height="7" rx="1.5" />
        <rect x="396" y="230" width="44" height="16" rx="3" />
        <rect x="434" y="222" width="18" height="24" rx="3" />
      </g>
      <g fill={palette.ink} opacity="0.8">
        <circle cx="204" cy="249" r="3" />
        <circle cx="220" cy="249" r="3" />
        <circle cx="406" cy="247" r="4" />
        <circle cx="442" cy="247" r="4" />
      </g>

      <!-- The box the composition promises the form: the left third stays
           quiet, so the inputs sit on flat colour. -->
      <rect x="0" y="0" width="480" height="270" fill="url(#keyart-scrim)" />
      <defs>
        <linearGradient id="keyart-scrim" x1="0" y1="0" x2="1" y2="0">
          <stop offset="0" stop-color={night ? '#0b0f16' : '#2b2620'} stop-opacity="0.42" />
          <stop offset="0.55" stop-color={night ? '#0b0f16' : '#2b2620'} stop-opacity="0" />
        </linearGradient>
      </defs>
    </svg>
  {/if}
</div>

<style>
  .keyart {
    position: relative;
    width: 100%;
    height: 100%;
    overflow: hidden;
    background: #eaae7f;
  }
  .keyart.night {
    background: #161d29;
  }

  .painted {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    opacity: 0;
  }
  .painted.ready {
    opacity: 1;
  }

  .scene {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
</style>
