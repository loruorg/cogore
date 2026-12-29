import type { Page } from "@playwright/test";
/** Compare browser SVG rasterization with the real server PNG. */
export async function cardPixelDifference(page: Page, svgUrl: string, pngUrl: string) {
  return page.evaluate(
    async ({ svgUrl, pngUrl }) => {
      const pixels = async (url: string) => {
        const response = await fetch(url);
        if (!response.ok) throw Error(`Card fetch failed: ${response.status}`);
        const object = URL.createObjectURL(await response.blob()),
          image = new Image();
        await new Promise<void>((resolve, reject) => {
          image.onload = () => resolve();
          image.onerror = reject;
          image.src = object;
        });
        const canvas = document.createElement("canvas");
        canvas.width = 1200;
        canvas.height = 630;
        const context = canvas.getContext("2d");
        if (!context) throw Error("Canvas 2D is required.");
        context.drawImage(image, 0, 0);
        URL.revokeObjectURL(object);
        return context.getImageData(0, 0, 1200, 630).data;
      };
      const a = await pixels(svgUrl),
        b = await pixels(pngUrl);
      let changed = 0;
      for (let i = 0; i < a.length; i += 4)
        if (
          Math.max(
            Math.abs((a[i] ?? 0) - (b[i] ?? 0)),
            Math.abs((a[i + 1] ?? 0) - (b[i + 1] ?? 0)),
            Math.abs((a[i + 2] ?? 0) - (b[i + 2] ?? 0)),
          ) > 25
        )
          changed++;
      return changed / (1200 * 630);
    },
    { svgUrl, pngUrl },
  );
}
