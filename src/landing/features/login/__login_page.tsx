import { AnimatePresence, motion } from "motion/react";
import { useState, type FormEvent } from "react";

import __card_background from "../../../assets/__login_intro_background.png";
import __native_background from "../../../assets/__login_background.png";
import __discord from "../../../assets/icons/central-icons-fill/discord.svg";
import __logo from "../../../assets/__logo.svg";
import __web_background from "../../../assets/__web_background.png";

const __styles = {

  __back: "w-fit border-0 bg-transparent px-1 py-1 text-[12px] font-medium text-white/70 hover:text-white",
  __brand: "m-0 text-[clamp(34px,5.8vh,46px)] leading-[0.92] font-semibold tracking-[-0.065em] text-[#151515]",
  __card: "relative aspect-[0.64] h-[min(680px,calc(100%-40px))] max-h-full w-auto max-w-[calc(100%-40px)] overflow-hidden rounded-[42px] bg-white shadow-[0_30px_90px_rgba(0,0,0,0.48)]",
  __choice: "flex min-h-[52px] w-full items-center justify-between gap-4 border-0 bg-transparent p-0 text-left text-[clamp(18px,3vh,23px)] leading-[1.05] font-normal tracking-[-0.035em] text-white",
  __choice_arrow: "grid size-[44px] shrink-0 place-items-center rounded-full bg-white text-[27px] leading-none font-normal text-[#607de4]",
  __choice_copy: "flex min-w-0 items-center gap-2.5",
  __discord_icon: "size-5 shrink-0 brightness-0 invert",
  __error: "min-h-5 text-[11px] font-medium text-white/90",
  __eyebrow: "m-0 text-[clamp(20px,3.2vh,27px)] leading-[1.03] font-normal tracking-[-0.04em] text-[#171717]",
  __form: "grid w-full gap-2.5",
  __input: "h-[50px] w-full rounded-[16px] border border-white/70 bg-white/80 px-4 text-[13px] font-medium text-[#18245a] shadow-[0_10px_30px_rgba(31,53,130,0.16)] outline-none placeholder:text-[#6878ad] focus:border-white focus:bg-white",
  __intro: "grid gap-5",
  __key_button: "w-fit rounded-full border border-white bg-white px-4 py-2.5 text-[12px] font-semibold text-[#151515] shadow-[0_8px_22px_rgba(30,50,120,0.14)] hover:bg-[#f4f4f4]",
  __logo: "absolute top-9 right-8 w-[48px] brightness-0 opacity-[0.11]",
  __page: "fixed inset-0 grid min-h-[560px] min-w-0 place-items-center overflow-hidden bg-[#0b0c10] p-5 sm:p-7",
  __primary: "flex min-h-[62px] w-full items-center justify-between gap-3 border-0 bg-transparent p-0 text-left text-[clamp(34px,6vh,52px)] leading-[0.9] font-semibold tracking-[-0.065em] text-white",
  __primary_arrow: "grid size-[46px] shrink-0 place-items-center rounded-full bg-white text-[28px] leading-none font-normal text-[#607de4]",
  __submit: "h-[50px] rounded-[16px] border border-white bg-white px-5 text-[13px] font-semibold text-[#263979] shadow-[0_10px_30px_rgba(31,53,130,0.2)]",
  __tagline: "m-0 max-w-[280px] text-[clamp(20px,3.7vh,28px)] leading-[1.02] font-normal tracking-[-0.045em] text-white",
  __stage_shade: "pointer-events-none absolute inset-0 bg-black/20",
  __stage_visual: "pointer-events-none absolute inset-0 size-full object-cover opacity-80",
  __top: "relative z-10 grid gap-2 px-[clamp(28px,5.2vh,40px)] pt-[clamp(32px,5.6vh,44px)]",
  __visual: "pointer-events-none absolute inset-0 size-full object-cover",
  __bottom: "absolute inset-x-0 bottom-0 z-10 px-[clamp(28px,5.2vh,40px)] pb-[clamp(38px,6.5vh,52px)]",

} as const;

type __login_stage = "intro" | "choices" | "license";

interface __login_page_props {
  on_login: () => void;
}

