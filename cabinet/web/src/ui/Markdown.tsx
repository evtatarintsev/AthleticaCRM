/** Блок документа: заголовок, абзац или список. */
type Block =
  | { readonly kind: "h1" | "h2" | "p"; readonly text: string }
  | { readonly kind: "ul"; readonly items: readonly string[] };

/**
 * Блоки markdown-текста [text] в подмножестве, которого хватает политике: `#` и `##` — заголовки,
 * строки `- ` подряд — список, остальные строки до пустой — абзац.
 */
function blocks(text: string): Block[] {
  const result: Block[] = [];
  let paragraph: string[] = [];
  let list: string[] = [];
  const flush = () => {
    if (paragraph.length > 0) {
      result.push({ kind: "p", text: paragraph.join(" ") });
      paragraph = [];
    }
    if (list.length > 0) {
      result.push({ kind: "ul", items: list });
      list = [];
    }
  };
  text.split("\n").forEach((raw) => {
    const line = raw.trim();
    if (line.startsWith("## ")) {
      flush();
      result.push({ kind: "h2", text: line.slice(3) });
    } else if (line.startsWith("# ")) {
      flush();
      result.push({ kind: "h1", text: line.slice(2) });
    } else if (line.startsWith("- ")) {
      if (paragraph.length > 0) {
        flush();
      }
      list.push(line.slice(2));
    } else if (line === "") {
      flush();
    } else {
      if (list.length > 0) {
        flush();
      }
      paragraph.push(line);
    }
  });
  flush();
  return result;
}

/** Строка [text] с `**жирным**`; остальное — текст как есть. */
function Inline({ text }: { text: string }) {
  return (
    <>
      {text
        .split("**")
        .map((part, index) => (index % 2 === 1 ? <strong key={index}>{part}</strong> : part))}
    </>
  );
}

/**
 * Документ [text] в подмножестве markdown (заголовки `#`/`##`, абзацы, списки `-`, `**жирный**`).
 * Разметка строится React-элементами, поэтому HTML в тексте показывается как текст.
 */
export function Markdown({ text }: { text: string }) {
  return (
    <div className="markdown">
      {blocks(text).map((block, index) => {
        switch (block.kind) {
          case "h1":
            return (
              <h1 key={index}>
                <Inline text={block.text} />
              </h1>
            );
          case "h2":
            return (
              <h2 key={index}>
                <Inline text={block.text} />
              </h2>
            );
          case "p":
            return (
              <p key={index}>
                <Inline text={block.text} />
              </p>
            );
          case "ul":
            return (
              <ul key={index}>
                {block.items.map((item, itemIndex) => (
                  <li key={itemIndex}>
                    <Inline text={item} />
                  </li>
                ))}
              </ul>
            );
        }
      })}
    </div>
  );
}
