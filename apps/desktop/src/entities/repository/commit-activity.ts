export function commitActivityRange(today = new Date()) {
  const year = today.getFullYear();
  const month = today.getMonth();
  const day = today.getDate();
  const lastDayOfStartMonth = new Date(year - 1, month + 1, 0).getDate();
  const start = new Date(year - 1, month, Math.min(day, lastDayOfStartMonth) + 1);
  const end = new Date(year, month, day + 1);

  return { start: start.getTime() / 1000, end: end.getTime() / 1000 };
}
