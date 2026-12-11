import {
  BaseEdge,
  EdgeLabelRenderer,
  getBezierPath,
  type Edge,
  type EdgeProps,
} from "@xyflow/react";
import type { ReactElement } from "react";

export type TransitionEdge = Edge<{ remove: ReactElement | null }, "transition">;

/** Переход с командой удаления у подписи стрелки. */
export function ProcessTransitionEdge({
  data,
  label,
  sourceHandleId,
  markerEnd,
  interactionWidth,
  ...coordinates
}: EdgeProps<TransitionEdge>) {
  const [path, labelX, labelY] = getBezierPath(coordinates);
  const placeLeft = sourceHandleId === "onTrue";
  const gap = label === undefined ? 6 : 22;

  return (
    <>
      <BaseEdge
        path={path}
        label={label}
        labelX={labelX}
        labelY={labelY}
        {...(markerEnd === undefined ? {} : { markerEnd })}
        {...(interactionWidth === undefined ? {} : { interactionWidth })}
      />
      {data?.remove != null && (
        <EdgeLabelRenderer>
          <div
            className="pointer-events-auto absolute z-10 -translate-y-1/2"
            style={{
              left: labelX + (placeLeft ? -gap : gap),
              top: labelY,
              transform: placeLeft ? "translateX(-100%)" : undefined,
            }}
          >
            {data.remove}
          </div>
        </EdgeLabelRenderer>
      )}
    </>
  );
}
