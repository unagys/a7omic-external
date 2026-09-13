import { useLayoutEffect, useRef, useState } from "react";

type output_level = "info" | "warning" | "error";
export type lua_output = { level: output_level; message: string; runId: string; sequence: number; timestampMs: number };
export type lua_notice = { id: string; level: output_level; message: string };
type line_props = { level: output_level; message: string; timestamp?: number };
type props = { output: readonly lua_output[]; notices: readonly lua_notice[] };

const __time = new Intl.DateTimeFormat(undefined, {

  hour: "2-digit",
  minute: "2-digit",
  second: "2-digit",
  hourCycle: "h23",

});
const __styles = {

  __console: "col-span-full row-start-3 min-h-0 min-w-0 overflow-auto rounded-[20px] bg-settings-secondary px-5 py-4 font-['Cascadia_Code',Consolas,monospace] text-[14px] leading-5 font-medium [overflow-anchor:none] [scrollbar-color:#404040_transparent] [scrollbar-width:thin] @max-[760px]/workspace:px-[14px] @max-[760px]/workspace:text-[12px]",
  __line: "m-0 flex gap-2 whitespace-pre-wrap text-settings-text-secondary [overflow-wrap:anywhere] data-[level=warning]:text-[#d9aa62] data-[level=error]:text-[#e77777]",

} as const;

function __LuaLine({ level, message, timestamp }: line_props) {

  const [observed] = useState(Date.now);
  const date       = new Date(timestamp ?? observed);

  return (

    <p className={__styles.__line} data-level={level}>
      <time className="shrink-0 whitespace-nowrap" dateTime={date.toISOString()}>[{__time.format(date)}]</time>
      <span className="min-w-0"><span className="sr-only">{level}: </span>{message}</span>
    </p>

  );

}

/**BEGIN lua console */
export function __LuaConsole({ output, notices }: props) {

  const __scroll     = useRef<HTMLDivElement>(null);
  const __content    = useRef<HTMLDivElement>(null);
  const __follow     = useRef(true);
  const __last       = output.at(-1);
  const __run        = useRef(__last?.runId);
  const __notice_key = JSON.stringify(notices);

  useLayoutEffect(() => {

    if (__run.current !== __last?.runId) {

      __run.current = __last?.runId;
      __follow.current = true;

    }
    if (__follow.current && __scroll.current) __scroll.current.scrollTop = __scroll.current.scrollHeight;

  }, [__last?.runId, __last?.sequence, output.length, __notice_key]);

  useLayoutEffect(() => {

    const scroll  = __scroll.current;
    const content = __content.current;

    if (!scroll || !content) return;

    const observer = new ResizeObserver(() => {

      if (__follow.current) scroll.scrollTop = scroll.scrollHeight;

    });

    observer.observe(scroll);
    observer.observe(content);

    return () => observer.disconnect();

  }, []);

  return (

    <div aria-label="LuaVM output" aria-live="polite" aria-relevant="additions text" className={__styles.__console} onScroll={(event) => {

      const scroll = event.currentTarget;

      __follow.current = scroll.scrollHeight - scroll.clientHeight - scroll.scrollTop <= 1;

    }} ref={__scroll} role="log">
      <div className="flex flex-col gap-2" ref={__content}>
        {notices.map((notice) => <__LuaLine key={`${notice.id}:${notice.message}`} level={notice.level} message={notice.message} />)}
        {output.map((line) => <__LuaLine key={`${line.runId}:${line.sequence}`} level={line.level} message={line.message} timestamp={line.timestampMs} />)}
      </div>
    </div>

  );

}
