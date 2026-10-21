import { RiCheckboxCircleFill, RiDownloadLine, RiFileCopyLine } from "@remixicon/react";
import { motion, useReducedMotion } from "motion/react";
import { useState } from "react";

import { __central_icon as __CentralIcon } from "../../components/icons/__central_icon";
import { __lua_editor as __LuaEditor } from "../scripting/__editor";
import { __settings_button as __SettingsButton } from "../../components/controls/settings/__controls";
import type { explorer_node } from "./__api";
import { __ease } from "./__layout";

export type explorer_decompile = {
  bytecodeBytes: number;
  decompiler: string;
  hash: string;
  source: string;
  sourceBytes: number;
};

type props = {
  error: string | null;
  height: number;
  left: number;
  loading: boolean;
  node: explorer_node;
  on_close: () => void;
  on_copy: () => Promise<boolean>;
  result: explorer_decompile | null;
  top: number;
  width: number;
};

function save_source(node: explorer_node, source: string) {

  const name =
    node.name
      .trim()
      .replace(/[<>:"/\\|?*\x00-\x1f]/g, "_")
      .replace(/\.(lua|luau)$/i, "") || "script";
  const url  = URL.createObjectURL(new Blob([source], { type: "text/plain;charset=utf-8" }));
  const link = document.createElement("a");

  link.download = `${name}.luau`;
  link.href = url;
  link.click();
  URL.revokeObjectURL(url);

}

function __feedback_clock({ on_complete }: { on_complete: () => void }) {

  return (

    <motion.span
      animate             = {{ scaleX: 1 }}
      aria-hidden         = "true"
      className           = "pointer-events-none absolute size-px opacity-0"
      initial             = {{ scaleX: 0 }}
      onAnimationComplete = {on_complete}
      transition          = {{ duration: 2, ease: "linear" }}
    />

  );

}

/**begin explorer script */
export function __explorer_script({
  error,
  height,
  left,
  loading,
  node,
  on_close,
  on_copy,
  result,
  top,
  width
}: props) {

  const __FeedbackClock = __feedback_clock;

  const __reduced_motion           = useReducedMotion();
  const [copy_done, set_copy_done] = useState(false);
  const [save_done, set_save_done] = useState(false);

  async function copy_source() {

    if (await on_copy()) set_copy_done(true);

  }

  function download_source() {

    if (!result) return;

    set_save_done(true);
    save_source(node, result.source);

  }

  return (

    <motion.aside
      animate    = {{ filter: "blur(0px)", opacity: 1, scale: 1, x: 0 }}
      aria-label = {`Decompiled script ${node.name}`}
      className  = "absolute z-40 flex flex-col overflow-hidden rounded-3xl bg-settings-full text-settings-text-primary shadow-[0_1px_2px_rgba(0,0,0,0.18)]"
      exit={{
        filter: __reduced_motion ? "blur(0px)" : "blur(4px)",
        opacity: 0,
        scale: __reduced_motion ? 1 : 0.97,
        x: __reduced_motion ? 0 : -18
      }}
      initial={{
        filter: __reduced_motion ? "blur(0px)" : "blur(4px)",
        opacity: 0,
        scale: __reduced_motion ? 1 : 0.97,
        x: __reduced_motion ? 0 : -18
      }}
      style      = {{ height, left, top: top - height / 2, width }}
      transition = {{ duration: __reduced_motion ? 0 : 0.24, ease: __ease }}
    >
      <header className="flex h-12 shrink-0 items-center justify-between border-b border-settings-separator px-4">
        <span className="min-w-0 truncate text-[15px] leading-5 font-medium tracking-[-0.01em]">{node.name}</span>
        <motion.button
          aria-label = "Close decompiled script"
          className  = "grid size-8 shrink-0 cursor-pointer place-items-center border-0 bg-transparent p-0 text-settings-text-secondary outline-none focus-visible:ring-2 focus-visible:ring-[#478af7]"
          onClick    = {on_close}
          type       = "button"
          whileHover={{
            backgroundColor: "var(--color-settings-primary-hover)",
            color: "var(--color-settings-text-primary)"
          }}
          whileTap={{ scale: __reduced_motion ? 1 : 0.9 }}
        >
          <__CentralIcon class_name="size-5" icon_name="cross-small" icon_style="reversed" tint />
        </motion.button>
      </header>
      <div className="relative min-h-0 flex-1 bg-v2-code">
        {loading ? (
          <div className="absolute inset-0 grid place-items-center px-8 text-center">
            <div>
              <p className="m-0 text-[13px] font-medium text-settings-text-primary">Decompiling live bytecode</p>
              <p className="mt-1.5 mb-0 text-[11px] leading-4 text-settings-text-tertiary">
                Reading {node.class_name} from the current target…</p>
            </div>
          </div>
        ) : null}
        {error ? (
          <div className="absolute inset-0 grid place-items-center px-8 text-center">
            <div>
              <p className="m-0 text-[13px] font-medium text-[#ef8585]">Decompile failed</p>
              <p className="mt-1.5 mb-0 max-w-sm text-[11px] leading-4 text-settings-text-tertiary">{error}</p>
            </div>
          </div>
        ) : null}
        {result ? (
          <__LuaEditor
            aria_label  = "Decompiled script source"
            document_id = {`explorer-${node.id}`}
            font_size   = {13}
            globals     = {[]}
            on_change   = {() => undefined}
            read_only
            value={result.source}
          />
        ) : null}
        {result ? (
          <div
            aria-label = "Decompiled source actions"
            className  = "absolute right-4 bottom-4 z-10 flex items-center gap-2"
          >
            <__SettingsButton
              animated_text_weight = {copy_done ? "normal" : "inherit"}
              aria_label           = {copy_done ? "Copied to clipboard" : "Copy to clipboard"}
              icon                 = {copy_done ? RiCheckboxCircleFill : RiFileCopyLine}
              label                = {copy_done ? "Copied" : "Copy"}
              on_click={() => {

                if (!copy_done) void copy_source();

              }}
              pill
              press_scale = {1.035}
              text_prefix = "Cop"
              tone        = {copy_done ? "success" : "primary"}
            />
            <__SettingsButton
              animated_text_weight = {save_done ? "normal" : "inherit"}
              aria_label           = {save_done ? "Saved decompiled source" : "Save decompiled source"}
              icon                 = {save_done ? RiCheckboxCircleFill : RiDownloadLine}
              label                = {save_done ? "Saved" : "Save"}
              on_click={() => {

                if (!save_done) download_source();

              }}
              pill
              press_scale = {1.035}
              text_prefix = "Sav"
              tone        = {save_done ? "success" : "default"}
            />
            {copy_done ? <__FeedbackClock on_complete={() => set_copy_done(false)} /> : null}
            {save_done ? <__FeedbackClock on_complete={() => set_save_done(false)} /> : null}
          </div>
        ) : null}
      </div>
    </motion.aside>

  );

}
