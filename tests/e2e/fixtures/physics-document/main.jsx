import { createElement } from "react";
import { createRoot } from "react-dom/client";
import { BoardControls } from "../../../../apps/web/src/features/board/Board";
import { canonicalBoardJson } from "../../../../packages/board/src/canonical";
import { simulationSnapshot } from "../../../../packages/board/src/doc/document";
import { openLocalBoard } from "../../../../packages/board/src/doc/persistence";
import { physicsBoard } from "../../../../packages/board/src/doc/physics.fixture";
import { BoardModel } from "../../../../packages/board/src/model/board";
import { oxblood, whiteMask } from "../../../../packages/ui/src/themes";
import "../../../../packages/ui/src/tokens.css";

const theme = new URLSearchParams(location.search).get("theme") === "light" ? whiteMask : oxblood;
for (const [name, color] of Object.entries(theme.colors))
  document.documentElement.style.setProperty(`--${name}`, color);
document.documentElement.style.colorScheme = theme.appearance;
const local = await openLocalBoard("physics-document-test", physicsBoard(), {
  title: "Physical board",
});
const model = new BoardModel(local.doc, new Map());
let imports = 0;
const importFile = model.importFile.bind(model);
model.importFile = (value) => {
  try {
    return importFile(value);
  } finally {
    imports++;
  }
};
window.physicsFixture = {
  imports: () => imports,
  simulation: () => simulationSnapshot(local.doc),
  canonical: () => canonicalBoardJson(simulationSnapshot(local.doc)),
};
createRoot(document.querySelector("#app")).render(
  createElement(BoardControls, { model, save: local.save, title: "Physical board" }),
);
