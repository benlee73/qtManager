import type {
  ActiveDelivery,
  PersonDetail,
  SubscriptionDeleteRequest,
} from "./phase3";

export type SubscriptionDeleteTarget = SubscriptionDeleteRequest & {
  period: string;
  quantity: number;
  activeDeliveries: ActiveDelivery[];
  paymentConfirmed: boolean;
  corrected: boolean;
  fromSpreadsheet: boolean;
};

export function annualDeleteTarget(
  subscription: PersonDetail["subscriptions"][number],
): SubscriptionDeleteTarget | null {
  if (!subscription.revision) return null;
  return {
    kind: "annual",
    recordId: subscription.id,
    expectedRevision: subscription.revision,
    period: `${subscription.startIssue} ~ ${subscription.lastIssue}`,
    quantity: subscription.quantity,
    activeDeliveries: subscription.activeDeliveries ?? [],
    paymentConfirmed: subscription.paymentStatus === "confirmed",
    corrected: false,
    fromSpreadsheet: subscription.source === "스프레드시트",
  };
}

export function purchaseDeleteTarget(
  purchase: NonNullable<PersonDetail["purchases"]>[number],
): SubscriptionDeleteTarget | null {
  if (
    !purchase.id ||
    !purchase.revision ||
    purchase.isGroupDistribution ||
    purchase.reversed ||
    purchase.cancelled
  )
    return null;
  return {
    kind: "purchase",
    recordId: purchase.id,
    expectedRevision: purchase.revision,
    period: purchase.issue,
    quantity: purchase.quantity,
    activeDeliveries: purchase.activeDeliveries ?? [],
    paymentConfirmed: purchase.paymentStatus === "confirmed",
    corrected: Boolean(purchase.correctionOf),
    fromSpreadsheet: false,
  };
}
