import { Tag } from "./Tag";

export default { title: "Tag" };

export const Statuses = () => (
  <div data-story-row>
    <Tag kind="status" value="draft" />
    <Tag kind="status" value="proposed" />
    <Tag kind="status" value="accepted" />
    <Tag kind="status" value="deprecated" />
  </div>
);

export const Types = () => (
  <div data-story-row>
    <Tag kind="type" value="requirement" />
    <Tag kind="type" value="adr" />
    <Tag kind="type" value="test-case" />
    <Tag kind="type" value="risk" />
  </div>
);
