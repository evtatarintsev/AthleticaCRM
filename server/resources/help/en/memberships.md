# Subscriptions and tariffs

A tariff is a subscription template with a price and terms. A subscription is what is issued to a particular client; sessions are debited from it.

## Create a tariff

1. Open **Settings** → **Subscription tariffs** and click **New tariff**.
2. Enter the **Name**, **Sessions** or tick **Unlimited**, **Validity** with its **Validity unit** (Days or Months) and the price.
3. Save.

Remove a tariff you no longer need with **Archive**: it can no longer be chosen when issuing, and issued subscriptions don't change.

## Issue a subscription

1. In the client card click **Issue subscription** (or in a group, on the **Clients** tab — **Issue membership**).
2. Choose a tariff — its terms can be changed — or **Individual subscription** to set the terms by hand.
3. Choose the **Membership groups** — sessions are debited only in these groups.
4. Choose **Activation**: **Immediately**, **From a date** or **On first visit**. For the first visit you can set an **Activation deadline** — if the client doesn't come by then, the subscription activates on its own.
5. Choose a **Closing** mode. With **Manually**, an employee or a business process can close the subscription. **On the last session** closes the subscription automatically when a debit brings the balance to zero. Unlimited subscriptions only offer **Manually**.
6. If the client pays right away, tick **Accept payment now** (requires the **Accept payments** permission).
7. Click **Issue**.

Issuing a subscription is a sale: its price becomes the client's debt until it is paid. See [Payments and client balance](/help/payments).

## How sessions are debited

When a session is completed, one session is debited for everyone marked "Present" from a suitable active subscription of the client in this group. If there is no suitable subscription, the session stays **unpaid**: it is shown in the client card and in the group.

To debit unpaid sessions from a new subscription, click **Repay debt** and choose the sessions. When you issue a subscription, the system offers to do this itself.

## What happens when a subscription expires

The end date is the last day of the subscription's term. When an active subscription expires, the organization's active [business process](/help/business-processes) determines what happens. This applies to both closing modes, whether you issue the subscription with a tariff or on individual terms. If the process is disabled, expiry alone does not close the subscription.

If the sessions run out before the subscription expires in **Manually** mode, the employee who issued the subscription receives a “To close” notification if they still have access to CRM. Notifications at expiry are configured in the business process.

When a business process closes or extends a subscription, its **History** shows the change as a system action. With the **Manage business processes** permission, you can open the corresponding run step from that entry.

## Freeze, close, revoke

- **Freeze** — set the **First day**, **Last day** and **Reason**. The subscription term is extended by the frozen days. If the client comes during the freeze, it is lifted.
- **Close subscription** — close it by hand in the subscription card. No more sessions are debited from a closed subscription.
- **Revoke** — for a subscription issued by mistake that nothing has been debited from yet. Revoking cannot be undone.

Any employee can issue, freeze and close subscriptions and create tariffs.
