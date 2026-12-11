import {
  Background,
  Controls,
  Handle,
  Position,
  ReactFlow,
  type Node,
  type NodeProps,
} from "@xyflow/react";
import "@xyflow/react/dist/style.css";
import type {
  BusinessProcessNodeType,
  BusinessProcessRunDetailResponse,
} from "@/api/generated/contracts";
import { useI18n } from "@/i18n/context";
import { cn } from "@/lib/utils";
import { toProcessCanvas } from "./processCanvas";
import { outputs } from "./processEditorGraph";
import { blockLabels, outputLabels } from "./processEditorLabels";
import { emailStatusLabels, stepStateLabels } from "./processRunLabels";

type RunNode = Node<{ blockType: BusinessProcessNodeType; status: string }>;

function RunBlock({ data }: NodeProps<RunNode>) {
  const { t } = useI18n();
  const branches = outputs(data.blockType);
  return (
    <div className="w-56 rounded-lg border bg-card p-3 text-card-foreground shadow-sm">
      {data.blockType !== "start" && (
        <Handle type="target" position={Position.Top} isConnectable={false} />
      )}
      <p className="text-sm font-medium">{t(blockLabels[data.blockType])}</p>
      <p className="text-xs text-muted-foreground">{data.status}</p>
      {branches.map((output, index) => (
        <Handle
          key={output}
          id={output}
          type="source"
          position={Position.Bottom}
          isConnectable={false}
          style={{ left: `${String(((index + 0.5) / branches.length) * 100)}%` }}
        />
      ))}
    </div>
  );
}

const nodeTypes = { runBlock: RunBlock };

/** Схема закреплённой версии и фактические переходы по сохранённым результатам. */
export function ProcessRunGraph({ detail }: { readonly detail: BusinessProcessRunDetailResponse }) {
  const { t } = useI18n();
  const { definition, layout } = detail.version;
  if (definition === null || layout === null) {
    return (
      <p className="rounded-lg border p-4 text-sm text-muted-foreground" role="status">
        {t("businessProcesses.runGraphUnavailable")}
      </p>
    );
  }
  const { nodes, edges, viewport } = toProcessCanvas(definition, layout);
  const steps = new Map<string, BusinessProcessRunDetailResponse["steps"][number]>(
    detail.steps.map((step) => [step.nodeId, step]),
  );
  const runNodes = nodes.map<RunNode>((node) => {
    const step = steps.get(node.id);
    const status = t(
      step === undefined
        ? "businessProcesses.stepNotVisited"
        : step.email === null
          ? stepStateLabels[step.state]
          : emailStatusLabels[step.email.status],
    );
    return {
      id: node.id,
      type: "runBlock",
      position: node.position,
      data: { blockType: node.data.block.type, status },
      ariaLabel: `${t(blockLabels[node.data.block.type])} · ${status}`,
      className: cn(
        "rounded-lg",
        step === undefined ? "opacity-60" : "ring-1 ring-primary",
        detail.currentNodeId === node.id && "outline-2 outline-offset-2 outline-primary",
      ),
    };
  });

  return (
    <div className="h-[30rem] overflow-hidden rounded-lg border bg-background">
      <ReactFlow<RunNode>
        nodes={runNodes}
        edges={edges.map((edge) => {
          const step = steps.get(edge.source);
          const branch =
            edge.sourceHandle === "onTrue" || edge.sourceHandle === "onFalse"
              ? edge.sourceHandle
              : null;
          const matched = step?.result?.matched;
          const taken =
            step?.state === "SUCCEEDED" &&
            (branch === null ||
              (typeof matched === "boolean" && (branch === "onTrue") === matched));
          const status = t(
            taken ? "businessProcesses.branchTaken" : "businessProcesses.branchNotTaken",
          );
          const label = branch === null ? undefined : t(outputLabels[branch]);
          return {
            ...edge,
            ...(label === undefined ? {} : { label }),
            ariaLabel: label === undefined ? status : `${label} · ${status}`,
            style: taken
              ? { stroke: "var(--primary)", strokeWidth: 3 }
              : { strokeDasharray: "5 4" },
          };
        })}
        nodeTypes={nodeTypes}
        {...(viewport === null ? { fitView: true } : { defaultViewport: viewport })}
        nodesDraggable={false}
        nodesConnectable={false}
        connectOnClick={false}
        edgesReconnectable={false}
        elementsSelectable={false}
        deleteKeyCode={null}
        ariaLabelConfig={{
          "controls.ariaLabel": t("businessProcesses.canvasControls"),
          "controls.zoomIn.ariaLabel": t("businessProcesses.canvasZoomIn"),
          "controls.zoomOut.ariaLabel": t("businessProcesses.canvasZoomOut"),
          "controls.fitView.ariaLabel": t("businessProcesses.canvasFit"),
        }}
      >
        <Background />
        <Controls showInteractive={false} />
      </ReactFlow>
    </div>
  );
}
