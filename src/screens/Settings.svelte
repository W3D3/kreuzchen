<script lang="ts">
  import * as Card from "$lib/components/ui/card/index.js";
  import { Checkbox } from "$lib/components/ui/checkbox/index.js";
  import { Label } from "$lib/components/ui/label/index.js";
  import * as RadioGroup from "$lib/components/ui/radio-group/index.js";
  import { Button } from "$lib/components/ui/button/index.js";
  import { getVersion } from "@tauri-apps/api/app";
  import Download from "@lucide/svelte/icons/download";
  import LifeBuoy from "@lucide/svelte/icons/life-buoy";
  import RefreshCw from "@lucide/svelte/icons/refresh-cw";
  import RotateCcw from "@lucide/svelte/icons/rotate-ccw";
  import {
    DEFAULT_RESULT_COLORS,
    autoSaveResult,
    barContrast,
    dotContrast,
    keyMode,
    previews,
    resultColors,
    resultLegend,
    type KeyMode,
    type Look,
  } from "../lib/settings";
  import { applyResultColors } from "../lib/colors";
  import { loadTheme, saveTheme, type Theme } from "../lib/theme";
  import type { ResultColors } from "../lib/types";
  import { findUpdate, updates } from "../lib/updates.svelte";

  let { oninstall, onsupport }: { oninstall: () => void; onsupport: () => void } = $props();
  let version = $state<string | null>(null);
  getVersion().then((v) => (version = v), () => {});

  let theme = $state<Theme>(loadTheme());
  const choices: [Theme, string][] = [["system", "Wie das System"], ["light", "Hell"], ["dark", "Dunkel"]];
  let autoSave = $state(autoSaveResult.load());
  let legend = $state(resultLegend.load());
  let keys = $state<KeyMode>(keyMode.load());
  const keyChoices: [KeyMode, string][] = [["definition", "Wie im Fragebogen festgelegt"], ["index", "Index (1, 2, 3 … nach Position der Antwort)"]];

  let colors = $state<ResultColors>(resultColors.load());
  const colorChoices: [keyof ResultColors, string][] = [
    ["accent", "Typischer Bereich (Normbereich bzw. ±1 SD)"],
    ["dot", "Profilpunkte"],
    ["line", "Profillinie"],
    ["over", "Hervorhebung auffällig"],
    ["bar", "Balken bis zum Cut-off"],
    ["row", "Zeilenhintergrund"],
  ];
  const isDefault = $derived(colorChoices.every(([key]) => colors[key] === DEFAULT_RESULT_COLORS[key]));
  const contrast = $derived(dotContrast(colors));
  const bars = $derived(barContrast(colors));
  function setColor(key: keyof ResultColors, value: string) {
    colors = { ...colors, [key]: value };
    resultColors.save(colors);
    applyResultColors(document.documentElement, colors);
  }
  function resetColors() {
    colors = { ...DEFAULT_RESULT_COLORS };
    resultColors.save(null);
    applyResultColors(document.documentElement, colors);
  }
  const looks = $derived(previews(colors));
  // Mini profile: three rows of 24, axis from 120 to 300, middle range 180–240, markers joined.
  const points: [number, number][] = [[160, 12], [262, 36], [205, 60]];
</script>

