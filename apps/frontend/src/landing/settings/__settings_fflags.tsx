import {
  RiCheckboxCircleFill,
  RiCheckLine,
  RiDeleteBin6Line,
  RiFileCopyLine,
  RiSubtractLine,
  RiUploadCloud2Line
} from "@remixicon/react";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useEffect, useMemo, useState } from "react";
import { createPortal } from "react-dom";
import {
  __settings_button as __Button,
  __settings_notice as __Notice,
  __settings_select as __Select
} from "../../components/controls/settings/__controls";
import type { a7omic_notification } from "../../components/feedback/__notifications";
import { __settings_group as __SettingsGroup } from "../../components/layout/__settings_frame";
import { __fflags_status as FflagsStatus } from "../../components/feedback/__fflags_status";
import type { app_state, settings_store } from "../../lib/settings/__store";
import {
  __feedback_clock as __FeedbackClock,
  __fflags_copy_modal as __FflagsCopyModal,
  __fflags_detail_modal as __FflagsDetailModal,
  __fflags_edit_modal as __FflagsEditModal,
  __fflags_import_modal as __FflagsImportModal
} from "./__fflags_modals";
import { flag_type, flag_value } from "./__fflags_values";
import { use_fastflag_values } from "./__use_fflags_values";

function __fflags_check({
  checked,
  label,
  mixed = false,
  on_click
}: {
  checked: boolean;
  label: string;
  mixed?: boolean;
  on_click: () => void;
}) {

  const __reduced_motion = useReducedMotion();
  const __active         = checked || mixed;

  return (

    <motion.button
      aria-checked = {mixed ? "mixed" : checked}
      aria-label   = {label}
      className    = {`grid size-[17px] cursor-pointer place-items-center rounded-[5px] border opacity-100 outline-none focus-visible:ring-2 focus-visible:ring-[#478af7] ${__active ? "border-settings-accent-500 bg-settings-accent-500 text-white" : "border-settings-border bg-settings-primary text-transparent"}`}
      onClick      = {on_click}
      role         = "checkbox"
      transition   = {{ duration: __reduced_motion ? 0 : 0.12, ease: "easeOut" }}
      type         = "button"
      whileTap     = {{ scale: __reduced_motion ? 1 : 0.9 }}
    >
      {mixed ? (
        <RiSubtractLine aria-hidden="true" className="size-[13px]" />
      ) : (
        <RiCheckLine aria-hidden="true" className="size-[13px]" />
      )}
    </motion.button>

  );

}

