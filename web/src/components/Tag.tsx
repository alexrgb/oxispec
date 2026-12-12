import "./tag.css";

export type TagKind = "status" | "type";

export interface TagProps {
  /** Whether the tag is a status (`accepted`) or a kind of node (`requirement`). */
  kind: TagKind;
  /** The status or the type; it picks the colour. */
  value: string;
}

// spec: REQ-WEB-0003
export function Tag({ kind, value }: TagProps) {
  return (
    <span data-ui="tag" data-variant={kind} data-state={value}>
      {value}
    </span>
  );
}
