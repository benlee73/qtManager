import { useEffect, useRef, useState } from "react";
import type { SubscriptionDeleteTarget } from "./subscriptionDeleteTarget";

const kindLabels = { annual: "1년 구독", purchase: "1달 구독" } as const;

export function SubscriptionDeleteButton({
  target,
  busy,
  onSelect,
}: {
  target: SubscriptionDeleteTarget;
  busy: boolean;
  onSelect: (target: SubscriptionDeleteTarget) => void;
}) {
  return (
    <button
      type="button"
      className="subscription-delete"
      data-testid="delete-subscription"
      data-record-id={target.recordId}
      aria-label={`${target.period} ${kindLabels[target.kind]} ${target.quantity}권 삭제`}
      title={`${kindLabels[target.kind]} 삭제`}
      disabled={busy}
      onClick={() => onSelect(target)}
    >
      ×
    </button>
  );
}

export function SubscriptionDeleteDialog({
  target,
  busy,
  onClose,
  onDelete,
}: {
  target: SubscriptionDeleteTarget;
  busy: boolean;
  onClose: () => void;
  onDelete: () => Promise<boolean>;
}) {
  const submitting = useRef(false);
  const [saving, setSaving] = useState(false);
  const locked = busy || saving;
  const blocked = target.activeDeliveries.length > 0;
  useEffect(() => {
    const close = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !locked) {
        event.preventDefault();
        event.stopImmediatePropagation();
        onClose();
      }
    };
    window.addEventListener("keydown", close);
    return () => window.removeEventListener("keydown", close);
  }, [locked, onClose]);
  return (
    <div
      className="modal-backdrop"
      role="presentation"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget && !locked) onClose();
      }}
    >
      <section
        role="dialog"
        aria-modal="true"
        aria-labelledby="subscription-delete-title"
        className="dialog subscription-delete-dialog"
        data-testid="subscription-delete-dialog"
      >
        <header className="dialog-heading">
          <h2 id="subscription-delete-title">
            {blocked ? "배부를 먼저 취소하세요" : "이 구독을 삭제할까요?"}
          </h2>
          <button
            type="button"
            aria-label="닫기"
            disabled={locked}
            onClick={onClose}
          >
            ×
          </button>
        </header>
        <p>
          <strong>
            {kindLabels[target.kind]} {target.quantity}권
          </strong>
          <br />
          {target.period}
        </p>
        {blocked ? (
          <>
            <p className="subscription-delete-note">
              실제로 배부한 기록이 남아 있어 삭제할 수 없습니다. 아래 배부
              이력에서 × 버튼으로 배부를 먼저 취소한 뒤 다시 삭제하세요.
            </p>
            <ul className="subscription-delete-list">
              {target.activeDeliveries.map((delivery, index) => (
                <li key={`${delivery.distributedAt}-${index}`}>
                  <span>
                    {`${delivery.issue} · 배부 ${delivery.quantity}권`}
                  </span>
                  <time dateTime={delivery.distributedAt}>
                    {delivery.distributedAt.replace("T", " ").slice(0, 16)}
                  </time>
                </li>
              ))}
            </ul>
          </>
        ) : (
          <ul className="subscription-delete-list subscription-delete-notes">
            <li>
              구독 이력과 입금 관리에서 완전히 사라집니다. 바로 되돌리려면
              ⌘/Ctrl+Z를 누르세요.
            </li>
            {target.paymentConfirmed && (
              <li className="subscription-delete-warning">
                입금 확인된 구독입니다. 입금 확인 기록도 함께 사라집니다.
              </li>
            )}
            {target.corrected && (
              <li>수정한 구독이라 정정하기 전 기록도 함께 삭제합니다.</li>
            )}
            <li>
              삭제하기 전에 만든 XLSX 백업을 가져오면 이 구독이 다시 생깁니다.
            </li>
            {target.fromSpreadsheet && (
              <li>
                스프레드시트에서 같은 행을 다시 붙여넣으면 새 구독으로
                추가됩니다.
              </li>
            )}
          </ul>
        )}
        <div className="confirm-actions">
          <button
            type="button"
            autoFocus
            className="secondary-button"
            disabled={locked}
            onClick={onClose}
          >
            돌아가기
          </button>
          {!blocked && (
            <button
              type="button"
              className="danger-button"
              data-testid="confirm-delete-subscription"
              disabled={locked}
              onClick={async () => {
                if (submitting.current || locked) return;
                submitting.current = true;
                setSaving(true);
                try {
                  if (await onDelete()) onClose();
                } finally {
                  submitting.current = false;
                  setSaving(false);
                }
              }}
            >
              삭제
            </button>
          )}
        </div>
      </section>
    </div>
  );
}
