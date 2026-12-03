package org.athletica.crm.routes

import io.ktor.server.routing.RoutingCall
import org.athletica.crm.api.generated.HelpApi
import org.athletica.crm.api.generated.models.HelpArticleLinkSchema
import org.athletica.crm.api.generated.models.HelpArticleResponse
import org.athletica.crm.api.generated.models.HelpListResponse
import org.athletica.crm.api.generated.models.HelpSectionSchema
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.errors.ensureNotNull
import org.athletica.crm.help.HelpArticles
import org.athletica.crm.i18n.LocalizationKey

/**
 * Реализация [HelpApi]: справка для сотрудников на языке сотрудника из [helpArticles].
 * Ответ не зависит от организации, к БД не обращается.
 */
fun helpApi(helpArticles: HelpArticles): HelpApi =
    object : HelpApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun list(call: RoutingCall): HelpListResponse =
            HelpListResponse(
                helpArticles.contents(ctx.lang).map { section ->
                    HelpSectionSchema(section.title, section.articles.map { HelpArticleLinkSchema(it.id, it.title) })
                },
            )

        context(ctx: EmployeeRequestContext)
        override suspend fun article(
            call: RoutingCall,
            id: String,
        ): HelpArticleResponse {
            val article =
                ensureNotNull(helpArticles.article(ctx.lang, id)) {
                    CommonDomainError("HELP_ARTICLE_NOT_FOUND", HelpArticleNotFound.localize())
                }
            return HelpArticleResponse(article.id, article.title, article.section, article.markdown)
        }
    }

/** Сообщение об ошибке: статьи справки с таким `id` нет. */
private object HelpArticleNotFound : LocalizationKey {
    override val ru = "Статья справки не найдена"
    override val en = "Help article not found"
}
