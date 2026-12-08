<script lang="ts">
  import ArrowLeft from "@lucide/svelte/icons/arrow-left";
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import CircleCheck from "@lucide/svelte/icons/circle-check";
  import Download from "@lucide/svelte/icons/download";
  import FileText from "@lucide/svelte/icons/file-text";
  import LoaderCircle from "@lucide/svelte/icons/loader-circle";
  import Paperclip from "@lucide/svelte/icons/paperclip";
  import X from "@lucide/svelte/icons/x";
  import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import Info from "@lucide/svelte/icons/info";
  import Send from "@lucide/svelte/icons/send";
  import Server from "@lucide/svelte/icons/server";
  import Banner from "$lib/components/Banner.svelte";
  import { Badge } from "$lib/components/ui/badge/index.js";
  import { Button } from "$lib/components/ui/button/index.js";
  import * as Card from "$lib/components/ui/card/index.js";
  import { Input } from "$lib/components/ui/input/index.js";
  import { Label } from "$lib/components/ui/label/index.js";
  import * as RadioGroup from "$lib/components/ui/radio-group/index.js";
  import * as Select from "$lib/components/ui/select/index.js";
  import { downloadAttachment, inspectAttachments, listDefinitions, listTickets, registryConnection, replyTicket, sendTicket, uploadAttachment } from "../lib/api";
  import { inbox } from "../lib/inbox.svelte";
  import { addFiles, choices, FILE_TYPES, formatSize, KENNUNG_WARNING, KINDS, kindLabel, listProblem, markSeen, mentionsKennung, MAX_FILE, MAX_FILES, MAX_TOTAL, overallProgress, type PendingFile, sendable, sendWithFiles, statusLabel, thread, ticketForm, ticketsSeen, totalSize, unread, unreadReplies } from "../lib/support";
  import type { ConnectionInfo, QRef, TicketAttachment, TicketKind, TicketSummary } from "../lib/types";

  let { questionnaire = null, subjectId = "", onback, onregistry }: {
    /** Pre-selected, e.g. from "Feedback zu diesem Fragebogen". */
    questionnaire?: QRef | null;
    /** The Kennung of the result support was opened from: only to warn before it is sent, never sent itself. */
    subjectId?: string;
    /** Absent when opened from the header tab: then there is nowhere to go back to. */
    onback?: (() => void) | null;
    onregistry: () => void;
  } = $props();

  let conn = $state<ConnectionInfo | null | undefined>(undefined);
  let options = $state<QRef[]>([]);
  const blank = () => ({ type: "feedback" as TicketKind, subject: "", message: "", reply_email: "" });
  let form = $state(blank());
  // "" is "Allgemein"; otherwise a questionnaire id from `options`. The prop only pre-selects.
  // svelte-ignore state_referenced_locally
  let picked = $state(questionnaire?.id ?? "");
  let busy = $state(false);
  let error = $state<string | null>(null);
  let sent = $state<number | null>(null);
  let tickets = $state<TicketSummary[] | null>(null);
  let listError = $state<string | null>(null);
  let seen = $state(ticketsSeen.load());
  let openId = $state<number | null>(null);
  let replyText = $state("");
  let replyBusy = $state(false);
  let replyError = $state<string | null>(null);
  let files = $state<PendingFile[]>([]);
  let dragging = $state(false);
  let fileError = $state<string | null>(null);
  // Set when sending was stopped because the text names the Kennung; editing it out clears the warning.
  let warned = $state(false);
  let replyWarned = $state(false);
  const formLeaks = $derived(mentionsKennung(subjectId, [form.subject, form.message, form.reply_email, ...files.map((f) => f.name)]));
  const replyLeaks = $derived(mentionsKennung(subjectId, [replyText]));
  const request = $derived(form.type === "questionnaire_request");
  const filesProblem = $derived(listProblem(files));
  const progress = $derived(Math.round(overallProgress(files) * 100));
  // Keeps the tab's badge in step with what this screen loaded and marked read.
  $effect(() => {
    if (tickets) inbox.unread = unreadReplies(tickets, seen);
  });
  const when = (at: string) => new Date(at).toLocaleString("de-DE", { dateStyle: "medium", timeStyle: "short" });
  const pickedLabel = $derived(options.find((q) => q.id === picked)?.title ?? "Allgemein");

  async function loadTickets() {
    try {
      tickets = await listTickets();
      listError = null;
    } catch (e) {
      listError = String(e);
    }
  }

  registryConnection().then((c) => {
    conn = c;
    if (c) loadTickets();
  });
  listDefinitions().then((entries) => (options = choices(entries, questionnaire)), () => (options = choices([], questionnaire)));

  async function addPaths(paths: string[]) {
    if (!paths.length) return;
    try {
      files = addFiles(files, await inspectAttachments(paths));
    } catch (e) {
      error = String(e);
    }
  }

  async function pickFiles() {
    const picked = await openDialog({ multiple: true, filters: [{ name: "PDF oder Bild", extensions: FILE_TYPES }] });
    if (picked) await addPaths(Array.isArray(picked) ? picked : [picked]);
  }

  // Tauri hands dropped files to the window as paths (the webview's own drop events carry none).
  $effect(() => {
    let unlisten: (() => void) | undefined;
    let gone = false;
    getCurrentWebview()
      .onDragDropEvent(({ payload }) => {
        if (!conn || busy) return;
        if (payload.type === "drop") {
          dragging = false;
          addPaths(payload.paths);
        } else dragging = payload.type !== "leave";
      })
      .then((u) => (gone ? u() : (unlisten = u)), () => {});
    return () => {
      gone = true;
      unlisten?.();
    };
  });

  async function saveAttachment(t: TicketSummary, a: TicketAttachment) {
    fileError = null;
    try {
      const dest = await saveDialog({ defaultPath: a.name });
      if (dest) await downloadAttachment(t.id, a.id, dest);
    } catch (e) {
      fileError = String(e);
    }
  }

  function markRead(t: TicketSummary) {
    seen = markSeen(seen, t);
    ticketsSeen.save(seen);
  }

  function toggle(t: TicketSummary) {
    openId = openId === t.id ? null : t.id;
    replyText = "";
    replyError = null;
    replyWarned = false;
    fileError = null;
    if (openId === t.id) markRead(t);
  }

  async function sendReply(e: SubmitEvent | null, t: TicketSummary, anyway = false) {
    e?.preventDefault();
    if (replyLeaks && !anyway) {
      replyWarned = true;
      return;
    }
    replyWarned = false;
    replyBusy = true;
    replyError = null;
    try {
      const updated = await replyTicket(t.id, replyText.trim());
      tickets = tickets?.map((x) => (x.id === updated.id ? updated : x)) ?? null;
      markRead(updated);
      replyText = "";
    } catch (err) {
      replyError = String(err);
    } finally {
      replyBusy = false;
    }
  }

  async function submit(e: SubmitEvent | null, anyway = false) {
    e?.preventDefault();
    if (!sendable(files)) return;
    if (formLeaks && !anyway) {
      warned = true;
      return;
    }
    warned = false;
    busy = true;
    error = null;
    sent = null;
    const q = request ? null : (options.find((q) => q.id === picked) ?? null);
    try {
      const n = await sendWithFiles(files, uploadAttachment, (ids) => sendTicket(ticketForm(form), q, ids));
      if (n == null) {
        error = "Nicht alle Dateien wurden übertragen. Die Anfrage ist noch nicht gesendet – bitte die markierten Dateien prüfen und erneut senden.";
        return;
      }
      sent = n;
      form = blank();
      picked = "";
      files = [];
      loadTickets();
    } catch (err) {
      error = String(err);
    } finally {
      busy = false;
    }
  }
