import { TextField } from "./TextField";

export default { title: "TextField" };

export const States = () => (
  <div data-story-column>
    <TextField label="Search" placeholder="session timeout" />
    <TextField label="Search" defaultValue="no words" error="Type at least one word." />
    <TextField label="Search" disabled defaultValue="not now" />
  </div>
);
