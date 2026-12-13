import type { ReactNode } from "react";

// spec: REQ-WEB-0010
/** The menu of the documents beside the page, on every page. */
export function Layout({ menu, children }: { menu: ReactNode; children: ReactNode }) {
  return (
    <div data-app="layout">
      {menu}
      <main data-app="main">{children}</main>
    </div>
  );
}
