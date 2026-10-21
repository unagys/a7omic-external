import { motion, useReducedMotion } from "motion/react";

export type preview_game_id = "blade_ball" | "hypershot" | "universal" | "violence_district";

type game_preview_switcher_props = {
  active_game: preview_game_id;
  on_select: (game: preview_game_id) => void;
};

const __games: readonly { id: preview_game_id; label: string; name: string }[] = [

  { id: "violence_district", label: "VD", name: "Violence District" },
  { id: "hypershot", label: "Hypershot", name: "Hypershot" },
  { id: "blade_ball", label: "BB", name: "Blade Ball" },
  { id: "universal", label: "Universal", name: "Universal" }

];

/**begin game preview switcher */
export function __game_preview_switcher({ active_game, on_select }: game_preview_switcher_props) {

  const __reduced_motion = useReducedMotion();

  return (

    <motion.div
      animate    = {{ opacity: 1, scale: 1, y: 0 }}
      aria-label = "UI preview game"
      className  = "absolute top-4 left-4 z-50 flex h-10 items-center gap-1 rounded-full border border-settings-border bg-v2-panel p-1 pl-3 text-settings-text-primary shadow-[0_12px_32px_rgba(0,0,0,0.2)] backdrop-blur-[18px]"
      initial    = {{ opacity: 0, scale: __reduced_motion ? 1 : 0.97, y: __reduced_motion ? 0 : -6 }}
      role       = "toolbar"
      transition = {{ duration: __reduced_motion ? 0 : 0.2, ease: [0.22, 1, 0.36, 1] }}
    >
      <span className="mr-1 text-[10px] font-semibold tracking-[0.12em] text-settings-text-tertiary uppercase">
        ui only</span>
      {__games.map((game) => {

        const __active = active_game === game.id;

        return (

          <motion.button
            aria-label   = {`Preview ${game.name}`}
            aria-pressed = {__active}
            className    = {`relative h-8 cursor-pointer rounded-full border-0 bg-transparent px-3 text-[12px] font-semibold outline-none focus-visible:ring-2 focus-visible:ring-[#478af7] ${__active ? "text-settings-text-primary" : "text-settings-text-secondary"}`}
            key          = {game.id}
            onClick      = {() => on_select(game.id)}
            type         = "button"
            whileHover   = {__reduced_motion ? {} : { color: "var(--color-settings-text-primary)" }}
            whileTap     = {__reduced_motion ? {} : { scale: 0.96 }}
          >
            {__active ? (
              <motion.span
                className  = "absolute inset-0 rounded-full bg-v2-panel-inset-hover ring-1 ring-inset ring-settings-border"
                layoutId   = "active-web-preview-game"
                transition = {{ duration: __reduced_motion ? 0 : 0.2, ease: [0.22, 1, 0.36, 1] }}
              />
            ) : null}
            <span className="relative z-10">{game.label}</span>
          </motion.button>

        );

      })}
    </motion.div>

  );

}
