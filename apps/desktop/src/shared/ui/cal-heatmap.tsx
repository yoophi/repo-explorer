// Ported from ~/support/github-pr-viewer src/renderer/src/shared/ui/cal-heatmap.tsx
import CalHeatmap from "cal-heatmap";
// cal-heatmap reaches d3-transition only through "d3", whose sideEffects:false lets production builds drop it.
import "d3-transition";
import "cal-heatmap/cal-heatmap.css";
import { useEffect, useRef } from "react";

export type CalDatum = { date: string; value: number };

type CalProps = {
  data: CalDatum[];
  startDate: Date;
  range?: number;
};

export function Cal({ data, startDate, range = 12 }: CalProps) {
  const calRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const element = calRef.current;
    if (!element) return;
    element.innerHTML = "";
    let cancelled = false;
    const cal = new CalHeatmap();
    // A fixed [0..5] domain paints busy repositories solid; cap at the 90th percentile (minimum 5).
    const values = data.map((d) => d.value).sort((x, y) => x - y);
    const upper = Math.max(5, values[Math.floor((values.length - 1) * 0.9)] ?? 0);

    void cal
      .paint({
        itemSelector: element,
        animationDuration: 0,
        theme: "light",
        // cal-heatmap puts a local midnight on the 1st into the previous month; mid-month avoids the boundary.
        date: { start: new Date(startDate.getFullYear(), startDate.getMonth(), 15) },
        data: { source: data, x: "date", y: "value" },
        range,
        scale: { color: { type: "quantize", scheme: "Greens", domain: [0, upper] } },
        domain: { type: "month" },
        subDomain: { type: "day" },
      })
      .then(() => {
        if (cancelled) return;
        // Overlapping paints (StrictMode re-run) can leave a second svg behind.
        element.querySelectorAll("svg.ch-container").forEach((svg, index) => {
          if (index > 0) svg.remove();
        });
      });
    // CalHeatmap instances leak unless destroyed.
    return () => {
      cancelled = true;
      void cal.destroy();
    };
  }, [data, startDate, range]);

  return <div ref={calRef} className="overflow-x-auto" />;
}
