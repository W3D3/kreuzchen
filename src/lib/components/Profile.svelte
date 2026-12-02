<script lang="ts">
  import TriangleAlert from "@lucide/svelte/icons/triangle-alert";
  import * as Card from "$lib/components/ui/card/index.js";
  import { num, pos, type Profile } from "../profile";

  let { profile: p, class: classOf }: {
    profile: Profile;
    /** The „Einordnung“ of a row: its band and the --band-N level to colour it (0: neutral), or none. */
    class: (row: Profile["rows"][number]) => { band: string; level: number } | null;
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
</script>

<Card.Root class="gap-3 py-4">
  <Card.Header class="px-5"><Card.Title class="text-[17px] font-bold">Profil ({p.name}-Werte)</Card.Title></Card.Header>
  <Card.Content class="px-5">
    <div class="flex text-[13px]">
      <!-- Scale names and values -->
      <div class="w-[clamp(9rem,30%,17rem)] shrink-0">
        <div class="flex h-16 items-end justify-between border-b pb-1 pl-2 font-bold text-muted-foreground"><span>Skala</span><span class="pr-3">{p.name}</span></div>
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
        <div class="relative h-16 border-b text-muted-foreground">
          {#each p.bands as b (b.lo)}
            <span class="absolute top-0 truncate px-0.5 text-center text-[12px] {b.label === p.shade?.label ? '' : 'font-bold text-viz-accent'}"
              style:left="{left(b.lo)}%" style:width="{span(b.lo, b.hi)}%" title={b.label}>{b.label}</span>
          {/each}
          {#if p.middle}
            {#each p.middle as v, i (i)}
              {#if inAxis(v)}<span class="absolute top-5 -translate-x-1/2 text-[12px] font-bold text-viz-accent" style:left="{pos(p.axis, v)}%">{["-s", "m", "+s"][i]}</span>{/if}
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
            <rect x="{left(p.shade.lo)}%" width="{span(p.shade.lo, p.shade.hi)}%" y="0" height="100%" fill="var(--viz-mid)" />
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
          <div class="flex h-16 items-end border-b pb-1 pl-3 font-bold text-muted-foreground">Einordnung</div>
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
  </Card.Content>
</Card.Root>
