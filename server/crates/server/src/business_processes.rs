//! HTTP-команды и проекции бизнес-процессов организации.

use std::sync::Arc;

use api::generated::business_processes::{BusinessProcessesApi, business_processes_routes};
use api::generated::models::{
    BusinessProcessCatalogResponse, BusinessProcessCreateRequest, BusinessProcessDetailResponse,
    BusinessProcessDisableRequest, BusinessProcessDisableResponse, BusinessProcessDraft,
    BusinessProcessEditorCapabilitiesResponse, BusinessProcessEventType,
    BusinessProcessInstallTemplateRequest, BusinessProcessListResponse,
    BusinessProcessPreviewOutcome, BusinessProcessPreviewOutcomeCondition,
    BusinessProcessPreviewOutcomeEmailSend, BusinessProcessPreviewOutcomeEnd,
    BusinessProcessPreviewOutcomeMembershipClose, BusinessProcessPreviewOutcomeMembershipExtend,
    BusinessProcessPreviewOutcomeNotificationSend, BusinessProcessPreviewOutcomeStart,
    BusinessProcessPreviewOutcomeTaskCreate, BusinessProcessPreviewRequest,
    BusinessProcessPreviewResponse, BusinessProcessPreviewStep, BusinessProcessPublishRequest,
    BusinessProcessPublishResponse, BusinessProcessRetryRequest, BusinessProcessRunDetailResponse,
    BusinessProcessRunListResponse, BusinessProcessSaveDraftRequest, BusinessProcessTemplate,
    BusinessProcessValidateRequest, BusinessProcessValidationResponse,
};
use api::support::Call;
use athletica_core::auth::{Actor, EmployeeCtx};
use athletica_core::errors::AppError;
use athletica_core::ids::{BusinessProcessId, BusinessProcessRunId};
use axum::Router;
use domain::business_processes::drafts::{self, Draft, SaveDraft, require_manage};
use domain::business_processes::preview::{self, PreviewOutcome};
use domain::business_processes::templates::{Template, install_template};
use domain::business_processes::{publication, registry, runs, validation};
use read::business_processes as queries;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::json;

use crate::state::AppState;

pub(crate) fn routes(state: &Arc<AppState>) -> Router {
    business_processes_routes(state.clone(), state.clone())
}

impl BusinessProcessesApi for AppState {
    async fn list(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        page: i32,
        page_size: i32,
    ) -> Result<BusinessProcessListResponse, AppError> {
        let (limit, offset) = page_bounds(page, page_size);
        let mut conn = self.db.acquire().await?;
        queries::list(&ctx, &mut conn, limit, offset).await
    }

