import { useState } from "react";
import { Select } from "./Select";

export default { title: "Select" };

export const Languages = () => {
  const [value, setValue] = useState("en");
  return (
    <Select
      label="Language"
      value={value}
      onChange={setValue}
      options={[
        { value: "en", label: "English" },
        { value: "de", label: "Deutsch" },
        { value: "ja", label: "日本語" },
      ]}
    />
  );
};
