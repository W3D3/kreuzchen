import { Channel, invoke } from "@tauri-apps/api/core";
import type { ConnectionInfo, Definition, DefinitionEntry, Draft, DraftSummary, Graded, InstallOutcome, Input, Opened, OpenedDefinition, OpenedResult, Progress, QRef, Report, RowsResult, SavedRecord, SavedSummary, Summary, TicketForm, TicketSummary, FileCheck, Uploaded } from "./types";

export const listDefinitions = () => invoke<DefinitionEntry[]>("list_definitions");
export const getDefinition = (file: string, locked: boolean) => invoke<OpenedDefinition>("get_definition", { file, locked });
export const grade = (file: string, locked: boolean, hash: string, input: Input) => invoke<Graded>("grade", { file, locked, hash, input });
export const dataDir = () => invoke<string>("data_dir");
export const openDefinitionsFolder = () => invoke<void>("open_definitions_folder");
/** Overwrites `name` when given (the entry was saved before), then deletes `draft`, the entry's autosaved draft. */
export const saveResult = (record: SavedRecord, name: string | null, draft: string | null) => invoke<string>("save_result", { record, name, draft });
export const listResults = () => invoke<SavedSummary[]>("list_results");
export const openResult = (name: string) => invoke<OpenedResult>("open_result", { name });
export const deleteResult = (name: string) => invoke<void>("delete_result", { name });
export const saveDraft = (name: string | null, draft: Draft) => invoke<string>("save_draft", { name, draft });
export const listDrafts = () => invoke<DraftSummary[]>("list_drafts");
export const openDraft = (name: string) => invoke<Opened<Draft>>("open_draft", { name });
export const deleteDraft = (name: string) => invoke<void>("delete_draft", { name });
export const exportResult = (name: string, dest: string) => invoke<void>("export_result", { name, dest });
export const exportPdf = (report: Report, dest: string) => invoke<void>("export_pdf", { report, dest });
/** Writes the report to the app's PDF temp folder and opens it in the system viewer. */
export const openPdf = (report: Report, name: string) => invoke<void>("open_pdf", { report, name });
export const importResult = (src: string) => invoke<string>("import_result", { src });
export const validateDefinition = (yaml: string) => invoke<Summary>("validate_definition", { yaml });
export const definitionToYaml = (def: Definition) => invoke<string>("definition_to_yaml", { def });
export const yamlToDefinition = (yaml: string) => invoke<Definition>("yaml_to_definition", { yaml });
export const gradeDraft = (yaml: string, input: Input) => invoke<Graded>("grade_draft", { yaml, input });
export const readDefinitionSource = (file: string, locked: boolean) => invoke<string>("read_definition_source", { file, locked });
/** `idChangeConfirmed` must be set when the id differs from the one in the saved file. */
export const saveDefinition = (file: string, locked: boolean, yaml: string, expectedHash: string | null, idChangeConfirmed: boolean) =>
  invoke<string>("save_definition", { file, locked, yaml, expectedHash, idChangeConfirmed });
export const deleteDefinition = (file: string, locked: boolean) => invoke<void>("delete_definition", { file, locked });
export const duplicateDefinition = (file: string, locked: boolean) => invoke<string>("duplicate_definition", { file, locked });
export const registryConnection = () => invoke<ConnectionInfo | null>("registry_connection");
export const registryConnect = (url: string, user: string, key: string) => invoke<void>("registry_connect", { url, user, key });
export const registryDisconnect = () => invoke<void>("registry_disconnect");
export const registryRows = () => invoke<RowsResult>("registry_rows");
export function registryInstall(id: string, replaceLocal: boolean, onProgress: (p: Progress) => void) {
  const ch = new Channel<Progress>();
  ch.onmessage = onProgress;
  return invoke<InstallOutcome>("registry_install", { id, replaceLocal, onProgress: ch });
}
export const registryRemove = (file: string) => invoke<void>("registry_remove", { file });
/** Files the 0.4 upgrade on this start could not convert (left as they were), and the data folder holding the backup. */
export const migrationProblems = () => invoke<{ problems: string[]; folder: string }>("migration_problems");
export const sendTicket = (form: TicketForm, questionnaire: QRef | null, attachments: string[]) => invoke<number>("send_ticket", { form, questionnaire, attachments });
export const inspectAttachments = (paths: string[]) => invoke<FileCheck[]>("inspect_attachments", { paths });
export function uploadAttachment(path: string, onProgress: (sent: number) => void) {
  const ch = new Channel<number>();
  ch.onmessage = onProgress;
  return invoke<Uploaded>("upload_attachment", { path, onProgress: ch });
}
export const downloadAttachment = (ticket: number, n: number, dest: string) => invoke<void>("download_attachment", { ticket, n, dest });
export const listTickets = () => invoke<TicketSummary[]>("list_tickets");
export const replyTicket = (id: number, message: string) => invoke<TicketSummary>("reply_ticket", { id, message });
