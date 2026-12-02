<script lang="ts">
  import TriangleAlert from "@lucide/svelte/icons/triangle-alert";
  import * as Card from "$lib/components/ui/card/index.js";
  import Legend from "./Legend.svelte";
  import { legend, num, placeLabels, pos, type Profile } from "../profile";

  let { profile: p, class: classOf, showLegend }: {
    profile: Profile;
    /** The „Einordnung“ of a row: its band and the --band-N level to colour it (0: neutral), or none. */
    class: (row: Profile["rows"][number]) => { band: string; level: number } | null;
    showLegend: boolean;
  } = $props();

  // Row height in px: the SVG draws in it, the label rows are this tall.
  const R = 56;
  const n = $derived(p.axis.hi - p.axis.lo + 1);
  const left = (v: number) => ((v - p.axis.lo) / n) * 100;
  const span = (lo: number, hi: number) => ((hi - lo + 1) / n) * 100;
  const ticks = $derived(Array.from({ length: (p.axis.hi - p.axis.lo) / p.axis.step + 1 }, (_, i) => p.axis.lo + i * p.axis.step));
  const inAxis = (v: number) => v >= p.axis.lo && v <= p.axis.hi;
  const points = $derived(p.rows.map((r, i) => (r.norm ? { x: pos(p.axis, r.norm.value), y: i * R + R / 2, over: r.over } : null)));
  // Every other row striped, as in the PDF's profile and table.
  const stripe = (i: number) => (i % 2 ? "var(--viz-row)" : null);
  const classified = $derived(p.rows.some((r) => classOf(r) || r.over));

  // Band names are placed in px like the PDF's (`placeLabels`): whole, lifted with a leader when
  // their zone is too narrow. Measured again once the web font has loaded.
  let chartW = $state(0);
  let fontsReady = $state(false);
  document.fonts?.ready.then(() => (fontsReady = true));
  const ctx = document.createElement("canvas").getContext("2d");
  function measure(s: string, bold: boolean): number {
    if (!ctx) return s.length * 7;
    ctx.font = `${bold ? 700 : 400} 12px "Atkinson Hyperlegible", system-ui, sans-serif`;
    return ctx.measureText(s).width;
  }
  const labels = $derived.by(() => {
    void fontsReady;
    const cell = chartW / n;
    const zones = p.bands.map((b) => ({ l: (b.lo - p.axis.lo) * cell, r: (b.hi - p.axis.lo + 1) * cell, w: measure(b.label, b.label !== p.shade?.label) }));
    const placed = chartW ? placeLabels(zones, 0, chartW) : zones.map((z) => ({ x: z.l, lifted: false }));
    return p.bands.map((b, i) => ({ ...b, ...placed[i], w: zones[i].w, centre: (zones[i].l + zones[i].r) / 2, typical: b.label === p.shade?.label }));
  });
  // Head room for the lifted names, in px.
  const lift = $derived(labels.some((b) => b.lifted) ? 18 : 0);
</script>