</script>

{#snippet kennungWarning(anyway: () => void, disabled: boolean, where: string)}
  <div class="grid gap-2.5">
    <Banner class="font-bold">{KENNUNG_WARNING} Bitte entfernen Sie sie {where}.</Banner>
    <div><Button type="button" variant="outline" class="h-11 px-4" {disabled} onclick={anyway}>Trotzdem senden</Button></div>
  </div>
{/snippet}

<div class="flex flex-col gap-5 pb-16">
  <div>
    {#if onback}
      <Button variant="ghost" class="-ml-2.5 h-11 px-3" onclick={onback}><ArrowLeft />Zurück</Button>
    {/if}
    <h1 class="text-[26px] leading-tight font-bold">Support & Feedback</h1>
  </div>

  {#if conn === null}
    <Card.Root class="gap-3">
      <Card.Content class="flex flex-col gap-3 text-[15px]">
        <p class="flex items-start gap-2"><Server class="mt-[3px] size-4.5 shrink-0 text-muted-foreground" />Anfragen und Feedback werden über den Bibliotheksserver gesendet. Verbinden Sie Kreuzchen zuerst unter „Bibliothek“ mit Ihrem Benutzernamen und Schlüssel.</p>
        <div><Button class="h-11 px-5 font-bold" onclick={onregistry}>Zur Bibliothek</Button></div>
      </Card.Content>
    </Card.Root>
  {:else if conn}
    {#if sent != null}
      <p role="status" class="flex items-center gap-2.5 rounded-xl border border-primary/40 bg-secondary px-5 py-3 text-[15px]">
        <CircleCheck class="size-4.5 shrink-0 text-primary" />Danke! Ihre Anfrage wurde als Nr. {sent} gesendet.
      </p>
    {/if}
    {#if error}
      <Banner>{error}</Banner>
    {/if}
    <Card.Root class="py-5">
      <Card.Content>
        <form class="grid gap-5" onsubmit={submit}>
          <Banner kind="info" icon={Info}>Bitte keine Patientendaten eintragen. Gesendet wird nur, was Sie hier schreiben, und die Dateien, die Sie anhängen, dazu Ihre Praxis, der gewählte Fragebogen, die App-Version und das Betriebssystem.</Banner>
          <div class="grid gap-1.5">
            <span id="kind-label" class="text-[14px] font-bold">Art</span>
            <RadioGroup.Root bind:value={form.type} aria-labelledby="kind-label" class="flex flex-wrap gap-x-8 gap-y-2">
              {#each KINDS as [value, label] (value)}
                <div class="flex min-h-11 items-center gap-2.5">
                  <RadioGroup.Item {value} id="kind-{value}" class="size-5" />
                  <Label for="kind-{value}" class="cursor-pointer text-[15px]">{label}</Label>
                </div>
              {/each}
            </RadioGroup.Root>
          </div>
          {#if !request}
          <div class="grid gap-1.5">
            <Label for="ticket-questionnaire" class="text-[14px] font-bold">Fragebogen</Label>
            <Select.Root type="single" bind:value={picked}>
              <Select.Trigger id="ticket-questionnaire" class="h-11 w-full text-[15px]">{pickedLabel}</Select.Trigger>
              <Select.Content>
                <Select.Item value="" label="Allgemein" />
                {#each options as q (q.id)}
                  <Select.Item value={q.id} label={q.title} />
                {/each}
              </Select.Content>
            </Select.Root>
          </div>
          {/if}
          <div class="grid gap-1.5">
            <Label for="ticket-subject" class="text-[14px] font-bold">{request ? "Name des Fragebogens" : "Betreff"}</Label>
            <Input id="ticket-subject" class="h-11" bind:value={form.subject} required maxlength={200} />
          </div>
          <div class="grid gap-1.5">
            <Label for="ticket-message" class="text-[14px] font-bold">{request ? "Beschreibung" : "Nachricht"}</Label>
            <textarea
              id="ticket-message"
              placeholder={request ? "Wofür wird er eingesetzt, für welche Altersgruppe? Hinweise zur Auswertung, z. B. umgepolte Items oder Normtabellen." : undefined}
              class="min-h-40 w-full rounded-md border border-input bg-transparent p-3 text-[15px] outline-none focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50"
              bind:value={form.message} required maxlength={10000}></textarea>
          </div>
          <div class="grid gap-2">
            <span id="files-label" class="text-[14px] font-bold">{request ? "Dateien" : "Anhänge"} <span class="font-normal text-muted-foreground">(optional)</span></span>
            <Banner kind="info" class="border-over/60 font-bold">Bitte nur leere Vorlagen, Auswertungsbögen oder Manualseiten hochladen – keine ausgefüllten Fragebögen und keine Patientendaten.</Banner>
            <div class={["flex flex-wrap items-center gap-x-4 gap-y-2 rounded-lg border-2 border-dashed p-4", dragging ? "border-primary bg-secondary" : "border-input"]}>
              <Button type="button" variant="outline" class="h-11 px-4" onclick={pickFiles} disabled={busy}><Paperclip />Dateien hinzufügen</Button>
              <p class="text-[14px] text-muted-foreground">oder hierher ziehen · PDF, JPEG, PNG oder HEIC · bis {formatSize(MAX_FILE)} je Datei, höchstens {MAX_FILES} Dateien, zusammen bis {formatSize(MAX_TOTAL)}</p>
            </div>
            {#if files.length}
              <ul class="divide-y rounded-lg border" aria-labelledby="files-label">
                {#each files as f (f.path)}
                  {@const problem = f.error ?? f.uploadError}
                  <li class="flex flex-col gap-1.5 py-1.5 pr-1.5 pl-4">
                    <div class="flex items-center gap-3">
                      <FileText class="size-4.5 shrink-0 text-muted-foreground" />
                      <span class="min-w-0 flex-1 truncate text-[15px]" title={f.name}>{f.name}</span>
                      <span class="text-[14px] text-muted-foreground tabular-nums">{formatSize(f.size)}</span>
                      {#if f.upload}<CircleCheck class="size-4.5 shrink-0 text-primary" aria-label="übertragen" />{/if}
                      <Button type="button" variant="ghost" class="size-10 p-0" aria-label="{f.name} entfernen" disabled={busy} onclick={() => (files = files.filter((x) => x !== f))}><X /></Button>
                    </div>
                    {#if busy && !f.upload && f.sent > 0}
                      <div class="mr-3 h-1.5 overflow-hidden rounded-full bg-muted" role="progressbar" aria-label="{f.name} wird übertragen" aria-valuenow={Math.round((f.sent / f.size) * 100)} aria-valuemin={0} aria-valuemax={100}>
                        <div class="h-full bg-primary transition-[width]" style:width="{(f.sent / f.size) * 100}%"></div>
                      </div>
                    {/if}
                    {#if problem}<p role="alert" class="pr-3 text-[14px] text-over">{problem}</p>{/if}
                  </li>
                {/each}
              </ul>
              <p class="text-[14px] text-muted-foreground tabular-nums">{files.length} {files.length === 1 ? "Datei" : "Dateien"} · zusammen {formatSize(totalSize(files))} von höchstens {formatSize(MAX_TOTAL)}</p>
              {#if filesProblem}<Banner>{filesProblem}</Banner>{/if}
            {/if}
          </div>
          <div class="grid gap-1.5">
            <Label for="ticket-email" class="text-[14px] font-bold">E-Mail für die Antwort <span class="font-normal text-muted-foreground">(optional)</span></Label>
            <Input id="ticket-email" type="email" class="h-11" bind:value={form.reply_email} maxlength={254} autocomplete="email" />
          </div>
          {#if warned && formLeaks}
            {@render kennungWarning(() => submit(null, true), busy, "aus dem Text und den Dateinamen")}
          {/if}
          <div>
            {#if busy && files.length}
              <!-- Full opacity while disabled: the fill is the progress display. -->
              <Button type="submit" class="relative h-11 min-w-40 overflow-hidden px-5 font-bold tabular-nums disabled:opacity-100" disabled aria-busy="true">
                <span class="absolute inset-y-0 left-0 bg-primary-foreground/25 transition-[width]" style:width="{progress}%"></span>
                <LoaderCircle class="animate-spin" />Wird gesendet … {progress} %
              </Button>
            {:else}
              <Button type="submit" class="h-11 px-5 font-bold" disabled={busy || !sendable(files)}><Send />{busy ? "Wird gesendet …" : "Senden"}</Button>
            {/if}
          </div>
        </form>
      </Card.Content>
    </Card.Root>

    <section class="flex flex-col gap-2.5">
      <h2 class="text-[19px] font-bold">Meine Anfragen</h2>
      {#if listError}
        <p class="text-[15px] text-muted-foreground">{listError}</p>
      {:else if tickets?.length === 0}
        <p class="text-[15px] text-muted-foreground">Noch keine Anfragen gesendet.</p>
      {:else if tickets}
        <Card.Root class="gap-0 py-0">
          <ul class="divide-y">
            {#each tickets as t (t.id)}
              {@const open = openId === t.id}
              <li>
                <button type="button" class="flex w-full flex-wrap items-center gap-x-4 gap-y-1 px-5 py-3 text-left hover:bg-muted/50 focus-visible:outline-2 focus-visible:outline-ring" aria-expanded={open} aria-controls="ticket-{t.id}" onclick={() => toggle(t)}>
                  <div class="min-w-0 flex-1">
                    <p class="font-bold">Nr. {t.id} · {t.subject}</p>
                    <p class="text-[15px] text-muted-foreground">{kindLabel(t.type)}{t.type === "questionnaire_request" ? "" : ` · ${t.questionnaire?.title ?? "Allgemein"}`} · {when(t.created_at)}{t.replies.length ? ` · ${t.replies.length} ${t.replies.length === 1 ? "Antwort" : "Antworten"}` : ""}{t.attachments.length ? ` · ${t.attachments.length} ${t.attachments.length === 1 ? "Anhang" : "Anhänge"}` : ""}</p>
                  </div>
                  {#if unread(t, seen)}
                    <Badge class="h-6 px-2 text-[13px]">neue Antwort</Badge>
                  {/if}
                  <Badge variant={t.status === "open" ? "secondary" : "outline"} class="h-6 px-2 text-[13px]">{statusLabel(t.status)}</Badge>
                  <ChevronDown class={["size-4.5 shrink-0 text-muted-foreground transition-transform", open && "rotate-180"]} />
                </button>
                {#if open}
                  <div id="ticket-{t.id}" class="flex flex-col gap-3 px-5 pt-1 pb-5">
                    <ol class="flex flex-col gap-2.5" aria-label="Verlauf">
                      {#each thread(t) as m (m.key)}
                        <li class={["flex flex-col gap-1", m.mine ? "items-end" : "items-start"]}>
                          <span class="text-[13px] text-muted-foreground">{m.who} · {when(m.created_at)}</span>
                          <p class={["max-w-[85%] rounded-xl px-4 py-2.5 text-[15px] whitespace-pre-wrap [overflow-wrap:anywhere]", m.mine ? "bg-secondary" : "border border-primary/40 bg-card"]}>{m.message}</p>
                        </li>
                      {/each}
                    </ol>
                    {#if t.attachments.length}
                      <div class="flex flex-col gap-1">
                        <span class="text-[14px] font-bold">Anhänge</span>
                        <ul class="flex flex-col">
                          {#each t.attachments as a (a.id)}
                            <li class="flex items-center gap-3 text-[15px]">
                              <FileText class="size-4.5 shrink-0 text-muted-foreground" />
                              <span class="min-w-0 flex-1 truncate" title={a.name}>{a.name}</span>
                              <span class="text-[14px] text-muted-foreground tabular-nums">{formatSize(a.size)}</span>
                              <Button variant="ghost" class="h-10 px-3" aria-label="{a.name} speichern" onclick={() => saveAttachment(t, a)}><Download />Speichern</Button>
                            </li>
                          {/each}
                        </ul>
                        {#if fileError}<Banner>{fileError}</Banner>{/if}
                      </div>
                    {/if}
                    <form class="grid gap-2.5" onsubmit={(e) => sendReply(e, t)}>
                      <Label for="reply-{t.id}" class="text-[14px] font-bold">Antworten</Label>
                      <textarea
                        id="reply-{t.id}"
                        class="min-h-24 w-full rounded-md border border-input bg-transparent p-3 text-[15px] outline-none focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50"
                        bind:value={replyText} required maxlength={10000}></textarea>
                      <Banner kind="info" icon={Info}>Bitte keine Patientendaten eintragen.{t.status === "done" ? " Mit Ihrer Antwort wird die Anfrage wieder geöffnet." : ""}</Banner>
                      {#if replyWarned && replyLeaks}
                        {@render kennungWarning(() => sendReply(null, t, true), replyBusy, "aus der Antwort")}
                      {/if}
                      {#if replyError}
                        <Banner>{replyError}</Banner>
                      {/if}
                      <div><Button type="submit" class="h-11 px-5 font-bold" disabled={replyBusy || !replyText.trim()}><Send />{replyBusy ? "Wird gesendet …" : "Antwort senden"}</Button></div>
                    </form>
                  </div>
                {/if}
              </li>
            {/each}
          </ul>
        </Card.Root>
      {/if}
    </section>
  {/if}
</div>
