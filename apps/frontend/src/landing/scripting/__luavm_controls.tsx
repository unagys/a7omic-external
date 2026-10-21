import { motion, useReducedMotion } from "motion/react";
import { useEffect, useRef, useState } from "react";

import {
  __settings_button as __Button,
  __settings_color_picker as __ColorPicker,
  __settings_keybind as __Keybind,
  __settings_select as __Select,
  __settings_slider as __Slider,
  __settings_toggle as __Toggle
} from "../../components/controls/settings/__controls";
import { __settings_card as __Card, __settings_row as __Row } from "../../components/layout/__settings_frame";
import { get_runtime_mode, invoke_backend } from "../../lib/bridge/__bridge";

type value = boolean | number | string | number[] | null;

type widget = {
  id: string;
  scope: string;
  kind: "toggle" | "keybind" | "integer" | "slider" | "combo" | "button" | "input" | "text" | "spacing" | "color";
  label: string;
  value: value;
  minimum: number | null;
  maximum: number | null;
  format: string | null;
  options: string[];
  key: number | null;
  mode: string | null;
  tip: string | null;
  parentId: string | null;
  hotkeyLabel: string | null;
  width: number | null;
  height: number | null;
};

type section = {
  id: string;
  scope: string;
  label: string;
  side: "left" | "right";
  pages: string[];
  page: number;
  maxHeight: number | null;
  widgets: widget[];
};

type menu = {
  runId: string;
  name: string;
  targetGeneration: string;
  revision: number;
  closed: boolean;
  tabs: { id: string; label: string; sections: section[] }[];
};

type snapshot = { revision: number; menus: menu[] };
type action = { id: string; scope: string } & (
  | { kind: "value"; value: value }
  | { kind: "click" }
  | { kind: "page"; value: number }
  | { kind: "keybind"; key: number; mode: string }
);
type send_action    = (menu: menu, action: action) => void;
type pending_action = { menu: menu; action: action };

const __empty_snapshot: snapshot = { revision: 0, menus: [] };
const __key_modes                = ["toggle", "hold", "always", "click"] as const;
const __select_style             =
  "h-8 max-w-48 min-w-24 rounded-lg border border-settings-border bg-settings-primary px-2 text-[12px] text-settings-text-primary outline-none focus-visible:ring-2 focus-visible:ring-[#478af7]";

function request_args(request: Record<string, unknown>) {

  return get_runtime_mode() === "native" ? { request } : request;

}

function error_text(error: unknown) {

  return error instanceof Error ? error.message : String(error);

}

function color_hex(rgba: number[]) {

  return `#${rgba.slice(0, 3).map((part) => Math.round(Math.min(1, Math.max(0, part)) * 255).toString(16).padStart(2, "0")).join("")}`;

}

function color_value(hex: string, alpha: number) {

  return [1, 3, 5].map((index) => parseInt(hex.slice(index, index + 2), 16) / 255).concat(alpha);

}

function __text_input({ item, on_change }: { item: widget; on_change: (value: string) => void }) {

  const [text, set_text] = useState(String(item.value ?? ""));
  const __editing        = useRef(false);

  useEffect(() => {

    if (!__editing.current) set_text(String(item.value ?? ""));

  }, [item.value]);

  return (

    <input
      aria-label = {item.label}
      className  = "h-8 w-44 min-w-0 rounded-lg border border-settings-border bg-settings-primary px-2.5 text-[12px] text-settings-text-primary outline-none focus-visible:ring-2 focus-visible:ring-[#478af7]"
      maxLength  = {2_048}
      onBlur={() => {

        __editing.current = false;
        if (text !== item.value) on_change(text);

      }}
      onChange={(event) => set_text(event.target.value)}
      onFocus={() => {

        __editing.current = true;

      }}
      onKeyDown={(event) => {

        if (event.key === "Enter") event.currentTarget.blur();
        if (event.key === "Escape") {
          set_text(String(item.value ?? ""));
          event.stopPropagation();
        }

      }}
      value={text}
    />

  );

}

