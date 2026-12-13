import type { GlobalProvider } from "@ladle/react";
import "../base.css";
import "oxispec-user-theme.css";

// Every story is drawn in the theme that was given, under the name that its `theme.json` has.
const theme = import.meta.env.VITE_OXISPEC_THEME_NAME as string | undefined;

export const Provider: GlobalProvider = ({ children, globalState }) => {
  document.documentElement.dataset.theme =
    theme ?? (globalState.theme === "dark" ? "dark" : "light");
  return <>{children}</>;
};
