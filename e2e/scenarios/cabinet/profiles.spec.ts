import type { APIRequestContext } from "@playwright/test";
import { uuidv7 } from "../../../crm/web/src/lib/uuid";
import { otherOrganization } from "../../support/actors";
import { call, callError, type ApiRefusal } from "../../support/api";
import {
  cabinet,
  connectedClient,
  enableClientApp,
  phoneClient,
  randomPhone,
  signIn,
} from "../../support/cabinet";
import {
  addToGroup,
  createClient,
  createGroup,
  createSession,
  rub,
  todayInOrg,
  tomorrowInOrg,
} from "../../support/data";
import { expect, scenario } from "../../support/fixtures";
import { drain } from "../../support/hooks";
import { snap } from "../../support/snap";
import { sell } from "../money/helpers";

scenario("C05 приглашения двух организаций: подключить и «это не я»", async ({ request }) => {
  const phone = randomPhone();
  await enableClientApp(request);
  const ours = await phoneClient(request, "Иван", phone);
  await call(request, "client-app-admin/invite", { clientId: ours.clientId });
  const stranger = await otherOrganization();
  await enableClientApp(stranger.api);
  const theirs = await phoneClient(stranger.api, "Иван Чужой", phone);
  await call(stranger.api, "client-app-admin/invite", { clientId: theirs.clientId });

  const api = await cabinet();
  await signIn(api, phone);
  const { invitations } = await call(api, "client-app/invitations", undefined);
  snap("приглашения", invitations);
  const ourOrg = invitations.find((it) => it.orgName === "Клуб")?.orgId ?? "";
  const theirOrg = invitations.find((it) => it.orgName === "Чужой клуб")?.orgId ?? "";
  snap("профили до ответа", await call(api, "client-app/profiles", undefined));

  await call(api, "client-app/connect", { orgId: ourOrg });
  await call(api, "client-app/not-me", { orgId: theirOrg });
  snap("профили", await call(api, "client-app/profiles", undefined));
  snap("приглашения после ответа", await call(api, "client-app/invitations", undefined));
  snap(
    "доступ «это не я»",
    await call(stranger.api, "client-app-admin/client", { clientId: theirs.clientId }),
  );
  const { tasks } = await call(stranger.api, "tasks/list", { clientId: theirs.clientId });
  snap(
    "задача «проверьте номер»",
    tasks.map((it) => ({ title: it.title, status: it.status })),
  );

  snap(
    "подключение после «это не я»",
    await callError(api, "client-app/connect", { orgId: theirOrg }),
  );
  snap(
    "«это не я» после подключения",
    await callError(api, "client-app/not-me", { orgId: ourOrg }),
  );
});

/** Клиент [clientId] в новой группе организации [request]; возвращает группу. */
async function inNewGroup(request: APIRequestContext, clientId: string): Promise<string> {
  const groupId = await createGroup(request, "Взрослые");
  await addToGroup(request, clientId, groupId);
  return groupId;
}

scenario(
  "C06 данные профиля: главная, расписание, посещения, абонементы, баланс",
  async ({ request }) => {
    const client = await connectedClient(request, "Иван");
    const profile = { orgId: client.orgId, clientId: client.clientId };
    const groupId = await inNewGroup(request, client.clientId);
    await call(request, "memberships/issue", {
      id: uuidv7(),
      clientId: client.clientId,
      tariffPlanId: null,
      name: "Месяц",
      sessions: 8,
      groupIds: [groupId],
      durationValue: 1,
      durationUnit: "MONTHS",
      price: rub(3000),
      activationMode: "ON_DATE",
      activateOn: "2030-01-01",
      closeMode: "MANUAL",
    });
    await sell(request, client.clientId, 500);
    const sessionId = await createSession(request, groupId, tomorrowInOrg());
    const attended = await createSession(request, groupId, todayInOrg());
    await call(request, "sessions/journal/mark", {
      sessionId: attended,
      clientId: client.clientId,
      presence: "PRESENT",
    });
    await call(request, "sessions/complete", { sessionId: attended });
    await drain(request);

    snap("главная", await call(client.api, "client-app/home", profile));
    snap("баланс", await call(client.api, "client-app/balance", profile));
    snap("абонементы", await call(client.api, "client-app/memberships", profile));
    const schedule = await call(client.api, "client-app/schedule", {
      ...profile,
      weekOf: tomorrowInOrg(),
    });
    snap(
      "занятие в расписании",
      schedule.sessions.find((it) => it.sessionId === sessionId),
    );
    const visits = await call(client.api, "client-app/visits", profile);
    snap("посещения", visits.visits);

    const sibling = await createClient(request, "Брат");
    snap(
      "профиль неподключённого клиента",
      await callError(client.api, "client-app/home", { orgId: client.orgId, clientId: sibling }),
    );
    snap("без сессии", await callError(await cabinet(), "client-app/home", profile));
  },
);

