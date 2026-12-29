import site from "../../apps/web/astro.config.mjs";

// Page generation can overlap while each page waits for its assets.
export default { ...site, build: { ...site.build, concurrency: 4 } };
