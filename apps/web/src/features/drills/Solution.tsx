import type { Draw } from "@cogore/study/drill";
import type { Translate } from "../../lib/i18n";

export interface LessonLink {
  title: string;
  href: string;
}
export function LessonLinks({ links }: { links: readonly LessonLink[] }) {
  return (
    <ul className="drill-lessons">
      {links.map((link) => (
        <li key={link.href}>
          <a href={link.href}>{link.title}</a>
        </li>
      ))}
    </ul>
  );
}
export function Solution({
  draw,
  lessons,
  t,
}: {
  draw: Draw;
  lessons: readonly LessonLink[];
  t: Translate;
}) {
  return (
    <div className="drill-solution">
      <h3>{t("drills.steps")}</h3>
      <ol>
        {draw.steps.map((step) => (
          <li key={step}>{step}</li>
        ))}
      </ol>
      {draw.anchor && (
        <>
          <h3>{t("drills.shortcut")}</h3>
          <p>{draw.anchor}</p>
        </>
      )}
      {lessons.length > 0 && (
        <>
          <h3>{t("drills.lessons")}</h3>
          <LessonLinks links={lessons} />
        </>
      )}
    </div>
  );
}
