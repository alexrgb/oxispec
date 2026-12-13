import "./breadcrumb.css";

export interface Crumb {
  label: string;
  /** Where it goes. The last crumb, the page itself, has none. */
  href?: string;
}

// spec: REQ-WEB-0003
export function Breadcrumb({ items, label = "Path to this page" }: { items: Crumb[]; label?: string }) {
  return (
    <nav data-ui="breadcrumb" aria-label={label}>
      <ol>
        {items.map((item, index) => {
          const last = index === items.length - 1;
          return (
            <li key={`${index}-${item.label}`} data-state={last ? "current" : "idle"}>
              {item.href && !last ? (
                <a href={item.href}>{item.label}</a>
              ) : (
                <span aria-current={last ? "page" : undefined}>{item.label}</span>
              )}
            </li>
          );
        })}
      </ol>
    </nav>
  );
}