/**begin fflags page */
export function __fflags_page({
  on_notify,
  state,
  update
}: {
  on_notify: (notification?: a7omic_notification) => void;
  state: app_state;
  update: settings_store["update"];
}) {

  const __FflagsCheck = __fflags_check;

  const [detail_flag, set_detail_flag]       = useState<readonly [string, unknown] | null>(null);
  const [edit_flag, set_edit_flag]           = useState<readonly [string, unknown] | null>(null);
  const [bulk_copied, set_bulk_copied]       = useState(false);
  const [export_open, set_export_open]       = useState(false);
  const [import_open, set_import_open]       = useState(false);
  const [selected_flags, set_selected_flags] = useState<ReadonlySet<string>>(() => new Set());
  const fastflag_settings                    = state.settings.universal.fastflags;
  const resolved                             = use_fastflag_values(
    state.settings_revision,
    state.selected_game,
    fastflag_settings.custom_values,
    fastflag_settings.excluded_flags
  );
  const flags                                = resolved.values;
  const entries                              = useMemo(() => Object.entries(flags).sort(([left], [right]) => left.localeCompare(right)), [flags]);
  const selected_entries                     = useMemo(
    () => entries.filter(([name]) => selected_flags.has(name)),
    [entries, selected_flags]
  );
  const content                              = JSON.stringify(Object.fromEntries(entries), null, 2);
  const __modal_root                         = document.querySelector<HTMLElement>('[data-v2-frame="settings-sections"]') ?? document.body;
  const __all_selected                       = entries.length > 0 && entries.every(([name]) => selected_flags.has(name));
  const __some_selected                      = !__all_selected && entries.some(([name]) => selected_flags.has(name));
  const __reduced_motion                     = useReducedMotion();

  useEffect(() => {

    set_bulk_copied(false);

  }, [selected_flags]);

  function toggle_all() {

    set_selected_flags(__all_selected ? new Set() : new Set(entries.map(([name]) => name)));

  }

  function toggle_flag(name: string) {

    set_selected_flags((current) => {

      const next = new Set(current);

      if (next.has(name)) next.delete(name);
      else next.add(name);

      return next;

    });

  }

  async function copy_flags(values: readonly [string, unknown][], description: string) {

    try {
      await navigator.clipboard.writeText(JSON.stringify(Object.fromEntries(values), null, 2));
      on_notify({ description, kind: "success", title: "FFlags copied" });
      return true;
    } catch {
      on_notify({ description: "Clipboard access failed.", kind: "warning", title: "FFlags copy failed" });
      return false;
    }

  }

  async function copy_selected() {

    const copied = await copy_flags(
      selected_entries,
      `${selected_entries.length} selected FFlag${selected_entries.length === 1 ? "" : "s"} copied as JSON.`
    );

    if (!copied) return;

    set_bulk_copied(true);

  }

  async function import_flags(values: Record<string, unknown>, mode: "edit" | "import" = "import") {

    const names   = new Set(Object.keys(values));
    const receipt = await update({
      universal: {
        fastflags: {
          custom_values: { ...fastflag_settings.custom_values, ...values },
          excluded_flags: fastflag_settings.excluded_flags.filter((name) => !names.has(name))
        }
      }
    });

    if (receipt.status !== "saved") {
      on_notify({
        description: receipt.error ?? "The FastFlag values could not be staged.",
        kind: "warning",
        title: mode === "edit" ? "FFlag edit failed" : "FFlags import failed"
      });
      return false;
    }

    set_import_open(false);
    set_edit_flag(null);
    on_notify(
      mode === "edit"
        ? {
            description: `${Array.from(names)[0]} staged. Select Save to apply it.`,
            kind: "success",
            title: "FFlag staged"
          }
        : {
            description: `${names.size} FastFlag${names.size === 1 ? "" : "s"} staged. Select Save to apply them.`,
            kind: "success",
            title: "FFlags staged"
          }
    );
    return true;

  }

  async function delete_flags(names: readonly string[]) {

    const removed       = new Set(names);
    const custom_values = { ...fastflag_settings.custom_values };

    for (const name of removed) delete custom_values[name];

    const receipt = await update({
      universal: {
        fastflags: {
          custom_values,
          excluded_flags: Array.from(new Set([...fastflag_settings.excluded_flags, ...removed])).sort()
        }
      }
    });

    if (receipt.status !== "saved") {
      on_notify({
        description: receipt.error ?? "The selected FastFlags could not be staged for deletion.",
        kind: "warning",
        title: "FFlags delete failed"
      });
      return;
    }

    set_selected_flags((current) => new Set(Array.from(current).filter((name) => !removed.has(name))));
    on_notify({
      description: `${removed.size} FastFlag${removed.size === 1 ? "" : "s"} staged for deletion. Select Save to apply.`,
      kind: "success",
      title: "FFlags staged"
    });

  }

  return (

    <div className="flex flex-col gap-6">
      {resolved.error ? (
        <__Notice
          description = {resolved.error}
          on_close    = {() => void resolved.load()}
          title       = "FFlags could not be resolved"
          tone        = "warning"
        />
      ) : null}
      <FflagsStatus state={state} />
      <__SettingsGroup
        action={
          <div className="flex items-center gap-2">
            <__Button icon={RiUploadCloud2Line} label="Import" on_click={() => set_import_open(true)} pill />
            <__Button icon={RiFileCopyLine} label="Export" on_click={() => set_export_open(true)} pill />
          </div>
        }
        label="Configured FFlags"
      >
        <div className="overflow-hidden">
          <table aria-label="FFlags" className="w-full table-fixed border-collapse text-left">
            <thead className="text-[12px] leading-4 font-normal text-settings-text-primary">
              <tr className="h-9">
                <th className="w-10 rounded-l-full bg-settings-primary px-2 pl-4 font-normal" scope="col">
                  <__FflagsCheck
                    checked  = {__all_selected}
                    label    = "Select all FFlags"
                    mixed    = {__some_selected}
                    on_click = {toggle_all}
                  />
                </th>
                <th className="w-[58%] bg-settings-primary px-2 font-normal" scope="col">
                  Name</th>
                <th className="bg-settings-primary px-3 font-normal" scope="col">
                  Value</th>
                <th className="w-10 rounded-r-full bg-settings-primary pr-2 font-normal" scope="col">
                  <span className="sr-only">Details</span>
                </th>
              </tr>
            </thead>
            <tbody>
              {entries.length ? (
                entries.map(([name, value]) => (
                  <tr
                    className = {`h-[46px] border-b border-settings-separator ${selected_flags.has(name) ? "bg-settings-primary-hover" : ""}`}
                    key       = {name}
                  >
                    <td className="w-10 pl-4">
                      <__FflagsCheck
                        checked  = {selected_flags.has(name)}
                        label    = {`${selected_flags.has(name) ? "Deselect" : "Select"} ${name}`}
                        on_click = {() => toggle_flag(name)}
                      />
                    </td>
                    <th className="min-w-0 px-2 py-2.5 font-normal" scope="row">
                      <span className="block truncate text-[14px] leading-5 text-settings-text-primary" title={name}>
                        {name}
                      </span>
                    </th>
                    <td
                      className = "truncate px-3 py-2.5 text-[14px] leading-5 text-settings-text-secondary"
                      title     = {flag_value(value)}
                    >
                      <span data-fflag-type={flag_type(value)}>{flag_value(value)}</span>
                    </td>
                    <td className="w-10 pr-2">
                      <__Select
                        appearance = "icon"
                        icon_name  = "dot-grid-1x3-vertical-tight"
                        icon_style = "reversed"
                        label      = {`Open actions for ${name}`}
                        on_change={(action) => {

                          if (action === "View") set_detail_flag([name, value]);
                          else if (action === "Delete") void delete_flags([name]);
                          else if (action === "Copy as JSON")
                            void copy_flags([[name, value]], `${name} copied as JSON.`);
                          else if (action === "Edit") set_edit_flag([name, value]);

                        }}
                        option_icons={{
                          "Copy as JSON": "clipboard-2",
                          Delete: "trash-can-simple",
                          Edit: "pencil",
                          View: "eye-open"
                        }}
                        options = {["View", "Delete", "Copy as JSON", "Edit"]}
                        value   = "Actions"
                      />
                    </td>
                  </tr>
                ))
              ) : (
                <tr>
                  <td className="py-7 text-center text-[13px] text-settings-text-secondary" colSpan={4}>
                    No FFlags configured.</td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
        <AnimatePresence initial={false}>
          {selected_entries.length ? (
            <motion.div
              animate    = {{ opacity: 1, y: 0 }}
              aria-label = "FFlag bulk actions"
              className  = "mt-3 flex min-h-8 items-center justify-end"
              exit       = {{ opacity: 0, y: __reduced_motion ? 0 : -4 }}
              initial    = {{ opacity: 0, y: __reduced_motion ? 0 : 4 }}
              transition = {{ duration: __reduced_motion ? 0 : 0.16, ease: "easeOut" }}
            >
              <div className="flex min-w-0 flex-wrap items-center justify-end gap-2">
                <__Button label="Clear selection" on_click={() => set_selected_flags(new Set())} pill />
                <__Button
                  animated_text_weight = {bulk_copied ? "normal" : "inherit"}
                  aria_label           = {bulk_copied ? "Copied to clipboard" : "Copy selected"}
                  icon                 = {bulk_copied ? RiCheckboxCircleFill : RiFileCopyLine}
                  label                = {bulk_copied ? "Copied" : "Copy"}
                  on_click={() => {

                    if (!bulk_copied) void copy_selected();

                  }}
                  pill
                  press_scale = {1.035}
                  text_prefix = "Cop"
                  tone        = {bulk_copied ? "success" : "default"}
                />
                {bulk_copied ? <__FeedbackClock on_complete={() => set_bulk_copied(false)} /> : null}
                <__Button
                  icon     = {RiDeleteBin6Line}
                  label    = "Delete selected"
                  on_click = {() => void delete_flags(selected_entries.map(([name]) => name))}
                  pill
                  tone="danger"
                />
              </div>
            </motion.div>
          ) : null}
        </AnimatePresence>
      </__SettingsGroup>
      {createPortal(
        <>
          <AnimatePresence>
            {import_open && <__FflagsImportModal on_close={() => set_import_open(false)} on_import={import_flags} />}
          </AnimatePresence>
          <AnimatePresence>
            {export_open && (
              <__FflagsCopyModal
                content   = {content}
                count     = {entries.length}
                on_close  = {() => set_export_open(false)}
                on_notify = {on_notify}
              />
            )}
          </AnimatePresence>
          <AnimatePresence>
            {detail_flag && (
              <__FflagsDetailModal
                name     = {detail_flag[0]}
                on_close = {() => set_detail_flag(null)}
                value    = {detail_flag[1]}
              />
            )}
          </AnimatePresence>
          <AnimatePresence>
            {edit_flag && (
              <__FflagsEditModal
                name     = {edit_flag[0]}
                on_close = {() => set_edit_flag(null)}
                on_save  = {(value) => import_flags({ [edit_flag[0]]: value }, "edit")}
                value    = {edit_flag[1]}
              />
            )}
          </AnimatePresence>
        </>,
        __modal_root
      )}
    </div>

  );

}
