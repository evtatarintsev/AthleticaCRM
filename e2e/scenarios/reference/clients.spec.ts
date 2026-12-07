import { uuidv7 } from "../../../crm/web/src/lib/uuid";
import { employee, otherOrganization } from "../../support/actors";
import { call, callError } from "../../support/api";
import { createClient, createGroup, tomorrowInOrg, upload } from "../../support/data";
import { expect, scenario } from "../../support/fixtures";
import { snap } from "../../support/snap";

/** PNG 1×1: минимальная картинка для загрузок. */
const PIXEL = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==",
  "base64",
);

/** Файл-картинка [name] для загрузки. */
function pixel(name: string) {
  return { name, mimeType: "image/png", buffer: PIXEL };
}

scenario("R06 клиенты: создание, правка, архив, восстановление и список", async ({ request }) => {
  const id = uuidv7();
  await call(request, "clients/create", {
    id,
    name: "Анна Петрова",
    gender: "FEMALE",
    birthday: "2010-03-15",
    contacts: [{ type: "PHONE", value: "+7 (999) 111-22-33", isPrimary: true }],
  });
  const edited = await call(request, "clients/edit", {
    id,
    name: "Анна Сидорова",
    gender: "FEMALE",
    birthday: "2010-03-15",
    contacts: [
      { type: "PHONE", value: "+79991112233", isPrimary: true },
      { type: "EMAIL", value: "anna@example.com" },
    ],
  });
  expect(edited.name).toBe("Анна Сидорова");
  snap("карточка после правки", edited);
  const boy = await createClient(request, "Борис");
  await call(request, "clients/edit", { id: boy, name: "Борис", gender: "MALE" });

  snap("поиск по имени", await call(request, "clients/list", { name: "сидор" }));
  snap("фильтр по полу", await call(request, "clients/list", { gender: "MALE" }));

  await call(request, "clients/archive", { clientIds: [id] });
  expect((await call(request, "clients/list", {})).clients.map((c) => c.id)).toEqual([boy]);
  snap("архив", await call(request, "clients/list", { archived: true }));
  await call(request, "clients/restore", { clientIds: [id] });
  snap("после восстановления", await call(request, "clients/list", {}));

  snap(
    "повтор поля сортировки",
    await callError(request, "clients/list", {
      sort: [{ field: "NAME" }, { field: "NAME", direction: "Desc" }],
    }),
  );
  const stranger = await otherOrganization();
  const source = uuidv7();
  await call(request, "lead-sources/create", { id: source, name: "Сарафан" });
  const strangerClient = await createClient(stranger.api, "Чужой клиент");
  snap("источник другой организации", {
    create: await callError(stranger.api, "clients/create", {
      id: uuidv7(),
      name: "Чужой",
      gender: "MALE",
      leadSourceId: source,
    }),
    edit: await callError(stranger.api, "clients/edit", {
      id: strangerClient,
      name: "Чужой клиент",
      gender: "MALE",
      leadSourceId: source,
    }),
  });
  expect(
    (await call(stranger.api, "clients/detail", { id: strangerClient })).leadSourceId,
  ).toBeNull();
  snap(
    "карточка клиента другой организации",
    await callError(stranger.api, "clients/detail", { id }),
  );
  snap(
    "правка клиента другой организации",
    await callError(stranger.api, "clients/edit", { id, name: "Чужая", gender: "FEMALE" }),
  );
  expect((await call(request, "clients/detail", { id })).name).toBe("Анна Сидорова");
});

scenario("R07 клиент в группах: добавить и убрать", async ({ request }) => {
  const clientId = await createClient(request, "Вера");
  const morning = await createGroup(request, "Утро");
  const evening = await createGroup(request, "Вечер");
  await call(request, "clients/add-to-groups", { clientId, groupIds: [morning, evening] });
  snap("группы клиента", (await call(request, "clients/detail", { id: clientId })).groups);
  await call(request, "clients/remove-from-group", { clientIds: [clientId], groupId: morning });
  snap(
    "после удаления из группы",
    (await call(request, "clients/detail", { id: clientId })).groups,
  );

  const stranger = await otherOrganization();
  const foreignGroup = await createGroup(stranger.api, "Чужая");
  snap(
    "группа другой организации",
    await callError(request, "clients/add-to-group", {
      clientIds: [clientId],
      groupId: foreignGroup,
    }),
  );
  snap(
    "клиент другой организации в группу",
    await callError(stranger.api, "clients/add-to-group", {
      clientIds: [clientId],
      groupId: foreignGroup,
    }),
  );
  snap(
    "клиент другой организации в группы",
    await callError(stranger.api, "clients/add-to-groups", { clientId, groupIds: [foreignGroup] }),
  );
  expect((await call(request, "clients/detail", { id: clientId })).groups).toHaveLength(1);
});

