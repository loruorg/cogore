import type { CatalogDefaults } from "@cogore/board";
import { type Locale, localePath, type Messages, message } from "@cogore/i18n";
import type { ChallengeText, PartSpec, PriceTable } from "@cogore/schema";
import { useMemo } from "react";
import { type PackedChallenge, unpackChallenge } from "./page-props";
import StageFlow from "./StageFlow";

export interface ChallengeProps {
  challenge: PackedChallenge;
  words: ChallengeText;
  prices: Record<string, PriceTable>;
  catalog: PartSpec[];
  defaults: CatalogDefaults;
  contentVersion: string;
  simVersion: string;
  locale: Locale;
  /** Empty on an English page: the island has the English words. */
  messages: Partial<Messages>;
  artwork: { svg: string; parts: { type: string; count: number; name: string }[] };
  prerequisites: { id: string; title: string; href: string }[];
}

/** A challenge page (`/c/<id>`): the shared stage flow with the challenge text. */
export default function ChallengeApp(props: ChallengeProps) {
  const challenge = useMemo(() => unpackChallenge(props.challenge), [props.challenge]);
  return (
    <StageFlow
      {...props}
      challenge={challenge}
      kind="challenge"
      back={{
        href: localePath("/challenges", props.locale),
        label: message("nav.challenges", props.messages),
      }}
    />
  );
}
