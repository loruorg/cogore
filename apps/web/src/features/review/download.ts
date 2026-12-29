/** Saves a file on the device of the learner. */
export function download(name: string, text: string | Uint8Array, type = "text/plain") {
  const url = URL.createObjectURL(
    new Blob([typeof text === "string" ? text : text.slice()], { type }),
  );
  const link = document.createElement("a");
  link.href = url;
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 10_000);
}
