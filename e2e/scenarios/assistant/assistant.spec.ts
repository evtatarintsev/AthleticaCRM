import type { APIRequestContext } from "@playwright/test";
import { uuidv7 } from "../../../crm/web/src/lib/uuid";
import { employee, otherOrganization } from "../../support/actors";
import { call, callError, type ResponseOf } from "../../support/api";
import { upload } from "../../support/data";
import { expect, scenario } from "../../support/fixtures";
import { providerCalls, PROVIDER, SOURCE_ID, stubLlm } from "../../support/providers";
import { snap } from "../../support/snap";

/** Включает помощника организации владельца [request]. */
async function enableAssistant(request: APIRequestContext): Promise<void> {
  await call(request, "assistant/settings/update", { enabled: true, dailyMessageLimit: 50 });
}

/** Уникальный ASCII-маркер сценария для стабов модели (`stubLlm`). */
function marker(): string {
  return `e2e-${uuidv7()}`;
}

/** Блоки ответа последнего сообщения помощника в диалоге [dialog]. */
function lastBlocks(dialog: ResponseOf<"assistant/messages/send">) {
  return dialog.messages.at(-1)?.blocks ?? [];
}

scenario("AI01 статус и настройки помощника", async ({ owner, request }) => {
  snap("статус владельца", await call(request, "assistant/status", undefined));
  snap("настройки по умолчанию", await call(request, "assistant/settings", undefined));
  snap(
    "после включения",
    await call(request, "assistant/settings/update", { enabled: true, dailyMessageLimit: 20 }),
  );

  const coach = await employee(owner, "Тренер");
  snap("статус сотрудника без права", await call(coach.api, "assistant/status", undefined));
  snap("настройки не владельцем", await callError(coach.api, "assistant/settings", undefined));
  snap(
    "изменение настроек не владельцем",
    await callError(coach.api, "assistant/settings/update", {
      enabled: false,
      dailyMessageLimit: 1,
    }),
  );
  expect((await call(request, "assistant/settings", undefined)).enabled).toBe(true);
});

scenario("AI02 диалог сохраняется с ответом модели", async ({ request }) => {
  await enableAssistant(request);
  const tag = marker();
  await stubLlm(request, tag, [{ text: "Здравствуйте! Чем помочь?" }]);
  const dialog = await call(request, "assistant/dialogs/create", undefined);
  const answered = await call(request, "assistant/messages/send", {
    dialogId: dialog.id,
    text: `Привет ${tag}`,
  });
  expect(answered.messages.at(-1)?.text).toBe("Здравствуйте! Чем помочь?");
  snap("диалог после ответа", answered);
  expect(await call(request, "assistant/dialogs/current", undefined)).toEqual(answered);
  const calls = (await providerCalls(request, PROVIDER.llm)).filter((c) => c.body.includes(tag));
  expect(calls).toHaveLength(1);

  const stranger = await otherOrganization();
  await enableAssistant(stranger.api);
  snap(
    "сообщение в диалог другой организации",
    await callError(stranger.api, "assistant/messages/send", {
      dialogId: dialog.id,
      text: "Чужое",
    }),
  );
  expect((await call(request, "assistant/dialogs/current", undefined)).messages).toHaveLength(2);
});

scenario("AI03 черновик клиента от модели и подтверждение", async ({ owner, request }) => {
  await enableAssistant(request);
  const assistant = await employee(owner, "Администратор", { permissions: ["CAN_USE_ASSISTANT"] });
  const tag = marker();
  await stubLlm(assistant.api, tag, [
    {
      tool: "prepare_client",
      arguments: { name: "Кира Новикова", gender: "FEMALE", birthday: "2012-05-04" },
    },
    { text: "Проверьте карточку и подтвердите." },
  ]);
  const dialog = await call(assistant.api, "assistant/dialogs/create", undefined);
  const answered = await call(assistant.api, "assistant/messages/send", {
    dialogId: dialog.id,
    text: `Добавь Киру Новикову, 4 мая 2012 ${tag}`,
  });
  snap("карточка черновика", answered);
  const draft = lastBlocks(answered).find((b) => b.type === "client_draft");
  if (draft?.type !== "client_draft") {
    throw new Error("Модель не подготовила черновик клиента");
  }
  expect((await call(request, "clients/list", {})).total).toBe(0);

  const intruder = await employee(owner, "Другой администратор", {
    permissions: ["CAN_USE_ASSISTANT"],
  });
  snap(
    "подтверждение чужого черновика",
    await callError(intruder.api, "assistant/drafts/confirm", { clientId: draft.clientId }),
  );

  const update = { id: assistant.id, name: "Администратор", email: assistant.email };
  await call(request, "employees/update", { ...update, grantedPermissions: [] });
  snap(
    "подтверждение без права на помощника",
    await callError(assistant.api, "assistant/drafts/confirm", { clientId: draft.clientId }),
  );
  expect((await call(request, "clients/list", {})).total).toBe(0);

  await call(request, "employees/update", { ...update, grantedPermissions: ["CAN_USE_ASSISTANT"] });
  expect(
    await call(assistant.api, "assistant/drafts/confirm", { clientId: draft.clientId }),
  ).toEqual({ clientId: draft.clientId });
  snap("созданный клиент", await call(request, "clients/detail", { id: draft.clientId }));
});

scenario("AI04 импорт клиентов через помощника", async ({ request }) => {
  await enableAssistant(request);
  const tag = marker();
  await stubLlm(request, tag, [
    {
      tool: "prepare_import",
      arguments: {
        sourceId: SOURCE_ID,
        headerRow: 1,
        columns: [
          { index: 0, target: "name" },
          { index: 1, target: "contact", contactType: "PHONE" },
        ],
        defaultGender: "MALE",
      },
    },
    { text: "Готово к импорту." },
  ]);
  const uploadId = await upload(request, {
    name: "clients.csv",
    mimeType: "text/csv",
    buffer: Buffer.from("Имя,Телефон\nЛев Орлов,+79990000001\nМарк Орлов,+79990000002\n"),
  });
  const dialog = await call(request, "assistant/dialogs/create", undefined);
  const answered = await call(request, "assistant/messages/send", {
    dialogId: dialog.id,
    text: `Импортируй клиентов ${tag}`,
    attachments: [uploadId],
  });
  snap("карточка импорта", lastBlocks(answered));
  const draft = lastBlocks(answered).find((b) => b.type === "import_draft");
  if (draft?.type !== "import_draft") {
    throw new Error("Модель не подготовила импорт");
  }
  expect(await call(request, "assistant/imports/confirm", { draftId: draft.draftId })).toEqual({
    created: 2,
  });
  snap("клиенты после импорта", await call(request, "clients/list", {}));

  const junk = await upload(request, {
    name: "data.bin",
    mimeType: "application/octet-stream",
    buffer: Buffer.from([0, 1, 2, 3, 4, 5, 6, 7]),
  });
  snap(
    "неподдерживаемый файл",
    await callError(request, "assistant/messages/send", {
      dialogId: dialog.id,
      text: `Ещё ${tag}`,
      attachments: [junk],
    }),
  );
});
