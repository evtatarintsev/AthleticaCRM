import { queryOptions } from "@tanstack/react-query";
import type { ApiClient } from "@/api/client";
import type { HelpListResponse } from "@/api/generated/contracts";
import type { Locale } from "@/i18n/locale";
import { unwrap } from "@/query/apiFailure";

/**
 * Оглавление справки на языке [locale]. Справка не зависит от филиала, но зависит от языка:
 * язык входит в ключ, чтобы после смены языка оглавление запросилось заново.
 */
export function helpListQuery(api: ApiClient, locale: Locale) {
  return queryOptions({
    queryKey: ["help", locale, "help/list"] as const,
    queryFn: async () => unwrap(await api.call("help/list")),
    staleTime: Infinity,
  });
}

/** Статья справки [id] на языке [locale]. */
export function helpArticleQuery(api: ApiClient, locale: Locale, id: string) {
  return queryOptions({
    queryKey: ["help", locale, "help/article", id] as const,
    queryFn: async () => unwrap(await api.call("help/article", { id })),
    staleTime: Infinity,
  });
}

/**
 * Разделы оглавления [sections], в которых остались статьи с [query] в заголовке без учёта регистра;
 * пустые разделы отбрасываются. Пустой запрос оставляет всё.
 */
export function filterHelpSections(
  sections: HelpListResponse["sections"],
  query: string,
): HelpListResponse["sections"] {
  const needle = query.trim().toLocaleLowerCase();
  if (needle === "") {
    return sections;
  }
  return sections
    .map((section) => ({
      ...section,
      articles: section.articles.filter((a) => a.title.toLocaleLowerCase().includes(needle)),
    }))
    .filter((section) => section.articles.length > 0);
}
