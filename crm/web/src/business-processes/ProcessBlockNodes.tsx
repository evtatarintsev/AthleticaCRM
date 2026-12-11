import { Handle, Position, type Node, type NodeProps } from "@xyflow/react";
import { CircleAlertIcon, TriangleAlertIcon } from "lucide-react";
import type { ReactNode } from "react";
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
  return (
    <div
      data-process-node={data.block.id}
      className={cn(
        "relative w-56 rounded-lg border bg-card px-3 py-3 text-card-foreground shadow-sm",
        selected && "border-primary ring-2 ring-primary/30",
        data.candidate && "border-primary ring-2 ring-primary",
      )}
    >
      {type !== "start" && <Handle type="target" position={Position.Top} />}
      <div className="flex items-center gap-2 text-sm font-medium">
        <Icon aria-hidden size={16} className="shrink-0 text-muted-foreground" />
        {data.chooseBlock}
        {data.hasError ? (
          <CircleAlertIcon aria-hidden size={16} className="ml-auto shrink-0 text-destructive" />
        ) : (
          data.missingTransition && (
            <TriangleAlertIcon aria-hidden size={16} className="ml-auto shrink-0 text-amber-600" />
          )
        )}
      </div>
      {data.summary !== null && data.summary !== "" && (
        <p className="mt-1 text-xs text-muted-foreground">{data.summary}</p>
      )}
      {data.repairStart}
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
