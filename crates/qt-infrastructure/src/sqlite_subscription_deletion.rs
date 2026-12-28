use crate::SqliteCoreRepository;
use crate::sqlite_core_repository::{
    distribution_from_row, person_from_row, subscription_from_row, upsert_change,
    upsert_distribution, upsert_subscription,
};
use crate::sqlite_distribution_desk::{purchase_from_row, upsert_purchase};
use qt_application::{PortError, SubscriptionDeletionRepository, SubscriptionRecords};
use qt_domain::{ChangeLog, Distribution, Person};
use rusqlite::{OptionalExtension, Transaction};

impl SubscriptionDeletionRepository for SqliteCoreRepository {
    fn delete_subscription_records(
        &mut self,
        person: &Person,
        records: &SubscriptionRecords,
        change: &ChangeLog,
    ) -> Result<(), PortError> {
        let tx = begin(self, person, change)?;
        ensure_unchanged(&tx, records)?;
        for item in &records.distributions {
            delete_row(&tx, "DELETE FROM distributions WHERE id = ?1", &item.id)?;
        }
        for item in &records.subscriptions {
            delete_row(&tx, "DELETE FROM subscriptions WHERE id = ?1", &item.id)?;
        }
        for item in &records.purchases {
            delete_row(
                &tx,
                "DELETE FROM one_time_purchases WHERE id = ?1",
                &item.id,
            )?;
        }
        upsert_change(&tx, change)?;
        tx.commit().map_err(error)
    }

    fn restore_subscription_records(
        &mut self,
        person: &Person,
        records: &SubscriptionRecords,
        change: &ChangeLog,
    ) -> Result<(), PortError> {
        let tx = begin(self, person, change)?;
        ensure_absent(&tx, records)?;
        for item in &records.subscriptions {
            upsert_subscription(&tx, item)?;
        }
        for item in &records.distributions {
            upsert_distribution(&tx, item)?;
        }
        // 조회는 최신 행부터 돌려주므로 거꾸로 넣어 원래 저장 순서를 되살린다.
        for item in records.purchases.iter().rev() {
            upsert_purchase(&tx, item)?;
        }
        upsert_change(&tx, change)?;
        tx.commit().map_err(error)
    }
}

fn begin<'a>(
    repo: &'a mut SqliteCoreRepository,
    person: &Person,
    change: &ChangeLog,
) -> Result<Transaction<'a>, PortError> {
    change
        .validate()
        .map_err(|value| PortError::new(value.to_string()))?;
    let tx = repo.connection.transaction().map_err(error)?;
    // 원본과 취소·정정 행이 서로를 참조하므로 외래 키는 커밋할 때 한 번에 확인한다.
    tx.pragma_update(None, "defer_foreign_keys", "ON")
        .map_err(error)?;
    let current = tx
        .query_row(
            "SELECT id, name, cohort, phone, normalized_phone, status, person_note,
                    created_at, updated_at, is_group, cohort_not_applicable
             FROM people WHERE id = ?1",
            [&person.id],
            person_from_row,
        )
        .optional()
        .map_err(error)?;
    if current.as_ref() != Some(person) {
        return Err(stale());
    }
    Ok(tx)
}

fn ensure_unchanged(tx: &Transaction<'_>, records: &SubscriptionRecords) -> Result<(), PortError> {
    for expected in &records.subscriptions {
        let current = tx
            .query_row(
                "SELECT id, person_id, start_issue_year, start_issue_month, issue_count, quantity,
                        applied_at, source, source_reference, memo, created_at, updated_at,
                        archived_at, payment_status
                 FROM subscriptions WHERE id = ?1",
                [&expected.id],
                subscription_from_row,
            )
            .optional()
            .map_err(error)?;
        let mut distributions = records
            .distributions
            .iter()
            .filter(|item| item.subscription_id == expected.id)
            .collect::<Vec<_>>();
        distributions.sort_by(|left, right| left.id.cmp(&right.id));
        let stored = stored_distributions(tx, &expected.id)?;
        if current.as_ref() != Some(expected) || !stored.iter().eq(distributions) {
            return Err(stale());
        }
    }
    for expected in &records.purchases {
        let current = tx
            .query_row(
                "SELECT id, person_id, buyer_name, issue_year, issue_month, quantity, purchased_at,
                        note, reversal_of, created_at, updated_at, payment_status,
                        is_group_distribution, correction_of, delivery_records
                 FROM one_time_purchases WHERE id = ?1",
                [&expected.id],
                purchase_from_row,
            )
            .optional()
            .map_err(error)?;
        if current.as_ref() != Some(expected) {
            return Err(stale());
        }
        // 읽은 뒤 새로 생긴 취소·정정 기록을 고아로 남기지 않는다.
        let mut statement = tx
            .prepare(
                "SELECT id FROM one_time_purchases WHERE reversal_of = ?1 OR correction_of = ?1",
            )
            .map_err(error)?;
        let linked = statement
            .query_map([&expected.id], |row| row.get::<_, String>(0))
            .map_err(error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(error)?;
        if linked
            .iter()
            .any(|id| !records.purchases.iter().any(|item| &item.id == id))
        {
            return Err(stale());
        }
    }
    Ok(())
}

fn stored_distributions(
    tx: &Transaction<'_>,
    subscription_id: &str,
) -> Result<Vec<Distribution>, PortError> {
    let mut statement = tx
        .prepare(
            "SELECT id, subscription_id, issue_year, issue_month, quantity, distributed_at, note,
                    reversal_of, created_at, updated_at
             FROM distributions WHERE subscription_id = ?1 ORDER BY id",
        )
        .map_err(error)?;
    statement
        .query_map([subscription_id], distribution_from_row)
        .map_err(error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(error)
}

fn ensure_absent(tx: &Transaction<'_>, records: &SubscriptionRecords) -> Result<(), PortError> {
    let queries = [
        (
            "SELECT EXISTS(SELECT 1 FROM subscriptions WHERE id = ?1)",
            records
                .subscriptions
                .iter()
                .map(|item| &item.id)
                .collect::<Vec<_>>(),
        ),
        (
            "SELECT EXISTS(SELECT 1 FROM distributions WHERE id = ?1)",
            records.distributions.iter().map(|item| &item.id).collect(),
        ),
        (
            "SELECT EXISTS(SELECT 1 FROM one_time_purchases WHERE id = ?1)",
            records.purchases.iter().map(|item| &item.id).collect(),
        ),
    ];
    for (query, ids) in queries {
        for id in ids {
            let exists: bool = tx.query_row(query, [id], |row| row.get(0)).map_err(error)?;
            if exists {
                return Err(PortError::new(
                    "이미 되돌린 구독입니다. 구독 이력을 확인하세요.",
                ));
            }
        }
    }
    Ok(())
}

fn delete_row(tx: &Transaction<'_>, query: &str, id: &str) -> Result<(), PortError> {
    if tx.execute(query, [id]).map_err(error)? != 1 {
        return Err(stale());
    }
    Ok(())
}

fn stale() -> PortError {
    PortError::new("다른 변경이 반영되었습니다. 이력을 다시 열어 확인하세요.")
}

fn error(value: rusqlite::Error) -> PortError {
    PortError::new(format!("구독 삭제 저장 오류: {value}"))
}
