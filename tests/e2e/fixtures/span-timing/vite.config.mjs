import { fileURLToPath } from "node:url";

const from = (path) => fileURLToPath(new URL(path, import.meta.url));
export default {
  root: from("."),
  // Use the renderer choice of the main browser build on software WebGL hosts.
  define: { "import.meta.env.PUBLIC_AUTH_TEST_MODE": JSON.stringify("true") },
  resolve: {
    alias: {
      react: from("../../../../apps/web/node_modules/react"),
      "react-dom": from("../../../../apps/web/node_modules/react-dom"),
    },
  },
  build: { target: "es2022", emptyOutDir: true },
};
