import type {
  BusinessProcessEmailStatus,
  BusinessProcessRunState,
  BusinessProcessStep,
  BusinessProcessStepState,
} from "@/api/generated/contracts";
import type { PlainMessageKey } from "@/i18n/context";

export const runStateLabels: Record<BusinessProcessRunState, PlainMessageKey> = {
  READY: "businessProcesses.runStatus.ready",
  WAITING_EMAIL: "businessProcesses.runStatus.waitingEmail",
  FAILED: "businessProcesses.runStatus.failed",
  SUCCEEDED: "businessProcesses.runStatus.succeeded",
};

export const stepStateLabels: Record<BusinessProcessStepState, PlainMessageKey> = {
  PENDING: runStateLabels.READY,
  WAITING_EMAIL: runStateLabels.WAITING_EMAIL,
  FAILED: runStateLabels.FAILED,
  SUCCEEDED: runStateLabels.SUCCEEDED,
};

export const emailStatusLabels: Record<BusinessProcessEmailStatus, PlainMessageKey> = {
  PENDING: runStateLabels.WAITING_EMAIL,
  SENT: "businessProcesses.emailAccepted",
  FAILED: "businessProcesses.emailFailed",
};

/** SMTP уже ответил, а исполнитель ещё не обновил состояние шага. */
export function emailResultPending(step: BusinessProcessStep | undefined): boolean {
  return (
    step?.state === "WAITING_EMAIL" &&
    (step.email?.status === "SENT" || step.email?.status === "FAILED")
  );
}
