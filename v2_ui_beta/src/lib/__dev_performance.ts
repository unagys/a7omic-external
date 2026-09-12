/**begin trim react measures */
export function trim_react_measures() {

  if (typeof PerformanceObserver === "undefined") return () => undefined;

  // react 19.2 retains serialized props in the dev timing buffer (react/react#34803).
  const __observer = new PerformanceObserver((list) => {

    const __names = new Set<string>();

    for (const entry of list.getEntries()) {

      if (__names.has(entry.name)) continue;
      const __detail = (entry as PerformanceMeasure).detail as {

        devtools?: { track?: string; trackGroup?: string };

      } | null;

      if (__detail?.devtools?.track === "Components \u269b"
        || __detail?.devtools?.trackGroup === "Scheduler \u269b") __names.add(entry.name);

    }
    for (const name of __names) performance.clearMeasures(name);

  });

  __observer.observe({ type: "measure", buffered: true });

  return () => __observer.disconnect();

}
