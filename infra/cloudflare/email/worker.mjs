/**
 * Cogore email Worker, main module (docs/deploy.md, section "Email"). The logic and the
 * protocol are in send.mjs. workerd reads every named export of this file as an
 * entrypoint, so it exports only the handler and the Durable Object class.
 */
import { createHandler, SendLog } from "./send.mjs";

export { SendLog };
export default createHandler();
