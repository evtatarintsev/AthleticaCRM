# Business processes

A business process determines what CRM does when the **Subscription expired** event occurs. The event occurs when the end date of an active [subscription](/help/memberships) has passed in the organization's time zone. If an extension puts the subscription back within its valid term, the next expiry can trigger the process again.

Open **Business processes**. The section is available to the organization owner and employees with the **Manage business processes** permission.

## Set up and enable a process

1. Create a draft for the event or install a template from the catalog. An installed template becomes a separate draft you can edit.
2. Begin at **Subscription expired**. Press **+** on an open output and choose a block from **Events**, **Actions**, or **Conditions**. To connect existing blocks, drag from the output to the target or choose the output command and then the target card. Select an arrow to redirect it. Press **Escape** to cancel target selection. If a target is missing, reset the link or choose a new target at the output.
3. Select a card to open its settings. In **Condition**, set the comparisons and connect the **Yes** and **No** outputs. Both branches can lead to the same **End** block. Insert values such as the client's name, remaining sessions, or end date from the list of placeholders. On narrow screens, use the buttons to open the palette and settings.
4. Select **Check process**. Open an issue to jump to its field, output, or start recovery command. The list refreshes after edits. You can save an unfinished draft.
5. Select **Check with an example** and choose a subscription in your organization. CRM shows the expected actions and explains which branches it takes using the subscription's actual values. **Check again** recalculates the preview for that subscription with the current edits. The preview leaves the subscription intact and creates no tasks or messages.
6. Save the draft and **publish** the completed process. Only one process can be active for an event. If another process is active for this event, the dialog names both processes. You can open the active process from the link, even when both copies have the same name. Choose **Publish and replace** to send new events to this draft once it is published. Existing runs continue with their original version. Saving a draft leaves the current response to the event in place.

Disabling a process stops new events from creating runs. Existing runs continue with their original version. Conditions check the subscription's current state, so you can account for a closure or extension that happened after the event.

## Remove a block or transition

In the draft diagram, select a block to reveal **Remove block**. Removing it also removes its incoming and outgoing arrows. To remove the current start, first designate another start as primary.

To disconnect one branch, select its arrow and choose **Remove transition**. The output is immediately available for a new connection. Other branches keep their connections, even when they lead to the same block.

## The default process and unassigned tasks

The default process is active when an organization signs up. It checks that the subscription is still active and has expired. If no sessions remain, the process closes the subscription. If sessions remain or the subscription is unlimited, it creates an unassigned manual review task linked to the client.

In **Create task**, select **Unassigned**, a specific employee, or the employee who issued the subscription. The due date is optional. You can find unassigned tasks in the **All** view in **Tasks** and assign them to yourself. With the **Manage tasks** permission, you can assign one to another employee.

## Run history and retries

Open a run in **Run history**. The run details show its version, which branches ran, the attempts, the reason for any failure, and related records. CRM automatically retries a step after a temporary failure. After a final failure, active employees with permission to manage processes receive a notification that links to the run.

Fix the cause of the failure if possible and click **Retry step** in the run details. The run resumes at the failed step with the same version. Earlier attempts, successful actions, and branch decisions are preserved. If the failure has changed, open the refreshed run details and review its current state.

## What SMTP acceptance means

The process waits for SMTP confirmation before moving on to the next step. **Accepted by SMTP** confirms that the mail server accepted the email. Inbox delivery and reading remain unconfirmed. The step fails after five unsuccessful attempts to send the email.

If the email step failed before preparing a message because an address was missing, add the address and retry the step. If an email was already prepared, a retry uses the same address and content. If confirmation was lost after the mail server accepted the email, the recipient may receive a second copy.
