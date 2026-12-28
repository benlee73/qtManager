import { beforeEach, expect, it, vi } from "vitest";
import { subscriptionDeletionAction } from "./subscriptionDeletionAction";

const { calls } = vi.hoisted(() => ({ calls: [] as unknown[] }));
vi.mock("@tauri-apps/api/core", () => ({
  invoke: async (command: string, args: { request: unknown }) => {
    calls.push([command, args.request]);
    return command === "delete_subscription_command"
      ? { changeId: `deleted-again-${calls.length}` }
      : null;
  },
}));

beforeEach(() => {
  calls.length = 0;
});

const request = {
  kind: "annual" as const,
  recordId: "duplicate",
  expectedRevision: "revision",
};

it("undo restores the latest deletion and redo deletes the same subscription again", async () => {
  const action = subscriptionDeletionAction("person", request, "first-change");
  await action.undo();
  await action.redo();
  await action.undo();

  const deletion = { personId: "person", ...request };
  expect(calls).toEqual([
    [
      "restore_subscription_command",
      { personId: "person", changeId: "first-change" },
    ],
    ["delete_subscription_command", deletion],
    [
      "restore_subscription_command",
      { personId: "person", changeId: "deleted-again-2" },
    ],
  ]);
});

it("names the deleted subscription kind in the undo message", () => {
  expect(subscriptionDeletionAction("person", request, "c").description).toBe(
    "1년 구독 삭제",
  );
  expect(
    subscriptionDeletionAction("person", { ...request, kind: "purchase" }, "c")
      .description,
  ).toBe("1달 구독 삭제");
});
