import { isDefaultSubjectId } from "./subject";
import type { DefinitionEntry, FileCheck, QRef, TicketForm, TicketKind, TicketSummary, Uploaded } from "./types";

export const KINDS: [TicketKind, string][] = [["question", "Frage"], ["bug", "Fehler melden"], ["feedback", "Feedback"], ["wish", "Wunsch"], ["questionnaire_request", "Fragebogen anfragen"]];
export const kindLabel = (k: TicketKind) => (k === "questionnaire_request" ? "Fragebogen-Anfrage" : (KINDS.find(([v]) => v === k)?.[1] ?? k));
export const statusLabel = (s: "open" | "done") => (s === "open" ? "offen" : "erledigt");

/** The questionnaire reference of an installed definition: id, title, version and hash, nothing else. */
export const qrefOf = (e: DefinitionEntry): QRef | null => (e.summary ? { id: e.summary.id, title: e.summary.title, version: e.summary.version, hash: e.hash } : null);

/** The request form from the inputs, trimmed; a blank email becomes `null`. Builds a fresh object so nothing else rides along. */
export const ticketForm = (f: { type: TicketKind; subject: string; message: string; reply_email: string }): TicketForm => ({
  type: f.type,
  subject: f.subject.trim(),
  message: f.message.trim(),
  reply_email: f.reply_email.trim() || null,
});

export const KENNUNG_WARNING = "Die Kennung dieses Ergebnisses ist personenbezogen und sollte nicht gesendet werden.";

/**
 * Whether a result's `kennung` appears in any of `texts` (case-insensitive, trimmed). The generated
 * default names no one and never counts. Checked on this device only; the Kennung is never sent.
 */
export function mentionsKennung(kennung: string | null | undefined, texts: (string | null | undefined)[]): boolean {
  const k = kennung?.trim() ?? "";
  if (!k || isDefaultSubjectId(k)) return false;
  const needle = k.toLocaleLowerCase("de");
  return texts.some((t) => t?.toLocaleLowerCase("de").includes(needle));
}

/** Installed questionnaires to pick from, plus `extra` (e.g. a saved result's) when it is not installed; by title. */
export function choices(entries: DefinitionEntry[], extra: QRef | null): QRef[] {
  const list = entries.flatMap((e) => qrefOf(e) ?? []);
  if (extra && !list.some((q) => q.id === extra.id)) list.push(extra);
  return list.sort((a, b) => a.title.localeCompare(b.title, "de"));
}

/** One message of a ticket's thread: the ticket's own text first, then the replies. */
export interface ThreadEntry { key: string; mine: boolean; who: string; created_at: string; message: string }

export const thread = (t: TicketSummary): ThreadEntry[] => [
  { key: "ticket", mine: true, who: "Sie", created_at: t.created_at, message: t.message },
  ...t.replies.map((r) => ({ key: `r${r.id}`, mine: r.author === "practice", who: r.author === "practice" ? "Sie" : "Support", created_at: r.created_at, message: r.message })),
];

/** Per ticket id, the highest admin reply id the user has opened. */
export type Seen = Record<string, number>;

const lastAdminReply = (t: TicketSummary) => Math.max(0, ...t.replies.filter((r) => r.author === "admin").map((r) => r.id));

/** Whether `t` has an admin reply the user has not opened yet. */
export const unread = (t: TicketSummary, seen: Seen) => lastAdminReply(t) > (seen[t.id] ?? 0);

/** How many admin replies across `tickets` the user has not opened yet. */
export const unreadReplies = (tickets: TicketSummary[], seen: Seen) =>
  tickets.reduce((n, t) => n + t.replies.filter((r) => r.author === "admin" && r.id > (seen[t.id] ?? 0)).length, 0);

/** `seen` with every admin reply of `t` marked as read. */
export const markSeen = (seen: Seen, t: TicketSummary): Seen => ({ ...seen, [t.id]: Math.max(seen[t.id] ?? 0, lastAdminReply(t)) });

export function parseSeen(raw: string | null): Seen {
  let stored: unknown;
  try {
    stored = JSON.parse(raw ?? "{}");
  } catch {
    return {};
  }
  if (!stored || typeof stored !== "object" || Array.isArray(stored)) return {};
  return Object.fromEntries(Object.entries(stored).filter(([k, v]) => /^\d+$/.test(k) && typeof v === "number" && Number.isInteger(v) && v >= 0));
}

