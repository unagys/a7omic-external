import { AnimatePresence, motion, useReducedMotion } from "motion/react";

import { __central_icon as __CentralIcon } from "../../components/icons/__central_icon";
import { can_decompile, find_explorer_node, get_explorer_kind, type explorer_kind, type explorer_node } from "./__api";
import { __ease, type context_point } from "./__layout";

type tree_node_props = {
  depth: number;
  expanded: ReadonlySet<string>;
  force_open: boolean;
  node: explorer_node;
  on_context_menu: (node: explorer_node, point: context_point) => void;
  on_decompile: (node: explorer_node) => void;
  on_select: (node: explorer_node) => void;
  on_toggle: (id: string) => void;
  selected_id: string;
};

const __indent = ["pl-2", "pl-7", "pl-12", "pl-[68px]", "pl-[92px]"] as const;

const __kind_icons: Record<explorer_kind, string> = {

  camera: "camera-1",
  folder: "folder-2",
  model: "3d-package",
  part: "3d-box-top",
  player: "user",
  script: "code",
  service: "server",
  terrain: "world"

};

const __kind_tones: Record<explorer_kind, string> = {

  camera: "text-[#d9dde5]",
  folder: "text-[#e8bd58]",
  model: "text-[#55aafa]",
  part: "text-[#b6bcc8]",
  player: "text-[#67d08a]",
  script: "text-[#70d7b1]",
  service: "text-[#78a4fb]",
  terrain: "text-[#48bf83]"

};

const __class_icons: Partial<Record<string, string>> = {

  Camera: "camera-1",
  Folder: "folder-2",
  Frame: "window",
  Lighting: "light-bulb",
  MaterialService: "color-palette",
  Model: "3d-package",
  NetworkClient: "agent-network",
  Part: "3d-box-top",
  Player: "user",
  Players: "people-group-2",
  ReplicatedFirst: "arrow-share-right",
  ReplicatedStorage: "storage",
  ScreenGui: "window",
  Script: "code",
  ServerScriptService: "script",
  ServerStorage: "storage",
  SoundService: "volume-up",
  SpawnLocation: "map-pin",
  StarterGui: "window",
  StarterPack: "suitcase",
  StarterPlayer: "user-settings",
  Teams: "team",
  Terrain: "world",
  TextChatService: "chat-bubble-7",
  Workspace: "earth"

};

const __class_tones: Partial<Record<string, string>> = {

  Lighting: "text-[#f0cf68]",
  MaterialService: "text-[#dc82e6]",
  NetworkClient: "text-[#62b8d8]",
  Players: "text-[#67d08a]",
  ReplicatedFirst: "text-[#789af7]",
  ReplicatedStorage: "text-[#e8bd58]",
  ServerScriptService: "text-[#70d7b1]",
  ServerStorage: "text-[#b68bea]",
  SoundService: "text-[#df8fb0]",
  SpawnLocation: "text-[#ee8d67]",
  StarterGui: "text-[#62b8e8]",
  StarterPack: "text-[#e4a863]",
  StarterPlayer: "text-[#67d08a]",
  Teams: "text-[#ef8d93]",
  TextChatService: "text-[#82b0ef]",
  Workspace: "text-[#78a4fb]"

};

/**begin explorer tree node */
export function __tree_node({
  depth,
  expanded,
  force_open,
  node,
  on_context_menu,
  on_decompile,
  on_select,
  on_toggle,
  selected_id
}: tree_node_props) {

  const __TreeNode = __tree_node;

  const __kind           = node.kind ?? get_explorer_kind(node.class_name);
  const __icon_name      = __class_icons[node.class_name] ?? __kind_icons[__kind];
  const __icon_tone      = __class_tones[node.class_name] ?? __kind_tones[__kind];
  const __children       = node.children ?? [];
  const __child_count    = node.child_count ?? __children.length;
  const __has_children   = __child_count > 0;
  const __open           = force_open || expanded.has(node.id) || find_explorer_node(__children, selected_id) !== null;
  const __selected       = selected_id === node.id;
  const __indent_class   = __indent[Math.min(depth, __indent.length - 1)];
  const __reduced_motion = useReducedMotion();

  return (

    <div>
      <motion.button
        aria-expanded = {__has_children ? __open : undefined}
        aria-label    = {node.name}
        aria-selected = {__selected}
        className     = {`flex h-8 w-full cursor-pointer items-center gap-1.5 border-0 pr-3 text-left text-[15px] leading-5 outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[#478af7] ${__indent_class} ${__selected ? "bg-settings-secondary-hover text-settings-text-primary" : "bg-transparent text-settings-text-secondary"}`}
        onClick       = {() => on_select(node)}
        onContextMenu={(event) => {

          event.preventDefault();
          event.stopPropagation();
          on_context_menu(node, { x: event.clientX, y: event.clientY });

        }}
        onDoubleClick={() => {

          if (can_decompile(node)) on_decompile(node);
          else if (__has_children) on_toggle(node.id);

        }}
        onKeyDown={(event) => {

          if (event.key !== "ContextMenu" && !(event.shiftKey && event.key === "F10")) return;

          const __rect = event.currentTarget.getBoundingClientRect();

          event.preventDefault();
          on_context_menu(node, { x: __rect.left + 24, y: __rect.bottom });

        }}
        type="button"
        whileHover={{
          backgroundColor: __selected ? "var(--color-settings-tertiary-hover)" : "var(--color-settings-primary-hover)",
          color: "var(--color-settings-text-primary)"
        }}
      >
        <span
          aria-hidden = "true"
          className   = {`grid size-4 shrink-0 place-items-center ${__has_children ? "text-settings-text-secondary" : "text-transparent"}`}
          onClick={(event) => {

            event.preventDefault();
            event.stopPropagation();
            if (__has_children) on_toggle(node.id);

          }}
        >
          {__has_children ? (
            <__CentralIcon
              class_name = "size-4"
              icon_name  = {__open ? "chevron-down-small" : "chevron-right-small"}
              icon_style = "reversed"
              tint
            />
          ) : null}
        </span>
        <__CentralIcon class_name={`size-[18px] ${__icon_tone}`} icon_name={__icon_name} tint />
        <span className="min-w-0 flex-1 truncate">{node.name}</span>
        {__has_children && (
          <span className="text-[12px] tabular-nums text-settings-text-tertiary">{__child_count}</span>
        )}
      </motion.button>
      <AnimatePresence initial={false}>
        {__has_children && __open ? (
          <motion.div
            animate    = {{ height: "auto", opacity: 1 }}
            exit       = {{ height: 0, opacity: 0 }}
            initial    = {{ height: 0, opacity: 0 }}
            transition = {{ duration: __reduced_motion ? 0 : 0.18, ease: __ease }}
          >
            {__children.map((child) => (
              <__TreeNode
                depth           = {depth + 1}
                expanded        = {expanded}
                force_open      = {force_open}
                key             = {child.id}
                node            = {child}
                on_context_menu = {on_context_menu}
                on_decompile    = {on_decompile}
                on_select       = {on_select}
                on_toggle       = {on_toggle}
                selected_id     = {selected_id}
              />
            ))}
          </motion.div>
        ) : null}
      </AnimatePresence>
    </div>

  );

}
