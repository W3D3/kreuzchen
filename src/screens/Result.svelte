<script lang="ts">
  import ArrowLeft from "@lucide/svelte/icons/arrow-left";
  import Check from "@lucide/svelte/icons/check";
  import CircleCheck from "@lucide/svelte/icons/circle-check";
  import TriangleAlert from "@lucide/svelte/icons/triangle-alert";
  import Copy from "@lucide/svelte/icons/copy";
  import Info from "@lucide/svelte/icons/info";
  import MessageSquare from "@lucide/svelte/icons/message-square";
  import OctagonX from "@lucide/svelte/icons/octagon-x";
  import PencilLine from "@lucide/svelte/icons/pencil-line";
  import RefreshCw from "@lucide/svelte/icons/refresh-cw";
  import Save from "@lucide/svelte/icons/save";
  import Banner from "$lib/components/Banner.svelte";
  import PdfButton from "$lib/components/PdfButton.svelte";
  import Legend from "$lib/components/Legend.svelte";
  import Profile from "$lib/components/Profile.svelte";
  import X from "@lucide/svelte/icons/x";
  import { Button } from "$lib/components/ui/button/index.js";
  import * as Card from "$lib/components/ui/card/index.js";
  import { writeText } from "@tauri-apps/plugin-clipboard-manager";
  import { saveResult } from "../lib/api";
  import { autoSaveResult, resultLegend } from "../lib/settings";
  import { formatCreatedAt, localTimestamp, pdfName } from "../lib/subject";
  import { compactItems } from "../lib/ranges";
  import { meter } from "../lib/meter";
  import { BAR_LEGEND, bandLevel, num, profile } from "../lib/profile";
  import type { Graded, Input, Norms, OpenedDefinition, QRef, SavedRecord } from "../lib/types";

  let { opened, record = null, norms = null, input, graded, notice, fresh = false, draft, savedFile, onsaved, preview = false, onregrade, onback, oneditor, onfeedback }: {
    opened: OpenedDefinition | null;
    /** The saved result on display, if any; without `opened` its date is the evaluation date. */
    record?: SavedRecord | null;
    /** Norm tables of the installed definition, for a saved result shown without `opened`. */
    norms?: Norms | null;
    input: Input;
    graded: Graded;
    notice: string | null;
    /** Just graded from an entry (not a stored record); saved at once when the setting is on. */
    fresh?: boolean;
    /** The entry's autosaved draft; saving the result deletes it. */
    draft?: string;
    /** The record this entry was saved as before; saving again overwrites it. */
    savedFile?: string;
    onsaved?: (name: string) => void;
    preview?: boolean;
    onregrade?: (() => void) | null;
    onback: () => void;
    /** Leaves a preview for the editor. */
    oneditor: () => void;
    /** Opens the support form about this questionnaire; gets its reference and, to warn before it is sent, the Kennung, never answers. */
    onfeedback: (q: QRef, subjectId: string) => void;
  } = $props();

  const g = $derived(graded.grading);
  const subjectId = $derived(String(input.fields.subject_id ?? ""));
  const title = $derived(opened?.definition.title ?? record?.questionnaire.title ?? "");
  const qref = $derived<QRef | null>(
    opened ? { id: opened.definition.id, title: opened.definition.title, version: opened.definition.version, hash: opened.hash } : (record?.questionnaire ?? null),
  );
  const anyMet = $derived(g.rules.some((r) => r.met));
  // Results saved before 0.7.0 have no `invalid`.
  const invalid = $derived(g.invalid ?? []);
  const tables = $derived(opened ? (opened.definition.norms ?? null) : norms);
  // An invalid result gets no profile: plotted norm values would read as a finding.
  const prof = $derived(invalid.length ? null : profile(g, tables));
  const rest = $derived(g.rows.filter((r) => !prof?.rows.some((m) => m.id === r.id)));
  const bars = $derived(!invalid.length && rest.some((r) => r.kind === "sum" && r.cutoff !== null));
  const showLegend = resultLegend.load();

  let banner = $state<string | null>(null);
  let status = $state("");
  let saved = $state(false);

  async function copy() {
    banner = null;
    try {
      await writeText(graded.text);
      status = "Kopiert.";
    } catch (e) {
      status = "";
      banner = String(e);
    }
  }

  // Saved results keep their evaluation date; a fresh or regraded one is dated now.
  const report = async () => ({
    title,
    date: formatCreatedAt(opened || !record ? localTimestamp(new Date()) : record.created_at),
    grading: g,
    norms: tables,
  });

  async function save() {
    if (!opened || saved) return;
    banner = null;
    try {
      const name = await saveResult({
        format: 1,
        subject_id: subjectId,
        created_at: localTimestamp(new Date()),
        questionnaire: {
          id: opened.definition.id,
          title: opened.definition.title,
          version: opened.definition.version,
          hash: opened.hash,
        },
        input,
        grading: g,
        text: graded.text,
      }, savedFile ?? null, draft ?? null);
      saved = true;
      onsaved?.(name);
      status = "Gespeichert.";
    } catch (e) {
      banner = String(e);
    }
  }

  // svelte-ignore state_referenced_locally
  const autoSaving = fresh && !preview && autoSaveResult.load() ? save() : null;

  // The entry must learn the saved record's name before it reopens, or the next save adds a duplicate.
  async function back() {
    await autoSaving;
    onback();
  }
