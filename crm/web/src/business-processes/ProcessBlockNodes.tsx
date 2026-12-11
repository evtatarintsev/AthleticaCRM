import { Handle, Position, type NodeProps } from "@xyflow/react";
import {
  BellIcon,
  CalendarCheckIcon,
  CalendarPlusIcon,
  CircleAlertIcon,
  FlagIcon,
  GitBranchIcon,
  ListTodoIcon,
  MailIcon,
  PlayIcon,
  TriangleAlertIcon,
  type LucideIcon,
} from "lucide-react";
import type { BusinessProcessNodeType } from "@/api/generated/contracts";
import { useI18n } from "@/i18n/context";
import { cn } from "@/lib/utils";
import { outputs } from "./processEditorGraph";
import { blockLabels, outputLabels } from "./processEditorLabels";

type BlockNodeProps = Pick<NodeProps, "selected" | "data">;

function BlockNode({
  type,
  selected,
  data,
  icon: Icon,
}: BlockNodeProps & { readonly type: BusinessProcessNodeType; readonly icon: LucideIcon }) {
  const { t } = useI18n();
  const branches = outputs(type);

  return (
    <div
      className={cn(
        "relative w-56 rounded-lg border bg-card px-3 py-3 text-card-foreground shadow-sm",
        selected && "border-primary ring-2 ring-primary/30",
      )}
    >
      {type !== "start" && <Handle type="target" position={Position.Top} />}
      <div className="flex items-center gap-2 text-sm font-medium">
        <Icon aria-hidden size={16} className="shrink-0 text-muted-foreground" />
        {t(blockLabels[type])}
        {data["hasError"] === true ? (
          <CircleAlertIcon aria-hidden size={16} className="ml-auto shrink-0 text-destructive" />
        ) : (
          data["missingTransition"] === true && (
            <TriangleAlertIcon aria-hidden size={16} className="ml-auto shrink-0 text-amber-600" />
          )
        )}
      </div>
      {branches.length > 0 && (
        <div className="mt-2 flex justify-around">
          {branches.map((output, index) => (
            <div key={output}>
              {output !== "next" && (
                <span className="text-xs text-muted-foreground">{t(outputLabels[output])}</span>
              )}
              <Handle
                id={output}
                type="source"
                position={Position.Bottom}
                aria-label={t(outputLabels[output])}
                style={{ left: `${String(((index + 0.5) / branches.length) * 100)}%` }}
              />
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

export function StartBlock(props: BlockNodeProps) {
  return <BlockNode {...props} type="start" icon={PlayIcon} />;
}

export function ConditionBlock(props: BlockNodeProps) {
  return <BlockNode {...props} type="condition" icon={GitBranchIcon} />;
}

export function MembershipCloseBlock(props: BlockNodeProps) {
  return <BlockNode {...props} type="membership_close" icon={CalendarCheckIcon} />;
}

export function MembershipExtendBlock(props: BlockNodeProps) {
  return <BlockNode {...props} type="membership_extend" icon={CalendarPlusIcon} />;
}

export function TaskCreateBlock(props: BlockNodeProps) {
  return <BlockNode {...props} type="task_create" icon={ListTodoIcon} />;
}

export function NotificationSendBlock(props: BlockNodeProps) {
  return <BlockNode {...props} type="notification_send" icon={BellIcon} />;
}

export function EmailSendBlock(props: BlockNodeProps) {
  return <BlockNode {...props} type="email_send" icon={MailIcon} />;
}

export function EndBlock(props: BlockNodeProps) {
  return <BlockNode {...props} type="end" icon={FlagIcon} />;
}
