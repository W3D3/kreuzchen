<script lang="ts">
  import Entry from "./screens/Entry.svelte";
  import Result from "./screens/Result.svelte";
  import List from "./screens/List.svelte";
  import Saved from "./screens/Saved.svelte";
  import Definitions from "./screens/Definitions.svelte";
  import Editor from "./screens/Editor.svelte";
  import Registry from "./screens/Registry.svelte";
  import Settings from "./screens/Settings.svelte";
  import Support from "./screens/Support.svelte";
  import ClipboardList from "@lucide/svelte/icons/clipboard-list";
  import Download from "@lucide/svelte/icons/download";
  import FilePenLine from "@lucide/svelte/icons/file-pen-line";
  import FolderOpen from "@lucide/svelte/icons/folder-open";
  import LibraryBig from "@lucide/svelte/icons/library-big";
  import LifeBuoy from "@lucide/svelte/icons/life-buoy";
  import SettingsIcon from "@lucide/svelte/icons/settings";
  import type { Component } from "svelte";
  import { MediaQuery } from "svelte/reactivity";
  import ConfirmDialog from "$lib/components/ConfirmDialog.svelte";
  import { confirm } from "$lib/components/confirm.svelte";
  import { Badge } from "$lib/components/ui/badge/index.js";
  import { Button } from "$lib/components/ui/button/index.js";
  import * as Tooltip from "$lib/components/ui/tooltip/index.js";
  import { relaunch } from "@tauri-apps/plugin-process";
  import { findUpdate, updates } from "./lib/updates.svelte";
  import Banner from "$lib/components/Banner.svelte";
  import { getDefinition, grade, migrationProblems } from "./lib/api";
  import { isDirty, type Doc } from "./lib/editor";
  import { initialInput } from "./lib/input";
  import { inbox, installInbox } from "./lib/inbox.svelte";
  import { TAB_OF, type Tab } from "./lib/nav";
  import { installTech } from "./lib/tech.svelte";
  import type { Definition, Graded, Input, Norms, OpenedDefinition, OpenedResult, QRef, SavedRecord } from "./lib/types";

  // `preview` is the editor's draft YAML while it is being tested; `draftFile` and `savedFile` name the entry's autosaved draft and its saved result.
  type Screen =
    | { name: "list" }
    | { name: "entry"; opened: OpenedDefinition; input: Input; draftFile?: string; savedFile?: string; notice?: string | null; preview?: string }
    | { name: "result"; opened: OpenedDefinition | null; record: SavedRecord | null; norms?: Norms | null; input: Input; graded: Graded; notice: string | null; onregrade?: (() => void) | null; draftFile?: string; savedFile?: string; preview?: string }
    | { name: "saved" }
    | { name: "definitions" }
    | { name: "editor" }
    | { name: "registry" }
    | { name: "settings" }
    // `back` is the screen to return to, kept whole so a result comes back as it was; `null` from the tab.
    | { name: "support"; questionnaire: QRef | null; back: Screen | null };

  let screen = $state<Screen>({ name: "list" });
  let entry = $state<Entry>();
  let draft = $state<Doc | null>(null);
  installTech();
  installInbox();
  // Below these widths the tabs show only their icons: all six labels need ~1150px, the update button ~200px more.
  const wide = new MediaQuery("min-width: 1200px");
  const wideWithUpdate = new MediaQuery("min-width: 1440px");
  const labels = $derived(updates.available ? wideWithUpdate.current : wide.current);

  // Quiet check at start; the button in the bar appears only when an update exists.
  findUpdate();

  // Shown once, on the start that upgraded the data of Kreuzchen 0.4.
  let migration = $state<{ problems: string[]; folder: string } | null>(null);
  migrationProblems().then((m) => {
    if (m.problems.length) migration = m;
  });

  /** True when there is no unsaved entry or editor draft, or the user agrees to discard it. */
  async function mayLeave(): Promise<boolean> {
    if (screen.name === "entry" && !(await entry?.leave())) return false;
    return !(draft && isDirty(draft)) || (await confirm({ title: "Fragebogen bearbeiten", message: "Ungespeicherte Änderungen verwerfen?", confirmLabel: "Verwerfen", destructive: true }));
  }

  async function go(next: Screen) {
    if (!(await mayLeave())) return;
    draft = null;
    screen = next;
  }

  async function installUpdate() {
    if (!updates.available || !(await mayLeave())) return;
    updates.installing = true;
    updates.error = null;
    try {
      await updates.available.downloadAndInstall();
      await relaunch();
    } catch (e) {
      updates.error = `Update fehlgeschlagen: ${e}`;
      updates.installing = false;
    }
  }

  function preview(yaml: string, definition: Definition) {
    screen = { name: "entry", opened: { file: "", hash: "", definition, locked: false }, input: initialInput(definition, new Date()), preview: yaml };
  }

  function showSaved(res: OpenedResult, notice: string | null) {
    const { record, current, outdated } = res;
    screen = {
      name: "result", opened: null, record, norms: res.norms, input: record.input,
      graded: { grading: record.grading, text: record.text },
      notice: notice ?? (outdated
        ? "Dieser Fragebogen wurde seit dem Speichern geändert. Angezeigt wird das gespeicherte Ergebnis."
        : current ? null : "Dieser Fragebogen ist nicht mehr installiert. Angezeigt wird das gespeicherte Ergebnis."),
      onregrade: outdated && current ? () => regrade(res) : null,
    };
  }

  async function regrade(res: OpenedResult) {
    try {
      const opened = await getDefinition(res.current!.file, res.current!.locked);
      const graded = await grade(opened.file, opened.locked, opened.hash, res.record.input);
      screen = { name: "result", opened, record: res.record, input: res.record.input, graded, notice: null };
    } catch (e) {
      showSaved(res, String(e));
    }
  }
