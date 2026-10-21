import { __workspace_source } from "../../../scripting/__lua_workspace";
import type { draft } from "./__luavm_types";
import { create_source_journal, plain_record, replay_source } from "../../../scripting/__source_journal";
import type { source_compact } from "../../../scripting/__source_compact";
import type { source_edit, source_edit_info } from "../../../scripting/__source_stats";
import type { source_json } from "../../../scripting/__source_json";

const __starter_source = `local players = game:GetService("Players")

print("executor", identifyexecutor())
print("players", #players:GetPlayers())`;

export const __draft_key       = "a7omic.external_luavm.draft.v1";
export const __timeout_options = ["Persistent", "5 seconds", "15 seconds", "60 seconds"] as const;
const __edit_key               = `${__draft_key}.edit.`;

function read_revision(raw: string | null) {

  return raw?.match(/^\{"revision":"([a-f0-9]{32})",/)?.[1] ?? null;

}

function new_revision() {

  return Array.from(crypto.getRandomValues(new Uint8Array(16)), (byte) => byte.toString(16).padStart(2, "0")).join("");

}

/**begin load_draft */
export function load_draft(workspace = false): draft {

  return open_draft(workspace).draft;

}

/**begin open_draft */
export function open_draft(workspace = false, compact?: source_compact) {

  const fallback = {

    name: workspace ? "tab1" : "main",
    source: workspace ? __workspace_source : __starter_source,
    timeout: "15 seconds"

  };

  let current: draft          = fallback;
  let revision: string | null = null;
  let base_raw: string | null = null;
  let blocked                 = false;
  let base_source             = current.source;

  try {
    for (let attempt = 0; attempt < 2; attempt += 1) {
      base_raw = window.localStorage.getItem(__draft_key);
      revision = read_revision(base_raw);
      const value = JSON.parse(base_raw ?? "null") as Partial<draft> | null;

      if (
        revision &&
        (typeof value?.name !== "string" ||
          typeof value.source !== "string" ||
          !__timeout_options.includes(value.timeout as (typeof __timeout_options)[number]))
      )
        throw new Error("invalid draft snapshot");
      current = {
        name: typeof value?.name === "string" ? value.name : fallback.name,
        source: typeof value?.source === "string" ? value.source : fallback.source,
        timeout: __timeout_options.includes(value?.timeout as (typeof __timeout_options)[number])
          ? value!.timeout!
          : fallback.timeout
      };
      base_source = current.source;
      if (!revision) break;
      const raw_edit = window.localStorage.getItem(`${__edit_key}${revision}`);

      if (raw_edit !== null) {
        const edit = JSON.parse(raw_edit);

        if (edit?.revision !== revision) throw new Error("invalid draft edit");
        current = { ...current, source: replay_source(current.source, edit) };
      }
      if (window.localStorage.getItem(__draft_key) === base_raw) break;
      if (attempt === 1) throw new Error("draft changed while loading");
    }
  } catch {
    blocked = revision !== null;
  }
  const initial = current;
  let journal   = create_source_journal(base_source);
  let ticket    = 0;

  function save(
    next: draft,
    encoded?: source_json,
    change?: {
      before: string;
      changes: readonly source_edit[];
      info: source_edit_info;
    }
  ) {

    if (blocked) throw new Error("draft edit recovery required");
    const saved = window.localStorage.getItem(__draft_key);
    const plain = plain_record(next, ["name", "source", "timeout"]);
    const same  = plain && plain_record(current, ["name", "source", "timeout"]);

    if (
      same &&
      next.name === current.name &&
      next.source === current.source &&
      next.timeout === current.timeout &&
      saved === base_raw &&
      ticket
    )
      return;
    const range =
      change &&
      compact?.available() &&
      revision &&
      saved === base_raw &&
      same &&
      current.name === next.name &&
      current.timeout === next.timeout &&
      current.source === change.before
        ? journal.edit(change.before, next.source, change.changes, change.info)
        : undefined;

    if (range && revision && base_raw) {
      const old      = revision;
      const base     = base_raw;
      const raw_edit = `{"revision":${JSON.stringify(old)},${range.encoded.slice(1)}`;

      try {
        window.localStorage.setItem(`${__edit_key}${old}`, raw_edit);
        if (window.localStorage.getItem(__draft_key) === base) {
          current = next;
          ticket += 1;
          range.accept();
          compact!.invalidate("draft");
          if (range.compact) {
            const expected = ticket;

            compact!.request("draft", old, new_revision(), base, raw_edit, (raw, fresh) => {

              if (ticket !== expected || revision !== old) return;
              try {
                if (
                  window.localStorage.getItem(__draft_key) !== base ||
                  window.localStorage.getItem(`${__edit_key}${old}`) !== raw_edit
                )
                  return;
                window.localStorage.setItem(__draft_key, raw);
                revision = fresh;
                base_raw = raw;
                journal = create_source_journal(next.source);
                try {
                  window.localStorage.removeItem(`${__edit_key}${old}`);
                } catch {
                  /* unreachable old journal */
                }
              } catch {
                /* the current range journal is already durable */
              }

            });
          }
          return;
        }
      } catch (error) {
        if (!(error instanceof DOMException) || error.name !== "QuotaExceededError") throw error;
      }
    }
    const previous = revision;
    const fresh    = (change || revision) && plain ? new_revision() : null;
    const body     =
      plain && encoded?.source === next.source
        ? `{"name":${JSON.stringify(next.name)},"source":${encoded.encoded},"timeout":${JSON.stringify(next.timeout)}}`
        : JSON.stringify(next);
    const raw      = fresh ? `{"revision":${JSON.stringify(fresh)},${body.slice(1)}` : body;

    window.localStorage.setItem(__draft_key, raw);
    current = next;
    revision = fresh;
    base_raw = raw;
    journal = create_source_journal(plain ? next.source : "");
    ticket += 1;
    compact?.invalidate("draft");
    for (const old of new Set([previous, read_revision(saved)])) {
      if (!old || old === fresh) continue;
      try {
        window.localStorage.removeItem(`${__edit_key}${old}`);
      } catch {
        /* unreachable old journal */
      }
    }

  }

  function edit(
    name: string,
    timeout: string,
    before: string,
    source: string,
    changes: readonly source_edit[],
    info: source_edit_info
  ) {

    if (
      !plain_record(current, ["name", "source", "timeout"]) ||
      current.name !== name ||
      current.timeout !== timeout ||
      current.source !== before
    )
      return false;
    save({ name, source, timeout }, undefined, { before, changes, info });

    return true;

  }

  function save_effect(next: draft, encoded: source_json | undefined, expected: number) {

    if (expected !== ticket) return;
    save(next, encoded);

  }

  return { draft: initial, error: blocked, save, edit, save_effect, stamp: () => ticket };

}

/**begin timeout_value */
export function timeout_value(value: string) {

  if (value === "5 seconds") return 5_000;
  if (value === "15 seconds") return 15_000;
  if (value === "60 seconds") return 60_000;

  return null;

}
