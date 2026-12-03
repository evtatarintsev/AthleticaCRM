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

/** Сотрудник сценария: его id, почта, пароль и клиент API с его сессией. */
export interface Employee {
  /** Идентификатор сотрудника. */
  readonly id: string;
  /** Логин сотрудника. */
  readonly email: string;
  /** Пароль сотрудника. */
  readonly password: string;
  /** Клиент API с сессией сотрудника. */
  readonly api: APIRequestContext;
}

/** Доступ создаваемого сотрудника. */
export interface Access {
  /** Права сверх ролей. */
  readonly permissions?: Permissions;
  /** Роли сотрудника. */
  readonly roleIds?: string[];
  /** Филиалы; без них — доступ ко всем филиалам. */
  readonly branchIds?: string[];
}

/**
 * Создаёт в организации [owner] сотрудника [name] с доступом [access], выдаёт ему доступ
 * и входит под ним в первый доступный ему филиал.
 */
export async function employee(owner: Owner, name: string, access: Access = {}): Promise<Employee> {
  const id = uuidv7();
  const email = uniqueEmail("employee");
  const password = "Employee-pass-1";
  await call(owner.api, "employees/create", {
    id,
    name,
    email,
    grantedPermissions: access.permissions ?? [],
    roleIds: access.roleIds ?? [],
    allBranchesAccess: access.branchIds === undefined,
    branchIds: access.branchIds ?? [],
  });
  await call(owner.api, "employees/send-access", { employeeId: id, email, password });
  return { id, email, password, api: await logIn(email, password) };
}

/** Новая сессия пользователя [username] с паролем [password] в первом доступном филиале. */
export async function logIn(username: string, password: string): Promise<APIRequestContext> {
  const api = await anonymous();
  const { branches } = await call(api, "auth/branches", { username, password });
  await call(api, "auth/login", { username, password, branchId: branches[0]?.id ?? "" });
  return api;
}
