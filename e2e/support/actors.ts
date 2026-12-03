import { request as playwrightRequest, type APIRequestContext } from "@playwright/test";
import { uuidv7 } from "../../crm/web/src/lib/uuid";
import { call, type RequestOf } from "./api";
import { signUp, uniqueEmail, type Owner } from "./fixtures";

/** Права сотрудника, как их принимает `employees/create`. */
type Permissions = NonNullable<RequestOf<"employees/create">["grantedPermissions"]>;

/** Новый клиент API стенда без сессии. Закрывать — `dispose()`. */
export function anonymous(): Promise<APIRequestContext> {
  return playwrightRequest.newContext({ baseURL: "https://app.e2e.test", ignoreHTTPSErrors: true });
}

/**
 * Владелец второй организации со своей сессией: для негативов «сущность другой организации».
 * Имена постоянны, как у фикстуры `scenario`.
 */
export async function otherOrganization(): Promise<Owner> {
  return signUp(await anonymous(), "Чужой владелец", "Чужой клуб");
}

/** Сотрудник сценария: его id и клиент API с его сессией. */
export interface Employee {
  /** Идентификатор сотрудника. */
  readonly id: string;
  /** Клиент API с сессией сотрудника. */
  readonly api: APIRequestContext;
}

/**
 * Создаёт в организации [owner] сотрудника [name] с правами [permissions] сверх базовых, выдаёт ему
 * доступ и входит под ним в текущий филиал владельца.
 */
export async function employee(
  owner: Owner,
  name: string,
  permissions: Permissions = [],
): Promise<Employee> {
  const id = uuidv7();
  const email = uniqueEmail("employee");
  const password = "Employee-pass-1";
  await call(owner.api, "employees/create", {
    id,
    name,
    email,
    grantedPermissions: permissions,
    allBranchesAccess: true,
  });
  await call(owner.api, "employees/send-access", { employeeId: id, email, password });
  const { currentBranch } = await call(owner.api, "auth/me", undefined);
  const api = await anonymous();
  await call(api, "auth/login", { username: email, password, branchId: currentBranch.id });
  return { id, api };
}
