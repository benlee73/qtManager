//! 실수로 입력한 구독을 완전히 지우고, 직후 되돌리기로 똑같이 복구한다.
//!
//! 실제로 전달한 책이 남은 구독을 지우면 배부 권수 합계가 틀어지므로 막는다.
//! 복구에 필요한 원본 행은 업무 변경 이력에만 남긴다.
use std::collections::HashSet;

use crate::{
    ApplicationError, Clock, IdGenerator, OperationsRepository, PortError, RuntimeServices,
};
use qt_domain::{
    ChangeLog, Distribution, OneTimePurchase, Person, PersonStatus, Subscription,
    active_distributions,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum SubscriptionDeletionKind {
    Annual,
    Purchase,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteSubscriptionRequest {
    pub person_id: String,
    pub kind: SubscriptionDeletionKind,
    pub record_id: String,
    pub expected_revision: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreSubscriptionRequest {
    pub person_id: String,
    pub change_id: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionDeletion {
    /// 되돌리기가 원본 행을 찾을 때 쓰는 삭제 이력 ID.
    pub change_id: String,
}

/// 한 번의 삭제·복구에서 함께 움직여야 하는 행 묶음.
#[derive(Clone, Debug, Default, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionRecords {
    pub subscriptions: Vec<Subscription>,
    pub distributions: Vec<Distribution>,
    pub purchases: Vec<OneTimePurchase>,
}

pub trait SubscriptionDeletionRepository: OperationsRepository {
    /// 읽은 뒤 행이 바뀌었거나 새 배부가 생겼으면 아무것도 지우지 않고 실패한다.
    fn delete_subscription_records(
        &mut self,
        person: &Person,
        records: &SubscriptionRecords,
        change: &ChangeLog,
    ) -> Result<(), PortError>;
    /// 같은 ID의 행이 이미 있으면 덮어쓰지 않고 실패한다.
    fn restore_subscription_records(
        &mut self,
        person: &Person,
        records: &SubscriptionRecords,
        change: &ChangeLog,
    ) -> Result<(), PortError>;
}

fn reject(message: &str) -> ApplicationError {
    PortError::new(message).into()
}

fn stale() -> ApplicationError {
    reject("다른 변경이 반영되었습니다. 이력을 다시 열어 확인하세요.")
}

fn operator<R: OperationsRepository>(repo: &R) -> Result<String, ApplicationError> {
    repo.current_operator()?
        .filter(|value| !value.trim().is_empty())
        .ok_or(ApplicationError::MissingOperator)
}

fn ensure_not_archived(person: &Person) -> Result<(), ApplicationError> {
    if person.status == PersonStatus::Archived {
        return Err(reject(
            "보관된 신청자의 구독은 변경할 수 없습니다. 보관을 해제한 뒤 다시 시도하세요.",
        ));
    }
    Ok(())
}

/// 정정한 1달 구독은 원본·취소·대체 기록이 이어져 있다. 최신 기록만 지우면
/// 쓰임이 없는 정정 전 기록이 이력에 남으므로 이어진 기록을 모두 고른다.
fn correction_chain(
    purchases: &[OneTimePurchase],
    latest: &OneTimePurchase,
) -> Vec<OneTimePurchase> {
    let mut ids = HashSet::new();
    let mut current = Some(latest);
    while let Some(purchase) = current {
        if !ids.insert(purchase.id.as_str()) {
            break;
        }
        current = purchase
            .correction_of
            .as_ref()
            .and_then(|id| purchases.iter().find(|item| &item.id == id));
    }
    purchases
        .iter()
        .filter(|item| {
            ids.contains(item.id.as_str())
                || item
                    .reversal_of
                    .as_deref()
                    .is_some_and(|id| ids.contains(id))
        })
        .cloned()
        .collect()
}

pub fn delete_subscription<R, C, I>(
    repo: &mut R,
    runtime: &RuntimeServices<C, I>,
    request: DeleteSubscriptionRequest,
) -> Result<SubscriptionDeletion, ApplicationError>
where
    R: SubscriptionDeletionRepository,
    C: Clock,
    I: IdGenerator,
{
    let operator = operator(repo)?;
    let record = repo
        .load_person(&request.person_id)?
        .ok_or(ApplicationError::MissingDeskRecord)?;
    ensure_not_archived(&record.person)?;

    let (records, revision, has_deliveries) = match request.kind {
        SubscriptionDeletionKind::Annual => {
            let subscription = record
                .subscriptions
                .iter()
                .find(|item| item.id == request.record_id)
                .ok_or(ApplicationError::MissingDeskRecord)?;
            let records = SubscriptionRecords {
                subscriptions: vec![subscription.clone()],
                distributions: record
                    .distributions
                    .iter()
                    .filter(|item| item.subscription_id == subscription.id)
                    .cloned()
                    .collect(),
                purchases: Vec::new(),
            };
            (
                records,
                to_json(subscription),
                !active_distributions(&subscription.id, &record.distributions).is_empty(),
            )
        }
        SubscriptionDeletionKind::Purchase => {
            let purchases = repo.list_person_purchases(&request.person_id)?;
            let purchase = purchases
                .iter()
                .find(|item| {
                    item.id == request.record_id
                        && !item.is_group_distribution
                        && item.reversal_of.is_none()
                        && !purchases
                            .iter()
                            .any(|other| other.reversal_of.as_deref() == Some(&item.id))
                })
                .ok_or(ApplicationError::MissingDeskRecord)?;
            let records = SubscriptionRecords {
                purchases: correction_chain(&purchases, purchase),
                ..Default::default()
            };
            (
                records,
                to_json(purchase),
                !purchase.active_deliveries().is_empty(),
            )
        }
    };
    if revision != request.expected_revision {
        return Err(stale());
    }
    if has_deliveries {
        return Err(ApplicationError::SubscriptionHasDeliveries);
    }

    let (action_type, entity_type, summary) = match request.kind {
        SubscriptionDeletionKind::Annual => {
            ("subscription_deleted", "subscription", "1년 구독 삭제")
        }
        SubscriptionDeletionKind::Purchase => {
            ("purchase_deleted", "one_time_purchase", "1달 구독 삭제")
        }
    };
    let change = ChangeLog {
        id: runtime.ids.next_id(),
        occurred_at: runtime.clock.now(),
        operator_name: operator,
        action_type: action_type.into(),
        entity_type: entity_type.into(),
        entity_id: request.record_id,
        summary: summary.into(),
        before_json: Some(to_json(&records)),
        after_json: None,
    };
    repo.delete_subscription_records(&record.person, &records, &change)?;
    Ok(SubscriptionDeletion {
        change_id: change.id,
    })
}

pub fn restore_subscription<R, C, I>(
    repo: &mut R,
    runtime: &RuntimeServices<C, I>,
    request: RestoreSubscriptionRequest,
) -> Result<(), ApplicationError>
where
    R: SubscriptionDeletionRepository,
    C: Clock,
    I: IdGenerator,
{
    let operator = operator(repo)?;
    let person = repo.find_person(&request.person_id)?.ok_or_else(|| {
        reject("신청자가 삭제되어 구독을 되돌릴 수 없습니다. 신청자와 구독을 새로 등록하세요.")
    })?;
    ensure_not_archived(&person)?;
    let deleted = repo
        .list_changes()?
        .into_iter()
        .find(|item| item.id == request.change_id)
        .ok_or(ApplicationError::MissingDeskRecord)?;
    let (action_type, summary) = match deleted.action_type.as_str() {
        "subscription_deleted" => ("subscription_restored", "1년 구독 삭제 되돌리기"),
        "purchase_deleted" => ("purchase_restored", "1달 구독 삭제 되돌리기"),
        _ => return Err(ApplicationError::MissingDeskRecord),
    };
    let records: SubscriptionRecords = deleted
        .before_json
        .as_deref()
        .and_then(|value| serde_json::from_str(value).ok())
        .ok_or(ApplicationError::MissingDeskRecord)?;
    let belongs_to_person = records
        .subscriptions
        .iter()
        .all(|item| item.person_id == person.id)
        && records
            .purchases
            .iter()
            .all(|item| item.person_id.as_deref() == Some(&person.id));
    if !belongs_to_person {
        return Err(ApplicationError::MissingDeskRecord);
    }
    for item in &records.subscriptions {
        item.validate()?;
    }
    for item in &records.distributions {
        item.validate()?;
    }
    for item in &records.purchases {
        item.validate()?;
    }

    let change = ChangeLog {
        id: runtime.ids.next_id(),
        occurred_at: runtime.clock.now(),
        operator_name: operator,
        action_type: action_type.into(),
        entity_type: deleted.entity_type,
        entity_id: deleted.entity_id,
        summary: summary.into(),
        before_json: None,
        after_json: deleted.before_json,
    };
    repo.restore_subscription_records(&person, &records, &change)?;
    Ok(())
}

fn to_json(value: &impl Serialize) -> String {
    serde_json::to_string(value).expect("domain records serialize")
}
