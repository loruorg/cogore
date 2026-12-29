import type { Picture, Side } from "@cogore/study/exchange";
import type { Translate } from "../../../lib/i18n";

export function Pictures({
  images = [],
  side,
  t,
}: {
  images?: Picture[] | undefined;
  side: Side;
  t: Translate;
}) {
  const unique = new Map(
    images.filter((image) => image.side === side).map((image) => [image.base64, image]),
  );
  return [...unique.values()].map((image) => (
    <img
      className="review-picture"
      key={image.base64}
      src={`data:image/${image.type};base64,${image.base64}`}
      alt={t("exchange.image")}
      loading="lazy"
    />
  ));
}
