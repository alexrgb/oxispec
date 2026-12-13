import type { ReactNode } from "react";
import "./tree.css";

export interface TreeNode {
  id: string;
  label: string;
  /** Where the label goes, for a node that is a page. Without it the label is a button. */
  href?: string;
  children?: TreeNode[];
}

export interface TreeProps {
  nodes: TreeNode[];
  selected?: string;
  /** The ids of the nodes whose children are shown. */
  expanded: string[];
  onSelect?: (id: string) => void;
  /** What the tree is, read out by a screen reader. */
  label: string;
}

function branch(nodes: TreeNode[], props: TreeProps, level: number): ReactNode {
  return (
    <ul role={level === 1 ? "tree" : "group"} aria-label={level === 1 ? props.label : undefined}>
      {nodes.map((node) => {
        const open = props.expanded.includes(node.id);
        const has = (node.children?.length ?? 0) > 0;
        const state = node.id === props.selected ? "selected" : open ? "expanded" : "idle";
        return (
          <li
            key={node.id}
            role="treeitem"
            aria-level={level}
            aria-selected={node.id === props.selected}
            aria-expanded={has ? open : undefined}
            data-part="item"
            data-state={state}
          >
            {node.href ? (
              <a data-part="label" href={node.href} aria-current={node.id === props.selected ? "page" : undefined}>
                {node.label}
              </a>
            ) : (
              <button type="button" data-part="label" onClick={() => props.onSelect?.(node.id)}>
                {node.label}
              </button>
            )}
            {has && open ? branch(node.children ?? [], props, level + 1) : null}
          </li>
        );
      })}
    </ul>
  );
}

// spec: REQ-WEB-0003
export function Tree(props: TreeProps) {
  return (
    <div data-ui="tree" data-state={props.nodes.length === 0 ? "empty" : "idle"}>
      {branch(props.nodes, props, 1)}
    </div>
  );
}
