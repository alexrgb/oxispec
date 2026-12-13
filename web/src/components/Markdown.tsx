import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import "./markdown.css";

// spec: REQ-WEB-0011
/**
 * Text written in markdown, shown as formatted text. It is built as elements, never as a string
 * of HTML: raw HTML in the text is shown as text, and an address that would run script is
 * dropped. A link to another site opens with no way back to this page.
 */
export function Markdown({ text }: { text: string }) {
  return (
    <div data-ui="markdown" data-state="idle">
      <ReactMarkdown
        remarkPlugins={[remarkGfm]}
        components={{
          a: ({ node: _node, href, children }) => {
            const outside = href !== undefined && /^[a-z][a-z0-9+.-]*:/i.test(href);
            return (
              <a href={href || undefined} {...(outside ? { rel: "noopener noreferrer", target: "_blank" } : {})}>
                {children}
              </a>
            );
          },
        }}
      >
        {text}
      </ReactMarkdown>
    </div>
  );
}
