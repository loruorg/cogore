import { useEffect, useRef, useState } from "react";
import { useMessages } from "../../lib/i18n";

interface Widget {
  render(element: HTMLElement, options: Record<string, unknown>): string;
  remove(id: string): void;
}
declare global {
  interface Window {
    turnstile?: Widget;
  }
}
let script: Promise<void> | undefined;
function load() {
  if (window.turnstile) return Promise.resolve();
  script ??= new Promise<void>((resolve, reject) => {
    const element = document.createElement("script");
    element.src = "https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit";
    element.async = true;
    element.onload = () => resolve();
    element.onerror = () => {
      script = undefined;
      element.remove();
      reject(new Error("Check unavailable"));
    };
    document.head.append(element);
  });
  return script;
}
export function Turnstile({
  onToken,
  version = 0,
}: {
  onToken: (token: string) => void;
  version?: number;
}) {
  const host = useRef<HTMLDivElement>(null),
    callback = useRef(onToken);
  callback.current = onToken;
  const [failed, setFailed] = useState(false);
  const { t } = useMessages();
  // biome-ignore lint/correctness/useExhaustiveDependencies: A new version explicitly resets a used challenge.
  useEffect(() => {
    if (
      import.meta.env.PUBLIC_AUTH_TEST_MODE === "true" &&
      ["localhost", "127.0.0.1"].includes(location.hostname)
    ) {
      callback.current("local-browser-test-proof");
      return;
    }
    let cancelled = false,
      id: string | undefined;
    setFailed(false);
    callback.current("");
    const key = import.meta.env.PUBLIC_TURNSTILE_SITE_KEY;
    if (!key) {
      setFailed(true);
      return;
    }
    void load()
      .then(() => {
        if (cancelled || !host.current) return;
        id = window.turnstile?.render(host.current, {
          sitekey: key,
          theme: "auto",
          size: "flexible",
          callback: (token: string) => callback.current(token),
          "expired-callback": () => callback.current(""),
          "error-callback": () => {
            callback.current("");
            setFailed(true);
          },
        });
      })
      .catch(() => setFailed(true));
    return () => {
      cancelled = true;
      if (id) window.turnstile?.remove(id);
    };
  }, [version]);
  return (
    <div data-testid="bot-check">
      <div ref={host} />
      {failed && <p role="status">{t("auth.turnstile.failed")}</p>}
    </div>
  );
}
