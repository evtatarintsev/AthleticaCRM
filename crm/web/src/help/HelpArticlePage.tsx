import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import type { ComponentProps } from "react";
import Markdown from "react-markdown";
import type { ApiClient, ApiError } from "@/api/client";
import { buttonVariants } from "@/components/ui/button-variants";
import { FormAlert } from "@/forms/FormAlert";
import { useI18n } from "@/i18n/context";
import { apiErrorMessage } from "@/query/apiErrorMessage";
import { apiErrorOf } from "@/query/apiFailure";
import { BackLink } from "@/ui/BackLink";
import { PageHeader } from "@/ui/PageHeader";
import { helpArticleQuery } from "./helpQueries";

/** Ссылка на другую статью справки: путь `/help/<id>`. */
const HELP_LINK = /^\/help\/([^/?#]+)$/;

/** Истина, если [error] — ответ «статьи нет». */
function isNotFound(error: ApiError): boolean {
  switch (error.kind) {
    case "business":
      return error.code === "HELP_ARTICLE_NOT_FOUND";
    case "unauthenticated":
    case "unavailable":
    case "contract":
      return false;
  }
}

/**
 * Ссылка внутри статьи: путь `/help/<id>` — переход роутером без перезагрузки,
 * остальные — обычная ссылка в новой вкладке.
 */
function ArticleLink({ href, children }: ComponentProps<"a">) {
  const match = HELP_LINK.exec(href ?? "");
  const articleId = match?.[1];
  if (articleId !== undefined) {
    return (
      <Link to="/help/$articleId" params={{ articleId }}>
        {children}
      </Link>
    );
  }
  return (
    <a href={href} target="_blank" rel="noreferrer">
      {children}
    </a>
  );
}

/**
 * Статья справки [articleId]: заголовок, раздел и текст из markdown. Встроенный HTML не
 * исполняется — `react-markdown` без `rehype-raw` показывает его как текст или отбрасывает.
 */
export function HelpArticlePage({
  api,
  articleId,
}: {
  readonly api: ApiClient;
  readonly articleId: string;
}) {
  const { t, locale } = useI18n();
  const article = useQuery(helpArticleQuery(api, locale, articleId));
  if (article.isError) {
    const error = apiErrorOf(article.error);
    return (
      <section className="max-w-3xl space-y-4">
        {isNotFound(error) ? (
          <>
            <PageHeader title={t("help.notFound")} />
            <Link to="/help" className={buttonVariants({ variant: "outline" })}>
              {t("help.allArticles")}
            </Link>
          </>
        ) : (
          <FormAlert message={apiErrorMessage(t, error)} />
        )}
      </section>
    );
  }
  if (article.data === undefined) {
    return null;
  }
  return (
    <article className="max-w-3xl space-y-4">
      <BackLink link={{ to: "/help" }} />
      <PageHeader title={article.data.title} description={article.data.section} />
      <div className="space-y-3 [&_a]:text-primary [&_a]:underline [&_h2]:mt-6 [&_h2]:text-lg [&_h2]:font-semibold [&_ol]:list-decimal [&_ol]:space-y-1 [&_ol]:pl-6 [&_ul]:list-disc [&_ul]:space-y-1 [&_ul]:pl-6">
        <Markdown components={{ a: ArticleLink }}>{article.data.markdown}</Markdown>
      </div>
    </article>
  );
}
