export type explorer_kind = "camera" | "folder" | "model" | "part" | "player" | "script" | "service" | "terrain";

export type explorer_node = {

  children?: readonly explorer_node[];
  class_name: string;
  id: string;
  kind: explorer_kind;
  name: string;

};

export const __explorer_nodes: readonly explorer_node[] = [

  {

    children: [

      { class_name: "Camera", id: "workspace/camera", kind: "camera", name: "Camera" },
      { class_name: "Terrain", id: "workspace/terrain", kind: "terrain", name: "Terrain" },
      { class_name: "SpawnLocation", id: "workspace/spawn", kind: "part", name: "SpawnLocation" },
      { class_name: "Part", id: "workspace/baseplate", kind: "part", name: "Baseplate" },
      {

        children: [

          { class_name: "Model", id: "workspace/sirius/character", kind: "model", name: "Character" },
          { class_name: "Folder", id: "workspace/sirius/effects", kind: "folder", name: "Effects" },

        ],
        class_name: "Model",
        id: "workspace/sirius",
        kind: "model",
        name: "Sirius",

      },

    ],
    class_name: "Workspace",
    id: "workspace",
    kind: "service",
    name: "Workspace",

  },
  {

    children: [

      { class_name: "Player", id: "players/local-player", kind: "player", name: "LocalPlayer" },

    ],
    class_name: "Players",
    id: "players",
    kind: "player",
    name: "Players",

  },
  { class_name: "Lighting", id: "lighting", kind: "service", name: "Lighting" },
  { class_name: "MaterialService", id: "material-service", kind: "service", name: "MaterialService" },
  { class_name: "NetworkClient", id: "network-client", kind: "service", name: "NetworkClient" },
  { class_name: "ReplicatedFirst", id: "replicated-first", kind: "service", name: "ReplicatedFirst" },
  {

    children: [

      { class_name: "Folder", id: "replicated-storage/assets", kind: "folder", name: "Assets" },
      { class_name: "Folder", id: "replicated-storage/remotes", kind: "folder", name: "Remotes" },
      { class_name: "Folder", id: "replicated-storage/shared", kind: "folder", name: "Shared" },

    ],
    class_name: "ReplicatedStorage",
    id: "replicated-storage",
    kind: "service",
    name: "ReplicatedStorage",

  },
  {

    children: [

      { class_name: "Script", id: "server-script-service/bootstrap", kind: "script", name: "Bootstrap" },
      { class_name: "Folder", id: "server-script-service/services", kind: "folder", name: "Services" },

    ],
    class_name: "ServerScriptService",
    id: "server-script-service",
    kind: "script",
    name: "ServerScriptService",

  },
  { class_name: "ServerStorage", id: "server-storage", kind: "service", name: "ServerStorage" },
  {

    children: [

      {

        children: [

          { class_name: "Frame", id: "starter-gui/sirius/character", kind: "model", name: "Character" },
          { class_name: "Frame", id: "starter-gui/sirius/inventory", kind: "model", name: "Inventory" },

        ],
        class_name: "ScreenGui",
        id: "starter-gui/sirius",
        kind: "model",
        name: "Sirius",

      },

    ],
    class_name: "StarterGui",
    id: "starter-gui",
    kind: "folder",
    name: "StarterGui",

  },
  { class_name: "StarterPack", id: "starter-pack", kind: "service", name: "StarterPack" },
  { class_name: "StarterPlayer", id: "starter-player", kind: "player", name: "StarterPlayer" },
  { class_name: "SoundService", id: "sound-service", kind: "service", name: "SoundService" },
  { class_name: "Teams", id: "teams", kind: "service", name: "Teams" },
  { class_name: "TextChatService", id: "text-chat-service", kind: "service", name: "TextChatService" },

] as const;

export function filter_explorer_nodes(nodes: readonly explorer_node[], query: string): readonly explorer_node[] {

  const __query = query.trim().toLowerCase();

  if (!__query) return nodes;

  return nodes.flatMap((node) => {

    const __children = filter_explorer_nodes(node.children ?? [], __query);
    const __matches  = node.name.toLowerCase().includes(__query) || node.class_name.toLowerCase().includes(__query);

    if (__matches) return [node];
    if (__children.length === 0) return [];

    return [{ ...node, children: __children }];

  });

}

export function find_explorer_parent(nodes: readonly explorer_node[], id: string, parent = "DataModel"): string {

  for (const node of nodes) {

    if (node.id === id) return parent;

    const __found = find_explorer_parent(node.children ?? [], id, node.name);

    if (__found !== "DataModel") return __found;

  }

  return "DataModel";

}

function format_explorer_segment(name: string) {

  if (/^[A-Za-z_][A-Za-z0-9_]*$/.test(name)) return `.${name}`;

  return `[${JSON.stringify(name)}]`;

}

export function find_explorer_path(nodes: readonly explorer_node[], id: string, parent = "game"): string {

  for (const node of nodes) {

    const __path = parent === "game"
      ? `game:GetService(${JSON.stringify(node.class_name)})`
      : `${parent}${format_explorer_segment(node.name)}`;

    if (node.id === id) return __path;

    const __found = find_explorer_path(node.children ?? [], id, __path);

    if (__found) return __found;

  }

  return "";

}
