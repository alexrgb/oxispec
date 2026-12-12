import type { ComponentType } from "react";
import { tokens } from "./design/tokens";

type Story = ComponentType;

interface StoryModule {
  default: { title: string };
  [story: string]: unknown;
}

const modules = import.meta.glob<StoryModule>("./components/*.stories.tsx", { eager: true });

/** `StatesOfAField` shown as `States of a field`. */
function humanise(name: string): string {
  const spaced = name.replace(/([a-z0-9])([A-Z])/g, "$1 $2").toLowerCase();
  return spaced.charAt(0).toUpperCase() + spaced.slice(1);
}

/** Every story of every component: the title of its file and the stories it exports. */
export const stories: { title: string; name: string; Story: Story }[] = Object.values(modules)
  .flatMap((mod) =>
    Object.entries(mod)
      .filter(([key, value]) => key !== "default" && typeof value === "function")
      .map(([key, value]) => ({ title: mod.default.title, name: humanise(key), Story: value as Story })),
  )
  .sort((a, b) => a.title.localeCompare(b.title));

// spec: REQ-WEB-0003
export function Gallery() {
  const titles = [...new Set(stories.map((s) => s.title))];
  return (
    <div data-app="gallery">
      <p>
        Every component in each of its states, and every token with its value. Choose a theme above
        to see them against it.
      </p>
      {titles.map((title) => (
        <section key={title} data-component={title}>
          <h2>{title}</h2>
          {stories
            .filter((s) => s.title === title)
            .map(({ name, Story }) => (
              <div key={name} data-story={name}>
                <h3>{name}</h3>
                <Story />
              </div>
            ))}
        </section>
      ))}
      <section data-component="tokens">
        <h2>Tokens</h2>
        <table data-app="tokens">
          <thead>
            <tr>
              <th>Name</th>
              <th>Layer</th>
              <th>Value</th>
              <th>Seen</th>
              <th>Used for</th>
            </tr>
          </thead>
          <tbody>
            {tokens.map((t) => (
              <tr key={t.name} data-token={t.name}>
                <td>
                  <code>{t.name}</code>
                </td>
                <td>{t.layer}</td>
                <td>
                  <code>{t.value}</code>
                </td>
                <td>
                  {t.name.startsWith("--palette-") || /^--(surface|text|border|accent|focus-ring|status|type)/.test(t.name) ? (
                    <span data-app="swatch" style={{ ["--swatch" as string]: `var(${t.name})` }} />
                  ) : null}
                </td>
                <td>{t.purpose}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>
    </div>
  );
}
