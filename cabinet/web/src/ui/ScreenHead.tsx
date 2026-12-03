import { useI18n } from "../i18n/context";
import { ChevronLeftIcon } from "./icons";

/** Заголовок вложенного экрана [title] со стрелкой назад [onBack]. */
export function ScreenHead({ title, onBack }: { title: string; onBack: () => void }) {
  const { t } = useI18n();
  return (
    <div className="head">
      <button type="button" className="round" aria-label={t("app.back")} onClick={onBack}>
        <ChevronLeftIcon />
      </button>
      <h1>{title}</h1>
    </div>
  );
}
