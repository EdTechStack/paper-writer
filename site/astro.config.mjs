// Paper Writer website (Issue 7b). Static output for GitHub Pages under /paper-writer/.
import solid from "@astrojs/solid-js";
import { defineConfig } from "astro/config";

export default defineConfig({
  site: "https://edtechstack.github.io",
  base: "/paper-writer",
  trailingSlash: "always",
  output: "static",
  integrations: [solid()],
  build: { format: "directory" },
  image: {
    layout: "constrained",
    // Keep AVIF where it wins, with a fast encoder setting so builds stay under 3 min.
    service: {
      entrypoint: "astro/assets/services/sharp",
      config: { avif: { effort: 2, quality: 55 } },
    },
  },
});
