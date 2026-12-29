import { afterEach, describe, expect, it, vi } from "vitest";
import { ApiError, errorText } from "./api";
import { load } from "./i18n-core";

function page(pathname: string, onLine = true) {
  vi.stubGlobal("navigator", { onLine });
  vi.stubGlobal("location", { pathname });
}
afterEach(() => vi.unstubAllGlobals());

describe("errorText", () => {
  it("shows English on an English page", () => {
    page("/settings");
    expect(errorText(new Error("x"))).toBe("The service could not connect. Try again.");
    expect(errorText(new ApiError(500, "The request failed. Try again.", "error.request"))).toBe(
      "The request failed. Try again.",
    );
  });
  it("shows a server detail as the server wrote it", () => {
    page("/settings");
    expect(errorText(new ApiError(400, "Handle is taken."))).toBe("Handle is taken.");
  });
  it("says that the device is offline", () => {
    page("/settings", false);
    expect(errorText(new ApiError(0, "x"))).toBe("You are offline. Connect to use your account.");
  });
  it("uses the language of the page once its catalog has loaded", async () => {
    page("/de/settings");
    errorText(new Error("x"));
    await load("de");
    expect(errorText(new Error("x"))).toBe(
      "Der Dienst konnte keine Verbindung herstellen. Versuche es erneut.",
    );
    expect(errorText(new ApiError(0, "x", "error.passkeyNotCreated"))).toBe(
      "Es wurde kein Passkey erstellt.",
    );
  });
});