{#snippet preview(l: Look)}
  <figure class="flex flex-col gap-1">
    <svg viewBox="0 0 320 100" class="w-80 max-w-full rounded-sm border {l.gray ? 'grayscale' : ''}" style:background={l.bg} role="img"
      aria-label="Vorschau: {l.name}">
      <rect x="0" y="24" width="320" height="24" fill={l.row} />
      <rect x="180" y="0" width="60" height="72" fill={l.shade} />
      <line x1="210" y1="0" x2="210" y2="72" stroke={l.accent} stroke-width="1" />
      {#each [120, 150, 270, 300] as x (x)}<line x1={x} y1="0" x2={x} y2="72" stroke={l.grid} stroke-width="0.6" />{/each}
      <text x="8" y="16" font-size="10" fill={l.fg}>Skala 1</text>
      <text x="8" y="40" font-size="10" fill={l.fg}>Skala 2</text>
      <text x="8" y="64" font-size="10" fill={l.fg}>Skala 3</text>
      <text x="70" y="40" font-size="9" font-weight="bold" fill={l.over}>auffällig</text>
      <polyline points={points.map((p) => p.join(",")).join(" ")} fill="none" stroke={l.line} stroke-width="1.4" />
      {#each points as [x, y] (y)}<circle cx={x} cy={y} r="4.4" fill={l.dot} stroke={l.bg} stroke-width="1" />{/each}
      <!-- Two cut-off bars below the profile: one under its cut-off, one over it. -->
      {#each [{ x: 8, share: 0.3, fill: l.bar }, { x: 170, share: 0.75, fill: l.over }] as b (b.x)}
        <rect x={b.x} y="82" width="120" height="9" fill={l.track} />
        <rect x={b.x} y="82" width={120 * b.share} height="9" fill={b.fill} />
        <line x1={b.x + 60} y1="78" x2={b.x + 60} y2="95" stroke={l.fg} stroke-width="1.5" />
      {/each}
    </svg>
    <figcaption class="text-[13px] text-muted-foreground">{l.name}</figcaption>
  </figure>
{/snippet}

<div class="flex flex-col gap-5">
  <h1 class="text-[26px] leading-tight font-bold">Einstellungen</h1>

  <Card.Root class="gap-4">
    <Card.Header><Card.Title id="theme-label" class="text-[17px] font-bold">Darstellung</Card.Title></Card.Header>
    <Card.Content>
      <RadioGroup.Root
        bind:value={() => theme, (v) => { theme = v as Theme; saveTheme(theme); }}
        aria-labelledby="theme-label"
        class="flex flex-wrap gap-x-8 gap-y-2"
      >
        {#each choices as [value, label] (value)}
          <div class="flex min-h-11 items-center gap-2.5">
            <RadioGroup.Item {value} id="theme-{value}" class="size-5" />
            <Label for="theme-{value}" class="cursor-pointer text-[15px]">{label}</Label>
          </div>
        {/each}
      </RadioGroup.Root>
    </Card.Content>
  </Card.Root>

  <Card.Root class="gap-4">
    <Card.Header><Card.Title id="keys-label" class="text-[17px] font-bold">Tastenkürzel beim Ausfüllen</Card.Title></Card.Header>
    <Card.Content class="flex flex-col gap-2 text-[15px]">
      <RadioGroup.Root
        bind:value={() => keys, (v) => { keys = v as KeyMode; keyMode.save(keys); }}
        aria-labelledby="keys-label"
        aria-describedby="keys-hint"
        class="flex flex-wrap gap-x-8 gap-y-2"
      >
        {#each keyChoices as [value, label] (value)}
          <div class="flex min-h-11 items-center gap-2.5">
            <RadioGroup.Item {value} id="keys-{value}" class="size-5" />
            <Label for="keys-{value}" class="cursor-pointer text-[15px]">{label}</Label>
          </div>
        {/each}
      </RadioGroup.Root>
      <p id="keys-hint" class="text-muted-foreground">
        {#if keys === "index"}
          Die Taste ist die Position der Antwort, nicht ihr Punktwert: Die erste Antwort liegt auf 1, die zweite auf 2
          usw., die zehnte auf 0 – auch auf dem Ziffernblock. Das gilt auch für Antwortsätze aus Zahlen. Die im
          Fragebogen festgelegten Tasten (z. B. j/n) gelten dann nicht. Antworten ab der elften haben keine Taste und
          bleiben anklickbar.
        {:else}
          Jeder Fragebogen legt seine Tasten selbst fest, z. B. 0–3 für eine Häufigkeitsskala oder j/n für Ja/Nein.
        {/if}
        Pfeiltasten, Enter, Tab und Entf funktionieren in beiden Fällen gleich.
      </p>
    </Card.Content>
  </Card.Root>

  <Card.Root class="gap-4">
    <Card.Header><Card.Title class="text-[17px] font-bold">Auswertung</Card.Title></Card.Header>
    <Card.Content>
      <div class="flex min-h-11 items-center gap-2.5">
        <Checkbox id="auto-save" class="size-5" bind:checked={() => autoSave, (v) => { autoSave = v; autoSaveResult.save(v); }} />
        <Label for="auto-save" class="cursor-pointer text-[15px]">Ergebnis beim Auswerten automatisch speichern</Label>
      </div>
    </Card.Content>
  </Card.Root>

  <Card.Root class="gap-4">
    <Card.Header><Card.Title class="text-[17px] font-bold">Farben für Ergebnisse (Bildschirm und PDF)</Card.Title></Card.Header>
    <Card.Content class="flex flex-col gap-4 text-[15px]">
      <div class="grid gap-x-8 gap-y-2 sm:grid-cols-2">
        {#each colorChoices as [key, label] (key)}
          <div class="flex min-h-11 items-center gap-2.5">
            <input
              type="color"
              id="pdf-{key}"
              class="h-9 w-12 shrink-0 cursor-pointer rounded-md border bg-transparent p-0.5"
              value={colors[key]}
              oninput={(e) => setColor(key, e.currentTarget.value)}
            />
            <Label for="pdf-{key}" class="cursor-pointer text-[15px]">{label}</Label>
          </div>
        {/each}
      </div>
      <div class="flex min-h-11 items-center gap-2.5">
        <Checkbox id="result-legend" class="size-5" bind:checked={() => legend, (v) => { legend = v; resultLegend.save(v); }} />
        <Label for="result-legend" class="cursor-pointer text-[15px]">Legende anzeigen</Label>
      </div>
      <div class="flex flex-wrap gap-4">
        {#each looks as l (l.name)}{@render preview(l)}{/each}
      </div>
      {#if contrast < 3}
        <p role="status" class="text-over">
          Profilpunkte und mittlerer Bereich sind in Graustufen kaum zu unterscheiden (Kontrast
          {contrast.toLocaleString("de-DE", { maximumFractionDigits: 1 })} : 1). Schwarz-Weiß-Ausdrucke werden
          schwer lesbar.
        </p>
      {/if}
      {#if bars < 1.5}
        <p role="status" class="text-over">
          Balken unter und über dem Cut-off sind in Graustufen kaum zu unterscheiden (Kontrast
          {bars.toLocaleString("de-DE", { maximumFractionDigits: 1 })} : 1). Im Ausdruck und für farbenblinde Leser
          bleibt dann nur das Wort „auffällig“.
        </p>
      {/if}
      <div>
        <Button variant="outline" class="h-10 px-4" onclick={resetColors} disabled={isDefault}>
          <RotateCcw />Zurücksetzen
        </Button>
      </div>
    </Card.Content>
  </Card.Root>

  <Card.Root class="gap-4">
    <Card.Header><Card.Title class="text-[17px] font-bold">Updates</Card.Title></Card.Header>
    <Card.Content class="flex flex-col gap-3 text-[15px]">
      {#if version}<p>Installierte Version: <span class="font-mono">{version}</span></p>{/if}
      <div class="flex flex-wrap items-center gap-3">
        <Button variant="outline" class="h-10 px-4 disabled:cursor-progress" onclick={findUpdate} disabled={updates.checking || updates.installing}>
          <RefreshCw class={updates.checking ? "animate-spin" : ""} />{updates.checking ? "Suche Updates …" : "Nach Updates suchen"}
        </Button>
        <span role="status" class="text-muted-foreground">
          {#if updates.available}
            Version {updates.available.version} ist verfügbar.
          {:else if updates.result === "current"}
            Kreuzchen ist aktuell.
          {:else if updates.result === "offline"}
            Keine Verbindung zum Update-Server.
          {/if}
        </span>
        {#if updates.available}
          <Button class="h-10 px-4 font-bold disabled:cursor-progress" onclick={oninstall} disabled={updates.installing}>
            <Download />{updates.installing ? "Update wird installiert …" : "Jetzt installieren"}
          </Button>
        {/if}
      </div>
      {#if updates.error}<p role="alert" class="text-destructive">{updates.error}</p>{/if}
    </Card.Content>
  </Card.Root>

  <Card.Root class="gap-4">
    <Card.Header><Card.Title class="text-[17px] font-bold">Support & Feedback</Card.Title></Card.Header>
    <Card.Content class="flex flex-col gap-3 text-[15px]">
      <p>Frage stellen, Fehler melden oder Wünsche schicken – über den verbundenen Bibliotheksserver.</p>
      <div><Button variant="outline" class="h-10 px-4" onclick={onsupport}><LifeBuoy />Support & Feedback öffnen</Button></div>
    </Card.Content>
  </Card.Root>
</div>
