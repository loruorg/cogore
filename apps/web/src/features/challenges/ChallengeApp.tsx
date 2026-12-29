import type { CatalogDefaults } from "@cogore/board";
import { type Locale, localePath, type Messages, message } from "@cogore/i18n";
import type { BuiltChallenge, ChallengeText, PartSpec, PriceTable } from "@cogore/schema";
import StageFlow from "./StageFlow";

export interface ChallengeProps {
  challenge: BuiltChallenge;
  words: ChallengeText;
  prices: Record<string, PriceTable>;
  catalog: PartSpec[];
  defaults: CatalogDefaults;
  contentVersion: string;
  simVersion: string;
  locale: Locale;
  messages: Messages;
  artwork: { svg: string; parts: { type: string; count: number; name: string }[] };
  prerequisites: { id: string; title: string; href: string }[];
}

/** A challenge page (`/c/<id>`): the shared stage flow with the challenge text. */
export default function ChallengeApp(props: ChallengeProps) {
  return (
    <StageFlow
      {...props}
      kind="challenge"
      back={{
        href: localePath("/challenges", props.locale),
        label: message("nav.challenges", props.messages),
      }}
    />
  );
}
