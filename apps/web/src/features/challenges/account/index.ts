import { createAccountService } from "./service";

export { hasGuestChallengeProgress, setGuestChallengeChoiceLocked } from "./consent";
export { openChallengeDB } from "./db";
export { createAccountService, type Dependencies } from "./service";
export type { AccountView, Scope } from "./types";
export { AccountError } from "./types";

const service = createAccountService();
export const readAccountProgress = service.read;
export const startAccountAttempt = service.start;
export const adoptGuestProgress = service.adopt;
export const commitAccountProgress = service.commit;
export const flushChallengeAccount = service.flush;
export const hydrateChallengeAccount = service.hydrate;
