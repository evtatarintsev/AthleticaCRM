import type { Edge, Node, Viewport } from "@xyflow/react";
import {
  BusinessProcessNodeIdSchema,
  type BusinessProcessDraftDefinition,
  type BusinessProcessDraftNode,
  type BusinessProcessLayout,
  type BusinessProcessNodeId,
  type BusinessProcessNodeType,
} from "@/api/generated/contracts";

/** Узел React Flow с настройками предметного блока. */
export type ProcessCanvasNode = Node<
  { block: BusinessProcessDraftNode },
  BusinessProcessNodeType
> & {
  id: BusinessProcessNodeId;
};

type Transition = "next" | "onTrue" | "onFalse";

/** Состояние схемы на канве с метаданными, нужными для сохранения. */
export interface ProcessCanvas {
  readonly schemaVersion: BusinessProcessDraftDefinition["schemaVersion"];
  readonly eventType: BusinessProcessDraftDefinition["eventType"];
  readonly startNodeId: BusinessProcessNodeId | null;
  readonly nodes: ProcessCanvasNode[];
  readonly edges: Edge[];
  readonly viewport: Viewport | null;
}

/** Ключ позиции может отличаться от ID узла дефисами и регистром. */
function positionKey(id: string): string {
  return id.replaceAll("-", "").toLowerCase();
}

/** Раскладывает схему черновика или опубликованной версии на узлы и связи React Flow. */
export function toProcessCanvas(
  definition: BusinessProcessDraftDefinition,
  layout: BusinessProcessLayout,
): ProcessCanvas {
  const { nodes: blocks, ...metadata } = definition;
  const positionsById = new Map(
    Object.entries(layout.positions).map(([id, position]) => [positionKey(id), position]),
  );
  const nodes = blocks.map<ProcessCanvasNode>((block, index) => ({
    id: block.id,
    type: block.type,
    data: { block },
    position: {
      ...(layout.positions[block.id] ??
        positionsById.get(positionKey(block.id)) ?? {
          x: 0,
          y: index * 120,
        }),
    },
  }));
  const edges: Edge[] = [];
  for (const block of blocks) {
    if (block.type === "condition") {
      addTransition(edges, block.id, "onTrue", block.onTrue);
      addTransition(edges, block.id, "onFalse", block.onFalse);
    } else if (block.type !== "end") {
      addTransition(edges, block.id, "next", block.next);
    }
  }
  return {
    ...metadata,
    nodes,
    edges,
    viewport: layout.viewport === null ? null : { ...layout.viewport },
  };
}

function addTransition(
  edges: Edge[],
  source: BusinessProcessNodeId,
  transition: Transition,
  target: BusinessProcessNodeId | null,
) {
  if (target !== null) {
    edges.push({ id: `${source}:${transition}`, source, sourceHandle: transition, target });
  }
}

/** Собирает ссылки из актуальных связей канвы, а координаты и камеру сохраняет в layout. */
export function fromProcessCanvas(canvas: ProcessCanvas): {
  definition: BusinessProcessDraftDefinition;
  layout: BusinessProcessLayout;
} {
  const { nodes, edges, viewport, ...metadata } = canvas;
  function targetOf(source: BusinessProcessNodeId, transition: Transition) {
    const target = edges.find(
      (edge) => edge.source === source && edge.sourceHandle === transition,
    )?.target;
    return target === undefined ? null : BusinessProcessNodeIdSchema.parse(target);
  }

  return {
    definition: {
      ...metadata,
      nodes: nodes.map(({ id, data: { block } }) => {
        if (block.type === "condition") {
          return { ...block, id, onTrue: targetOf(id, "onTrue"), onFalse: targetOf(id, "onFalse") };
        }
        if (block.type === "end") {
          return { ...block, id };
        }
        return { ...block, id, next: targetOf(id, "next") };
      }),
    },
    layout: {
      positions: Object.fromEntries(nodes.map(({ id, position: { x, y } }) => [id, { x, y }])),
      viewport: viewport === null ? null : { ...viewport },
    },
  };
}
