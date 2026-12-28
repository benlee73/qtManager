import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import {
  SubscriptionDeleteButton,
  SubscriptionDeleteDialog,
} from "./SubscriptionDeleteDialog";
import {
  annualDeleteTarget,
  purchaseDeleteTarget,
  type SubscriptionDeleteTarget,
} from "./subscriptionDeleteTarget";
import type { PersonDetail } from "./phase3";

const annual: PersonDetail["subscriptions"][number] = {
  id: "annual-1",
  revision: "annual-revision",
  startIssue: "2026년 11~12월호",
  lastIssue: "2027년 9~10월호",
  quantity: 2,
  appliedAt: null,
  source: "직접 등록",
  memo: null,
  archived: false,
  periodState: "current",
  paymentStatus: "pending",
  activeDeliveries: [],
};
const purchase: NonNullable<PersonDetail["purchases"]>[number] = {
  id: "purchase-1",
  revision: "purchase-revision",
  issue: "2026년 11~12월호",
  quantity: 1,
  purchasedAt: "2026-11-01T08:23:00+09:00",
  reversed: false,
  activeDeliveries: [],
};

function render(target: SubscriptionDeleteTarget, busy = false) {
  return renderToStaticMarkup(
    <SubscriptionDeleteDialog
      target={target}
      busy={busy}
      onClose={vi.fn()}
      onDelete={vi.fn(async () => true)}
    />,
  );
}

describe("delete targets", () => {
  it("identifies the exact annual and monthly record to delete", () => {
    expect(annualDeleteTarget(annual)).toMatchObject({
      kind: "annual",
      recordId: "annual-1",
      expectedRevision: "annual-revision",
      period: "2026년 11~12월호 ~ 2027년 9~10월호",
      quantity: 2,
    });
    expect(purchaseDeleteTarget(purchase)).toMatchObject({
      kind: "purchase",
      recordId: "purchase-1",
      expectedRevision: "purchase-revision",
      period: "2026년 11~12월호",
      quantity: 1,
    });
  });

  it("does not offer cancelled, reversal, group or unidentified records", () => {
    expect(annualDeleteTarget({ ...annual, revision: undefined })).toBeNull();
    for (const change of [
      { cancelled: true },
      { reversed: true },
      { isGroupDistribution: true },
      { id: undefined },
      { revision: undefined },
    ]) {
      expect(purchaseDeleteTarget({ ...purchase, ...change })).toBeNull();
    }
  });
});

describe("SubscriptionDeleteDialog", () => {
  it("shows what disappears and defaults to returning without deletion", () => {
    const html = render(annualDeleteTarget(annual)!);
    expect(html).toContain("이 구독을 삭제할까요?");
    expect(html).toContain("1년 구독 2권");
    expect(html).toContain("2026년 11~12월호 ~ 2027년 9~10월호");
    expect(html).toContain("⌘/Ctrl+Z");
    expect(html).toContain("백업");
    expect(html).toMatch(/autofocus=""[^>]*>돌아가기/);
    expect(html).toContain('data-testid="confirm-delete-subscription"');
    expect(html).not.toContain("입금 확인");
    expect(html).not.toContain("스프레드시트");
    expect(html).not.toContain("정정하기 전");
  });

  it("blocks deletion and lists the handovers to cancel first", () => {
    const html = render(
      annualDeleteTarget({
        ...annual,
        activeDeliveries: [
          {
            issue: "2026년 11~12월호",
            quantity: 2,
            distributedAt: "2026-11-01T08:23:00+09:00",
          },
        ],
      })!,
    );
    expect(html).toContain("배부를 먼저 취소");
    expect(html).toContain("2026년 11~12월호 · 배부 2권");
    expect(html).toContain("2026-11-01 08:23");
    expect(html).not.toContain('data-testid="confirm-delete-subscription"');
    expect(html).toMatch(/autofocus=""[^>]*>돌아가기/);
  });

  it("warns about the records that disappear or can come back", () => {
    const html = render(
      annualDeleteTarget({
        ...annual,
        paymentStatus: "confirmed",
        source: "스프레드시트",
      })!,
    );
    expect(html).toContain("입금 확인 기록도 함께 사라집니다");
    expect(html).toContain("같은 행을 다시 붙여넣으면");
    expect(
      render(purchaseDeleteTarget({ ...purchase, correctionOf: "before" })!),
    ).toContain("정정하기 전 기록도 함께");
  });

  it("locks every control while saving", () => {
    const html = render(annualDeleteTarget(annual)!, true);
    expect(html.match(/<button[^>]*disabled=""/g)).toHaveLength(3);
  });
});

it("gives each row button a specific accessible name", () => {
  const html = renderToStaticMarkup(
    <SubscriptionDeleteButton
      target={purchaseDeleteTarget(purchase)!}
      busy
      onSelect={vi.fn()}
    />,
  );
  expect(html).toContain('disabled=""');
  expect(html).toContain('data-record-id="purchase-1"');
  expect(html).toContain('aria-label="2026년 11~12월호 1달 구독 1권 삭제"');
});