scenario("C07 «Не придём» из кабинета", async ({ request }) => {
  const client = await connectedClient(request, "Иван");
  const profile = { orgId: client.orgId, clientId: client.clientId };
  const groupId = await inNewGroup(request, client.clientId);
  const sessionId = await createSession(request, groupId, tomorrowInOrg());
  const started = await createSession(request, groupId, todayInOrg());
  const foreign = await createSession(
    request,
    await createGroup(request, "Чужая группа"),
    tomorrowInOrg(),
  );

  await call(client.api, "client-app/absence-notices/create", { ...profile, sessionId });
  await call(client.api, "client-app/absence-notices/create", { ...profile, sessionId });
  const schedule = async () =>
    (
      await call(client.api, "client-app/schedule", { ...profile, weekOf: tomorrowInOrg() })
    ).sessions.find((it) => it.sessionId === sessionId);
  snap("расписание после «не придём»", await schedule());
  snap("журнал занятия", await call(request, "sessions/journal", { sessionId }));
  await call(client.api, "client-app/absence-notices/cancel", { ...profile, sessionId });
  snap("расписание после отмены", await schedule());

  snap(
    "начавшееся занятие",
    await callError(client.api, "client-app/absence-notices/create", {
      ...profile,
      sessionId: started,
    }),
  );
  snap(
    "занятие чужой группы",
    await callError(client.api, "client-app/absence-notices/create", {
      ...profile,
      sessionId: foreign,
    }),
  );
});

/** Загружает справку [file] в профиль [profile] кабинета [api]; возвращает HTTP-статус и тело. */
async function uploadCertificate(
  api: APIRequestContext,
  profile: { orgId: string; clientId: string },
  file: { name: string; mimeType: string; buffer: Buffer },
): Promise<ApiRefusal | null> {
  const response = await api.post("/api/client-app/medical-certificate/upload", {
    multipart: { ...profile, file },
  });
  if (response.status() === 200) {
    return null;
  }
  const body: unknown = await response.json();
  const code =
    typeof body === "object" && body !== null && "code" in body && typeof body.code === "string"
      ? body.code
      : null;
  return { status: response.status(), contentType: "application/json", code };
}

scenario("C08 медсправка в кабинете", async ({ request }) => {
  await call(request, "org/medical-certificates/update", { enabled: true });
  const client = await connectedClient(request, "Иван");
  const profile = { orgId: client.orgId, clientId: client.clientId };
  snap("справки нет", await call(client.api, "client-app/medical-certificate", profile));

  snap(
    "текстовый файл",
    await uploadCertificate(client.api, profile, {
      name: "spravka.txt",
      mimeType: "text/plain",
      buffer: Buffer.from("не справка"),
    }),
  );
  expect(
    await uploadCertificate(client.api, profile, {
      name: "spravka.jpg",
      mimeType: "image/jpeg",
      buffer: Buffer.from([0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10, 0x4a, 0x46, 0x49, 0x46]),
    }),
  ).toBeNull();
  snap("справка на проверке", await call(client.api, "client-app/medical-certificate", profile));
});

scenario("C14 медсправка больше 1 МБ проходит nginx кабинета", async ({ request }) => {
  await call(request, "org/medical-certificates/update", { enabled: true });
  const client = await connectedClient(request, "Иван");
  const profile = { orgId: client.orgId, clientId: client.clientId };
  const jpeg = (size: number) => {
    const buffer = Buffer.alloc(size);
    Buffer.from([0xff, 0xd8, 0xff, 0xe0]).copy(buffer);
    return { name: "spravka.jpg", mimeType: "image/jpeg", buffer };
  };

  snap(
    "файл больше 10 МБ",
    await uploadCertificate(client.api, profile, jpeg(10 * 1024 * 1024 + 1)),
  );
  expect(await uploadCertificate(client.api, profile, jpeg(2 * 1024 * 1024))).toBeNull();
  const { certificate } = await call(client.api, "client-app/medical-certificate", profile);
  expect(certificate?.pendingDocument?.sizeBytes).toBe(2 * 1024 * 1024);
});
