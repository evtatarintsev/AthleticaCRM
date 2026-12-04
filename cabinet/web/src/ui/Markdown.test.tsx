import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { Markdown } from "./Markdown";

describe("Markdown", () => {
  it("заголовки, абзацы, список и жирный", () => {
    const { container } = render(
      <Markdown
        text={[
          "# Политика",
          "",
          "Первая строка",
          "вторая строка абзаца.",
          "- пункт **важный**",
          "- второй пункт",
          "## Раздел",
          "Текст.",
        ].join("\n")}
      />,
    );

    expect(screen.getByRole("heading", { level: 1, name: "Политика" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { level: 2, name: "Раздел" })).toBeInTheDocument();
    expect(screen.getByText("Первая строка вторая строка абзаца.")).toBeInTheDocument();
    expect(screen.getAllByRole("listitem").map((it) => it.textContent)).toEqual([
      "пункт важный",
      "второй пункт",
    ]);
    expect(screen.getByText("важный").tagName).toBe("STRONG");
    expect(container.querySelectorAll("p")).toHaveLength(2);
  });

  it("HTML показывается текстом", () => {
    const { container } = render(<Markdown text={'<img src="x" onerror="alert(1)">'} />);

    expect(container.querySelector("img")).toBeNull();
    expect(screen.getByText('<img src="x" onerror="alert(1)">')).toBeInTheDocument();
  });
});