</script>

<Tooltip.Provider>
  <header class="border-b border-border bg-card">
    <nav class="mx-auto flex h-16 max-w-[1200px] items-center gap-1 px-6">
      {@render tab("list", "Fragebögen", ClipboardList, () => go({ name: "list" }))}
      {@render tab("saved", "Gespeicherte Auswertungen", FolderOpen, () => go({ name: "saved" }))}
      {@render tab("definitions", "Fragebögen bearbeiten", FilePenLine, () => go({ name: "definitions" }), "tech")}
      {@render tab("registry", "Bibliothek", LibraryBig, () => go({ name: "registry" }))}
      <div class="flex-1"></div>
      {#if updates.available}
        <Button class="h-10 px-4 font-bold disabled:cursor-progress" title={updates.error ?? undefined} onclick={installUpdate} disabled={updates.installing}>
          <Download />{updates.installing ? "Update wird installiert …" : updates.error ? "Update erneut versuchen" : `Update auf ${updates.available.version}`}
        </Button>
      {/if}
      {@render tab("support", "Support & Feedback", LifeBuoy, () => go({ name: "support", questionnaire: null, back: null }), "", inbox.unread)}
      {@render tab("settings", "Einstellungen", SettingsIcon, () => go({ name: "settings" }))}
    </nav>
  </header>
  <main class="mx-auto max-w-[56rem] p-6">
    {#if migration}
      <Banner class="mb-6">{`Beim Übernehmen der Daten aus Kreuzchen 0.4 blieben diese Dateien unverändert:\n${migration.problems.map((p) => `• ${p}`).join("\n")}\nEine vollständige Sicherungskopie liegt im Ordner „backup-0.4-…“ in ${migration.folder}.`}</Banner>
    {/if}
    {#if screen.name === "list"}
      <List onstart={(opened, input, draftFile, notice) => (screen = { name: "entry", opened, input, draftFile, notice })} onupdate={() => (screen = { name: "settings" })} />
    {:else if screen.name === "entry"}
      {@const e = screen}
      <Entry
        bind:this={entry}
        opened={e.opened}
        input={e.input}
        draft={e.draftFile}
        notice={e.notice}
        preview={e.preview}
        onback={() => (screen = e.preview == null ? { name: "list" } : { name: "editor" })}
        ongraded={(graded, input, draftFile) => (screen = { name: "result", opened: e.opened, record: null, input, graded, notice: null, draftFile, savedFile: e.savedFile, preview: e.preview })}
      />
    {:else if screen.name === "result"}
      {@const r = screen}
      <Result
        opened={r.opened}
        record={r.record}
        norms={r.norms}
        input={r.input}
        graded={r.graded}
        notice={r.notice}
        onregrade={r.onregrade}
        fresh={r.record == null}
        draft={r.draftFile}
        savedFile={r.savedFile}
        onsaved={(name) => {
          // Saving deleted the draft; later edits start a new one.
          r.savedFile = name;
          r.draftFile = undefined;
        }}
        preview={r.preview != null}
        onback={() => r.opened && (screen = { name: "entry", opened: r.opened, input: r.input, draftFile: r.draftFile, savedFile: r.savedFile, preview: r.preview })}
        oneditor={() => (screen = { name: "editor" })}
        onfeedback={(questionnaire) => (screen = { name: "support", questionnaire, back: r })}
      />
    {:else if screen.name === "saved"}
      <Saved onopen={(res) => showSaved(res, null)} />
    {:else if screen.name === "definitions"}
      <Definitions onedit={(doc) => { draft = doc; screen = { name: "editor" }; }} />
    {:else if screen.name === "registry"}
      <Registry />
    {:else if screen.name === "editor" && draft}
      <Editor bind:doc={draft} onclose={() => go({ name: "definitions" })} onpreview={preview} />
    {:else if screen.name === "settings"}
      <Settings oninstall={installUpdate} onsupport={() => (screen = { name: "support", questionnaire: null, back: { name: "settings" } })} />
    {:else if screen.name === "support"}
      {@const s = screen}
      <Support questionnaire={s.questionnaire} onback={s.back && (() => (screen = s.back!))} onregistry={() => (screen = { name: "registry" })} />
    {/if}
  </main>
  <ConfirmDialog />
</Tooltip.Provider>

{#snippet tab(id: Tab, label: string, Icon: Component, onclick: () => void, cls = "", unread = 0)}
  {@const name = unread ? `${label}, ${unread} ${unread === 1 ? "neue Antwort" : "neue Antworten"}` : label}
  <Button
    variant="ghost" aria-current={TAB_OF[screen.name] === id ? "page" : undefined} aria-label={name} title={labels ? undefined : name}
    class="h-11 shrink-0 px-3 text-[15px] aria-[current=page]:bg-secondary aria-[current=page]:font-bold {cls}" {onclick}>
    <Icon aria-hidden="true" />
    {#if labels}
      <!-- The invisible bold copy reserves the bold width, so selecting a tab does not shift the others. -->
      <span class="grid justify-items-center"><span class="col-start-1 row-start-1">{label}</span><span class="invisible col-start-1 row-start-1 font-bold">{label}</span></span>
    {/if}
    {#if unread}
      <Badge aria-hidden="true" class="h-5 min-w-5 px-1.5 text-[12px] font-bold">{unread}</Badge>
    {/if}
  </Button>
{/snippet}
