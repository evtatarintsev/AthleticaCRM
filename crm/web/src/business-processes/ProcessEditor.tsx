import { useQuery } from "@tanstack/react-query";
import {
  applyNodeChanges,
  Background,
  Controls,
  ReactFlow,
  type Connection,
  type Edge,
  type NodeDimensionChange,
  type NodeTypes,
} from "@xyflow/react";
import { useState } from "react";
import "@xyflow/react/dist/style.css";
import type { ApiClient } from "@/api/client";
import type {
  BranchId,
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
import {
  StartBlock,
  ConditionBlock,
  MembershipCloseBlock,
  MembershipExtendBlock,
  TaskCreateBlock,
  NotificationSendBlock,
  EmailSendBlock,
  EndBlock,
} from "./ProcessBlockNodes";
import { DraftSelect, type SelectOption } from "./ProcessFormFields";
import type { ProcessCanvas, ProcessCanvasNode } from "./processCanvas";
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
import { blockLabels, outputLabels } from "./processEditorLabels";

const processNodeTypes = {
  start: StartBlock,
  condition: ConditionBlock,
  membership_close: MembershipCloseBlock,
  membership_extend: MembershipExtendBlock,
  task_create: TaskCreateBlock,
  notification_send: NotificationSendBlock,
  email_send: EmailSendBlock,
  end: EndBlock,
} satisfies NodeTypes;

interface EditorProps {
  readonly api: ApiClient;
  readonly branchId: BranchId;
  readonly canvas: ProcessCanvas;
  readonly onChange: (canvas: ProcessCanvas) => void;
  readonly disabled?: boolean;
  readonly nodeError?: { readonly id: BusinessProcessNodeId; readonly message: string } | null;
}

/** Управляемая канва черновика и формы блоков для его события. */
export function ProcessEditor({
  api,
  branchId,
  canvas,
  onChange,
  disabled,
  nodeError,
}: EditorProps) {
  const { t } = useI18n();
  const [selection, setSelection] = useState<{
    id: BusinessProcessNodeId | null;
    errorId: BusinessProcessNodeId | undefined;
  }>({ id: null, errorId: undefined });
  const errorId = nodeError?.id;
  const selectedId = errorId !== selection.errorId ? (errorId ?? selection.id) : selection.id;
  function setSelectedId(id: BusinessProcessNodeId | null) {
    setSelection({ id, errorId });
  }
  const [blockType, setBlockType] = useState<BusinessProcessNodeType | null>(null);
  const [measurements, setMeasurements] = useState(
    new Map<string, NonNullable<NodeDimensionChange["dimensions"]>>(),
  );
  const [sizeExceeded, setSizeExceeded] = useState(false);
  const capabilitiesQuery = useQuery(
    apiQuery(api, branchId, "business-processes/editor-capabilities", {
      eventType: canvas.eventType,
    }),
  );
  const capabilities = capabilitiesQuery.data?.selectedEvent;
  if (capabilitiesQuery.isPending) {
    return <Skeleton className="h-96 w-full" />;
  }
  if (capabilities?.eventType !== canvas.eventType) {
    return <FormAlert message={t("businessProcesses.editorLoadError")} />;
  }
  const editing = disabled !== true;

  const selected = canvas.nodes.find((node) => node.id === selectedId);
  const hasStart = canvas.nodes.some(({ data }) => data.block.type === "start");
  const addOptions = capabilities.nodeTypes
    .filter((type) => type !== "start" || !hasStart)
    .map((type) => ({ value: type, label: t(blockLabels[type]) }));
  const blockOptions = canvas.nodes.map((node, index) => ({
    value: node.id,
    label: t("businessProcesses.blockOption", {
      number: index + 1,
      name: t(blockLabels[node.data.block.type]),
    }),
  }));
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

  function connect(source: BusinessProcessNodeId, sourceHandle: Output, target: string | null) {
    const edges = canvas.edges.filter(
      (edge) => edge.source !== source || edge.sourceHandle !== sourceHandle,
    );
    if (target !== null) {
      const link = { source, sourceHandle, target };
      if (!canConnect(canvas, link)) {
        return;
      }
      edges.push({ id: `${source}:${sourceHandle}`, ...link });
    }
    update({ ...canvas, edges });
  }

  function connectOnCanvas(connection: Connection) {
    const source = canvas.nodes.find((node) => node.id === connection.source);
    const output =
      source === undefined
        ? undefined
        : outputs(source.data.block.type).find(
            (candidate) => candidate === connection.sourceHandle,
          );
    if (source !== undefined && output !== undefined) {
      connect(source.id, output, connection.target);
    }
  }

  return (
    <div className="space-y-3">
      {sizeExceeded && <FormAlert message={t("businessProcesses.definitionSizeLimit")} />}
      <div className="grid gap-3 lg:grid-cols-[minmax(0,1fr)_minmax(20rem,24rem)]">
        <div className="h-[32rem] min-w-0 overflow-hidden rounded-lg border bg-background">
          <ReactFlow<ProcessCanvasNode>
            nodes={canvas.nodes.map((node, index) => {
              const broken = outputs(node.data.block.type).some((output) => {
                const edge = canvas.edges.find(
                  (edge) => edge.source === node.id && edge.sourceHandle === output,
                );
                return edge === undefined || !canConnect(canvas, edge);
              });
              const name = blockOptions[index]?.label ?? t(blockLabels[node.data.block.type]);
              const block = node.data.block;
              const invalidComparison =
                block.type === "condition" &&
                hasInvalidComparison(block.condition, capabilities.comparisonFields);
              const incomplete = hasMissingSettings(block);
              const error =
                nodeError?.id === node.id
                  ? nodeError.message
                  : invalidComparison
                    ? t("businessProcesses.condition.invalidComparison")
                    : incomplete
                      ? t("businessProcesses.blockSettingsIncomplete")
                      : null;
              return {
                ...node,
                data: { ...node.data, hasError: error !== null, missingTransition: broken },
                selected: node.id === selected?.id,
                ariaLabel:
                  error === null
                    ? broken
                      ? t("businessProcesses.blockIncomplete", { name })
                      : name
                    : t("businessProcesses.blockError", { name, error }),
                className: cn(
                  node.className,
                  error !== null
                    ? "rounded-lg ring-2 ring-destructive"
                    : broken && "rounded-lg ring-1 ring-amber-500",
                ),
                measured: measurements.get(node.id) ?? {},
              };
            })}
            edges={canvas.edges.map((edge) => {
              const output = outputs("condition").find((output) => output === edge.sourceHandle);
              return output === undefined
                ? edge
                : {
                    ...edge,
                    label: t(outputLabels[output]),
                    ariaLabel: t(outputLabels[output]),
                  };
            })}
            nodeTypes={processNodeTypes}
            {...(canvas.viewport === null ? {} : { defaultViewport: canvas.viewport })}
            deleteKeyCode={null}
            nodesDraggable={editing}
            {...(editing ? {} : { panActivationKeyCode: null, zoomActivationKeyCode: null })}
            panOnDrag={editing}
            zoomOnScroll={editing}
            zoomOnPinch={editing}
            zoomOnDoubleClick={editing}
            nodesConnectable={editing}
            edgesReconnectable={false}
            edgesFocusable={false}
            isValidConnection={(link: Connection | Edge) => canConnect(canvas, link)}
            onConnect={connectOnCanvas}
            onNodesChange={(changes) => {
              const selection = changes.find(
                (change) => change.type === "select" && change.selected,
              );
              if (selection?.type === "select") {
                setSelectedId(canvas.nodes.find((node) => node.id === selection.id)?.id ?? null);
              } else if (
                changes.some((change) => change.type === "select" && change.id === selectedId)
              ) {
                setSelectedId(null);
              }
              const measurements = changes.filter((change) => change.type === "dimensions");
              if (measurements.length > 0) {
                setMeasurements((previous) => {
                  const next = new Map(previous);
                  for (const change of measurements) {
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
              setSelectedId(node.id);
            }}
            onMoveEnd={(_, viewport) => {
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
          </ReactFlow>
        </div>

        <fieldset disabled={!editing} className="min-w-0 space-y-3 rounded-lg border p-3">
          <legend className="px-1 text-sm font-medium">
            {t("businessProcesses.editorSettings")}
          </legend>
          {canvas.nodes.length < MAX_NODES ? (
            <div className="space-y-2">
              <DraftSelect
                label={t("businessProcesses.blockType")}
                value={blockType}
                options={addOptions}
                onChange={setBlockType}
              />
              <Button
                type="button"
                variant="outline"
                disabled={!addOptions.some(({ value }) => value === blockType)}
                onClick={() => {
                  if (blockType === null) {
                    return;
                  }
                  const block = newBlock(blockType);
                  const last = canvas.nodes.at(-1)?.position;
                  const position =
                    last === undefined ? { x: 40, y: 40 } : { x: last.x, y: last.y + 120 };
                  if (
                    update({
                      ...canvas,
                      nodes: [
                        ...canvas.nodes,
                        { id: block.id, type: block.type, data: { block }, position },
                      ],
                      startNodeId: block.type === "start" ? block.id : canvas.startNodeId,
                    })
                  ) {
                    setBlockType(null);
                    setSelectedId(block.id);
                  }
                }}
              >
                {t("businessProcesses.addBlock")}
              </Button>
            </div>
          ) : (
            <p className="text-sm text-muted-foreground">
              {t("businessProcesses.nodeLimit", { max: MAX_NODES })}
            </p>
          )}
          <DraftSelect
            label={t("businessProcesses.selectedBlock")}
            value={selected?.id ?? null}
            options={blockOptions}
            onChange={setSelectedId}
          />
          {selected !== undefined && (
            <div className="space-y-3 border-t pt-3" key={selected.id}>
              {nodeError?.id === selected.id ? (
                <FormAlert message={nodeError.message} />
              ) : (
                hasMissingSettings(selected.data.block) && (
                  <p className="text-sm text-muted-foreground">
                    {t("businessProcesses.blockSettingsIncomplete")}
                  </p>
                )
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
              {outputs(selected.data.block.type).length > 0 && (
                <fieldset className="space-y-2 border-t pt-2">
                  <legend className="pr-1 text-sm font-medium">
                    {t("businessProcesses.connectBlocks")}
                  </legend>
                  {outputs(selected.data.block.type).map((output) => {
                    const edge = canvas.edges.find(
                      (edge) => edge.source === selected.id && edge.sourceHandle === output,
                    );
                    const options = blockOptions.filter(({ value }) =>
                      canConnect(canvas, {
                        source: selected.id,
                        sourceHandle: output,
                        target: value,
                      }),
                    );
                    const target =
                      options.find((option) => option.value === edge?.target)?.value ?? null;
                    return (
                      <ConnectionField
                        key={output}
                        hasEdge={edge !== undefined}
                        label={t(outputLabels[output])}
                        target={target}
                        options={options}
                        error={
                          target === null
                            ? t(
                                edge === undefined
                                  ? "businessProcesses.unconnected"
                                  : "businessProcesses.invalidConnection",
                              )
                            : null
                        }
                        onConnect={(target) => {
                          connect(selected.id, output, target);
                        }}
                      />
                    );
                  })}
                </fieldset>
              )}
              <Button
                variant="outline"
                size="sm"
                type="button"
                onClick={() => {
                  if (
                    update({
                      ...canvas,
                      startNodeId: canvas.startNodeId === selected.id ? null : canvas.startNodeId,
                      nodes: canvas.nodes.filter((node) => node.id !== selected.id),
                      edges: canvas.edges.filter(
                        (edge) => edge.source !== selected.id && edge.target !== selected.id,
                      ),
                    })
                  ) {
                    setSelectedId(null);
                  }
                }}
              >
                {t("businessProcesses.removeBlock")}
              </Button>
            </div>
          )}
        </fieldset>
      </div>
    </div>
  );
}

function ConnectionField({
  label,
  target,
  hasEdge,
  options,
  error,
  onConnect,
}: {
  readonly label: string;
  readonly target: BusinessProcessNodeId | null;
  readonly hasEdge: boolean;
  readonly options: readonly SelectOption<BusinessProcessNodeId>[];
  readonly error: string | null;
  readonly onConnect: (target: BusinessProcessNodeId | null) => void;
}) {
  const { t } = useI18n();
  const [pending, setPending] = useState<{
    target: BusinessProcessNodeId | null;
    choice: BusinessProcessNodeId | null;
  } | null>(null);
  const choice = pending?.target === target ? pending.choice : target;
  const unchanged = choice === target && (target !== null || !hasEdge);
  return (
    <div className="space-y-1">
      <DraftSelect
        label={label}
        value={choice}
        options={options}
        emptyLabel={t("businessProcesses.unconnected")}
        invalid={error !== null}
        onChange={(choice) => {
          setPending({ target, choice });
        }}
      />
      {error !== null && <p className="text-xs text-destructive">{error}</p>}
      <Button
        type="button"
        variant="outline"
        size="sm"
        aria-label={t("businessProcesses.applyConnection", { branch: label })}
        disabled={
          unchanged || (choice !== null && !options.some((option) => option.value === choice))
        }
        onClick={() => {
          setPending(null);
          onConnect(choice);
        }}
      >
        {t("businessProcesses.applyTransition")}
      </Button>
    </div>
  );
}
