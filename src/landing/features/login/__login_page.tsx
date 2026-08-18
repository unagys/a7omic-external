import { AnimatePresence, motion } from "motion/react";
import { useState, type FormEvent } from "react";

import __background from "../../../assets/__login_background.png";
import __logo from "../../../assets/__logo.svg";
import __web_background from "../../../assets/__web_background.png";

const __styles = {

  __back: "border-0 bg-transparent px-5 py-2 text-sm font-medium text-black/55 hover:text-black",
  __background: "pointer-events-none absolute inset-0 size-full object-cover",
  __card: "relative flex min-h-full w-[82%] flex-col items-center overflow-hidden rounded-[clamp(42px,4.5vw,86px)] border border-white/60 bg-white/50 px-8 pb-16 pt-[clamp(140px,25.4vh,292px)] shadow-[inset_0_1px_1px_rgba(255,255,255,0.72),0_30px_90px_rgba(33,65,173,0.18)] backdrop-blur-[34px] backdrop-saturate-150 max-[760px]:w-[90%]",
  __copy: "grid w-full justify-items-center gap-4 text-center",
  __discord: "flex h-[clamp(64px,10.4vh,120px)] w-full items-center justify-center rounded-full border-0 bg-[#0d0d0e] px-8 text-[clamp(20px,2.1vw,40px)] font-medium text-white shadow-[0_10px_30px_rgba(0,0,0,0.12)]",
  __error: "min-h-5 text-center text-sm font-medium text-[#9d2633]",
  __form: "grid w-full gap-2",
  __input: "h-[clamp(58px,8vh,82px)] w-full rounded-full border border-black/12 bg-white/20 px-7 text-center text-[clamp(17px,2vw,26px)] text-black outline-none placeholder:text-black/55 focus:border-black/30 focus:bg-white/35",
  __key_button: "flex h-[clamp(64px,10.4vh,120px)] w-full items-center justify-center rounded-full border border-black/10 bg-white/5 px-8 text-[clamp(20px,2.1vw,40px)] font-medium text-black shadow-[inset_0_1px_rgba(255,255,255,0.35)]",
  __logo: "h-auto w-[clamp(68px,8vw,112px)] brightness-0",
  __page: "relative flex size-full min-h-[560px] min-w-0 items-start justify-center overflow-hidden bg-[#8eabef] pt-[7.8vh]",
  __stack: "mt-[clamp(52px,9vh,108px)] grid w-[min(39%,600px)] min-w-[360px] gap-[clamp(34px,6.2vh,72px)] max-[760px]:w-[72%] max-[760px]:min-w-0",
  __submit: "h-[clamp(58px,8vh,82px)] rounded-full border-0 bg-[#0d0d0e] px-8 text-[clamp(17px,2vw,26px)] font-medium text-white",
  __title: "m-0 whitespace-nowrap text-[clamp(38px,4.2vw,70px)] font-medium tracking-[-0.045em] text-black",

} as const;

interface __login_page_props {
  on_login: () => void;
}

/**begin __login_page */
export function __LoginPage({ on_login }: __login_page_props) {

  const [key_open, set_key_open]       = useState(false);
  const [license_key, set_license_key] = useState("");
  const [error, set_error]             = useState<string | null>(null);
  const __background_src               = document.documentElement.dataset.host === "web" ? __web_background : __background;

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
    set_key_open(true);

  };

  const handle_back = () => {

    set_error(null);
    set_key_open(false);

  };

  return (

    <motion.main className={__styles.__page} exit={{ opacity: 0 }}>
      <img alt="" aria-hidden="true" className={__styles.__background} draggable={false} src={__background_src} />
      <section aria-labelledby="login_title" className={__styles.__card}>
        <div className={__styles.__copy}>
          <img alt="Fatomic" className={__styles.__logo} draggable={false} src={__logo} />
          <div className={__styles.__stack}>
            <h1 className={__styles.__title} id="login_title">Welcome to Fatomic</h1>
            <AnimatePresence initial={false} mode="wait">
              {key_open ? (
                <motion.form
                  animate={{ opacity: 1, y: 0 }}
                  className={__styles.__form}
                  exit={{ opacity: 0, y: 8 }}
                  initial={{ opacity: 0, y: 8 }}
                  key="license"
                  onSubmit={handle_key}
                  transition={{ duration: 0.18 }}
                >
                  <input
                    aria-label="License key"
                    autoComplete="off"
                    autoFocus
                    className={__styles.__input}
                    onChange={(event) => set_license_key(event.target.value)}
                    placeholder="Enter license key"
                    spellCheck={false}
                    type="password"
                    value={license_key}
                  />
                  <motion.button className={__styles.__submit} type="submit" whileHover={{ scale: 1.012 }} whileTap={{ scale: 0.985 }}>
                    Continue
                  </motion.button>
                  <p aria-live="polite" className={__styles.__error}>{error ?? ""}</p>
                  <motion.button className={__styles.__back} onClick={handle_back} type="button" whileTap={{ scale: 0.97 }}>
                    Back
                  </motion.button>
                </motion.form>
              ) : (
                <motion.div
                  animate={{ opacity: 1, y: 0 }}
                  className="grid gap-[clamp(22px,4vh,48px)]"
                  exit={{ opacity: 0, y: -8 }}
                  initial={{ opacity: 0, y: -8 }}
                  key="choices"
                  transition={{ duration: 0.18 }}
                >
                  <motion.button className={__styles.__discord} onClick={handle_discord} type="button" whileHover={{ scale: 1.012 }} whileTap={{ scale: 0.985 }}>
                    Continue with Discord
                  </motion.button>
                  <motion.button className={__styles.__key_button} onClick={handle_open_key} type="button" whileHover={{ backgroundColor: "rgba(255,255,255,0.16)" }} whileTap={{ scale: 0.985 }}>
                    Enter license key
                  </motion.button>
                </motion.div>
              )}
            </AnimatePresence>
          </div>
        </div>
      </section>
    </motion.main>

  );

}
