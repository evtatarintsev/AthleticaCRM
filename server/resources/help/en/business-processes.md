# Business processes

A business process determines what CRM does when the **Subscription expired** event occurs. The event occurs when the end date of an active [subscription](/help/memberships) has passed in the organization's time zone. If an extension puts the subscription back within its valid term, the next expiry can trigger the process again.

Open **Business processes**. The section is available to the organization owner and employees with the **Manage business processes** permission.

## Set up and enable a process

1. Create a draft for the event or install a template from the catalog. The catalog offers manual review of remaining sessions, closure regardless of the balance, and extension with a notification. An installed template becomes a separate draft you can edit.
2. Connect **Start on event** to the blocks you need. In a **Condition** block, choose fields and comparisons, set whether all checks or at least one must pass, and connect the **Yes** and **No** branches. Every path must lead to an **End** block.
3. Configure the actions. You can close a subscription, add days to its current end date and give a reason, create a task, send an internal notification, or send an email. Insert values such as the client's name, remaining sessions, or end date from the list of placeholders.
4. Save the draft and open **Preview**. Choose a subscription from your organization. The preview shows the expected path and action details, such as a new end date or the recipient and text of a message. The preview leaves your data intact and creates no tasks or messages.
5. **Publish** the completed process. Only one process can be active for an event. If publishing will replace another active process, CRM shows it before you publish. Saving a draft leaves the current response to the event in place.

Disabling a process stops new events from creating runs. Existing runs continue with their original version. Conditions check the subscription's current state, so you can account for a closure or extension that happened after the event.

## The default process and unassigned tasks

The default process is active when an organization signs up. It checks that the subscription is still active and has expired. If no sessions remain, the process closes the subscription. If sessions remain or the subscription is unlimited, it creates an unassigned manual review task linked to the client.

In **Create task**, select **Unassigned**, a specific employee, or the employee who issued the subscription. The due date is optional. You can find unassigned tasks in the **All** view in **Tasks** and assign them to yourself. With the **Manage tasks** permission, you can assign one to another employee.

## Run history and retries

Open a run in **Run history**. The run details show its version, which branches ran, the attempts, the reason for any failure, and related records. CRM automatically retries a step after a temporary failure. After a final failure, active employees with permission to manage processes receive a notification that links to the run.

Fix the cause of the failure if possible and click **Retry step** in the run details. The run resumes at the failed step with the same version. Earlier attempts, successful actions, and branch decisions are preserved. If the failure has changed, open the refreshed run details and review its current state.

## What SMTP acceptance means

The process waits for SMTP confirmation before moving on to the next step. **Accepted by SMTP** confirms that the mail server accepted the email. Inbox delivery and reading remain unconfirmed. The step fails after five unsuccessful attempts to send the email.

If the email step failed before preparing a message because an address was missing, add the address and retry the step. If an email was already prepared, a retry uses the same address and content. If confirmation was lost after the mail server accepted the email, the recipient may receive a second copy.
