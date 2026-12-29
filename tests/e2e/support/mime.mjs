import assert from "node:assert/strict";

// Decode only the two text parts used by our local SMTP fixtures.
export function decodeTextParts(letter) {
  const normalized = letter.replaceAll("\r\n", "\n");
  const rootEnd = normalized.indexOf("\n\n");
  assert.ok(rootEnd >= 0, "A MIME message needs a header/body boundary.");
  const root = normalized.slice(0, rootEnd).replace(/\n[\t ]+/g, " ");
  const boundary = root.match(/boundary="([^"\n]+)"/i)?.[1];
  assert.ok(boundary, "The local message needs its multipart boundary.");
  const parts = [];
  for (const part of normalized.slice(rootEnd + 2).split(`--${boundary}`)) {
    const value = part.trimStart();
    const end = value.indexOf("\n\n");
    if (end < 0) continue;
    const headers = value.slice(0, end).replace(/\n[\t ]+/g, " ");
    const type = headers.match(/^Content-Type:\s*(text\/(?:plain|html));/im)?.[1];
    if (!type) continue;
    const encoding = headers.match(/^Content-Transfer-Encoding:\s*(\S+)$/im)?.[1]?.toLowerCase();
    const body = value.slice(end + 2);
    let bytes;
    if (encoding === "base64") {
      const compact = body.replace(/\s/g, "");
      assert.match(compact, /^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$/);
      bytes = Buffer.from(compact, "base64");
      assert.equal(bytes.toString("base64"), compact);
    } else if (encoding === "quoted-printable") {
      const joined = body.replace(/=\n/g, "");
      assert.ok(!/=(?![0-9A-F]{2})/i.test(joined), "Quoted-printable escapes must be complete.");
      assert.ok([...joined].every((value) => value.charCodeAt(0) <= 127));
      bytes = Buffer.from(
        joined.replace(/=([0-9A-F]{2})/gi, (_, hex) =>
          String.fromCharCode(Number.parseInt(hex, 16)),
        ),
        "latin1",
      );
    } else {
      assert.equal(encoding, "7bit", "Use the declared text transfer encoding.");
      assert.ok([...body].every((value) => value.charCodeAt(0) <= 127));
      bytes = Buffer.from(body, "ascii");
    }
    parts.push({ type, encoding, text: new TextDecoder("utf-8", { fatal: true }).decode(bytes) });
  }
  assert.deepEqual(parts.map((part) => part.type).sort(), ["text/html", "text/plain"]);
  return parts;
}