function __widget({ item, menu, send }: { item: widget; menu: menu; send: send_action }) {

  const __TextInput = __text_input;

  const __reduced = useReducedMotion();

  function change(value: value) {

    send(menu, { kind: "value", id: item.id, scope: item.scope, value });

  }

  if (item.kind === "spacing") return <div aria-hidden="true" className="h-3" />;
  if (item.kind === "text")
    return (

      <p
        className = "m-0 px-3 py-2 text-[12px] leading-5 break-words whitespace-pre-wrap text-settings-text-secondary"
        title     = {item.tip ?? undefined}
      >
        {item.label}
      </p>

    );

  const __rgba      = Array.isArray(item.value) ? item.value : [1, 1, 1, 1];
  const __precision = Math.min(6, Number(item.format?.match(/%\.(\d+)[fF]/)?.[1] ?? 3));
  const __number    = Number(item.value ?? 0);
  const __formatted = item.format?.replace(/%(?:\.(\d+))?[fd]/g, (match, precision: string | undefined) =>
    match.endsWith("d") ? String(Math.round(__number)) : __number.toFixed(Math.min(8, Number(precision ?? 3)))
  );

  return (

    <__Row
      {...(item.kind === "slider" && __formatted ? { description: __formatted } : {})}
      label={item.label}
      {...(item.tip ? { tooltip: item.tip } : {})}
    >
      {item.kind === "toggle" ? <__Toggle checked={item.value === true} label={item.label} on_change={change} /> : null}
      {item.kind === "integer" || item.kind === "slider" ? (
        <__Slider
          label     = {item.label}
          max       = {item.maximum ?? 1}
          min       = {item.minimum ?? 0}
          on_change = {change}
          step      = {item.kind === "integer" ? 1 : 10 ** -__precision}
          value     = {__number}
        />
      ) : null}
      {item.kind === "combo" ? (
        <select
          aria-label = {item.label}
          className  = {__select_style}
          disabled   = {item.options.length === 0}
          onChange   = {(event) => change(Number(event.target.value))}
          value      = {__number}
        >
          {item.options.map((option, index) => (
            <option key={index} value={index}>
              {option}
            </option>
          ))}
        </select>
      ) : null}
      {item.kind === "button" ? (
        <motion.button
          className = "min-h-8 cursor-pointer rounded-lg border border-settings-border bg-settings-primary-hover px-3 text-[12px] text-settings-text-primary outline-none focus-visible:ring-2 focus-visible:ring-[#478af7]"
          onClick   = {() => send(menu, { kind: "click", id: item.id, scope: item.scope })}
          style={{
            ...(item.width ? { width: item.width < 0 ? "100%" : item.width } : {}),
            ...(item.height ? { height: item.height } : {})
          }}
          type     = "button"
          whileTap = {{ scale: __reduced ? 1 : 0.98 }}
        >
          {item.label}
        </motion.button>
      ) : null}
      {item.kind === "input" ? <__TextInput item={item} on_change={change} /> : null}
      {item.kind === "keybind" ? (
        <div className="flex flex-wrap items-center justify-end gap-2">
          <span
            aria-label = {`${item.label} status`}
            className  = {`size-1.5 rounded-full ${item.value === true ? "bg-[#57c786]" : "bg-settings-text-tertiary"}`}
            title      = {item.value === true ? "Active" : "Inactive"}
          />
          <__Keybind
            label={`${item.label} key`}
            on_change={(key: number) =>
              send(menu, { kind: "keybind", id: item.id, scope: item.scope, key, mode: item.mode ?? "toggle" })
            }
            value={item.key ?? 0}
          />
          <__Select
            label={`${item.label} mode`}
            on_change={(mode) =>
              send(menu, { kind: "keybind", id: item.id, scope: item.scope, key: item.key ?? 0, mode })
            }
            options = {__key_modes}
            size    = "sm"
            value   = {item.mode ?? "toggle"}
          />
        </div>
      ) : null}
      {item.kind === "color" ? (
        <div className="flex flex-wrap items-center justify-end gap-2">
          <__ColorPicker
            label     = {`${item.label} color`}
            on_change = {(hex) => change(color_value(hex, __rgba[3] ?? 1))}
            value     = {color_hex(__rgba)}
          />
          <__Slider
            label     = {`${item.label} opacity`}
            max       = {1}
            min       = {0}
            on_change = {(alpha) => change([...__rgba.slice(0, 3), alpha])}
            step      = {0.01}
            value     = {__rgba[3] ?? 1}
          />
        </div>
      ) : null}
    </__Row>

  );

}

