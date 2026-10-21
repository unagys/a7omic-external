import type { settings_snapshot } from "./__store";

/**begin select security */
export function select_security(snapshot: settings_snapshot) {

  return snapshot.state?.settings.application?.security;

}

/**begin redact diagnostics */
export function redact_diagnostics(value: unknown): unknown {

  if (Array.isArray(value)) return value.map(redact_diagnostics);
  if (!value || typeof value !== "object") return value;

  return Object.fromEntries(
    Object.entries(value).map(([key, child]) => [
      key,
      /(?:name|username|user_id|player_id|avatar|address|pid|place_id|universe_id|server_id|job_id|session_id|device_id|license|token|secret|state_epoch|file|path|error)/i.test(
        key
      )
        ? null
        : redact_diagnostics(child)
    ])
  );

}