scenario("R08 документы клиента: прикрепить, переименовать, удалить", async ({ request }) => {
  const clientId = await createClient(request, "Галина");
  const uploadId = await upload(request, pixel("pixel.png"));
  const docId = uuidv7();
  await call(request, "clients/docs/attach", { docId, clientId, uploadId, name: "Договор" });
  await call(request, "clients/docs/rename", { clientId, docId, name: " Договор 2026 " });
  snap("документы", (await call(request, "clients/detail", { id: clientId })).docs);

  snap(
    "пустое имя",
    await callError(request, "clients/docs/rename", { clientId, docId, name: "   " }),
  );
  snap(
    "длинное имя",
    await callError(request, "clients/docs/attach", {
      docId: uuidv7(),
      clientId,
      uploadId,
      name: "x".repeat(300),
    }),
  );

  await call(request, "clients/docs/delete", { clientId, docId });
  expect((await call(request, "clients/detail", { id: clientId })).docs).toEqual([]);
});

scenario("R09 медсправки сотрудником и правило организации", async ({ request }) => {
  snap("правило по умолчанию", await call(request, "org/medical-certificates", undefined));
  snap(
    "правило включено",
    await call(request, "org/medical-certificates/update", { enabled: true }),
  );
  const clientId = await createClient(request, "Дина");
  const uploadId = await upload(request, pixel("spravka.png"));
  await call(request, "clients/medical-certificate/set", {
    clientId,
    validUntil: tomorrowInOrg(),
    uploadId,
  });
  const detail = await call(request, "clients/detail", { id: clientId });
  expect(detail.medicalCertificate?.state).toEqual({
    type: "valid",
    until: tomorrowInOrg(),
    expiringSoon: true,
  });
  snap("справка в карточке", detail.medicalCertificate);
  snap("список со справкой", await call(request, "clients/list", {}));

  snap(
    "подтверждение без загруженной клиентом справки",
    await callError(request, "clients/medical-certificate/confirm", {
      clientId,
      validUntil: tomorrowInOrg(),
    }),
  );
  await call(request, "clients/medical-certificate/clear", { clientId });
  expect(
    (await call(request, "clients/detail", { id: clientId })).medicalCertificate?.state,
  ).toEqual({ type: "missing" });
});

scenario("R10 заметки клиента", async ({ owner, request }) => {
  const clientId = await createClient(request, "Елена");
  const { notes } = await call(request, "clients/notes/add", {
    clientId,
    text: "Аллергия на хлорку",
  });
  const noteId = notes[0]?.id ?? "";
  await call(request, "clients/notes/add", { clientId, text: "Просит вечерние занятия" });
  snap(
    "после правки",
    await call(request, "clients/notes/edit", {
      noteId,
      text: "Аллергия на хлорку, бассейн нельзя",
    }),
  );

  const coach = await employee(owner, "Тренер");
  snap(
    "правка чужой заметки",
    await callError(coach.api, "clients/notes/edit", { noteId, text: "Исправил" }),
  );
  snap("удаление чужой заметки", await callError(coach.api, "clients/notes/delete", { noteId }));
  const stranger = await otherOrganization();
  snap(
    "заметка клиенту другой организации",
    await callError(stranger.api, "clients/notes/add", { clientId, text: "Чужая" }),
  );
  expect((await call(stranger.api, "clients/notes/list", { clientId })).notes).toHaveLength(0);

  snap("после удаления", await call(request, "clients/notes/delete", { noteId }));
});

