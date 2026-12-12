import { Button } from "./Button";

export default { title: "Button" };

export const Variants = () => (
  <div data-story-row>
    <Button variant="primary">Open</Button>
    <Button variant="secondary">Copy link</Button>
    <Button variant="quiet">Cancel</Button>
  </div>
);

export const States = () => (
  <div data-story-row>
    <Button>Idle</Button>
    <Button pressed>Pressed</Button>
    <Button disabled>Disabled</Button>
  </div>
);
