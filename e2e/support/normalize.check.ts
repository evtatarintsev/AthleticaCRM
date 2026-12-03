import assert from "node:assert/strict";
import { newLabels, normalize } from "./normalize.ts";

/** Самопроверка `normalize()` (запускается в `npm run check`): правила решения 2 на фиксированном объекте. */
const client = "0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b";
const group = "0190a1b2-c3d4-7e5f-8a9b-ffffffffffff";
const email = "owner-6f1c2d3e-4b5a-4c6d-8e7f-9a0b1c2d3e4f@e2e.test";

assert.deepEqual(
  normalize(
    {
      id: client,
      groups: [{ id: group }, { id: client.toUpperCase() }],
      owner: email,
      note: `клиент ${client}`,
      createdAt: "2026-12-03T10:00:00Z",
      date: "2026-12-03",
      refreshToken: "abc",
      photoUrl: "https://minio.e2e.test/x?X-Amz-Signature=1",
      code: "PERMISSION_DENIED",
      amount: 100,
      archived: null,
    },
    newLabels(),
  ),
  {
    id: "<id:1>",
    groups: [{ id: "<id:2>" }, { id: "<id:1>" }],
    owner: "<email:1>",
    note: "клиент <id:1>",
    createdAt: "<ts>",
    date: "2026-12-03",
    refreshToken: "<token>",
    photoUrl: "<url>",
    code: "PERMISSION_DENIED",
    amount: 100,
    archived: null,
  },
);