<Card.Root class="gap-3 py-4">
  <Card.Header class="px-5"><Card.Title class="text-[17px] font-bold">Profil ({p.name}-Werte)</Card.Title></Card.Header>
  <Card.Content class="px-5">
    <div class="flex text-[13px]">
      <!-- Scale names and values -->
      <div class="w-[clamp(9rem,30%,17rem)] shrink-0">
        <div class="flex items-end justify-between border-b pb-1 pl-2 font-bold text-muted-foreground" style:height="{64 + lift}px"><span>Skala</span><span class="pr-3">{p.name}</span></div>
        {#each p.rows as r, i (r.id)}
          <div class="flex items-center gap-2 pr-3 pl-2" style:height="{R}px" style:background={stripe(i)}>
            <span class="line-clamp-2 min-w-0 flex-1 text-[15px] leading-tight" title={r.label}>{r.label}</span>
            <span class="flex flex-col items-end font-mono tabular-nums">
              <span class="text-[17px] font-bold {r.over ? 'text-viz-over' : ''}">{r.norm?.value ?? "–"}</span>
              <span class="text-[12px] whitespace-nowrap text-muted-foreground">RW {num(r.value)}{r.cutoff !== null ? ` / ${r.cutoff}` : ""}</span>
            </span>
          </div>
        {/each}
      </div>
      <!-- The chart: band and SD labels, tick values, then one SVG over all rows. -->
      <div class="relative min-w-0 flex-1">
        <div class="relative border-b text-muted-foreground" style:height="{64 + lift}px" bind:clientWidth={chartW}>
          {#each labels as b (b.lo)}
            <span class="absolute text-[12px] whitespace-nowrap {b.typical ? '' : 'font-bold text-viz-accent'}"
              style:left="{b.x}px" style:top="{b.lifted ? 0 : lift}px">{b.label}</span>
          {/each}
          {#if lift}
            <svg class="pointer-events-none absolute inset-0 size-full overflow-visible" aria-hidden="true">
              {#each labels.filter((b) => b.lifted) as b (b.lo)}
                <line x1={b.x + b.w / 2} y1="16" x2={b.centre} y2={lift + 9} stroke="var(--muted)" stroke-width="1" />
              {/each}
            </svg>
          {/if}
          {#if p.middle}
            {#each p.middle as v, i (i)}
              {#if inAxis(v)}<span class="absolute -translate-x-1/2 text-[12px] font-bold text-viz-accent" style:top="{lift + 20}px" style:left="{pos(p.axis, v)}%">{["-s", "m", "+s"][i]}</span>{/if}
            {/each}
          {/if}
          {#each ticks as t (t)}
            <span class="absolute bottom-1 -translate-x-1/2 font-mono text-[12px] tabular-nums" style:left="{pos(p.axis, t)}%">{t}</span>
          {/each}
        </div>
        <svg class="block w-full overflow-visible" height={p.rows.length * R} role="img" aria-label="Profilverlauf der {p.name}-Werte">
          {#each p.rows as r, i (r.id)}
            {#if i % 2}<rect x="0" width="100%" y={i * R} height={R} fill="var(--viz-row)" />{/if}
          {/each}
          {#if p.shade}
            <rect x="{left(p.shade.lo)}%" width="{span(p.shade.lo, p.shade.hi)}%" y="0" height="100%" fill="var(--viz-shade)" />
          {/if}
          {#each p.bands.slice(1) as b (b.lo)}
            <line x1="{left(b.lo)}%" x2="{left(b.lo)}%" y1="0" y2="100%" stroke="var(--viz-accent)" stroke-width="1.5" stroke-dasharray="4 3" />
          {/each}
          {#each ticks as t (t)}
            <line x1="{pos(p.axis, t)}%" x2="{pos(p.axis, t)}%" y1="0" y2="100%" stroke="var(--line)" stroke-width="1" />
          {/each}
          {#if p.middle && inAxis(p.middle[1])}
            <line x1="{pos(p.axis, p.middle[1])}%" x2="{pos(p.axis, p.middle[1])}%" y1="0" y2="100%" stroke="var(--viz-accent)" stroke-width="1.5" />
          {/if}
          {#each points.slice(1) as b, i (i)}
            {@const a = points[i]}
            {#if a && b}<line x1="{a.x}%" y1={a.y} x2="{b.x}%" y2={b.y} stroke="var(--viz-line)" stroke-width="2" />{/if}
          {/each}
          {#each points as pt, i (i)}
            {#if pt}
              {#if pt.over}<circle cx="{pt.x}%" cy={pt.y} r="10" fill="none" stroke="var(--viz-over)" stroke-width="2.5" />{/if}
              <circle cx="{pt.x}%" cy={pt.y} r={pt.over ? 6.5 : 5.5} fill="var(--viz-dot)" stroke="var(--surface)" stroke-width="1.5" />
            {/if}
          {/each}
        </svg>
      </div>
      {#if classified}
        <div class="w-[clamp(7rem,18%,10rem)] shrink-0">
          <div class="flex items-end border-b pb-1 pl-3 font-bold text-muted-foreground" style:height="{64 + lift}px">Einordnung</div>
          {#each p.rows as r, i (r.id)}
            {@const c = classOf(r)}
            <div class="flex flex-col items-start justify-center gap-1 pl-3" style:height="{R}px" style:background={stripe(i)}>
              {#if c}
                <span class="max-w-full truncate rounded-full px-2 py-0.5 text-[13px] font-bold {c.level > 0 ? '' : 'bg-muted text-foreground'}"
                  style:background={c.level > 0 ? `var(--band-${c.level})` : null}
                  style:color={c.level > 0 ? `var(--band-${c.level}-fg)` : null}>{c.band}</span>
              {/if}
              {#if r.over}
                <span class="flex items-center gap-1 text-[13px] font-bold whitespace-nowrap text-viz-over"><TriangleAlert class="size-3.5 shrink-0" aria-hidden="true" />über Cut-off</span>
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    </div>
    {#if showLegend}<div class="mt-3"><Legend lines={legend(p)} /></div>{/if}
  </Card.Content>
</Card.Root>
