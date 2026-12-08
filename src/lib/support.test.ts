import { describe, expect, it, vi } from "vitest";
import { replyTicket, sendTicket, uploadAttachment } from "./api";
import { defaultSubjectId } from "./subject";
import { addFiles, choices, formatSize, kindLabel, listProblem, markSeen, MAX_FILE, MAX_FILES, mentionsKennung, overallProgress, parseSeen, type PendingFile, qrefOf, sendable, sendWithFiles, thread, ticketForm, unread, unreadReplies } from "./support";
import type { DefinitionEntry, FileCheck, TicketReply, TicketSummary } from "./types";

// Every argument the support screen hands to the backend, which builds the requests from nothing else.
const invoked = vi.hoisted(() => [] as [string, unknown][]);
vi.mock("@tauri-apps/api/core", () => ({
  invoke: async (cmd: string, args: unknown) => {
    invoked.push([cmd, args]);
    if (cmd === "upload_attachment") return { id: "u1", name: "vorlage.pdf", size: 1000, type: "application/pdf" };
    return cmd === "reply_ticket" ? { id: 1 } : 1;
  },
  Channel: class {
    onmessage = () => {};
  },
}));

const entry = (id: string, title: string, hash = "h"): DefinitionEntry => ({
  file: `${id}.yaml`, hash, locked: false, error: null, needs_app: null,
  summary: { id, title, version: "2", item_count: 3, scale_count: 1 },
});

describe("ticketForm", () => {
  it("keeps only the typed fields", () => {
    // Extra keys a caller might hold (answers, subject id) must not reach the payload.
    const typed = { type: "bug" as const, subject: " Summe ", message: " falsch \n", reply_email: "  ", input: { items: { 1: 3 } }, subject_id: "K-1" };
    const form = ticketForm(typed);
    expect(form).toEqual({ type: "bug", subject: "Summe", message: "falsch", reply_email: null });
    expect(JSON.stringify(form)).not.toMatch(/K-1|items|subject_id/);
  });
  it("keeps a given email", () => {
    expect(ticketForm({ type: "wish", subject: "s", message: "m", reply_email: " a@b.at " }).reply_email).toBe("a@b.at");
  });
});

describe("qrefOf / choices", () => {
  it("references only id, title, version, hash", () => {
    expect(qrefOf(entry("a", "A", "x"))).toEqual({ id: "a", title: "A", version: "2", hash: "x" });
    expect(qrefOf({ ...entry("a", "A"), summary: null })).toBeNull();
  });
  it("lists installed by title and adds a missing extra once", () => {
    const list = [entry("b", "Beta"), entry("a", "Alpha")];
    expect(choices(list, null).map((q) => q.id)).toEqual(["a", "b"]);
    expect(choices(list, { id: "a", title: "Alpha", version: "1", hash: "old" }).map((q) => q.id)).toEqual(["a", "b"]);
    expect(choices(list, { id: "z", title: "Zeta", version: "1", hash: "h" }).map((q) => q.id)).toEqual(["a", "b", "z"]);
  });
});

const reply = (id: number, author: TicketReply["author"]): TicketReply => ({ id, author, created_at: `2026-11-26T1${id}:00:00Z`, message: `m${id}` });
const tkt = (id: number, replies: TicketReply[]): TicketSummary => ({
  id, created_at: "2026-11-26T09:00:00Z", type: "bug", subject: "s", message: "Erste Nachricht", questionnaire: null, status: "open", replies, attachments: [],
});

describe("thread", () => {
  it("starts with the ticket's own message, then the replies in order", () => {
    const entries = thread(tkt(3, [reply(1, "admin"), reply(2, "practice")]));
    expect(entries.map((e) => [e.who, e.mine, e.message])).toEqual([["Sie", true, "Erste Nachricht"], ["Support", false, "m1"], ["Sie", true, "m2"]]);
    expect(new Set(entries.map((e) => e.key)).size).toBe(3);
  });
});

