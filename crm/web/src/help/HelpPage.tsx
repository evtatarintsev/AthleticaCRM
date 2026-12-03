import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { useState } from "react";
import type { ApiClient } from "@/api/client";
import { Input } from "@/components/ui/input";
import { FormAlert } from "@/forms/FormAlert";
import { useI18n } from "@/i18n/context";
import { apiErrorMessage } from "@/query/apiErrorMessage";
import { apiErrorOf } from "@/query/apiFailure";
import { PageHeader } from "@/ui/PageHeader";
import { filterHelpSections, helpListQuery } from "./helpQueries";

/** Раздел «Справка»: оглавление статей по разделам и поиск по заголовкам. */
export function HelpPage({ api }: { readonly api: ApiClient }) {
  const { t, locale } = useI18n();
  const [query, setQuery] = useState("");
  const list = useQuery(helpListQuery(api, locale));
  const sections = filterHelpSections(list.data?.sections ?? [], query);
  return (
    <section className="max-w-3xl space-y-6">
      <PageHeader title={t("help.title")} />
      <Input
        type="search"
        aria-label={t("help.search")}
        placeholder={t("help.search")}
        value={query}
        onChange={(event) => {
          setQuery(event.target.value);
        }}
      />
      {list.isError && <FormAlert message={apiErrorMessage(t, apiErrorOf(list.error))} />}
      {list.isSuccess && sections.length === 0 && (
        <p className="text-muted-foreground">{t("help.noResults")}</p>
      )}
      {sections.map((section) => (
        <div key={section.title} className="space-y-2">
          <h2 className="text-lg font-semibold">{section.title}</h2>
          <ul className="space-y-1">
            {section.articles.map((article) => (
              <li key={article.id}>
                <Link
                  to="/help/$articleId"
                  params={{ articleId: article.id }}
                  className="text-primary hover:underline"
                >
                  {article.title}
                </Link>
              </li>
            ))}
          </ul>
        </div>
      ))}
    </section>
  );
}
