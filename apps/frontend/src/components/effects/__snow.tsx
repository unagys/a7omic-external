import { motion } from "motion/react";

const __flakes = Array.from({ length: 28 }, (_, index) => ({
  delay: (index * 0.47) % 8,
  drift: ((index * 29) % 70) - 35,
  duration: 7 + (index % 6),
  left: (index * 37) % 100,
  opacity: 0.22 + (index % 5) * 0.08,
  size: 2 + (index % 4)
}));

type snow_effect_props = {
  reduced: boolean;
};

/**begin application snow effect */
export function __snow_effect({ reduced }: snow_effect_props) {

  return (

    <div aria-hidden="true" className="pointer-events-none absolute inset-0 z-[1] overflow-hidden">
      {__flakes.map((flake, index) => (
        <motion.span
          animate={
            reduced
              ? { opacity: flake.opacity }
              : {
                  opacity: [0, flake.opacity, flake.opacity, 0],
                  x: [0, flake.drift],
                  y: ["-4vh", "104vh"]
                }
          }
          className = "absolute top-0 rounded-full bg-white"
          initial   = {reduced ? false : { opacity: 0, x: 0, y: "-4vh" }}
          key       = {index}
          style     = {{ height: flake.size, left: `${flake.left}%`, width: flake.size }}
          {...(!reduced
            ? {
                transition: {
                  delay: flake.delay,
                  duration: flake.duration,
                  ease: "linear",
                  repeat: Infinity
                }
              }
            : {})}
        />
      ))}
    </div>

  );

}
