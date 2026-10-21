import type { source_json } from "./__source_json";
import { create_source_journal, plain_record, replay_source } from "./__source_journal";
import type { source_compact } from "./__source_compact";
import type { source_edit, source_edit_info } from "./__source_stats";

export type workspace_file    = { id: string; name: string; source: string };
export type workspace_session = { active: string; tabs: workspace_file[]; closed: workspace_file[] };

const __session_key = "a7omic.luavm.workspace.session.v1";
const __edit_key    = `${__session_key}.edit.`;
const __source_max  = 256 * 1_024;

function valid_buffer(value: unknown): value is workspace_file {

  if (!value || typeof value !== "object") return false;
  const file = value as Partial<workspace_file>;

  return typeof file.id === "string" && typeof file.name === "string" && typeof file.source === "string";

}

/**begin valid_file */
export function valid_file(value: unknown): value is workspace_file {

  return valid_buffer(value) && value.source.length <= __source_max;

}

function read_revision(raw: string | null) {

  return raw?.match(/^\{"revision":"([a-f0-9]{32})",/)?.[1] ?? null;

}

function new_revision() {

  return Array.from(crypto.getRandomValues(new Uint8Array(16)), (byte) => byte.toString(16).padStart(2, "0")).join("");

}

/**begin open_session */
export function open_session(fallback: workspace_file, compact?: source_compact) {

  const initial: workspace_session = { active: fallback.id, tabs: [fallback], closed: [] };
  let base                         = initial;
  let revision: string | null      = null;
  let blocked                      = false;
  let session                      = base;
  let base_raw: string | null      = null;
  const cache                      = new Map<workspace_file, string>();

  try {
    for (let attempt = 0; attempt < 2; attempt += 1) {
      base = initial;
      session = initial;
      const raw = window.localStorage.getItem(__session_key);
      base_raw = raw;
      revision = read_revision(raw);
      const value = JSON.parse(raw ?? "null") as Partial<workspace_session> | null;
      const valid = revision ? valid_buffer : valid_file;
      const tabs  = Array.isArray(value?.tabs) ? value.tabs.filter(valid).slice(0, 24) : [];

      if (tabs.length) {
        base = {
          active: tabs.some((file) => file.id === value?.active) ? value!.active! : tabs[0]!.id,
          tabs,
          closed: Array.isArray(value?.closed) ? value.closed.filter(valid).slice(-10) : []
        };
        session = base;
      }
      if (revision && !tabs.length) throw new Error("invalid workspace snapshot");
      if (revision) {
        const raw_edit = window.localStorage.getItem(`${__edit_key}${revision}`);

        if (raw_edit !== null) {
          const edit = JSON.parse(raw_edit) as {
            revision?: unknown;
            file?: unknown;
            format?: unknown;
            file_id?: unknown;
          } | null;
          if (edit?.format !== undefined && edit.format !== 2) throw new Error("unknown workspace edit format");
          if (edit?.format === 2 && edit.file_id !== base.active) throw new Error("invalid workspace edit identity");
          const original = base.tabs.find((file) => file.id === base.active)!;
          const file     = edit?.format === 2 ? { ...original, source: replay_source(original.source, edit) } : edit?.file;

          if (
            edit?.revision !== revision ||
            !valid_buffer(file) ||
            file.id !== base.active ||
            base.tabs.filter((file) => file.id === base.active).length !== 1
          )
            throw new Error("invalid workspace edit");
          session = { ...base, tabs: base.tabs.map((item) => (item.id === base.active ? file : item)) };
        }
        if (read_revision(window.localStorage.getItem(__session_key)) !== revision) {
          if (attempt === 0) continue;
          throw new Error("workspace changed while loading");
        }
      }
      break;
    }
  } catch {
    // keep damaged journal bytes instead of silently replacing a newer draft.
    blocked = revision !== null;
  }
  let last_file = session.tabs.find((file) => file.id === session.active)!;
  let latest    = session;
  let journal   = create_source_journal(base.tabs.find((file) => file.id === base.active)!.source);
  let ticket    = 0;

  function encode_file(file: workspace_file, encoded?: source_json) {

    const saved = cache.get(file);
    if (saved !== undefined) return saved;
    const keys  = Object.keys(file);
    const value =
      plain_record(file, ["id", "name", "source"]) &&
      encoded?.source === file.source &&
      keys.length === 3 &&
      keys[0] === "id" &&
      keys[1] === "name" &&
      keys[2] === "source"
        ? `{"id":${JSON.stringify(file.id)},"name":${JSON.stringify(file.name)},"source":${encoded.encoded}}`
        : JSON.stringify(file);

    cache.set(file, value);
    return value;

  }

  function save(
    next: workspace_session,
    encoded?: source_json,
    change?: { before: string; changes: readonly source_edit[]; info: source_edit_info }
  ) {

    if (blocked) throw new Error("workspace edit recovery required");
    const live = new Set([...next.tabs, ...next.closed]);

    for (const file of cache.keys()) {
      if (!live.has(file)) cache.delete(file);
    }
    const active_index     = next.tabs.findIndex((file) => file.id === next.active);
    const file             = next.tabs[active_index];
    const patch            =
      file &&
      next.active === base.active &&
      next.tabs.length === base.tabs.length &&
      next.tabs.every((item, index) => index === active_index || item === base.tabs[index]) &&
      next.closed.length === base.closed.length &&
      next.closed.every((item, index) => item === base.closed[index]) &&
      next.tabs.filter((item) => item.id === next.active).length === 1;
    const current_raw      = window.localStorage.getItem(__session_key);
    const current_revision = read_revision(current_raw);

    if (revision && current_revision === revision && current_raw === base_raw && patch) {
      if (file === last_file) return;
      if (
        plain_record(file, ["id", "name", "source"]) &&
        plain_record(last_file, ["id", "name", "source"]) &&
        file.id === last_file.id &&
        file.name === last_file.name &&
        file.source === last_file.source
      ) {
        last_file = file;
        latest = next;
        return;
      }
      const range =
        change &&
        compact?.available() &&
        plain_record(file, ["id", "name", "source"]) &&
        plain_record(last_file, ["id", "name", "source"]) &&
        file.name === last_file.name &&
        file.id === last_file.id &&
        change.info.document_id === file.id &&
        change.before === last_file.source
          ? journal.edit(change.before, file.source, change.changes, change.info)
          : undefined;

      if (!change || range)
        try {
          const raw_edit = range
            ? `{"revision":${JSON.stringify(revision)},"file_id":${JSON.stringify(file.id)},${range.encoded.slice(1)}`
            : `{"revision":${JSON.stringify(revision)},"file":${encode_file(file, encoded)}}`;

          window.localStorage.setItem(`${__edit_key}${revision}`, raw_edit);
          // another window can publish a new base between the read and write.
          if (window.localStorage.getItem(__session_key) === base_raw) {
            last_file = file;
            latest = next;
            ticket += 1;
            compact?.invalidate("workspace");
            if (range) range.accept();
            if (range?.compact && base_raw) {
              const expected = ticket;
              const old      = revision;
              const saved    = base_raw;

              compact!.request("workspace", old, new_revision(), saved, raw_edit, (raw, fresh) => {

                if (ticket !== expected || revision !== old) return;
                try {
                  if (
                    window.localStorage.getItem(__session_key) !== saved ||
                    window.localStorage.getItem(`${__edit_key}${old}`) !== raw_edit
                  )
                    return;
                  window.localStorage.setItem(__session_key, raw);
                  revision = fresh;
                  base = next;
                  base_raw = raw;
                  journal = create_source_journal(file.source);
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
          // a full replacement can still fit when an extra journal cannot.
        }
    }
    const previous = revision;
    const fresh    = new_revision();
    const tabs     = next.tabs.map((file) => encode_file(file, encoded)).join(",");
    const closed   = next.closed.map((file) => encode_file(file, encoded)).join(",");

    const raw = `{"revision":${JSON.stringify(fresh)},"tabs":[${tabs}],"active":${JSON.stringify(next.active)},"closed":[${closed}]}`;

    window.localStorage.setItem(__session_key, raw);
    revision = fresh;
    base = next;
    base_raw = raw;
    last_file = file!;
    latest = next;
    journal = create_source_journal(file?.source ?? "");
    ticket += 1;
    compact?.invalidate("workspace");

    // old revisions can never become current again; cleanup follows commit.
    for (const old of new Set([previous, current_revision])) {
      if (!old || old === fresh) continue;
      try {
        window.localStorage.removeItem(`${__edit_key}${old}`);
      } catch {
        // an unreachable journal is harmless if cleanup is denied.
      }
    }

  }

  function edit(name: string, before: string, source: string, changes: readonly source_edit[], info: source_edit_info) {

    const file = latest.tabs.find((item) => item.id === latest.active);

    if (
      !file ||
      !plain_record(file, ["id", "name", "source"]) ||
      file.id !== info.document_id ||
      file.name !== name ||
      file.source !== before
    )
      return false;
    const next_file = { ...file, source };

    save({ ...latest, tabs: latest.tabs.map((item) => (item === file ? next_file : item)) }, undefined, {
      before,
      changes,
      info
    });

    return true;

  }

  function save_effect(next: workspace_session, encoded: source_json | undefined, expected: number) {

    if (expected !== ticket) return;
    save(next, encoded);

  }

  return { session, error: blocked, save, edit, save_effect, stamp: () => ticket };

}
