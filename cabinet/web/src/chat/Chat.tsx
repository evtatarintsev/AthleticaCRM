import type { ClientAppProfileSchema } from "../api/generated/contracts";
import { useI18n } from "../i18n/context";
import { SendIcon } from "../ui/icons";

/**
 * Заглушка раздела «Чат» до API переписки (`client-app-chat`): шапка с организацией профиля [profile],
 * статичный пример переписки и выключенное поле ввода с подписью. Запросов к серверу нет.
 */
export function Chat({ profile }: { profile: ClientAppProfileSchema }) {
  const { t } = useI18n();
  return (
    <>
      <header className="card chat-head">
        <span className="avatar" aria-hidden="true">
          {profile.orgName.charAt(0)}
        </span>
        <div>
          <h1>{profile.orgName}</h1>
          <p className="muted">{t("chat.replies")}</p>
        </div>
      </header>
      <p className="muted chat-day">{t("chat.yesterday")}</p>
      <p className="bubble">
        <b>{t("chat.admin")}</b>
        {t("chat.message1")}
      </p>
      <p className="bubble mine">{t("chat.message2")}</p>
      <p className="bubble">{t("chat.message3")}</p>
      <div className="composer">
        <input disabled aria-label={t("chat.placeholder")} placeholder={t("chat.placeholder")} />
        <button type="button" className="round" disabled aria-label={t("chat.send")}>
          <SendIcon />
        </button>
      </div>
      <p className="muted">{t("chat.soon")}</p>
    </>
  );
}
