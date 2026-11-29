import { listTickets, registryConnection } from "./api";
import { ticketsSeen, unreadReplies } from "./support";

/** Admin replies the user has not opened yet, for the badge on the Support tab. */
export const inbox = $state({ unread: 0 });

const GAP_MS = 60_000;
let last = 0;

/** Re-counts from the server; on focus at most once a minute. Without a connection the count is 0. */
export async function refreshInbox(throttle = false) {
  if (throttle && Date.now() - last < GAP_MS) return;
  last = Date.now();
  try {
    inbox.unread = (await registryConnection()) ? unreadReplies(await listTickets(), ticketsSeen.load()) : 0;
  } catch {
    // Server unreachable: keep the last count, the Support screen shows the error.
  }
}

/** Counts once now and again when the window regains focus. */
export function installInbox() {
  refreshInbox();
  window.addEventListener("focus", () => refreshInbox(true));
}
