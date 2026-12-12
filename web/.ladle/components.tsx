import type { GlobalProvider } from "@ladle/react";
import "../src/app.css";

// The stories are shown in the theme of the Ladle toolbar: light or dark.
export const Provider: GlobalProvider = ({ children, globalState }) => {
  document.documentElement.dataset.theme = globalState.theme === "dark" ? "dark" : "light";
  return <>{children}</>;
};