/**begin __login_page */
export function __LoginPage({ on_login }: __login_page_props) {

  const [stage, set_stage]             = useState<__login_stage>("intro");
  const [license_key, set_license_key] = useState("");
  const [error, set_error]             = useState<string | null>(null);
  const __stage_background             = document.documentElement.dataset.host === "web" ? __web_background : __native_background;

  const handle_begin = () => {

    set_error(null);
    set_stage("choices");

  };

  const handle_discord = () => {

    set_error(null);
    on_login();

  };

  const handle_key = (event: FormEvent<HTMLFormElement>) => {

    event.preventDefault();
    if (!license_key.trim()) {
      set_error("Enter a license key to continue.");
      return;
    }
    set_error(null);
    on_login();

  };

  const handle_open_key = () => {

    set_error(null);
    set_stage("license");

  };

  const handle_back = () => {

    set_error(null);
    set_stage(stage === "license" ? "choices" : "intro");

  };

  return (

    <motion.main animate={{ opacity: 1 }} className={__styles.__page} data-tauri-drag-region exit={{ opacity: 0 }} initial={{ opacity: 0 }} transition={{ duration: 0.38 }}>
      <img alt="" aria-hidden="true" className={__styles.__stage_visual} draggable={false} src={__stage_background} />
      <div aria-hidden="true" className={__styles.__stage_shade} />
      <section aria-labelledby="login_title" className={__styles.__card}>
        <img alt="" aria-hidden="true" className={__styles.__visual} draggable={false} src={__card_background} />
        <img alt="" aria-hidden="true" className={__styles.__logo} draggable={false} src={__logo} />

        <header className={__styles.__top}>
          <p className={__styles.__eyebrow}>Welcome to</p>
          <h1 className={__styles.__brand} id="login_title">Atomic</h1>
        </header>

        <div className={__styles.__bottom}>
          <AnimatePresence initial={false} mode="wait">
            {stage === "intro" ? (
              <motion.div
                animate={{ opacity: 1, y: 0 }}
                className={__styles.__intro}
                exit={{ opacity: 0, y: -14 }}
                initial={{ opacity: 0, y: 14 }}
                key="intro"
                transition={{ duration: 0.24 }}
              >
                <p className={__styles.__tagline}>Your edge, ready when you are.</p>
                <motion.button className={__styles.__primary} onClick={handle_begin} type="button" whileHover={{ x: 4 }} whileTap={{ scale: 0.985 }}>
                  <span>Get started</span>
                  <span aria-hidden="true" className={__styles.__primary_arrow}>→</span>
                </motion.button>
              </motion.div>
            ) : stage === "choices" ? (
              <motion.div
                animate={{ opacity: 1, y: 0 }}
                className="grid gap-4"
                exit={{ opacity: 0, y: -14 }}
                initial={{ opacity: 0, y: 14 }}
                key="choices"
                transition={{ duration: 0.24 }}
              >
                <p className={__styles.__tagline}>Choose how you want to continue.</p>
                <motion.button className={__styles.__choice} onClick={handle_discord} type="button" whileHover={{ x: 4 }} whileTap={{ scale: 0.985 }}>
                  <span className={__styles.__choice_copy}>
                    <img alt="" aria-hidden="true" className={__styles.__discord_icon} draggable={false} src={__discord} />
                    <span>Continue with Discord</span>
                  </span>
                  <span aria-hidden="true" className={__styles.__choice_arrow}>→</span>
                </motion.button>
                <motion.button className={__styles.__key_button} onClick={handle_open_key} type="button" whileTap={{ scale: 0.975 }}>
                  Enter license key
                </motion.button>
                <motion.button className={__styles.__back} onClick={handle_back} type="button" whileTap={{ scale: 0.97 }}>
                  Back
                </motion.button>
              </motion.div>
            ) : (
              <motion.form
                animate={{ opacity: 1, y: 0 }}
                className={__styles.__form}
                exit={{ opacity: 0, y: 14 }}
                initial={{ opacity: 0, y: 14 }}
                key="license"
                onSubmit={handle_key}
                transition={{ duration: 0.24 }}
              >
                <p className={__styles.__tagline}>Enter your license key.</p>
                <input
                  aria-label="License key"
                  autoComplete="off"
                  autoFocus
                  className={__styles.__input}
                  onChange={(event) => set_license_key(event.target.value)}
                  placeholder="License key"
                  spellCheck={false}
                  type="password"
                  value={license_key}
                />
                <motion.button className={__styles.__submit} type="submit" whileHover={{ scale: 1.01 }} whileTap={{ scale: 0.985 }}>
                  Continue
                </motion.button>
                <p aria-live="polite" className={__styles.__error}>{error ?? ""}</p>
                <motion.button className={__styles.__back} onClick={handle_back} type="button" whileTap={{ scale: 0.97 }}>
                  Back
                </motion.button>
              </motion.form>
            )}
          </AnimatePresence>
        </div>
      </section>
    </motion.main>

  );

}
