import { Handle, Position, type Node, type NodeProps } from "@xyflow/react";
import { CircleAlertIcon, TriangleAlertIcon } from "lucide-react";
import type { ReactElement, ReactNode } from "react";
import type { BusinessProcessNodeType } from "@/api/generated/contracts";
import { cn } from "@/lib/utils";
import type { ProcessCanvasNode } from "./processCanvas";
import { outputs, type Output } from "./processEditorGraph";

import { blockIcons } from "./processEditorLabels";

export type EditorNode = Node<
  ProcessCanvasNode["data"] & {
    summary: string | null;
    hasError: boolean;
    missingTransition: boolean;
    candidate: boolean;
    chooseBlock: ReactNode;
    repairStart: ReactNode;
    remove: ReactElement | null;
    outlet: (output: Output) => ReactNode;
    canDragFrom: (output: Output) => boolean;
  },
  BusinessProcessNodeType
>;

/** Карточка блока с портами и командами своего выхода. */
export function BlockNode({ selected, data }: NodeProps<EditorNode>) {
  const { type } = data.block;
  const Icon = blockIcons[type];
  const branches = outputs(type);
  const alert = data.hasError ? (
    <CircleAlertIcon aria-hidden size={16} className="ml-auto shrink-0 text-destructive" />
  ) : (
    data.missingTransition && (
      <TriangleAlertIcon aria-hidden size={16} className="ml-auto shrink-0 text-amber-600" />
    )
  );
  const outline = data.hasError
    ? "outline-2 outline-destructive"
    : data.missingTransition && "outline-1 outline-amber-500";
  const highlight = data.candidate ? "ring-2 ring-primary" : selected && "ring-2 ring-primary/40";

  if (type === "start" || type === "end") {
    return (
      <div data-process-node={data.block.id} className="w-56">
        <div className="flex items-center gap-2 text-sm font-medium">
          <div
            className={cn(
              "relative grid size-12 shrink-0 place-items-center rounded-full border-2 bg-card outline-offset-2",
              type === "start"
                ? "border-green-600 text-green-700 dark:text-green-400"
                : "border-red-600 text-red-700 dark:text-red-400",
              highlight,
              outline,
            )}
          >
            <Icon aria-hidden size={20} />
            {type === "start" ? (
              <Handle
                id="next"
                type="source"
                position={Position.Bottom}
                isConnectable={data.canDragFrom("next")}
                className="!size-3"
              />
            ) : (
              <Handle type="target" position={Position.Top} />
            )}
          </div>
          {data.chooseBlock}
          {alert}
          {data.remove}
        </div>
        {data.repairStart}
        {type === "start" && <div className="mt-3">{data.outlet("next")}</div>}
      </div>
    );
  }

  return (
    <div
      data-process-node={data.block.id}
      className={cn(
        "relative w-56 rounded-lg border bg-card px-3 py-3 text-card-foreground shadow-sm",
        (selected || data.candidate) && "border-primary",
        highlight,
        outline,
      )}
    >
      <Handle type="target" position={Position.Top} />
      <div className="flex items-center gap-2 text-sm font-medium">
        <Icon aria-hidden size={16} className="shrink-0 text-muted-foreground" />
        {data.chooseBlock}
        {alert}
      </div>
      {data.remove !== null && (
        <div className="absolute top-0 right-0 -translate-y-1/2 translate-x-1/2">{data.remove}</div>
      )}
      {data.summary !== null && data.summary !== "" && (
        <p className="mt-1 text-xs text-muted-foreground">{data.summary}</p>
      )}
      {branches.length > 0 && (
        <div className="mt-2 flex justify-around">
          {branches.map((output, index) => (
            <div className="min-w-0 text-center" key={output}>
              {data.outlet(output)}
              <Handle
                id={output}
                type="source"
                position={Position.Bottom}
                isConnectable={data.canDragFrom(output)}
                className="!size-3"
                style={{ left: `${String(((index + 0.5) / branches.length) * 100)}%` }}
              />
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
