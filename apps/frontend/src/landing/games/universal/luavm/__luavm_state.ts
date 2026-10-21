import type { settings_snapshot } from "../../../../lib/settings/__store";
import type { luavm_output, luavm_run, luavm_state } from "./__luavm_types";

const __output_lines = 256;

export const __empty_state: luavm_state = {

  activeRunId: null,
  activeRunIds: [],
  queued: 0,
  running: 0,
  runs: [],
  updatedAtMs: 0

};

/**begin select luavm */
export function select_luavm(snapshot: settings_snapshot) {

  const app = snapshot.state;

  return app
    ? {
        connection: app.connection,
        profile_status: app.profile_status,
        selected_game: app.selected_game,
        target_generation: app.target_generation,
        target_pid: app.target_pid
      }
    : null;

}

function merge_existing(current: luavm_run, incoming: luavm_run, output_limit: number) {

  const stage    = (run: luavm_run) => (run.status === "queued" ? 0 : run.status === "running" ? 1 : 2);
  const latest   = stage(incoming) >= stage(current) ? incoming : current;
  const sequence = Math.max(current.output.at(-1)?.sequence ?? 0, incoming.output.at(-1)?.sequence ?? 0);
  const dropped  = Math.max(current.outputDropped, incoming.outputDropped, sequence - output_limit);
  const output   = new Map(current.output.filter((line) => line.sequence > dropped).map((line) => [line.sequence, line]));
  for (const line of incoming.output) {
    if (line.sequence > dropped) output.set(line.sequence, line);
  }

  return {
    ...latest,
    cancelRequested: current.cancelRequested || incoming.cancelRequested,
    output: [...output.values()].sort((left, right) => left.sequence - right.sequence),
    outputDropped: dropped
  };

}

function run_state(state: luavm_state, runs: luavm_run[], updated_at_ms: number) {

  const active = runs.filter((run) => run.status === "running").map((run) => run.id);

  return {
    ...state,
    activeRunId: active.at(-1) ?? null,
    activeRunIds: active,
    queued: runs.filter((run) => run.status === "queued").length,
    running: active.length,
    runs,
    updatedAtMs: Math.max(state.updatedAtMs, updated_at_ms)
  };

}

/**begin merge state */
export function merge_state(current: luavm_state | null, incoming: luavm_state, output_limit = __output_lines) {

  if (!current) return incoming;
  const runs = incoming.runs.map((run) => {

    const previous = current.runs.find((item) => item.id === run.id);

    return previous ? merge_existing(previous, run, output_limit) : run;

  });

  return run_state(incoming, runs, current.updatedAtMs);

}

/**begin merge run */
export function merge_run(current: luavm_state | null, run: luavm_run, output_limit = __output_lines) {

  const state = current ?? __empty_state;
  const found = state.runs.some((item) => item.id === run.id);
  const runs  = found
    ? state.runs.map((item) => (item.id === run.id ? merge_existing(item, run, output_limit) : item))
    : [...state.runs, run];

  return run_state(state, runs, run.finishedAtMs ?? run.startedAtMs ?? run.submittedAtMs);

}

/**begin append output */
export function append_output(current: luavm_state | null, output: luavm_output, output_limit = __output_lines) {

  if (!current) return current;
  let changed = false;
  const runs = current.runs.map((run) => {

    if (
      run.id !== output.runId ||
      output.sequence <= run.outputDropped ||
      run.output.some((item) => item.sequence === output.sequence)
    )
      return run;

    const latest  = Math.max(output.sequence, run.output.at(-1)?.sequence ?? 0);
    const dropped = Math.max(run.outputDropped, latest - output_limit);
    if (output.sequence <= dropped) return run;

    const lines = run.output.filter((item) => item.sequence > dropped);
    const index = lines.findIndex((item) => item.sequence > output.sequence);
    if (index < 0) lines.push(output);
    else lines.splice(index, 0, output);
    changed = true;

    return { ...run, output: lines, outputDropped: dropped };

  });

  return changed ? { ...current, runs, updatedAtMs: Math.max(current.updatedAtMs, output.timestampMs) } : current;

}
