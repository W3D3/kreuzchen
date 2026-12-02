<script lang="ts">
  import type { LegendLine } from "../profile";

  let { lines }: { lines: LegendLine[] } = $props();
</script>

<!-- Each line after a small sample of what it explains, drawn as the chart draws it. -->
<ul class="flex flex-col gap-1 text-[13px] text-muted-foreground">
  {#each lines as l (l.symbol)}
    <li class="flex items-center gap-2">
      <svg class="h-3.5 w-5 shrink-0 overflow-visible" viewBox="0 0 20 14" aria-hidden="true">
        {#if l.symbol === "shade"}
          <rect x="3" y="1" width="14" height="12" fill="var(--viz-shade)" />
        {:else if l.symbol === "bands"}
          <line x1="10" y1="0" x2="10" y2="14" stroke="var(--viz-accent)" stroke-width="1.5" stroke-dasharray="4 3" />
        {:else if l.symbol === "ring"}
          <circle cx="10" cy="7" r="6" fill="none" stroke="var(--viz-over)" stroke-width="2" />
          <circle cx="10" cy="7" r="3.2" fill="var(--viz-dot)" />
        {:else if l.symbol === "bar"}
          <rect x="0" y="4" width="20" height="6" rx="1" fill="var(--viz-track)" />
          <rect x="0" y="4" width="7" height="6" rx="1" fill="var(--viz-bar)" />
          <line x1="10" y1="0" x2="10" y2="14" stroke="var(--fg)" stroke-width="1.5" />
        {/if}
      </svg>
      <span>{l.text}</span>
    </li>
  {/each}
</ul>
