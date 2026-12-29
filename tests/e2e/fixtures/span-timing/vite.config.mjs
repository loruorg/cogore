import { fileURLToPath } from "node:url";

const from = (path) => fileURLToPath(new URL(path, import.meta.url));
export default {
  root: from("."),
  resolve: {
    alias: {
      react: from("../../../../apps/web/node_modules/react"),
      "react-dom": from("../../../../apps/web/node_modules/react-dom"),
    },
  },
  build: { target: "es2022", emptyOutDir: true },
};
