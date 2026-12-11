import { useQuery } from "@tanstack/react-query";
import {
  applyNodeChanges,
  Background,
  Controls,
  MarkerType,
  Panel,
  ReactFlow,
  type Connection,
  type Edge,
  type EdgeTypes,
  type NodeDimensionChange,
  type NodeTypes,
  type ReactFlowInstance,
  type Viewport,
  type XYPosition,
} from "@xyflow/react";
import { useEffect, useRef, useState } from "react";
import "@xyflow/react/dist/style.css";
import { LinkIcon, PlusIcon, TrashIcon, UnlinkIcon } from "lucide-react";
import type { ApiClient } from "@/api/client";
import type {
  BranchId,
  BusinessProcessIssue,
  BusinessProcessNodeId,
  BusinessProcessNodeType,
} from "@/api/generated/contracts";
import { Button } from "@/components/ui/button";
import { Skeleton } from "@/components/ui/skeleton";
import { FormAlert } from "@/forms/FormAlert";
import { useI18n } from "@/i18n/context";
import { cn } from "@/lib/utils";
import { apiQuery } from "@/query/queries";
import { ProcessBlockForm } from "./ProcessBlockForms";
import { BlockNode, type EditorNode } from "./ProcessBlockNodes";
import type { IssueJump } from "./ProcessIssues";
import { blockSummary } from "./ProcessBlockSummary";
import type { ProcessCanvas } from "./processCanvas";
import {
  canConnect,
  comparisonCount,
  fitsDefinition,
  hasInvalidComparison,
  hasMissingSettings,
  MAX_NODES,
  newBlock,
  outputs,
  type Output,
} from "./processEditorGraph";
import { blockIcons, blockLabels, eventLabels, outputLabels } from "./processEditorLabels";
import { ProcessTransitionEdge, type TransitionEdge } from "./ProcessTransitionEdge";

const processNodeTypes = {
  start: BlockNode,
  condition: BlockNode,
  membership_close: BlockNode,
  membership_extend: BlockNode,
  task_create: BlockNode,
  notification_send: BlockNode,
  email_send: BlockNode,
  end: BlockNode,
} satisfies NodeTypes;

const processEdgeTypes = { transition: ProcessTransitionEdge } satisfies EdgeTypes;

const groups = ["events", "actions", "conditions"] as const;

interface Port {
  source: string;
  sourceHandle: Output;
}
interface TargetChoice {
  port: Port;
  origin: HTMLElement;
  replace: boolean;
}

interface EditorProps {
  readonly api: ApiClient;
  readonly branchId: BranchId;
  readonly canvas: ProcessCanvas;
  readonly onChange: (canvas: ProcessCanvas) => void;
  readonly disabled?: boolean;
  readonly issues?: readonly BusinessProcessIssue[];
  readonly jump?: IssueJump | null;
}

function CanvasDeleteButton({
  title,
  label,
  onRemove,
}: {
  readonly title: string;
  readonly label: string;
  readonly onRemove: () => void;
}) {
  return (
    <Button
      type="button"
      size="icon-sm"
      variant="outline"
      className="nodrag nopan nokey text-destructive hover:text-destructive"
      title={title}
      aria-label={label}
      onKeyDown={(event) => {
        if (event.key === "Enter" || event.key === " ") {
          event.stopPropagation();
        }
      }}
      onClick={(event) => {
        event.stopPropagation();
        onRemove();
      }}
    >
      <TrashIcon aria-hidden />
    </Button>
  );
}

