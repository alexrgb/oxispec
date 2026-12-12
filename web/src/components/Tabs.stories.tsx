import { useState } from "react";
import { Tabs } from "./Tabs";

export default { title: "Tabs" };

export const Switching = () => {
  const [selected, setSelected] = useState("text");
  return (
    <Tabs
      label="Parts of a requirement"
      selected={selected}
      onSelect={setSelected}
      items={[
        { id: "text", label: "Text" },
        { id: "links", label: "Links" },
        { id: "trace", label: "Code and tests" },
      ]}
    />
  );
};
