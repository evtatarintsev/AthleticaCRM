import { addEdge } from "@xyflow/react";
import { describe, expect, it } from "vitest";
import {
  BusinessProcessDraftDefinitionSchema,
  BusinessProcessLayoutSchema,
} from "@/api/generated/contracts";
import { fromProcessCanvas, toProcessCanvas } from "./processCanvas";

const start = "0199a0b2-7c3e-7d2a-9f10-000000000101";
const condition = "0199a0b2-7c3e-7d2a-9f10-000000000102";
const action = "0199a0b2-7c3e-7d2a-9f10-000000000103";
const end = "0199a0b2-7c3e-7d2a-9f10-000000000104";

const definition = BusinessProcessDraftDefinitionSchema.parse({
  schemaVersion: 1,
  eventType: "MembershipExpired",
  startNodeId: start,
  nodes: [
    { type: "start", id: start, next: condition },
    {
      type: "condition",
      id: condition,
      condition: {
        type: "compare",
        comparison: { field: null, operator: null, value: null },
      },
      onTrue: action,
      onFalse: end,
    },
    { type: "membership_extend", id: action, days: 7, reason: null, next: end },
    { type: "end", id: end },
  ],
});

const layout = BusinessProcessLayoutSchema.parse({
  positions: {
    [start]: { x: 10, y: 20 },
    [condition]: { x: 82, y: 120 },
    [action]: { x: -20, y: 200 },
    [end]: { x: 12, y: 300 },
  },
  viewport: { x: 20, y: 30, zoom: 1.5 },
});

describe("преобразование схемы бизнес-процесса и канвы", () => {
  it("сохраняет id, незаполненные настройки, ветки со схождением, координаты и камеру", () => {
    const canvas = toProcessCanvas(definition, layout);

    expect(canvas.nodes.map(({ id }) => id)).toEqual([start, condition, action, end]);
    expect(
      canvas.edges.map(({ source, sourceHandle, target }) => [source, sourceHandle, target]),
    ).toEqual([
      [start, "next", condition],
      [condition, "onTrue", action],
      [condition, "onFalse", end],
      [action, "next", end],
    ]);
    expect(fromProcessCanvas(canvas)).toEqual({ definition, layout });
  });

  it.each([
    start.replaceAll("-", ""),
    start.toUpperCase(),
    start.replaceAll("-", "").toUpperCase(),
  ])("сохраняет координаты узла с ключом layout %s", (key) => {
    const position = { x: 18, y: -7 };
    const stored = BusinessProcessLayoutSchema.parse({
      positions: { [key]: position },
      viewport: null,
    });
    const canvas = toProcessCanvas(definition, stored);

    expect(canvas.nodes[0]).toMatchObject({ id: start, position });
    const saved = fromProcessCanvas(canvas);
    expect(saved.definition).toEqual(definition);
    expect(saved.layout.positions[start]).toEqual(position);
  });

  it("переносит изменённое соединение в схему, а перемещение только в layout", () => {
    const canvas = toProcessCanvas(definition, layout);
    const updated = fromProcessCanvas({
      ...canvas,
      nodes: canvas.nodes.map((node) =>
        node.id === action ? { ...node, position: { x: 9, y: 18 } } : node,
      ),
      edges: addEdge(
        { source: condition, sourceHandle: "onTrue", target: end, targetHandle: null },
        canvas.edges.filter((edge) => edge.source !== condition),
      ),
    });

    expect(updated.definition.nodes).toEqual([
      definition.nodes[0],
      { ...definition.nodes[1], onTrue: end, onFalse: null },
      definition.nodes[2],
      definition.nodes[3],
    ]);
    expect(updated.layout.positions).toEqual({ ...layout.positions, [action]: { x: 9, y: 18 } });
  });
});
