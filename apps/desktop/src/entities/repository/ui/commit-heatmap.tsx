import { ChevronLeft, ChevronRight } from "lucide-react";
import { useMemo, useState } from "react";
import { Button } from "@shadcn-daisy/ui";
import { Cal } from "@/shared/ui/cal-heatmap";
import type { CommitDayCount } from "../api";

type CommitHeatmapProps = {
  activity: CommitDayCount[];
  /** Fixed "today" for stories and tests. */
  now?: Date;
};

/** Twelve months ending in the month `yearsBack` years before `now`. */
export function commitHeatmapWindow(now: Date, yearsBack: number) {
  const start = new Date(now.getFullYear() - yearsBack - 1, now.getMonth() + 1, 1);
  const end = new Date(now.getFullYear() - yearsBack, now.getMonth() + 1, 1);
  return { start, end };
}

const isoDay = (date: Date) =>
  `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
const monthLabel = (date: Date) => `${date.getFullYear()}.${String(date.getMonth() + 1).padStart(2, "0")}`;

export function CommitHeatmap({ activity, now }: CommitHeatmapProps) {
  const [yearsBack, setYearsBack] = useState(0);
  const today = useMemo(() => now ?? new Date(), [now]);
  const { start, end } = useMemo(() => commitHeatmapWindow(today, yearsBack), [today, yearsBack]);
  const data = useMemo(() => activity.map(({ date, count }) => ({ date, value: count })), [activity]);
  const from = isoDay(start);
  const until = isoDay(end);
  const total = activity.reduce((sum, day) => (day.date >= from && day.date < until ? sum + day.count : sum), 0);
  const earliest = activity[0]?.date;
  const lastMonth = new Date(end.getFullYear(), end.getMonth() - 1, 1);

  return (
    <div className="grid gap-2">
      <div className="flex items-center gap-2 text-sm">
        <Button
          variant="outline"
          size="sm"
          aria-label="이전 1년"
          disabled={!earliest || earliest >= from}
          onClick={() => setYearsBack((years) => years + 1)}
        >
          <ChevronLeft className="size-4" />
        </Button>
        <span className="font-mono text-xs">
          {monthLabel(start)} – {monthLabel(lastMonth)}
        </span>
        <Button
          variant="outline"
          size="sm"
          aria-label="다음 1년"
          disabled={yearsBack === 0}
          onClick={() => setYearsBack((years) => years - 1)}
        >
          <ChevronRight className="size-4" />
        </Button>
        <span className="text-xs text-muted-foreground">{total.toLocaleString()} commits</span>
      </div>
      <Cal data={data} startDate={start} />
    </div>
  );
}
