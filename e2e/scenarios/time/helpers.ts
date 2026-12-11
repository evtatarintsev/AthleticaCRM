import type { APIRequestContext } from "@playwright/test";
import { uuidv7 } from "../../../crm/web/src/lib/uuid";
import { call, type RequestOf } from "../../support/api";
import { addToGroup, createClient, createGroup, rub } from "../../support/data";
import { drain, setClock } from "../../support/hooks";

/*
 * Часы стенда идут только вперёд и общие на процесс, а проект `time` выполняет файлы по алфавиту
 * в один поток. Поэтому у каждого сценария свой год, и годы растут в порядке файлов и тестов:
 * attendance — 2030, schedule — 2034…2036, stand — 2037, home — 2040, journals — 2041, memberships — 2043…2050, processes — 2051…2052
 * (2044 — високосный).
 */

/** Переводит часы стенда на полдень по Москве даты [date] (`YYYY-MM-DD`). */
export function setDate(request: APIRequestContext, date: string): Promise<void> {
  return setClock(request, `${date}T09:00:00Z`);
}

/** Группа «Взрослые» с клиентом «Вера» в составе. */
export async function clientInGroup(request: APIRequestContext) {
  const groupId = await createGroup(request, "Взрослые");
  const clientId = await createClient(request, "Вера");
  await addToGroup(request, clientId, groupId);
  return { groupId, clientId };
}

/** Параметры выдачи абонемента, отличающиеся от умолчаний {@link issue}. */
type IssueOptions = Partial<Omit<RequestOf<"memberships/issue">, "id" | "clientId" | "groupIds">>;

/**
 * Выдаёт клиенту [clientId] абонемент в группу [groupId]: по умолчанию «Месяц» на 8 занятий за 3000 ₽,
 * активация сразу, закрытие вручную; [options] переопределяют поля.
 */
export async function issue(
  request: APIRequestContext,
  clientId: string,
  groupId: string,
  options: IssueOptions = {},
): Promise<string> {
  const id = uuidv7();
  await call(request, "memberships/issue", {
    id,
    clientId,
    tariffPlanId: null,
    name: "Месяц",
    sessions: 8,
    groupIds: [groupId],
    durationValue: 1,
    durationUnit: "MONTHS",
    price: rub(3000),
    activationMode: "IMMEDIATE",
    closeMode: "MANUAL",
    ...options,
  });
  return id;
}

/** Абонемент [membershipId] клиента [clientId] из `memberships/list`. */
export async function membership(
  request: APIRequestContext,
  clientId: string,
  membershipId: string,
) {
  const { memberships } = await call(request, "memberships/list", { clientId });
  const found = memberships.find((m) => m.id === membershipId);
  if (found === undefined) {
    throw new Error(`Нет абонемента ${membershipId} у клиента ${clientId}`);
  }
  return found;
}

/** Состояние абонемента [membershipId] клиента [clientId]. */
export async function stateOf(request: APIRequestContext, clientId: string, membershipId: string) {
  return (await membership(request, clientId, membershipId)).state;
}

/** Создаёт занятие группы [groupId] на дату [date] в [startTime] на минуту в первом зале. */
export async function sessionOn(
  request: APIRequestContext,
  groupId: string,
  date: string,
  startTime = "00:00:00",
): Promise<string> {
  const { halls } = await call(request, "halls/list", undefined);
  const id = uuidv7();
  const [hours = "00", minutes = "00"] = startTime.split(":");
  const end = `${hours}:${String(Number(minutes) + 1).padStart(2, "0")}:00`;
  await call(request, "sessions/create", {
    id,
    groupId,
    date,
    startTime,
    endTime: end,
    hallId: halls[0]?.id ?? "",
    employeeIds: [],
  });
  return id;
}

/**
 * Отмечает клиента [clientId] пришедшим на занятие [sessionId], проводит занятие и дожимает события:
 * списание с абонемента идёт обработчиком доменного события.
 */
export async function attend(
  request: APIRequestContext,
  sessionId: string,
  clientId: string,
): Promise<void> {
  await call(request, "sessions/journal/mark", { sessionId, clientId, presence: "PRESENT" });
  await call(request, "sessions/complete", { sessionId });
  await drain(request);
}
