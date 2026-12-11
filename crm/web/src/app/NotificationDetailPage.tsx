import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import type { ApiClient } from "@/api/client";
import type { NotificationId } from "@/api/generated/contracts";
import { Button } from "@/components/ui/button";
import { Skeleton } from "@/components/ui/skeleton";
import { FormAlert } from "@/forms/FormAlert";
import { useI18n } from "@/i18n/context";
import { apiErrorMessage } from "@/query/apiErrorMessage";
import { apiQuery } from "@/query/queries";
import { useSession } from "@/query/session";
import { BackLink } from "@/ui/BackLink";
import { PageHeader } from "@/ui/PageHeader";

/** Открывает только указанное уведомление из списка, доступного текущему получателю. */
export function NotificationDetailPage({
  api,
  notificationId,
  onBack,
}: {
  readonly api: ApiClient;
  readonly notificationId: NotificationId;
  readonly onBack: (() => void) | undefined;
}) {
  const { t, format } = useI18n();
  const branchId = useSession(api).currentBranch.id;
  const queryClient = useQueryClient();
  const markRead = useMutation({
    mutationFn: () => api.call("notifications/mark-as-read", { ids: [notificationId] }),
    onSuccess: async (result) => {
      if (result.ok) {
        await queryClient.invalidateQueries({ queryKey: ["api", branchId, "notifications"] });
      }
    },
  });
  const query = useQuery({
    ...apiQuery(api, branchId, "notifications", { id: notificationId }),
    staleTime: 0,
    gcTime: 0,
  });
  const notification = query.data?.notifications.find(({ id }) => id === notificationId);

  return (
    <section className="max-w-3xl space-y-4">
      <BackLink link={{ to: "/" }} onBack={onBack} />
      <PageHeader title={t("notifications.title")} />
      {query.isPending && <Skeleton className="h-24 w-full" />}
      {query.isError && <FormAlert message={t("notifications.loadError")} />}
      {query.isSuccess &&
        (notification === undefined ? (
          <FormAlert message={t("notifications.unavailable")} />
        ) : (
          <article className="space-y-2 rounded-lg border p-4">
            <h2 className="font-semibold break-words">{notification.title}</h2>
            <p className="break-words whitespace-pre-wrap">{notification.body}</p>
            <time className="text-sm text-muted-foreground" dateTime={notification.createdAt}>
              {format.dateTime(notification.createdAt)}
            </time>
            {!notification.isRead && (
              <div>
                <Button
                  variant="outline"
                  disabled={markRead.isPending}
                  onClick={() => {
                    markRead.mutate();
                  }}
                >
                  {t("notifications.markRead")}
                </Button>
                {markRead.data?.ok === false && (
                  <FormAlert message={apiErrorMessage(t, markRead.data.error)} />
                )}
              </div>
            )}
          </article>
        ))}
    </section>
  );
}
