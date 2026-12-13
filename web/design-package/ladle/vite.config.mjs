import { dirname, resolve } from "node:path";

// The theme to look at comes from the environment that `oxispec-design preview` sets. Vite
// watches the file it is given, so a save in the theme shows in the stories at once.
const theme = process.env.OXISPEC_THEME_CSS ?? "";

export default {
  resolve: {
    alias: {
      "oxispec-user-theme.css": theme,
    },
  },
  server: {
    // The stories are in a copy under the `node_modules` of the theme, and they read Ladle and
    // React from there and the theme from its folder.
    fs: { allow: [resolve(process.cwd(), "../../.."), dirname(theme)] },
  },
};