    async fn detail(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        id: BusinessProcessId,
    ) -> Result<BusinessProcessDetailResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        queries::detail(&ctx, &mut conn, id).await
    }

    async fn editor_capabilities(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        event_type: Option<BusinessProcessEventType>,
    ) -> Result<BusinessProcessEditorCapabilitiesResponse, AppError> {
        require_manage(&ctx)?;
        let selected_event = event_type
            .map(convert)
            .transpose()?
            .map(registry::for_event);
        convert(json!({"events": registry::EVENTS, "selectedEvent": selected_event}))
    }

    async fn create(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: BusinessProcessCreateRequest,
    ) -> Result<BusinessProcessDraft, AppError> {
        let mut conn = self.db.acquire().await?;
        let draft =
            drafts::create_draft(&ctx, &mut conn, body.name, convert(body.event_type)?).await?;
        draft_response(draft)
    }

    async fn save_draft(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: BusinessProcessSaveDraftRequest,
    ) -> Result<BusinessProcessDraft, AppError> {
        let draft = SaveDraft {
            id: body.id,
            expected_revision: body.expected_draft_revision,
            name: body.name,
            definition: convert(body.definition)?,
            layout: convert(body.layout)?,
        };
        let mut tx = self.db.begin().await?;
        let response = draft_response(drafts::save_draft(&ctx, &mut tx, draft).await?)?;
        tx.commit().await?;
        Ok(response)
    }

    async fn publish(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: BusinessProcessPublishRequest,
    ) -> Result<BusinessProcessPublishResponse, AppError> {
        let mut tx = self.db.begin().await?;
        let publication = publication::publish(
            &ctx,
            &mut tx,
            body.id,
            body.expected_draft_revision,
            body.expected_binding_revision,
            self.clock.now(),
        )
        .await?;
        tx.commit().await?;
        Ok(BusinessProcessPublishResponse {
            version_id: publication.version_id,
            version_number: publication.version_number,
            draft_revision: publication.draft_revision,
            binding_revision: publication.binding_revision,
        })
    }

    async fn disable(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: BusinessProcessDisableRequest,
    ) -> Result<BusinessProcessDisableResponse, AppError> {
        let mut tx = self.db.begin().await?;
        let binding_revision =
            publication::disable(&ctx, &mut tx, body.id, body.expected_binding_revision).await?;
        tx.commit().await?;
        Ok(BusinessProcessDisableResponse { binding_revision })
    }

    async fn catalog(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
    ) -> Result<BusinessProcessCatalogResponse, AppError> {
        require_manage(&ctx)?;
        let templates = Template::ALL
            .into_iter()
            .map(|template| {
                Ok(BusinessProcessTemplate {
                    key: template.key().to_owned(),
                    revision: template.revision(),
                    name: template.name(ctx.lang).to_owned(),
                    description: template.description(ctx.lang).to_owned(),
                    event_type: convert(template.event_type())?,
                })
            })
            .collect::<Result<_, AppError>>()?;
        Ok(BusinessProcessCatalogResponse { templates })
    }

    async fn install_template(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: BusinessProcessInstallTemplateRequest,
    ) -> Result<BusinessProcessDraft, AppError> {
        require_manage(&ctx)?;
        let template = Template::by_key(&body.template_key, ctx.lang)?;
        let mut conn = self.db.acquire().await?;
        let draft = install_template(Actor::Employee(&ctx), &mut conn, template, ctx.lang).await?;
        draft_response(draft)
    }

    async fn validate(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: BusinessProcessValidateRequest,
    ) -> Result<BusinessProcessValidationResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        let issues = validation::validate(&ctx, &mut conn, &convert(body.definition)?).await?;
        Ok(BusinessProcessValidationResponse {
            issues: convert(issues)?,
        })
    }

    async fn preview(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: BusinessProcessPreviewRequest,
    ) -> Result<BusinessProcessPreviewResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        let steps = preview::preview(
            &ctx,
            &mut conn,
            &convert(body.definition)?,
            body.membership_id,
            self.clock.now(),
        )
        .await?;
        Ok(BusinessProcessPreviewResponse {
            steps: steps
                .into_iter()
                .map(|step| {
                    Ok(BusinessProcessPreviewStep {
                        node_id: step.node_id,
                        outcome: preview_outcome(step.outcome)?,
                    })
                })
                .collect::<Result<_, AppError>>()?,
        })
    }

    async fn runs_list(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        process_id: Option<BusinessProcessId>,
        page: i32,
        page_size: i32,
    ) -> Result<BusinessProcessRunListResponse, AppError> {
        let (limit, offset) = page_bounds(page, page_size);
        let mut conn = self.db.acquire().await?;
        queries::runs_list(&ctx, &mut conn, process_id, limit, offset).await
    }

    async fn runs_detail(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        id: BusinessProcessRunId,
    ) -> Result<BusinessProcessRunDetailResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        queries::runs_detail(&ctx, &mut conn, id).await
    }

    async fn runs_retry(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: BusinessProcessRetryRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        runs::retry_run(
            &ctx,
            &mut tx,
            body.run_id,
            body.last_failure_id,
            self.clock.now(),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}

fn page_bounds(page: i32, page_size: i32) -> (i64, i64) {
    let limit = i64::from(page_size.clamp(1, 200));
    (limit, i64::from(page.max(0)) * limit)
}

fn draft_response(draft: Draft) -> Result<BusinessProcessDraft, AppError> {
    Ok(BusinessProcessDraft {
        id: draft.id,
        name: draft.name,
        draft_revision: draft.revision,
        definition: convert(draft.definition)?,
        layout: convert(draft.layout)?,
    })
}

// Граф и реестр используют проверенный контрактный JSON на границе независимых типов.
fn convert<T: DeserializeOwned>(source: impl Serialize) -> Result<T, AppError> {
    serde_json::to_value(source)
        .and_then(serde_json::from_value)
        .map_err(|error| anyhow::Error::from(error).into())
}

fn preview_outcome(outcome: PreviewOutcome) -> Result<BusinessProcessPreviewOutcome, AppError> {
    use BusinessProcessPreviewOutcome as Api;

    Ok(match outcome {
        PreviewOutcome::Start => Api::Start(BusinessProcessPreviewOutcomeStart {}),
        PreviewOutcome::Condition {
            matched,
            comparisons,
        } => Api::Condition(BusinessProcessPreviewOutcomeCondition {
            matched,
            comparisons: convert(comparisons)?,
        }),
        PreviewOutcome::MembershipClose { closed_on } => {
            Api::MembershipClose(BusinessProcessPreviewOutcomeMembershipClose {
                closed_on: closed_on.into(),
            })
        }
        PreviewOutcome::MembershipExtend { end_date, reason } => {
            Api::MembershipExtend(BusinessProcessPreviewOutcomeMembershipExtend {
                end_date: end_date.into(),
                reason,
            })
        }
        PreviewOutcome::TaskCreate {
            client_id,
            title,
            description,
            due_date,
            assignee_id,
        } => Api::TaskCreate(BusinessProcessPreviewOutcomeTaskCreate {
            client_id,
            title,
            description,
            due_date: due_date.map(Into::into),
            assignee_id,
        }),
        PreviewOutcome::NotificationSend {
            employee_id,
            title,
            text,
        } => Api::NotificationSend(BusinessProcessPreviewOutcomeNotificationSend {
            employee_id,
            title,
            text,
        }),
        PreviewOutcome::EmailSend { to, subject, text } => {
            Api::EmailSend(BusinessProcessPreviewOutcomeEmailSend { to, subject, text })
        }
        PreviewOutcome::End => Api::End(BusinessProcessPreviewOutcomeEnd {}),
    })
}
