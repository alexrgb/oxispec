import { Markdown } from "./Markdown";

export default { title: "Markdown" };

const text = `### Requirement: The server answers a JSON API
The system SHALL answer \`GET\` requests with JSON.

#### Scenario: Reading the project {#S1}
- **WHEN** a client asks for the tree
- **THEN** it lists every node

| Route | Answer |
| --- | --- |
| \`/api/v1/tree\` | the tree |

> A note, and a [link](https://example.com).

\`\`\`gherkin
Scenario: Active user
  Given a click
\`\`\`
`;

export const Requirement = () => <Markdown text={text} />;
