import { useEffect, useState } from "react";
import type { FormEvent } from "react";
import { Button } from "./components/Button";
import { TextField } from "./components/TextField";
import { useT } from "./i18n/context";
import { searchHref } from "./route";

// spec: REQ-WEB-0013
/** The box of the search that is on every page. It asks for the words and goes to the hits. */
export function SearchBox({ words }: { words: string }) {
  const t = useT();
  const [text, setText] = useState(words);
  // The words follow the address, so a back button shows what was searched.
  useEffect(() => setText(words), [words]);
  const submit = (event: FormEvent) => {
    event.preventDefault();
    window.location.hash = searchHref({ q: text.trim() });
  };
  return (
    <form data-app="search" role="search" onSubmit={submit}>
      <TextField label={t("search.label")} type="search" value={text} onChange={(e) => setText(e.target.value)} />
      <Button type="submit" variant="primary">
        {t("search.button")}
      </Button>
    </form>
  );
}