</script>

<!-- Full-bleed bar inside the centred column, as on the entry screen. -->
<header class="sticky top-0 z-20 -mx-6 -mt-6 mb-6 bg-card px-6 [clip-path:inset(0_-100vmax_-1px)] shadow-[0_0_0_100vmax_var(--surface),0_1px_0_100vmax_var(--line)]">
  <div class="flex min-h-16 flex-wrap items-center gap-2 py-2.5">
    {#if opened}<Button variant="ghost" class="-ml-2.5 h-11 px-3" onclick={back}><ArrowLeft />Zurück zu den Antworten</Button>{/if}
    <div class="flex-1"></div>
    <span aria-live="polite" class="mr-2 text-[14px] text-muted-foreground">{status}</span>
    {#if preview}<Button variant="outline" class="h-11 px-4" onclick={oneditor}><PencilLine />Zurück zum Editor</Button>{/if}
    {#if opened && !preview}<Button variant="outline" class="h-11 px-4" disabled={saved} onclick={save}><Save />Speichern</Button>{/if}
    <Button variant="outline" class="h-11 px-4" onclick={copy}><Copy />Als Text kopieren</Button>
    <PdfButton
      primary
      {report}
      name={pdfName(subjectId, title)}
      onstart={() => { banner = null; status = ""; }}
      onerror={(e) => (banner = e)}
      onstatus={(s) => (status = s)}
    />
  </div>
  {#if banner}
    <Banner class="mb-3">{banner}</Banner>
  {/if}
</header>

<div class="flex flex-col gap-5 pb-16">
  {#if notice}
    <div class="flex flex-wrap items-center gap-3 rounded-xl border border-primary/40 bg-secondary px-5 py-3 text-[15px]">
      <Info class="size-4.5 shrink-0 text-primary" /><p class="min-w-0 flex-1">{notice}</p>
      {#if onregrade}<Button variant="outline" class="h-11 px-4" onclick={onregrade}><RefreshCw />Neu auswerten</Button>{/if}
    </div>
  {/if}

  <div>
    {#if opened}<p class="text-[15px] text-muted-foreground">{opened.definition.title}</p>{/if}
    <h1 class="text-[26px] leading-tight font-bold">Ergebnis</h1>
    {#each g.fields.filter((f) => f.id === "subject_id") as f (f.id)}
      <p class="mt-1 font-mono text-[16px] font-bold">{f.value}</p>
    {/each}
  </div>

  {#if g.caveats.length}
    <section aria-labelledby="warnings" class="rounded-xl border border-l-[6px] border-over/50 border-l-over bg-card px-5 py-3.5 shadow-sm">
      <h2 id="warnings" class="flex items-center gap-2 text-[13px] font-bold tracking-wide text-over uppercase">
        <TriangleAlert class="size-4.5 shrink-0" aria-hidden="true" />{g.caveats.length > 1 ? "Warnungen" : "Warnung"}
      </h2>
      <ul class="mt-1.5 flex flex-col gap-1 text-[16px]">
        {#each g.caveats as c, i (i)}<li>{c}</li>{/each}
      </ul>
    </section>
  {/if}

  <section class="flex flex-col gap-4 overflow-hidden rounded-xl border border-l-[6px] px-6 py-5 shadow-sm {invalid.length ? 'border-destructive/50 border-l-destructive bg-destructive/8' : anyMet ? 'border-viz-over/50 border-l-viz-over bg-viz-over-soft' : 'border-primary/30 border-l-primary bg-primary/8'}">
    {#if invalid.length}
      <div class="flex items-start gap-4">
        <span class="flex size-11 shrink-0 items-center justify-center rounded-full bg-destructive text-background" aria-hidden="true">
          <OctagonX class="size-6" />
        </span>
        <div class="min-w-0">
          <h2 class="text-[30px] leading-tight font-bold text-destructive">Nicht auswertbar</h2>
          <ul class="mt-1 flex flex-col gap-1 text-[18px] font-bold break-words">
            {#each invalid as t, i (i)}<li>{t}</li>{/each}
          </ul>
          <p class="mt-1.5 text-[15px] text-muted-foreground">Es gibt kein Gesamturteil und keine Normwerte; die Rohwerte sind nicht interpretierbar.</p>
        </div>
      </div>
    {:else if g.verdict}
      <div class="flex items-center gap-4">
        <span class="flex size-11 shrink-0 items-center justify-center rounded-full {anyMet ? 'bg-viz-over text-background' : 'bg-primary text-primary-foreground'}" aria-hidden="true">
          {#if anyMet}<TriangleAlert class="size-6" />{:else}<CircleCheck class="size-6" />{/if}
        </span>
        <div class="min-w-0">
          <p class="text-[13px] font-bold tracking-wide text-muted-foreground uppercase">Gesamturteil</p>
          <p class="text-[30px] leading-tight font-bold break-words {anyMet ? 'text-viz-over' : ''}">{g.verdict}</p>
        </div>
      </div>
    {/if}
    <ul class="flex flex-col gap-1.5 text-[16px] {g.verdict || invalid.length ? 'border-t border-current/15 pt-4' : ''}">
      {#each g.rules as r (r.id)}
        {@const hit = r.met && !invalid.length}
        <!-- An invalid result highlights no rule: a met cut-off rule would read as a finding. -->
        <li class="flex items-center gap-2 {hit ? '' : 'text-muted-foreground'}">
          {#if r.met}<Check class="size-4.5 shrink-0 {hit ? 'text-viz-over' : ''}" strokeWidth={3} aria-label="erfüllt" />{:else}<X class="size-4.5 shrink-0" aria-label="nicht erfüllt" />{/if}
          <span class:font-bold={hit}>{r.label}</span>
        </li>
      {/each}
      <li class="text-[15px] text-muted-foreground {g.rules.length ? 'mt-1' : ''}">
        Fehlende Antworten: <span class="font-mono text-foreground">{g.missing}</span>{g.missing > 0 ? ` (Fragen ${compactItems(g.missing_items)})` : ""}
      </li>
    </ul>
  </section>

  {#if g.fields.some((f) => f.id !== "subject_id")}
      <dl class="grid grid-cols-[repeat(auto-fill,minmax(13rem,1fr))] gap-x-6 gap-y-2.5 rounded-xl border bg-card px-5 py-3.5">
        {#each g.fields.filter((f) => f.id !== "subject_id") as f (f.id)}
          <div class="min-w-0">
            <dt class="text-[13px] text-muted-foreground">{f.label}</dt>
            <dd class="text-[15px] font-medium break-words {f.value === '–' ? 'text-muted-foreground' : ''}">{f.value}</dd>
          </div>
        {/each}
      </dl>
  {/if}

  {#if prof}
    <Profile profile={prof} {showLegend} class={(r) => (r.norm?.band ? { band: r.norm.band, level: bandLevel(tables, r.norm.band) } : null)} />
  {/if}

  {#if rest.length}
  <Card.Root class="gap-0 py-2">
    {#if prof}<Card.Header class="px-5 pt-2 pb-1"><Card.Title class="text-[17px] font-bold">Weitere Skalen</Card.Title></Card.Header>{/if}
    {#if invalid.length}
      <p class="mx-6 mt-2 flex items-center gap-2 rounded-lg bg-destructive/8 px-3 py-2 text-[15px] font-bold text-destructive">
        <OctagonX class="size-4.5 shrink-0" aria-hidden="true" />Nicht interpretierbar – die Auswertung ist ungültig.
      </p>
    {/if}
    <!-- One grid with subgrid rows, so every column sizes to its widest value. -->
    <Card.Content class="grid grid-cols-[minmax(0,1fr)_repeat(4,auto)] gap-x-4">
      <div class="col-span-full grid grid-cols-subgrid items-center border-b px-2 py-2 text-[13px] font-bold text-muted-foreground">
        <span>Skala</span><span class="text-right">Rohwert</span><span>Cut-off</span><span class="text-right">Normwert</span><span>Einordnung</span>
      </div>
      <!-- Every other row striped, as in the profile and the PDF. -->
      {#each rest as r, i (r.id)}
        <div class="col-span-full grid min-h-14 grid-cols-subgrid items-center px-2 py-2.5" style:background={i % 2 ? "var(--viz-row)" : null}>
          <span class="text-[17px]">{r.label}</span>
          {#if r.kind === "sum"}
            <span class="text-right font-mono text-[17px] whitespace-nowrap tabular-nums">
              <span class="font-bold">{num(r.value)}</span>{#if r.cutoff !== null}<span class="text-[15px] text-muted-foreground">{` / ${r.cutoff}`}</span>{/if}
            </span>
            {#if r.cutoff !== null && !invalid.length}
              <div class="flex items-center gap-2.5">
                <!-- Track to twice the cut-off, the cut-off marked at its middle. -->
                <div class="relative h-3 w-32 shrink-0 rounded-sm bg-viz-track" role="img"
                  aria-label="{num(r.value)} von Cut-off {r.cutoff}{r.over ? ', darüber' : ''}">
                  <div class="h-full rounded-sm {r.over ? 'bg-viz-over' : 'bg-viz-bar'}" style:width="{meter(r.value, r.cutoff)}%"></div>
                  <div class="absolute inset-y-[-5px] left-1/2 w-0.5 -translate-x-1/2 bg-foreground"></div>
                </div>
                {#if r.over}<span class="flex items-center gap-1 text-[14px] font-bold whitespace-nowrap text-viz-over"><TriangleAlert class="size-4 shrink-0" aria-hidden="true" />über Cut-off</span>{/if}
              </div>
            {:else}
              <!-- An invalid result shows its cut-off only beside the raw score. -->
              <span class="text-muted-foreground">{r.cutoff === null ? "–" : ""}</span>
            {/if}
            <span class="text-right font-mono whitespace-nowrap tabular-nums">{r.norm ? `${r.norm.name} = ${r.norm.value}` : "–"}</span>
            {#if r.norm?.band}
              {@const b = bandLevel(tables, r.norm.band)}
              <span
                class="justify-self-start rounded-full px-2.5 py-0.5 text-[14px] font-bold {b > 0 ? '' : 'bg-muted text-foreground'}"
                style:background={b > 0 ? `var(--band-${b})` : null}
                style:color={b > 0 ? `var(--band-${b}-fg)` : null}>{r.norm.band}</span>
            {:else}<span></span>{/if}
          {:else}
            <span class="col-span-4 text-[17px] font-bold">{r.answer ?? "–"}</span>
          {/if}
        </div>
      {/each}
    </Card.Content>
    {#if bars && showLegend}<div class="px-6 py-2"><Legend lines={[BAR_LEGEND]} /></div>{/if}
  </Card.Root>
  {/if}

  {#if qref && !preview}
    <div><Button variant="ghost" class="-ml-2.5 h-11 px-3 text-muted-foreground" onclick={() => onfeedback(qref, subjectId)}><MessageSquare />Feedback zu diesem Fragebogen</Button></div>
  {/if}
</div>
