import { get_icon } from "./icons/__services";
import type { radar_icon, radar_resources } from "./__radar_canvas";

const __radar_icons = {

  local: ["compass-pointer", "#f1f7f7"],
  player: ["user", "#9ad6e5"],
  killer: ["sword", "#ef777d"],
  generator: ["bolt", "#efc56f"],
  pallet: ["building-blocks", "#90c6a5"],
  window: ["window", "#87b9d2"],
  gate: ["door", "#e1ded3"],
  hook: ["hook", "#c2a0cf"],
  hatch: ["home-roof-door", "#c4bc96"],
  chase: ["target-arrow", "#9ac8ca"],
  hazard: ["warning-sign", "#d8a29c"],
  scp: ["eye-open", "#b7a5c8"]

} satisfies Record<radar_icon, readonly [string, string]>;

let __icon_cache: Promise<radar_resources["icons"]> | null = null;

async function tint_icon(name: string, color: string): Promise<ImageBitmap> {

  const image = new Image();
  image.decoding = "async";
  image.src = get_icon(name);
  await image.decode();

  const canvas  = new OffscreenCanvas(48, 48);
  const context = canvas.getContext("2d");
  if (!context) throw new Error("Radar icon canvas is unavailable");
  context.drawImage(image, 0, 0, 48, 48);
  context.globalCompositeOperation = "source-in";
  context.fillStyle = color;
  context.fillRect(0, 0, 48, 48);

  return canvas.transferToImageBitmap();

}

/**begin load radar icons */
export function load_radar_icons(): Promise<radar_resources["icons"]> {

  if (
    typeof OffscreenCanvas === "undefined" ||
    typeof Image === "undefined" ||
    typeof Image.prototype.decode !== "function"
  ) {
    return Promise.resolve({});
  }
  __icon_cache ??= Promise.all(
    Object.entries(__radar_icons).map(async ([key, [name, color]]) => [key, await tint_icon(name, color)] as const)
  )
    .then((icons) => Object.fromEntries(icons) as radar_resources["icons"])
    .catch((reason) => {

      console.warn("Radar icons are unavailable", reason);
      return {};

    });
  return __icon_cache;

}
