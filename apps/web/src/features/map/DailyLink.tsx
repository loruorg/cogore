import { useEffect, useState } from "react";
import { dailyDay, dailyNumber, timeLeft } from "../../lib/daily-number";
import { type Translate, useMessages } from "../../lib/i18n";

const two = (value: number) => String(value).padStart(2, "0");

/**
 * The link to today's Daily. The server HTML says only "Daily": a static page cannot know
 * the date of the visit. In the browser the day and the time left come from the UTC date,
 * with no network request.
 */
export function DailyLink({ t }: { t: Translate }) {
  const { locale } = useMessages();
  const [now, setNow] = useState<number | null>(null);
  useEffect(() => {
    setNow(Date.now());
    const timer = setInterval(() => setNow(Date.now()), 30_000);
    return () => clearInterval(timer);
  }, []);
  const number = now === null ? undefined : dailyNumber(now);
  const left = now === null ? null : timeLeft(now);
  return (
    <a className="map-daily" href="/daily">
      {number && left
        ? t("map.daily", {
            date: dailyDay(number, locale, { month: "long", day: "numeric" }),
            time: `${two(left.hours)}:${two(left.minutes)}`,
          })
        : t("map.dailyPlain")}
    </a>
  );
}
