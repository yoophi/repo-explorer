import { Fragment, useId } from "react";
import { Skeleton } from "@shadcn-daisy/ui/feedback";

const colors = [
  "bg-muted",
  "bg-emerald-100 dark:bg-emerald-950",
  "bg-emerald-300 dark:bg-emerald-800",
  "bg-emerald-500 dark:bg-emerald-600",
  "bg-emerald-700 dark:bg-emerald-400",
];
const monthFormat = new Intl.DateTimeFormat("en", { month: "short" });
const dateFormat = new Intl.DateTimeFormat("en", { dateStyle: "medium" });
const numberFormat = new Intl.NumberFormat("en");

function dateKey(date: Date) {
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return `${date.getFullYear()}-${month}-${day}`;
}

function activityDays(start: number, end: number, counts: Record<string, number>) {
  const first = new Date(start * 1000);
  const date = new Date(first);
  const days = [];
  for (let slot = first.getDay(); date.getTime() < end * 1000; slot += 1) {
    const key = dateKey(date);
    days.push({
      key,
      label: dateFormat.format(date),
      month: date.getDate() === 1 ? monthFormat.format(date) : null,
      column: Math.floor(slot / 7) + 2,
      weekday: date.getDay(),
      count: counts[key] ?? 0,
    });
    date.setDate(date.getDate() + 1);
  }
  return days;
}

type CommitActivityHeatmapProps = {
  start: number;
  end: number;
  counts: Record<string, number> | undefined;
  loading?: boolean;
  error?: boolean;
  onRetry?: () => void;
};

export function CommitActivityHeatmap({
  start,
  end,
  counts,
  loading,
  error,
  onRetry,
}: CommitActivityHeatmapProps) {
  const headingId = useId();
  const days = counts ? activityDays(start, end, counts) : [];
  const total = days.reduce((sum, day) => sum + day.count, 0);
  const activeCounts = days.map((day) => day.count).filter((count) => count > 0).sort((a, b) => a - b);
  const upper = Math.max(5, activeCounts[Math.floor((activeCounts.length - 1) * 0.9)] ?? 0);

  return (
    <section aria-labelledby={headingId} className="min-w-0 rounded-md border bg-card p-4">
      <h3 id={headingId} className="text-sm font-semibold">Commit activity</h3>
      {loading ? (
        <div role="status">
          <span className="sr-only">Loading commits…</span>
          {/* Sized like the rendered grid so the layout does not jump when data arrives. */}
          <Skeleton className="mt-1 h-5 w-48" />
          <Skeleton className="mt-3 h-[107px] w-[721px] max-w-full" />
        </div>
      ) : null}
      {error ? (
        <p className="mt-2 text-sm text-muted-foreground" role="status">
          Could not load commit activity.
          {onRetry ? <button className="ml-2 underline" type="button" onClick={onRetry}>Retry</button> : null}
        </p>
      ) : null}
      {counts ? (
        <>
          <p className="mt-1 text-sm text-muted-foreground">
            {numberFormat.format(total)} {total === 1 ? "commit" : "commits"} in the past year
          </p>
          <div
            aria-label="Daily commit counts"
            className="mt-3 overflow-x-auto pb-2"
            role="region"
            tabIndex={0}
          >
            <div className="grid w-max auto-cols-[0.625rem] grid-cols-[2rem] grid-rows-[1rem_repeat(7,0.625rem)] items-stretch gap-[3px]" role="list">
              {["Mon", "Wed", "Fri"].map((label, index) => (
                <span aria-hidden="true" key={label} className="self-center text-[10px] text-muted-foreground" style={{ gridColumn: 1, gridRow: 3 + index * 2 }}>
                  {label}
                </span>
              ))}
              {days.map((day) => {
                const level = Math.min(4, Math.ceil((day.count * 4) / upper));
                const label = `${day.label}: ${numberFormat.format(day.count)} ${day.count === 1 ? "commit" : "commits"}`;
                return (
                  <Fragment key={day.key}>
                    {day.month ? (
                      <span aria-hidden="true" className="text-[10px] text-muted-foreground" style={{ gridColumn: day.column, gridRow: 1 }}>
                        {day.month}
                      </span>
                    ) : null}
                    <span
                      aria-label={label}
                      className={`rounded-[2px] ${colors[level]}`}
                      role="listitem"
                      style={{ gridColumn: day.column, gridRow: day.weekday + 2 }}
                      title={label}
                    />
                  </Fragment>
                );
              })}
            </div>
          </div>
          <div className="mt-1 flex items-center justify-end gap-1 text-xs text-muted-foreground">
            <span>Less</span>
            {colors.map((color) => <span aria-hidden="true" key={color} className={`size-2.5 rounded-[2px] ${color}`} />)}
            <span>More</span>
          </div>
        </>
      ) : null}
    </section>
  );
}
