import type { ReversibleAction } from "./actionHistory";
import {
  deleteSubscription,
  restoreSubscription,
  type SubscriptionDeleteRequest,
} from "./phase3";

export function subscriptionDeletionAction(
  personId: string,
  request: SubscriptionDeleteRequest,
  changeId: string,
): ReversibleAction {
  let current = changeId;
  return {
    description: request.kind === "annual" ? "1년 구독 삭제" : "1달 구독 삭제",
    undo: () => restoreSubscription(personId, current),
    redo: async () => {
      current = (await deleteSubscription(personId, request)).changeId;
    },
  };
}
