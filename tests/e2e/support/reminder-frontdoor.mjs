// This child belongs to the reminder runner. A lost parent pipe stops the origin.
import "./share-frontdoor.mjs";

process.stdin.resume();
process.stdin.once("end", () => process.exit(0));
