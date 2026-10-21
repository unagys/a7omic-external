import { useState } from "react";

import { __settings_button as __Button } from "../../../../components/controls/settings/__controls";
import {
  __settings_card as __Card,
  __settings_group as __SettingsGroup,
  __settings_row as __Row
} from "../../../../components/layout/__settings_frame";
import { invoke_backend } from "../../../../lib/bridge/__bridge";
import type { parry_trace_status } from "../../../../lib/__runtime_performance";
export type { parry_trace_status } from "../../../../lib/__runtime_performance";

/**begin parry diagnostics */
export function __parry_trace({ status }: { status: parry_trace_status | undefined }) {

  const [busy, set_busy]       = useState(false);
  const [error, set_error]     = useState<string | null>(null);
  const [receipt, set_receipt] = useState<parry_trace_status>();
  const current                =
    receipt && (!status || (receipt.revision ?? 0) > (status.revision ?? 0)) ? receipt : (status ?? receipt);

  async function change_trace() {

    if (!current || busy) return;
    set_busy(true);
    set_error(null);

    try {
      set_receipt(await invoke_backend<parry_trace_status>("set_auto_parry_trace", { enabled: !current.enabled }));
    } catch (failure) {
      set_error(String(failure));
    } finally {
      set_busy(false);
    }

  }

  return (

    <__SettingsGroup label="Blade Ball diagnostics">
      <__Card>
        <__Row
          description = "Records decisions and input receipts locally. Player names are removed. Maximum file size: 256 MiB."
          label       = "Live diagnostics"
        >
          <__Button
            disabled = {busy || !current}
            label    = {busy ? "Applying…" : current?.enabled ? "Stop recording" : "Start recording"}
            on_click = {() => void change_trace()}
          />
        </__Row>
        <__Row label="Status">
          <span>{current ? (current.enabled ? "Recording" : "Stopped") : "Unavailable"}</span>
        </__Row>
        <__Row label="Records">
          <span>{current ? `${current.written} written / ${current.submitted} submitted` : "Unavailable"}</span>
        </__Row>
        <__Row label="Dropped records">
          <span>{current ? String(current.dropped) : "Unavailable"}</span>
        </__Row>
        <__Row label="File">
          <span className="max-w-[380px] break-all text-right text-xs">{current?.file ?? "No recording"}</span>
        </__Row>
        <__Row label="Build">
          <span className="max-w-[380px] break-all text-right text-xs">
            {current?.binary_sha256
              ? `${current.version ?? "Unknown"} · SHA-256 ${current.binary_sha256}`
              : "Not recorded"}
          </span>
        </__Row>
        <__Row label="Effective combat settings">
          <span className="max-w-[380px] break-all text-right text-xs">
            {current?.settings_sha256
              ? `Revision ${current.settings_revision} · SHA-256 ${current.settings_sha256} · Values included in recording`
              : "Not recorded"}
          </span>
        </__Row>
        {(error || current?.error) && (
          <p className="px-4 py-3 text-sm text-red-400" role="alert">
            {error || current?.error}
          </p>
        )}
      </__Card>
    </__SettingsGroup>

  );

}