/** Управляемая канва черновика и формы блоков для его события. */
export function ProcessEditor({
  api,
  branchId,
  canvas,
  onChange,
  disabled,
  issues = [],
  jump,
}: EditorProps) {
  const { t } = useI18n();
  const [selectedId, setSelectedId] = useState<BusinessProcessNodeId | null>(null);
  const editor = useRef<HTMLDivElement>(null);
  const palette = useRef<HTMLElement>(null);
  const settings = useRef<HTMLFieldSetElement>(null);
  const flow = useRef<ReactFlowInstance<EditorNode, TransitionEdge> | null>(null);
  const issueViewport = useRef<Viewport | null>(null);
  const surface = useRef<HTMLDivElement>(null);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [addFrom, setAddFrom] = useState<{ port: Port; origin: HTMLElement } | null>(null);
  const [targetChoice, setTargetChoice] = useState<TargetChoice | null>(null);
  const [selectedEdgeId, setSelectedEdgeId] = useState<string | null>(null);
  const [connectionError, setConnectionError] = useState(false);
  const [measurements, setMeasurements] = useState(
    new Map<string, NonNullable<NodeDimensionChange["dimensions"]>>(),
  );
  const [sizeExceeded, setSizeExceeded] = useState(false);
  const capabilitiesQuery = useQuery(
    apiQuery(api, branchId, "business-processes/editor-capabilities", {
      eventType: canvas.eventType,
    }),
  );
  useEffect(() => {
    if (addFrom === null) {
      return;
    }
    palette.current?.querySelector<HTMLButtonElement>("button:not(:disabled)")?.focus();
  }, [addFrom]);
  const focusId = jump != null && "nodeId" in jump.target ? jump.target.nodeId : null;
  const focusedNode = canvas.nodes.find(({ id }) => id === focusId);
  const handledJump = useRef<IssueJump | null>(null);
  useEffect(() => {
    if (
      jump == null ||
      handledJump.current === jump ||
      disabled === true ||
      capabilitiesQuery.data === undefined
    ) {
      return;
    }
    const { target } = jump;
    let focusFrame = 0;
    const frame = requestAnimationFrame(() => {
      const node = focusedNode;
      if (node !== undefined) {
        setSelectedId(node.id);
        setSettingsOpen(true);
        setSelectedEdgeId(null);
        const instance = flow.current;
        if (instance !== null) {
          void instance
            .setCenter(node.position.x + 112, node.position.y + 60, { zoom: instance.getZoom() })
            .then((moved) => {
              if (moved) {
                issueViewport.current = instance.getViewport();
              }
            });
        }
      } else {
        setPaletteOpen(true);
      }
      focusFrame = requestAnimationFrame(() => {
        const card =
          node === undefined
            ? null
            : editor.current?.querySelector<HTMLElement>(`[data-process-node="${node.id}"]`);
        let control: HTMLElement | null | undefined;
        switch (target.kind) {
          case "field": {
            const fields = Array.from(
              settings.current?.querySelectorAll<HTMLElement>(
                "[data-process-field]:not(:disabled)",
              ) ?? [],
            );
            const findField = (path: string) =>
              fields.find((field) => field.dataset["processField"] === path);
            let path = target.path;
            control = findField(path);
            if (control === undefined && /\.comparison\.(operator|value)$/.test(path)) {
              control = findField(path.replace(/(operator|value)$/, "field"));
            }
            while (control === undefined && path.includes(".")) {
              path = path.slice(0, path.lastIndexOf("."));
              control = findField(path);
            }
            break;
          }
          case "output":
            control = card?.querySelector<HTMLElement>(`[data-process-output="${target.output}"]`);
            break;
          case "start":
            control = (card ?? palette.current)?.querySelector<HTMLElement>("[data-process-start]");
            break;
          case "palette":
            control = palette.current;
            break;
          case "node":
            break;
        }
        handledJump.current = jump;
        (control ?? card?.querySelector("button") ?? palette.current)?.focus();
      });
    });
    return () => {
      cancelAnimationFrame(frame);
      cancelAnimationFrame(focusFrame);
    };
  }, [jump, disabled, focusedNode, capabilitiesQuery.data]);
  const capabilities = capabilitiesQuery.data?.selectedEvent;
  if (capabilitiesQuery.isPending) {
    return <Skeleton className="h-96 w-full" />;
  }
  if (capabilities?.eventType !== canvas.eventType) {
    return <FormAlert message={t("businessProcesses.editorLoadError")} />;
  }
  const editing = disabled !== true;

  const selected = canvas.nodes.find((node) => node.id === selectedId);
  const starts = canvas.nodes.filter(({ data }) => data.block.type === "start");
  const primaryStart = starts.find(({ id }) => id === canvas.startNodeId);
  const nodeLabel = (node: ProcessCanvas["nodes"][number]) =>
    t(
      node.data.block.type === "start"
        ? eventLabels[canvas.eventType]
        : blockLabels[node.data.block.type],
    );
  const selectedEdge = canvas.edges.find((edge) => edge.id === selectedEdgeId);
  const totalComparisons = canvas.nodes.reduce(
    (total, { data }) =>
      total + (data.block.type === "condition" ? comparisonCount(data.block.condition) : 0),
    0,
  );

  function update(next: ProcessCanvas) {
    if (!editing) {
      return false;
    }
    const fits = fitsDefinition(next);
    setSizeExceeded(!fits);
    if (fits) {
      onChange(next);
    }
    return fits;
  }

  function edgeAt(port: Port) {
    return canvas.edges.find(
      (edge) => edge.source === port.source && edge.sourceHandle === port.sourceHandle,
    );
  }

  function without(port: Port) {
    return canvas.edges.filter(
      (edge) => edge.source !== port.source || edge.sourceHandle !== port.sourceHandle,
    );
  }

  function validLink(port: Port, target: string, replace: boolean) {
    return (
      (replace || edgeAt(port) === undefined) &&
      canConnect({ ...canvas, edges: without(port) }, { ...port, target })
    );
  }

  function changeLink(port: Port, target: string | null, replace: boolean) {
    if (target !== null && !validLink(port, target, replace)) {
      setConnectionError(true);
      return false;
    }
    const edges = without(port);
    if (target !== null) {
      edges.push({ id: `${port.source}:${port.sourceHandle}`, ...port, target });
    }
    if (!update({ ...canvas, edges })) {
      return false;
    }
    setConnectionError(false);
    return true;
  }

  function portOf(edge: Pick<Edge, "source" | "sourceHandle">): Port | undefined {
    const source = canvas.nodes.find((node) => node.id === edge.source);
    const sourceHandle =
      source !== undefined
        ? outputs(source.data.block.type).find((output) => output === edge.sourceHandle)
        : undefined;
    return sourceHandle === undefined ? undefined : { source: edge.source, sourceHandle };
  }

  function selectBlock(id: BusinessProcessNodeId) {
    setSelectedEdgeId(null);
    setSelectedId(id);
    setSettingsOpen(true);
  }

  function chooseBlock(id: BusinessProcessNodeId) {
    if (targetChoice !== null) {
      if (changeLink(targetChoice.port, id, targetChoice.replace)) {
        setTargetChoice(null);
        selectBlock(id);
      }
    } else {
      selectBlock(id);
    }
  }

  function beginLink(port: Port, origin: HTMLElement, replace: boolean) {
    setAddFrom(null);
    setConnectionError(false);
    setTargetChoice({ port, origin, replace });
  }

  function canRemoveBlock(node: ProcessCanvas["nodes"][number]) {
    return (
      editing &&
      (node.data.block.type !== "start" ||
        (primaryStart !== undefined && primaryStart.id !== node.id))
    );
  }

  function removeBlock(node: ProcessCanvas["nodes"][number]) {
    const { id } = node;
    if (
      !canRemoveBlock(node) ||
      !update({
        ...canvas,
        nodes: canvas.nodes.filter((remaining) => remaining.id !== id),
        edges: canvas.edges.filter((edge) => edge.source !== id && edge.target !== id),
      })
    ) {
      return;
    }
    if (selectedId === id) {
      setSelectedId(null);
      setSettingsOpen(false);
    }
    if (selectedEdge?.source === id || selectedEdge?.target === id) {
      setSelectedEdgeId(null);
    }
    if (addFrom?.port.source === id) {
      setAddFrom(null);
      setPaletteOpen(false);
    }
    if (
      targetChoice !== null &&
      (targetChoice.port.source === id || edgeAt(targetChoice.port)?.target === id)
    ) {
      setTargetChoice(null);
      setConnectionError(false);
    }
    surface.current?.focus({ preventScroll: true });
  }

  function removeTransition(port: Port) {
    if (edgeAt(port) === undefined || !changeLink(port, null, true)) {
      return;
    }
    setSelectedEdgeId(null);
    if (
      targetChoice?.port.source === port.source &&
      targetChoice.port.sourceHandle === port.sourceHandle
    ) {
      setTargetChoice(null);
    }
    requestAnimationFrame(() => {
      const output = surface.current?.querySelector<HTMLElement>(
        `[data-process-node="${port.source}"] [data-process-output="${port.sourceHandle}"]`,
      );
      (output ?? surface.current)?.focus({ preventScroll: true });
    });
  }

  function addBlock(type: BusinessProcessNodeType) {
    if (canvas.nodes.length >= MAX_NODES) {
      return;
    }
    const block = newBlock(type);
    const source = canvas.nodes.find((node) => node.id === addFrom?.port.source);
    const rect = surface.current?.getBoundingClientRect();
    let position: XYPosition = { x: 40, y: 40 };
    if (source !== undefined) {
      const branchOffset =
        addFrom?.port.sourceHandle === "onFalse"
          ? 128
          : addFrom?.port.sourceHandle === "onTrue"
            ? -128
            : 0;
      position = {
        x: source.position.x + branchOffset,
        y: source.position.y + (measurements.get(source.id)?.height ?? 110) + 52,
      };
    } else if (rect !== undefined && flow.current !== null) {
      position = flow.current.screenToFlowPosition({
        x: rect.left + rect.width * 0.2,
        y: rect.top + 44,
      });
    }
    while (
      canvas.nodes.some(
        (node) =>
          position.x < node.position.x + 240 &&
          position.x + 240 > node.position.x &&
          position.y < node.position.y + (measurements.get(node.id)?.height ?? 110) + 16 &&
          position.y + 126 > node.position.y,
      )
    ) {
      position = { x: position.x, y: position.y + 136 };
    }
    const next = {
      ...canvas,
      nodes: [...canvas.nodes, { id: block.id, type: block.type, data: { block }, position }],
      startNodeId: type === "start" ? block.id : canvas.startNodeId,
    };
    if (addFrom !== null && type !== "start") {
      const { port } = addFrom;
      const link = { ...port, target: block.id };
      if (edgeAt(port) !== undefined || !canConnect(next, link)) {
        return;
      }
      next.edges = [...canvas.edges, { id: `${port.source}:${port.sourceHandle}`, ...link }];
    }
    if (update(next)) {
      setAddFrom(null);
      setPaletteOpen(false);
      selectBlock(block.id);
      if (rect !== undefined && flow.current !== null && rect.width > 0) {
        const point = flow.current.flowToScreenPosition(position);
        if (point.x < rect.left || point.x + 224 > rect.right || point.y + 126 > rect.bottom) {
          void flow.current.setCenter(position.x + 112, position.y + 60, {
            zoom: flow.current.getZoom(),
          });
        }
      }
    }
  }

  function outlet(node: ProcessCanvas["nodes"][number], output: Output) {
    const port = { source: node.id, sourceHandle: output };
    const edge = edgeAt(port);
    const missing = edge !== undefined && !canvas.nodes.some(({ id }) => id === edge.target);
    const branch = t(outputLabels[output]);
    const address = { name: nodeLabel(node), branch };
    return (
      <>
        {output !== "next" && <span className="block text-xs text-muted-foreground">{branch}</span>}
        {missing && (
          <span className="block text-xs text-destructive">
            {t("businessProcesses.missingTarget")}
          </span>
        )}
        {editing && edge !== undefined && !missing && (
          <button
            type="button"
            className="nodrag nopan text-xs text-primary underline"
            data-process-output={output}
            aria-label={t("businessProcesses.edge", address)}
            onClick={(event) => {
              event.stopPropagation();
              setSelectedId(null);
              setSelectedEdgeId(edge.id);
            }}
          >
            <LinkIcon aria-hidden className="size-3" />
          </button>
        )}
        {editing && (edge === undefined || missing) && (
          <div className="nodrag nopan inline-flex gap-1">
            {missing ? (
              <Button
                type="button"
                size="icon-xs"
                variant="outline"
                aria-label={t("businessProcesses.resetOutput", address)}
                onClick={(event) => {
                  event.stopPropagation();
                  changeLink(port, null, true);
                }}
              >
                <UnlinkIcon />
              </Button>
            ) : (
              <Button
                type="button"
                size="icon-xs"
                variant="outline"
                disabled={canvas.nodes.length >= MAX_NODES}
                aria-label={t("businessProcesses.addAtOutput", address)}
                onClick={(event) => {
                  event.stopPropagation();
                  setTargetChoice(null);
                  setAddFrom({ port, origin: event.currentTarget });
                  setPaletteOpen(true);
                }}
              >
                <PlusIcon />
              </Button>
            )}
            <Button
              type="button"
              size="icon-xs"
              variant="outline"
              data-process-output={output}
              aria-label={t("businessProcesses.chooseTarget", address)}
              onClick={(event) => {
                event.stopPropagation();
                beginLink(port, event.currentTarget, missing);
              }}
            >
              <LinkIcon />
            </Button>
          </div>
        )}
      </>
    );
  }

  const selectedPort = selectedEdge === undefined ? undefined : portOf(selectedEdge);

  return (
    <div
      ref={editor}
      className="space-y-3"
      onKeyDownCapture={(event) => {
        if (event.key === "Escape" && (targetChoice !== null || addFrom !== null)) {
          event.stopPropagation();
          const origin = targetChoice?.origin ?? addFrom?.origin;
          setTargetChoice(null);
          setAddFrom(null);
          setPaletteOpen(false);
          setConnectionError(false);
          origin?.focus();
        }
      }}
    >
      {sizeExceeded && <FormAlert message={t("businessProcesses.definitionSizeLimit")} />}
      {connectionError && <FormAlert message={t("businessProcesses.invalidTarget")} />}
      <div className="flex flex-wrap gap-2 xl:hidden">
        <Button
          type="button"
          variant="outline"
          aria-expanded={paletteOpen}
          onClick={() => {
            setAddFrom(null);
            setPaletteOpen(!paletteOpen);
          }}
        >
          {t("businessProcesses.palette")}
        </Button>
        <Button
          type="button"
          variant="outline"
          aria-expanded={settingsOpen}
          onClick={() => {
            setSettingsOpen(!settingsOpen);
          }}
        >
          {t("businessProcesses.editorSettings")}
        </Button>
      </div>
      <div className="grid items-start gap-3 xl:grid-cols-[14rem_minmax(0,1fr)_minmax(17rem,21rem)]">
        <aside
          ref={palette}
          tabIndex={-1}
          aria-label={t("businessProcesses.palette")}
          className={cn("space-y-3 rounded-lg border p-3", !paletteOpen && "hidden xl:block")}
        >
          {addFrom !== null && (
            <p className="text-sm font-medium">{t(outputLabels[addFrom.port.sourceHandle])}</p>
          )}
          {groups.map((group) => (
            <fieldset
              key={group}
              disabled={!editing || canvas.nodes.length >= MAX_NODES}
              className="min-w-0 space-y-1"
            >
              <legend className="pb-1 text-xs font-medium text-muted-foreground">
                {t(`businessProcesses.${group}`)}
              </legend>
              {capabilities.nodeTypes
                .filter(
                  (type) =>
                    type !== "start" &&
                    (type === "end"
                      ? "events"
                      : type === "condition"
                        ? "conditions"
                        : "actions") === group,
                )
                .map((type) => {
                  const Icon = blockIcons[type];
                  return (
                    <Button
                      key={type}
                      type="button"
                      variant="ghost"
                      size="sm"
                      className="h-auto min-h-8 w-full justify-start py-1 text-left"
                      onClick={() => {
                        addBlock(type);
                      }}
                    >
                      <Icon aria-hidden />
                      <span className="min-w-0 wrap-anywhere whitespace-normal">
                        {t(blockLabels[type])}
                      </span>
                    </Button>
                  );
                })}
              {group === "events" && starts.length === 0 && addFrom === null && (
                <Button
                  data-process-start
                  type="button"
                  variant="outline"
                  size="sm"
                  onClick={() => {
                    addBlock("start");
                  }}
                >
                  {t("businessProcesses.restoreStart")}
                </Button>
              )}
            </fieldset>
          ))}
          {canvas.nodes.length >= MAX_NODES && (
            <p className="text-sm text-muted-foreground">
              {t("businessProcesses.nodeLimit", { max: MAX_NODES })}
            </p>
          )}
        </aside>
        <div
          ref={surface}
          tabIndex={-1}
          role="group"
          aria-label={t("businessProcesses.editorCanvas")}
          className="h-[32rem] min-w-0 overflow-hidden rounded-lg border bg-background focus-visible:ring-2 focus-visible:ring-ring"
        >
          <ReactFlow<EditorNode, TransitionEdge>
            onInit={(instance) => {
              flow.current = instance;
            }}
            nodes={canvas.nodes.map((node) => {
              const broken = outputs(node.data.block.type).some((output) => {
                const edge = edgeAt({ source: node.id, sourceHandle: output });
                return edge === undefined || !canConnect(canvas, edge);
              });
              const name = nodeLabel(node);
              const block = node.data.block;
              const invalidComparison =
                block.type === "condition" &&
                hasInvalidComparison(block.condition, capabilities.comparisonFields);
              const highlighted = issues.some(
                ({ target }) => "nodeId" in target && target.nodeId === node.id,
              );
              const error = invalidComparison
                ? t("businessProcesses.condition.invalidComparison")
                : hasMissingSettings(block)
                  ? t("businessProcesses.blockSettingsIncomplete")
                  : null;
              return {
                ...node,
                data: {
                  block,

                  summary: blockSummary(block, t),
                  hasError: error !== null || highlighted,
                  missingTransition: broken,
                  candidate:
                    targetChoice !== null &&
                    validLink(targetChoice.port, node.id, targetChoice.replace),
                  chooseBlock: (
                    <button
                      type="button"
                      className="nodrag nopan min-w-0 wrap-anywhere text-left"
                      aria-label={
                        targetChoice === null ? name : t("businessProcesses.target", { name })
                      }
                      onClick={(event) => {
                        event.stopPropagation();
                        chooseBlock(node.id);
                      }}
                    >
                      {name}
                    </button>
                  ),
                  repairStart: editing &&
                    block.type === "start" &&
                    primaryStart?.id !== node.id && (
                      <div className="nodrag nopan mt-2 flex flex-wrap gap-1">
                        <Button
                          data-process-start
                          type="button"
                          size="xs"
                          variant="outline"
                          onClick={() => {
                            update({ ...canvas, startNodeId: node.id });
                          }}
                        >
                          {t("businessProcesses.assignStart")}
                        </Button>
                        {canRemoveBlock(node) && (
                          <Button
                            type="button"
                            size="xs"
                            variant="outline"
                            onClick={() => {
                              removeBlock(node);
                            }}
                          >
                            {t("businessProcesses.removeExtraStart")}
                          </Button>
                        )}
                      </div>
                    ),
                  remove:
                    node.id === selectedId && canRemoveBlock(node) ? (
                      <CanvasDeleteButton
                        title={t("businessProcesses.removeBlock")}
                        label={t("businessProcesses.removeBlockNamed", { name })}
                        onRemove={() => {
                          removeBlock(node);
                        }}
                      />
                    ) : null,
                  outlet: (output: Output) => outlet(node, output),
                  canDragFrom: (sourceHandle: Output) =>
                    editing && edgeAt({ source: node.id, sourceHandle }) === undefined,
                },
                selected: node.id === selected?.id,
                ariaLabel:
                  error === null
                    ? broken
                      ? t("businessProcesses.blockIncomplete", { name })
                      : name
                    : t("businessProcesses.blockError", { name, error }),
                measured: measurements.get(node.id) ?? {},
              };
            })}
            edges={canvas.edges.flatMap((edge) => {
              const port = portOf(edge);
              const source = canvas.nodes.find(({ id }) => id === edge.source);
              if (
                port === undefined ||
                source === undefined ||
                !canvas.nodes.some(({ id }) => id === edge.target)
              ) {
                return [];
              }
              const branch = t(outputLabels[port.sourceHandle]);
              const name = nodeLabel(source);
              return [
                {
                  ...edge,
                  type: "transition",
                  label: port.sourceHandle === "next" ? undefined : branch,
                  ariaLabel: t("businessProcesses.edge", { branch, name }),
                  markerEnd: { type: MarkerType.ArrowClosed },
                  selected: edge.id === selectedEdgeId,
                  focusable: editing,
                  interactionWidth: 12,
                  data: {
                    remove:
                      editing && edge.id === selectedEdgeId ? (
                        <CanvasDeleteButton
                          title={t("businessProcesses.removeEdge")}
                          label={t("businessProcesses.removeEdgeNamed", { name, branch })}
                          onRemove={() => {
                            removeTransition(port);
                          }}
                        />
                      ) : null,
                  },
                  className:
                    edge.id === selectedEdgeId
                      ? "[&>path.react-flow__edge-path]:!stroke-primary"
                      : "",
                },
              ];
            })}
            nodeTypes={processNodeTypes}
            edgeTypes={processEdgeTypes}
            {...(canvas.viewport === null ? {} : { defaultViewport: canvas.viewport })}
            deleteKeyCode={editing ? ["Backspace", "Delete"] : null}
            nodesDraggable={editing}
            {...(editing ? {} : { panActivationKeyCode: null, zoomActivationKeyCode: null })}
            panOnDrag={editing}
            zoomOnScroll={editing}
            zoomOnPinch={editing}
            zoomOnDoubleClick={editing}
            nodesConnectable={editing}
            connectOnClick={false}
            edgesReconnectable={false}
            isValidConnection={(link: Connection | Edge) => {
              const port = portOf(link);
              return port !== undefined && validLink(port, link.target, false);
            }}
            onConnect={(link) => {
              const port = portOf(link);
              if (port !== undefined) {
                changeLink(port, link.target, false);
              }
            }}
            onBeforeDelete={({ edges }) => {
              if (selectedPort !== undefined && edges.some(({ id }) => id === selectedEdgeId)) {
                removeTransition(selectedPort);
              }
              return Promise.resolve(false);
            }}
            onEdgesChange={(changes) => {
              const change = changes.find((change) => change.type === "select" && change.selected);
              if (change?.type === "select") {
                setSelectedId(null);
                setSelectedEdgeId(change.id);
              } else if (
                changes.some((change) => change.type === "select" && change.id === selectedEdgeId)
              ) {
                setSelectedEdgeId(null);
              }
            }}
            onEdgeClick={(_, edge) => {
              setSelectedId(null);
              setSelectedEdgeId(edge.id);
            }}
            onNodesChange={(changes) => {
              const selection = changes.find(
                (change) => change.type === "select" && change.selected,
              );
              const node =
                selection?.type === "select"
                  ? canvas.nodes.find(({ id }) => id === selection.id)
                  : undefined;
              if (node !== undefined && targetChoice === null) {
                selectBlock(node.id);
              }
              const dimensions = changes.filter((change) => change.type === "dimensions");
              if (dimensions.length > 0) {
                setMeasurements((previous) => {
                  const next = new Map(previous);
                  for (const change of dimensions) {
                    if (change.dimensions !== undefined) {
                      next.set(change.id, change.dimensions);
                    }
                  }
                  return next;
                });
              }
              const positions = changes.filter((change) => change.type === "position");
              if (editing && positions.length > 0) {
                onChange({ ...canvas, nodes: applyNodeChanges(positions, canvas.nodes) });
              }
            }}
            onNodeClick={(_, node) => {
              chooseBlock(node.data.block.id);
            }}
            onPaneClick={() => {
              if (targetChoice === null) {
                setSelectedId(null);
                setSelectedEdgeId(null);
              }
            }}
            onMoveEnd={(event, viewport) => {
              const transient = issueViewport.current;
              issueViewport.current = null;
              if (
                event == null &&
                transient?.x === viewport.x &&
                transient.y === viewport.y &&
                transient.zoom === viewport.zoom
              ) {
                return;
              }
              const previous = canvas.viewport;
              if (
                editing &&
                (previous?.x !== viewport.x ||
                  previous.y !== viewport.y ||
                  previous.zoom !== viewport.zoom)
              ) {
                onChange({ ...canvas, viewport });
              }
            }}
            ariaLabelConfig={{
              "node.a11yDescription.default": t("businessProcesses.canvasNodeKeys"),
              "node.a11yDescription.keyboardDisabled": t("businessProcesses.canvasNodeSelect"),
              "controls.ariaLabel": t("businessProcesses.canvasControls"),
              "controls.zoomIn.ariaLabel": t("businessProcesses.canvasZoomIn"),
              "controls.zoomOut.ariaLabel": t("businessProcesses.canvasZoomOut"),
              "controls.fitView.ariaLabel": t("businessProcesses.canvasFit"),
            }}
          >
            <Background />
            {editing && <Controls showInteractive={false} />}
            {editing && selectedPort !== undefined && (
              <Panel position="bottom-right" className="flex flex-wrap gap-1">
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  onClick={(event) => {
                    beginLink(selectedPort, event.currentTarget, true);
                  }}
                >
                  {t("businessProcesses.redirect")}
                </Button>
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  onClick={() => {
                    removeTransition(selectedPort);
                  }}
                >
                  {t("businessProcesses.removeEdge")}
                </Button>
              </Panel>
            )}
          </ReactFlow>
        </div>
        <fieldset
          ref={settings}
          disabled={!editing}
          className={cn(
            "min-w-0 space-y-3 rounded-lg border p-3",
            !settingsOpen && "hidden xl:block",
          )}
        >
          <legend className="px-1 text-sm font-medium">
            {t("businessProcesses.editorSettings")}
          </legend>
          {selected !== undefined && (
            <div className="space-y-3" key={selected.id}>
              {hasMissingSettings(selected.data.block) && (
                <p className="text-sm text-muted-foreground">
                  {t("businessProcesses.blockSettingsIncomplete")}
                </p>
              )}
              <ProcessBlockForm
                api={api}
                branchId={branchId}
                capabilities={capabilities}
                block={selected.data.block}
                totalComparisons={totalComparisons}
                onChange={(block) => {
                  update({
                    ...canvas,
                    nodes: canvas.nodes.map((node) =>
                      node.id === block.id ? { ...node, data: { block } } : node,
                    ),
                  });
                }}
              />
              {canRemoveBlock(selected) && (
                <Button
                  variant="outline"
                  size="sm"
                  type="button"
                  onClick={() => {
                    removeBlock(selected);
                  }}
                >
                  {t("businessProcesses.removeBlock")}
                </Button>
              )}
            </div>
          )}
        </fieldset>
      </div>
    </div>
  );
}