describe("unread marker", () => {
  it("marks admin replies until the ticket is opened", () => {
    const t = tkt(5, [reply(1, "admin")]);
    expect(unread(t, {})).toBe(true);
    const seen = markSeen({}, t);
    expect(unread(t, seen)).toBe(false);
    // A newer admin reply is new again; the user's own replies never are.
    expect(unread(tkt(5, [reply(1, "admin"), reply(2, "practice")]), seen)).toBe(false);
    expect(unread(tkt(5, [reply(1, "admin"), reply(2, "practice"), reply(3, "admin")]), seen)).toBe(true);
    expect(unread(tkt(6, [reply(1, "practice")]), {})).toBe(false);
    // Per ticket: seeing #5 says nothing about #7.
    expect(unread(tkt(7, [reply(1, "admin")]), seen)).toBe(true);
  });
  it("counts the unseen admin replies across tickets", () => {
    const tickets = [tkt(5, [reply(1, "admin"), reply(2, "practice"), reply(3, "admin")]), tkt(6, [reply(1, "admin")]), tkt(7, [reply(1, "practice")])];
    expect(unreadReplies(tickets, {})).toBe(3);
    // #5 opened after reply 1: only reply 3 there is new; #6 fully seen.
    expect(unreadReplies(tickets, { 5: 1, 6: 1 })).toBe(1);
    expect(unreadReplies(tickets, markSeen(markSeen({}, tickets[0]), tickets[1]))).toBe(0);
    expect(unreadReplies([], {})).toBe(0);
  });
  it("never lowers the stored state", () => {
    expect(markSeen({ 5: 4 }, tkt(5, [reply(1, "admin")]))).toEqual({ 5: 4 });
  });
  it("parses stored state defensively", () => {
    expect(parseSeen(JSON.stringify(markSeen({}, tkt(5, [reply(2, "admin")]))))).toEqual({ 5: 2 });
    for (const raw of [null, "", "kaputt", "[1]", "null", "3"]) expect(parseSeen(raw)).toEqual({});
    expect(parseSeen('{"5": 1, "x": 2, "6": "3", "7": -1}')).toEqual({ 5: 1 });
  });
});

const check = (path: string, size = 1000, error: string | null = null): FileCheck => ({ path, name: path.split("/").pop()!, size, type: error ? null : "application/pdf", error });

describe("attachment list", () => {
  it("adds checked files once per path", () => {
    const one = addFiles([], [check("/a.pdf"), check("/b.pdf"), check("/a.pdf")]);
    expect(one.map((f) => f.path)).toEqual(["/a.pdf", "/b.pdf"]);
    expect(one[0]).toMatchObject({ sent: 0, upload: null, uploadError: null });
    expect(addFiles(one, [check("/b.pdf"), check("/c.pdf")]).map((f) => f.path)).toEqual(["/a.pdf", "/b.pdf", "/c.pdf"]);
  });
  it("blocks sending on a bad file, too many files or too much in total", () => {
    expect(sendable(addFiles([], [check("/a.pdf")]))).toBe(true);
    expect(sendable(addFiles([], [check("/a.zip", 10, "Kein PDF, JPEG, PNG oder HEIC")]))).toBe(false);
    const eleven = addFiles([], Array.from({ length: MAX_FILES + 1 }, (_, i) => check(`/${i}.pdf`)));
    expect(listProblem(eleven)).toMatch(/Höchstens 10 Dateien.*1 entfernen/);
    expect(sendable(eleven)).toBe(false);
    const big = addFiles([], Array.from({ length: 5 }, (_, i) => check(`/${i}.pdf`, MAX_FILE)));
    expect(listProblem(big)).toMatch(/100 MB/);
    expect(listProblem(big.slice(0, 4))).toBeNull();
  });
  it("formats sizes in German", () => {
    expect([formatSize(300), formatSize(340 * 1024), formatSize(2.5 * 1024 * 1024), formatSize(12.4 * 1024 * 1024)]).toEqual(["1 KB", "340 KB", "2,5 MB", "12 MB"]);
  });
  it("labels questionnaire requests", () => {
    expect(kindLabel("questionnaire_request")).toBe("Fragebogen-Anfrage");
  });
});

