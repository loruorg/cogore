import site from "../../astro.config.mjs";
import { optionalRouteList, optionalRoutes } from "../../optional-routes.mjs";

// Each historical build needs its own real service worker, shell, sign-in and queue pages.
// The main build covers every route. Keep the same navigation and assets in these fixtures.
const routes = optionalRouteList().filter(([pattern]) =>
  ["/signin/link", "/challenges", "/[locale]/challenges", "/packs/[version]/[file]"].includes(
    pattern,
  ),
);
const shell = {
  name: "queue-shell",
  hooks: {
    "astro:config:setup": ({ injectRoute }) => {
      for (const name of ["index", "offline", "settings"]) {
        injectRoute({
          pattern: name === "index" ? "/" : `/${name}`,
          entrypoint: new URL(`../../src/pages/${name}.astro`, import.meta.url),
        });
      }
    },
  },
};
export default {
  ...site,
  srcDir: "./test/queue",
  build: { ...site.build, concurrency: 4 },
  integrations: [
    ...site.integrations.filter((integration) => integration.name !== "cogore-optional-routes"),
    optionalRoutes(process.env, routes),
    shell,
  ],
};
