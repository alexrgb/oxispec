import "./tabs.css";

export interface TabItem {
  id: string;
  label: string;
}

export interface TabsProps {
  items: TabItem[];
  selected: string;
  onSelect?: (id: string) => void;
  /** What the tabs are for, read out by a screen reader. */
  label: string;
}

// spec: REQ-WEB-0003
export function Tabs({ items, selected, onSelect, label }: TabsProps) {
  return (
    <div data-ui="tabs" role="tablist" aria-label={label}>
      {items.map((item) => {
        const on = item.id === selected;
        return (
          <button
            key={item.id}
            type="button"
            role="tab"
            aria-selected={on}
            data-part="tab"
            data-state={on ? "selected" : "idle"}
            onClick={() => onSelect?.(item.id)}
          >
            {item.label}
          </button>
        );
      })}
    </div>
  );
}