describe("sendWithFiles", () => {
  const files = () => addFiles([], [check("/a.pdf", 100), check("/b.jpg", 300)]);

  it("uploads each file with progress, then sends all ids in order", async () => {
    const list = files();
    const seen: number[] = [];
    const upload = async (path: string, progress: (n: number) => void) => {
      progress(50);
      seen.push(overallProgress(list));
      return { id: `id-${path}`, name: "", size: 0, type: "" };
    };
    const ids: string[][] = [];
    const n = await sendWithFiles(list, upload, async (x) => (ids.push(x), 7));
    expect(n).toBe(7);
    expect(ids).toEqual([["id-/a.pdf", "id-/b.jpg"]]);
    expect(seen).toEqual([50 / 400, (100 + 50) / 400]);
    expect(overallProgress(list)).toBe(1);
  });

  it("keeps per-file errors, sends no ticket, and retries only the failed file", async () => {
    const list = files();
    const uploaded: string[] = [];
    let fail = true;
    const upload = async (path: string) => {
      if (path === "/b.jpg" && fail) throw "Dateityp nicht erlaubt";
      uploaded.push(path);
      return { id: `id-${path}`, name: "", size: 0, type: "" };
    };
    const send = vi.fn(async () => 1);
    expect(await sendWithFiles(list, upload, send)).toBeNull();
    expect(send).not.toHaveBeenCalled();
    expect(list.map((f) => [f.upload, f.uploadError])).toEqual([["id-/a.pdf", null], [null, "Dateityp nicht erlaubt"]]);
    fail = false;
    expect(await sendWithFiles(list, upload, send)).toBe(1);
    expect(uploaded).toEqual(["/a.pdf", "/b.jpg"]);
    expect(list[1].uploadError).toBeNull();
  });

  it("keeps the uploads when the ticket fails for another reason, e.g. 429", async () => {
    const list: PendingFile[] = files();
    const uploaded: string[] = [];
    const upload = async (path: string) => (uploaded.push(path), { id: `id-${path}`, name: "", size: 0, type: "" });
    const err = "Zu viele Anfragen in kurzer Zeit – bitte später erneut senden.";
    await expect(sendWithFiles(list, upload, async () => { throw err; })).rejects.toBe(err);
    expect(list.map((f) => f.upload)).toEqual(["id-/a.pdf", "id-/b.jpg"]);
    const ids: string[][] = [];
    expect(await sendWithFiles(list, upload, async (x) => (ids.push(x), 3))).toBe(3);
    expect(uploaded).toEqual(["/a.pdf", "/b.jpg"]);
    expect(ids).toEqual([["id-/a.pdf", "id-/b.jpg"]]);
  });

  it("uploads again when the server reports an upload gone", async () => {
    const list: PendingFile[] = files();
    const upload = async (path: string) => ({ id: `id-${path}`, name: "", size: 0, type: "" });
    const err = "Der Bibliotheksserver hat die Anfrage abgelehnt: attachments[1]: Datei nicht gefunden oder abgelaufen – bitte erneut senden";
    await expect(sendWithFiles(list, upload, async () => { throw err; })).rejects.toBe(err);
    expect(list.every((f) => f.upload === null && f.sent === 0)).toBe(true);
  });

  it("sends a ticket without files as before", async () => {
    expect(await sendWithFiles([], async () => { throw "never"; }, async (ids) => ids.length)).toBe(0);
  });
});

describe("Kennung", () => {
  const kennung = "Max Muster";

  it("reaches no request: tickets, uploads, questionnaire requests and replies", async () => {
    invoked.length = 0;
    // The screen's state as typed, next to the result's Kennung it was opened with.
    const typed = { type: "questionnaire_request" as const, subject: "MBAS", message: "Bitte aufnehmen", reply_email: "", subject_id: kennung };
    const files = addFiles([], [check("/home/praxis/vorlage.pdf")]);
    const q = { id: "mbas", title: "MBAS", version: "1", hash: "h" };
    expect(await sendWithFiles(files, uploadAttachment, (ids) => sendTicket(ticketForm(typed), q, ids))).toBe(1);
    await sendTicket(ticketForm({ ...typed, type: "bug" }), q, []);
    await replyTicket(1, "Danke");
    expect(invoked.map(([cmd]) => cmd)).toEqual(["upload_attachment", "send_ticket", "send_ticket", "reply_ticket"]);
    expect(JSON.stringify(invoked)).not.toMatch(/Max Muster|subject_id/i);
  });

  it("is found in what is about to be sent, ignoring case and spaces", () => {
    expect(mentionsKennung(kennung, ["Frage zu max muster, Item 3"])).toBe(true);
    expect(mentionsKennung(`  ${kennung} `, ["", null, "Ergebnis von MAX MUSTER"])).toBe(true);
    expect(mentionsKennung(kennung, ["Max Muster – MBAS.pdf"])).toBe(true);
    expect(mentionsKennung(kennung, ["Summe stimmt nicht", null])).toBe(false);
  });

  it("is not warned about when it is the generated default or empty", () => {
    const anon = defaultSubjectId(new Date(2026, 11, 8, 9, 5));
    expect(mentionsKennung(anon, [`Ergebnis ${anon} ist falsch`])).toBe(false);
    expect(mentionsKennung("", ["irgendwas"])).toBe(false);
    expect(mentionsKennung(null, ["irgendwas"])).toBe(false);
    expect(mentionsKennung("   ", ["   "])).toBe(false);
  });
});
