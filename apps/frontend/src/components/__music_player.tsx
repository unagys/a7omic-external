import { RiFolderMusicLine, RiPauseFill, RiPlayFill, RiRestartLine } from "@remixicon/react";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useEffect, useRef, useState } from "react";

type props = {
  visible: boolean;
};

function format_time(value: number) {

  if (!Number.isFinite(value) || value < 0) return "0:00";
  const minutes = Math.floor(value / 60);
  const seconds = Math.floor(value % 60);

  return `${minutes}:${String(seconds).padStart(2, "0")}`;

}

/**begin music player */
export function __music_player({ visible }: props) {

  const [current, set_current]   = useState(0);
  const [duration, set_duration] = useState(0);
  const [error, set_error]       = useState<string | null>(null);
  const [playing, set_playing]   = useState(false);
  const [source, set_source]     = useState<string | null>(null);
  const [title, set_title]       = useState("Choose a local track");
  const [volume, set_volume]     = useState(0.72);
  const __audio                  = useRef<HTMLAudioElement>(null);
  const __picker                 = useRef<HTMLInputElement>(null);
  const __reduced_motion         = useReducedMotion();

  useEffect(
    () => () => {

      if (source) URL.revokeObjectURL(source);

    },
    [source]
  );

  useEffect(() => {

    if (__audio.current) __audio.current.volume = volume;

  }, [volume]);

  useEffect(() => {

    if (visible) return;
    __audio.current?.pause();
    set_playing(false);

  }, [visible]);

  async function toggle_playback() {

    const audio = __audio.current;

    if (!audio || !source) {
      __picker.current?.click();
      return;
    }
    set_error(null);
    try {
      if (audio.paused) await audio.play();
      else audio.pause();
    } catch (reason) {
      set_error(reason instanceof Error ? reason.message : String(reason));
    }

  }

  function choose_track(file: File | undefined) {

    if (!file) return;
    const next = URL.createObjectURL(file);

    set_source(next);
    set_title(file.name.replace(/\.[^.]+$/, "") || file.name);
    set_current(0);
    set_duration(0);
    set_error(null);

  }

  function restart() {

    const audio = __audio.current;

    if (!audio) return;
    audio.currentTime = 0;
    set_current(0);

  }

  return (

    <AnimatePresence initial={false}>
      {visible ? (
        <motion.aside
          animate    = {{ filter: "blur(0px)", opacity: 1, y: 0 }}
          aria-label = "Music player"
          className  = "pointer-events-auto absolute right-8 bottom-24 z-50 w-[310px] rounded-2xl border border-settings-border bg-v2-tooltip p-3.5 text-settings-text-primary shadow-[0_16px_38px_rgba(0,0,0,0.26)] backdrop-blur-xl"
          exit       = {{ filter: __reduced_motion ? "blur(0px)" : "blur(4px)", opacity: 0, y: __reduced_motion ? 0 : 8 }}
          initial    = {{ filter: __reduced_motion ? "blur(0px)" : "blur(4px)", opacity: 0, y: __reduced_motion ? 0 : 8 }}
          transition = {{ duration: __reduced_motion ? 0 : 0.2, ease: [0.22, 1, 0.36, 1] }}
        >
          <audio
            onDurationChange={(event) =>
              set_duration(Number.isFinite(event.currentTarget.duration) ? event.currentTarget.duration : 0)
            }
            onEnded      = {() => set_playing(false)}
            onPause      = {() => set_playing(false)}
            onPlay       = {() => set_playing(true)}
            onTimeUpdate = {(event) => set_current(event.currentTarget.currentTime)}
            ref          = {__audio}
            src          = {source ?? undefined}
          />
          <input
            accept     = "audio/*"
            aria-label = "Choose local audio"
            className  = "sr-only"
            onChange   = {(event) => choose_track(event.target.files?.[0])}
            ref        = {__picker}
            type       = "file"
          />
          <div className="flex items-center gap-3">
            <div
              aria-hidden = "true"
              className   = "grid size-12 shrink-0 place-items-center rounded-xl bg-[radial-gradient(circle_at_30%_20%,#8caeff_0%,#4468c8_42%,#181f39_100%)] shadow-inner"
            >
              <RiFolderMusicLine className="size-6 text-white/88" />
            </div>
            <div className="min-w-0 flex-1">
              <p className="m-0 truncate text-[13px] font-semibold tracking-[-0.01em]">{title}</p>
              <p className="mt-1 mb-0 text-[11px] text-settings-text-secondary">Local audio</p>
            </div>
            <motion.button
              aria-label = "Choose track"
              className  = "grid size-8 cursor-pointer place-items-center rounded-full border-0 bg-settings-primary-hover text-settings-text-primary"
              onClick    = {() => __picker.current?.click()}
              type       = "button"
              whileTap   = {{ scale: __reduced_motion ? 1 : 0.92 }}
            >
              <RiFolderMusicLine className="size-4" />
            </motion.button>
          </div>
          <input
            aria-label = "Music position"
            className  = "mt-3 h-1 w-full cursor-pointer accent-[#6f96ed]"
            disabled   = {!source || duration <= 0}
            max        = {Math.max(duration, 1)}
            min        = {0}
            onChange={(event) => {

              const next = Number(event.target.value);

              if (__audio.current) __audio.current.currentTime = next;
              set_current(next);

            }}
            step  = {0.1}
            type  = "range"
            value = {Math.min(current, Math.max(duration, 1))}
          />
          <div className="mt-1 flex justify-between text-[10px] text-settings-text-secondary">
            <span>{format_time(current)}</span>
            <span>{format_time(duration)}</span>
          </div>
          <div className="mt-2 flex items-center justify-between">
            <div className="flex items-center gap-2">
              <motion.button
                aria-label = "Restart track"
                className  = "grid size-8 cursor-pointer place-items-center rounded-full border-0 bg-settings-primary-hover text-settings-text-primary"
                disabled   = {!source}
                onClick    = {restart}
                type       = "button"
                whileTap   = {{ scale: __reduced_motion ? 1 : 0.9 }}
              >
                <RiRestartLine className="size-4" />
              </motion.button>
              <motion.button
                aria-label = {playing ? "Pause track" : "Play track"}
                className  = "grid size-10 cursor-pointer place-items-center rounded-full border-0 bg-settings-text-primary text-settings-primary disabled:opacity-45"
                onClick    = {() => void toggle_playback()}
                type       = "button"
                whileTap   = {{ scale: __reduced_motion ? 1 : 0.92 }}
              >
                {playing ? <RiPauseFill className="size-5" /> : <RiPlayFill className="size-5" />}
              </motion.button>
            </div>
            <label className="flex items-center gap-2 text-[10px] text-settings-text-secondary">
              VOL<input
                aria-label = "Music volume"
                className  = "h-1 w-24 cursor-pointer accent-[#6f96ed]"
                max        = {1}
                min        = {0}
                onChange={(event) => {

                  const next = Number(event.target.value);

                  set_volume(next);
                  if (__audio.current) __audio.current.volume = next;

                }}
                step  = {0.01}
                type  = "range"
                value = {volume}
              />
            </label>
          </div>
          {error ? (
            <p className="mt-2 mb-0 text-[11px] text-v2-danger" role="alert">
              {error}
            </p>
          ) : null}
        </motion.aside>
      ) : null}
    </AnimatePresence>

  );

}