function __menu({ menu, send }: { menu: menu; send: send_action }) {

  const __Widget = __widget;

  const [selected, set_selected] = useState(menu.tabs[0]?.id ?? "");
  const __reduced                = useReducedMotion();
  const __tab                    = menu.tabs.find((tab) => tab.id === selected) ?? menu.tabs[0];

  return (

    <section aria-label={`${menu.name} controls`} className="flex min-w-0 flex-col gap-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <p className="m-0 text-[12px] font-medium text-settings-text-primary">{menu.name}</p>
        <div
          aria-label = {`${menu.name} tabs`}
          className  = "flex flex-wrap gap-1 rounded-lg bg-settings-primary-hover p-1"
          role       = "tablist"
        >
          {menu.tabs.map((tab) => (
            <motion.button
              aria-selected = {__tab?.id === tab.id}
              className     = {`relative isolate cursor-pointer rounded-md border-0 bg-transparent px-2.5 py-1.5 text-[12px] outline-none focus-visible:ring-2 focus-visible:ring-[#478af7] ${__tab?.id === tab.id ? "text-settings-text-primary" : "text-settings-text-secondary"}`}
              key           = {tab.id}
              onClick       = {() => set_selected(tab.id)}
              role          = "tab"
              type          = "button"
              whileTap      = {{ scale: __reduced ? 1 : 0.98 }}
            >
              {__tab?.id === tab.id ? (
                <motion.span
                  className  = "absolute inset-0 -z-10 rounded-md bg-settings-primary"
                  layoutId   = {`script-tab-${menu.runId}`}
                  transition = {__reduced ? { duration: 0 } : { type: "spring", stiffness: 420, damping: 28 }}
                />
              ) : null}
              {tab.label}
            </motion.button>
          ))}
        </div>
      </div>
      {__tab ? (
        <div
          aria-label = {__tab.label}
          className  = "grid grid-cols-2 items-start gap-3 max-[900px]:grid-cols-1"
          role       = "tabpanel"
        >
          {(["left", "right"] as const).map((side) => (
            <div className="flex min-w-0 flex-col gap-3" key={side}>
              {__tab.sections
                .filter((section) => section.side === side)
                .map((section) => (
                  <div className="min-w-0" key={section.scope}>
                    <div className="flex min-h-9 items-center justify-between gap-2 px-1 pb-2">
                      <p className="m-0 text-[11px] font-medium text-settings-text-secondary">{section.label}</p>
                      {section.pages.length ? (
                        <select
                          aria-label = {`${section.label} page`}
                          className  = {__select_style}
                          onChange={(event) =>
                            send(menu, {
                              kind: "page",
                              id: section.id,
                              scope: section.scope,
                              value: Number(event.target.value)
                            })
                          }
                          value={section.page}
                        >
                          {section.pages.map((page, index) => (
                            <option key={index} value={index}>
                              {page}
                            </option>
                          ))}
                        </select>
                      ) : null}
                    </div>
                    <div
                      className = "overflow-y-auto [scrollbar-width:thin]"
                      style     = {section.maxHeight ? { maxHeight: section.maxHeight } : undefined}
                    >
                      <__Card>
                        {section.widgets.map((item) => (
                          <__Widget item={item} key={`${item.id}:${item.scope}`} menu={menu} send={send} />
                        ))}
                      </__Card>
                    </div>
                  </div>
                ))}
            </div>
          ))}
        </div>
      ) : null}
    </section>

  );

}