scenario("R11 импорт клиентов из CSV", async ({ request }) => {
  const uploadId = await upload(request, {
    name: "clients.csv",
    mimeType: "text/csv",
    buffer: Buffer.from(
      "ФИО;Пол;Дата рождения;Откуда\nИванов Иван;м;01.02.2012;Сарафан\nПетрова Мария;ж;31.02.2011;Вывеска\n;м;;\n",
    ),
  });
  snap("разбор", await call(request, "clients/import/parse", { uploadId }));
  const commit = (dryRun: boolean) =>
    call(request, "clients/import/commit", {
      uploadId,
      columnMapping: [
        { sourceColumn: "ФИО", target: { type: "name" } },
        { sourceColumn: "Пол", target: { type: "gender" } },
        { sourceColumn: "Дата рождения", target: { type: "birthday" } },
        { sourceColumn: "Откуда", target: { type: "lead_source" } },
      ],
      defaultGender: "FEMALE",
      genderMapping: { м: "MALE", ж: "FEMALE" },
      leadSourceMapping: {
        Сарафан: { type: "create_new", name: "Сарафан" },
        Вывеска: { type: "skip" },
      },
      dateFormat: "dd.MM.yyyy",
      dryRun,
    });
  snap("пробный прогон", await commit(true));
  expect((await call(request, "clients/list", {})).total).toBe(0);
  const result = await commit(false);
  snap("импорт", result);
  expect((await call(request, "clients/list", {})).total).toBe(result.imported);

  snap(
    "неизвестная колонка",
    await callError(request, "clients/import/commit", {
      uploadId,
      columnMapping: [{ sourceColumn: "Нет такой", target: { type: "name" } }],
      defaultGender: "FEMALE",
      dryRun: true,
    }),
  );
  const stranger = await otherOrganization();
  snap(
    "файл другой организации",
    await callError(stranger.api, "clients/import/parse", { uploadId }),
  );
});

scenario("R12 загрузка файла отдаётся по выданной ссылке", async ({ request }) => {
  const id = await upload(request, pixel("pixel.png"));
  const info = await call(request, "upload/info", { id });
  snap("сведения о файле", info);
  const file = await request.get(info.url);
  expect(file.status()).toBe(200);
  expect(Buffer.compare(await file.body(), PIXEL)).toBe(0);

  const large = await request.post("/api/upload", {
    multipart: {
      file: {
        name: "big.bin",
        mimeType: "application/octet-stream",
        buffer: Buffer.alloc(12 * 1024 * 1024),
      },
    },
  });
  expect(large.status()).toBe(413);
  const stranger = await otherOrganization();
  snap("файл другой организации", await callError(stranger.api, "upload/info", { id }));

  const client = await createClient(stranger.api, "Чужой клиент");
  const coach = uuidv7();
  await call(stranger.api, "employees/create", { id: coach, name: "Чужой тренер" });
  const task = uuidv7();
  await call(stranger.api, "tasks/create", {
    id: task,
    title: "Чужая задача",
    description: "",
    clientId: null,
    dueDate: null,
    dueDateEnd: null,
  });
  await call(stranger.api, "org/medical-certificates/update", { enabled: true });
  snap("файл другой организации в командах", {
    clientCreate: await callError(stranger.api, "clients/create", {
      id: uuidv7(),
      name: "С чужим аватаром",
      gender: "MALE",
      avatarId: id,
    }),
    clientEdit: await callError(stranger.api, "clients/edit", {
      id: client,
      name: "Чужой клиент",
      gender: "MALE",
      avatarId: id,
    }),
    docAttach: await callError(stranger.api, "clients/docs/attach", {
      docId: uuidv7(),
      clientId: client,
      uploadId: id,
      name: "Договор",
    }),
    medicalCertificate: await callError(stranger.api, "clients/medical-certificate/set", {
      clientId: client,
      validUntil: tomorrowInOrg(),
      uploadId: id,
    }),
    employeeCreate: await callError(stranger.api, "employees/create", {
      id: uuidv7(),
      name: "С чужим аватаром",
      avatarId: id,
    }),
    employeeUpdate: await callError(stranger.api, "employees/update", {
      id: coach,
      name: "Чужой тренер",
      avatarId: id,
    }),
    profile: await callError(stranger.api, "auth/me/update", {
      name: "Чужой владелец",
      avatarId: id,
    }),
    taskAttach: await callError(stranger.api, "tasks/attach", { taskId: task, uploadId: id }),
  });
  const detail = await call(stranger.api, "clients/detail", { id: client });
  expect([detail.avatarId, detail.docs, detail.medicalCertificate?.state]).toEqual([
    null,
    [],
    { type: "missing" },
  ]);
});