// shortcut: one map for all servers (ticket ids are per server); key it by server URL if practices switch servers.
const SEEN = "kreuzchen.ticketsSeen";

/** Read state of admin replies, kept on this device only. */
export const ticketsSeen = {
  load(): Seen {
    try {
      return parseSeen(localStorage.getItem(SEEN));
    } catch {
      return {};
    }
  },
  save(seen: Seen) {
    try {
      localStorage.setItem(SEEN, JSON.stringify(seen));
    } catch {
      // Storage unavailable: markers come back after a restart.
    }
  },
};

// Same limits as the server (kreuzchen_engine::attachment).
export const MAX_FILE = 25 * 1024 * 1024;
export const MAX_FILES = 10;
export const MAX_TOTAL = 100 * 1024 * 1024;
export const FILE_TYPES = ["pdf", "jpg", "jpeg", "png", "heic", "heif"];

/** `340 KB`, `2,5 MB`, `12 MB`. */
export function formatSize(bytes: number) {
  if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))} KB`;
  const mb = bytes / (1024 * 1024);
  return `${mb < 10 ? mb.toFixed(1).replace(".", ",") : Math.round(mb)} MB`;
}

/** A file picked for the next ticket, with its upload state. */
export interface PendingFile extends FileCheck {
  /** Bytes sent so far in the current attempt. */
  sent: number;
  /** Upload id once on the server; a retry skips it. */
  upload: string | null;
  uploadError: string | null;
}

/** `files` plus the newly checked ones; a path already in the list is not added twice. */
export const addFiles = (files: PendingFile[], checks: FileCheck[]): PendingFile[] => [
  ...files,
  ...checks.filter((c, i) => !files.some((f) => f.path === c.path) && checks.findIndex((x) => x.path === c.path) === i).map((c) => ({ ...c, sent: 0, upload: null, uploadError: null })),
];

export const totalSize = (files: PendingFile[]) => files.reduce((n, f) => n + f.size, 0);

/** What keeps the list from being sent as a whole (count or total size); per-file problems are on the files. */
export function listProblem(files: PendingFile[]): string | null {
  if (files.length > MAX_FILES) return `Höchstens ${MAX_FILES} Dateien je Anfrage – bitte ${files.length - MAX_FILES} entfernen.`;
  if (totalSize(files) > MAX_TOTAL) return `Zusammen höchstens ${formatSize(MAX_TOTAL)} – bitte Dateien entfernen.`;
  return null;
}

export const sendable = (files: PendingFile[]) => listProblem(files) === null && files.every((f) => !f.error);

/** Share of all bytes on the server, 0–1. */
export function overallProgress(files: PendingFile[]) {
  const total = totalSize(files);
  return total ? files.reduce((n, f) => n + (f.upload ? f.size : Math.min(f.sent, f.size)), 0) / total : 1;
}

/**
 * Uploads every file not yet on the server, one at a time, then creates the ticket with all of
 * them. A failed file keeps its error and stops the ticket; the others stay uploaded so a retry
 * sends only what is missing. A failed ticket keeps the uploads (e.g. after a 429), unless the
 * server reports one of them gone (`attachments[i]: … nicht gefunden oder abgelaufen`): then all
 * are uploaded again, as an evicted upload rarely goes alone. `files` is mutated so the UI can
 * follow along.
 */
export async function sendWithFiles(
  files: PendingFile[],
  upload: (path: string, onProgress: (sent: number) => void) => Promise<Uploaded>,
  send: (ids: string[]) => Promise<number>,
): Promise<number | null> {
  let failed = false;
  for (const f of files) {
    if (f.upload) continue;
    f.uploadError = null;
    f.sent = 0;
    try {
      f.upload = (await upload(f.path, (n) => (f.sent = n))).id;
      f.sent = f.size;
    } catch (e) {
      f.uploadError = String(e);
      f.sent = 0;
      failed = true;
    }
  }
  if (failed) return null;
  try {
    return await send(files.map((f) => f.upload as string));
  } catch (e) {
    if (String(e).includes("attachments[")) {
      for (const f of files) {
        f.upload = null;
        f.sent = 0;
      }
    }
    throw e;
  }
}