/**begin luavm controls */
export function __lua_vm_controls({ generation }: { generation: string | null }) {

  const __Menu = __menu;

  const [snapshot, set_snapshot] = useState<snapshot>(__empty_snapshot);
  const [error, set_error]       = useState<string | null>(null);
  const [retry, set_retry]       = useState(0);
  const __send                   = useRef<send_action>(() => {});

  useEffect(() => {

    set_snapshot(__empty_snapshot);
    set_error(null);

    if (!generation || get_runtime_mode() === "template") return;
    let active                      = true;
    let frame                       = 0;
    let latest: snapshot | null     = null;
    let sending                     = false;
    const pending: pending_action[] = [];

    async function receive() {

      let revision: number | null = null;
      try {
        while (active) {
          const value: snapshot = await invoke_backend<snapshot>(
            "get_external_luavm_ui",
            request_args({ targetGeneration: generation, afterRevision: revision })
          );
          if (!active) return;
          revision = value.revision;
          latest = value;
          if (!frame)
            frame = window.requestAnimationFrame(() => {

              frame = 0;
              if (active && latest) set_snapshot(latest);

            });
        }
      } catch (error) {
        if (active) set_error(error_text(error));
      }

    }

    async function drain() {

      if (sending) return;
      sending = true;
      try {
        while (active && pending.length) {
          const item = pending.shift()!;
          await invoke_backend<void>(
            "set_external_luavm_ui",
            request_args({ runId: item.menu.runId, targetGeneration: generation, action: item.action })
          );
        }
      } catch (error) {
        pending.length = 0;
        if (active) set_error(error_text(error));
      } finally {
        sending = false;
      }

    }

    __send.current = (menu, action) => {

      if (!active || menu.targetGeneration !== generation) return;
      const index =
        action.kind === "click"
          ? -1
          : pending.findIndex(
              (item) =>
                item.menu.runId === menu.runId && item.action.kind === action.kind && item.action.id === action.id
            );
      if (index >= 0) pending[index] = { menu, action };
      else if (pending.length < 256) pending.push({ menu, action });
      else {
        set_error("Too many control actions are waiting. Try again after the script responds.");
        return;
      }
      void drain();

    };
    void receive();

    return () => {

      active = false;
      pending.length = 0;
      __send.current = () => {};
      if (frame) window.cancelAnimationFrame(frame);

    };

  }, [generation, retry]);

  const __menus = snapshot.menus.filter(
    (menu) => !menu.closed && menu.targetGeneration === generation && menu.tabs.length > 0
  );

  return (

    <div className="flex min-w-0 flex-col gap-5" data-luavm-controls="true">
      {error ? (
        <div className="flex items-center justify-between gap-3 rounded-xl border border-[#d9aa62]/20 bg-[#d9aa62]/5 p-3">
          <p className="m-0 text-[12px] leading-5 text-[#d9aa62]" role="alert">
            {error}
          </p>
          <__Button label="Reconnect" on_click={() => set_retry((value) => value + 1)} />
        </div>
      ) : null}
      {__menus.map((menu) => (
        <__Menu key={menu.runId} menu={menu} send={(menu, action) => __send.current(menu, action)} />
      ))}
      {!__menus.length ? (
        <div className="grid min-h-40 place-items-center rounded-2xl bg-settings-secondary px-5 text-center text-[12px] leading-5 text-settings-text-secondary">
          {generation
            ? "Controls appear here when a running script creates a menu with UI.AddTab."
            : "Attach a target and start a script to use its controls."}
        </div>
      ) : null}
    </div>

  );

}
