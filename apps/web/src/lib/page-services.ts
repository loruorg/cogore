// Capture install/update events before the optional React controls load.
import "../state/pwa-events";
import "./stale-build";
import { requestAutomaticUpload } from "../state/outbox-service";
import { deferredService } from "./deferred-service";
import { accountsEnabled } from "./features";
import { hasServiceFailure } from "./service-failures";

const boards = deferredService({
  id: "boards",
  load: () => import("../state/board-sync"),
  start: () => {}, // This module scans durable pending boards when it loads.
});
const offline = deferredService({
  id: "offline",
  load: () => import("./register-pwa"),
  start: (module) => module.registerOffline(),
  failed: () => document.dispatchEvent(new CustomEvent("cogore:offline-unavailable")),
});
const notice = document.querySelector<HTMLElement>("[data-service-notice]");
const reload = document.querySelector<HTMLElement>("[data-service-reload]");
const update = () => {
  if (notice) notice.hidden = !hasServiceFailure();
  if (reload) reload.hidden = !hasServiceFailure();
};
reload?.addEventListener("click", () => location.reload());
document.addEventListener("cogore:service-failure", update);
update();
if (accountsEnabled) {
  requestAutomaticUpload();
  boards.request();
}
offline.request();
