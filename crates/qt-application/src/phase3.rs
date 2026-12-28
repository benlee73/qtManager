use qt_domain::{
    ChangeLog, CheckItem, Distribution, Issue, Memo, MemoStatus, OneTimePurchase, Person,
    PersonStatus, Subscription, SubscriptionSource, SubscriptionStatus, active_distributions,
    format_phone, normalize_phone,
};
use serde::{Deserialize, Serialize};

use crate::{ApplicationError, Clock, IdGenerator, PortError, RuntimeServices};

#[derive(Clone, Debug)]
pub struct ManagedPersonRecord {
    pub person: Person,
    pub subscriptions: Vec<Subscription>,
    pub distributions: Vec<Distribution>,
}

pub trait PeopleManagementRepository {
    fn migrate(&mut self) -> Result<(), PortError>;
    fn current_operator(&self) -> Result<Option<String>, PortError>;
    fn list_people(
        &self,
        query: &str,
        include_archived: bool,
    ) -> Result<Vec<ManagedPersonRecord>, PortError>;
    fn load_person(&self, id: &str) -> Result<Option<ManagedPersonRecord>, PortError>;
    fn person_has_history(&self, id: &str) -> Result<bool, PortError>;
    fn delete_person(&mut self, id: &str, change: &ChangeLog) -> Result<(), PortError>;
    fn list_person_check_items(&self, _person_id: &str) -> Result<Vec<CheckItem>, PortError> {
        Ok(Vec::new())
    }
    fn list_person_memos(&self, _person_id: &str) -> Result<Vec<Memo>, PortError> {
        Ok(Vec::new())
    }
    fn list_person_purchases(&self, _person_id: &str) -> Result<Vec<OneTimePurchase>, PortError> {
        Ok(Vec::new())
    }
    fn duplicate_candidates(
        &self,
        name: &str,
        cohort: Option<&str>,
        normalized_phone: Option<&str>,
        excluding_id: Option<&str>,
    ) -> Result<Vec<Person>, PortError>;
    fn save_person_with_subscription(
        &mut self,
        person: &Person,
        subscription: &Subscription,
        changes: &[ChangeLog],
    ) -> Result<(), PortError>;
    fn update_person(&mut self, person: &Person, change: &ChangeLog) -> Result<(), PortError>;
    fn save_subscription(
        &mut self,
        subscription: &Subscription,
        change: &ChangeLog,
    ) -> Result<(), PortError>;
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeopleManagement {
    pub people: Vec<PersonSummary>,
    pub draft_count: u32,
    pub archived_count: u32,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonSummary {
    pub is_group: bool,
    pub cohort_not_applicable: bool,
    pub id: String,
    pub name: String,
    pub cohort: Option<String>,
    pub phone: Option<String>,
    pub status: String,
    pub person_note: Option<String>,
    pub subscription_count: u32,
    pub latest_last_issue: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonDetail {
    pub is_group: bool,
    pub cohort_not_applicable: bool,
    pub id: String,
    pub name: String,
    pub cohort: Option<String>,
    pub phone: Option<String>,
    pub status: String,
    pub person_note: Option<String>,
    pub subscriptions: Vec<SubscriptionView>,
    pub distributions: Vec<DistributionView>,
    pub purchases: Vec<PurchaseView>,
    #[serde(skip_serializing)]
    pub check_items: Vec<LinkedCheckItemView>,
    pub memos: Vec<LinkedMemoView>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SubscriptionPeriodState {
    Current,
    Scheduled,
    Past,
    Archived,
}

/// 구독을 삭제하기 전에 먼저 취소해야 하는 실제 배부.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveDeliveryView {
    pub issue: String,
    pub quantity: u32,
    pub distributed_at: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionView {
    pub active_deliveries: Vec<ActiveDeliveryView>,
    pub delivery_warnings: Vec<String>,
    pub revision: String,
    pub payment_status: Option<qt_domain::PaymentStatus>,
    pub id: String,
    pub start_issue: String,
    pub last_issue: String,
    pub quantity: u32,
    pub applied_at: Option<String>,
    pub source: String,
    pub memo: Option<String>,
    pub archived: bool,
    pub period_state: SubscriptionPeriodState,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkedCheckItemView {
    pub id: String,
    pub summary: String,
    pub status: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkedMemoView {
    pub id: String,
    pub content: String,
    pub status: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DistributionView {
    pub purchase_id: Option<String>,
    pub id: String,
    pub cancelled: bool,
    pub issue: String,
    pub quantity: u32,
    pub distributed_at: String,
    pub reversed: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseView {
    pub active_deliveries: Vec<ActiveDeliveryView>,
    pub id: String,
    pub revision: String,
    pub correction_of: Option<String>,
    pub cancelled: bool,
    pub note: Option<String>,
    pub payment_status: Option<qt_domain::PaymentStatus>,
    pub is_group_distribution: bool,
    pub issue: String,
    pub quantity: u32,
    pub purchased_at: String,
    pub reversed: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateCandidate {
    pub id: String,
    pub name: String,
    pub cohort: Option<String>,
    pub phone: Option<String>,
    pub status: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegisterPersonRequest {
    #[serde(default)]
    pub cohort_not_applicable: bool,
    pub name: String,
    pub cohort: Option<String>,
    pub phone: Option<String>,
    pub person_note: Option<String>,
    pub issue_year: i32,
    pub issue_month: u8,
    pub quantity: u32,
    pub applied_at: Option<String>,
    pub memo: Option<String>,
    pub confirm_duplicate: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdatePersonRequest {
    #[serde(default)]
    pub cohort_not_applicable: bool,
    pub person_id: String,
    pub name: String,
    pub cohort: Option<String>,
    pub phone: Option<String>,
    pub person_note: Option<String>,
    pub confirm_duplicate: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenewSubscriptionRequest {
    pub person_id: String,
    pub issue_year: i32,
    pub issue_month: u8,
    pub quantity: u32,
    pub applied_at: Option<String>,
    pub memo: Option<String>,
    pub confirm_overlap: bool,
}

pub fn issue_containing_date(today: &str) -> Result<Issue, ApplicationError> {
    let (year, month) = parse_current_date(today).ok_or(ApplicationError::InvalidCurrentDate)?;
    Issue::new(year, if month % 2 == 0 { month - 1 } else { month })
        .map_err(|_| ApplicationError::InvalidCurrentDate)
}

fn parse_current_date(today: &str) -> Option<(i32, u8)> {
    let bytes = today.as_bytes();
    if bytes.len() != 10
        || bytes.get(4) != Some(&b'-')
        || bytes.get(7) != Some(&b'-')
        || ![&bytes[0..4], &bytes[5..7], &bytes[8..10]]
            .into_iter()
            .flatten()
            .all(u8::is_ascii_digit)
    {
        return None;
    }
    let year = today.get(0..4)?.parse().ok()?;
    let month = today.get(5..7)?.parse::<u8>().ok()?;
    let day = today.get(8..10)?.parse::<u8>().ok()?;
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        _ => return None,
    };
    (1..=days_in_month).contains(&day).then_some((year, month))
}

pub fn load_people_management<R: PeopleManagementRepository>(
    repository: &mut R,
    query: &str,
    include_archived: bool,
) -> Result<PeopleManagement, ApplicationError> {
    repository.migrate()?;
    let records = repository.list_people(query, include_archived)?;
    let mut draft_count = 0;
    let mut archived_count = 0;
    let mut summaries = Vec::with_capacity(records.len());
    for record in records {
        let person = record.person;
        let display_status = management_person_status(&person).to_owned();
        if needs_profile_completion(&person) {
            draft_count += 1;
        }
        if person.status == PersonStatus::Archived {
            archived_count += 1;
        }
        let latest_last_issue = record
            .subscriptions
            .iter()
            .filter(|item| item.archived_at.is_none())
            .filter_map(|item| item.last_issue().ok())
            .max()
            .map(|issue| issue.display_name());
        summaries.push(PersonSummary {
            is_group: person.is_group,
            cohort_not_applicable: person.cohort_not_applicable,
            id: person.id,
            name: person.name,
            cohort: person.cohort,
            phone: person.phone,
            status: display_status,
            person_note: person.person_note,
            subscription_count: record
                .subscriptions
                .iter()
                .filter(|item| item.archived_at.is_none())
                .count() as u32,
            latest_last_issue,
        });
    }
    Ok(PeopleManagement {
        people: summaries,
        draft_count,
        archived_count,
    })
}

pub fn load_person_detail<R: PeopleManagementRepository>(
    repository: &mut R,
    person_id: &str,
    reference_issue: Issue,
) -> Result<PersonDetail, ApplicationError> {
    repository.migrate()?;
    let record = repository
        .load_person(person_id)?
        .ok_or(ApplicationError::MissingDeskRecord)?;
    let display_status = management_person_status(&record.person).to_owned();
    let mut subscriptions = record
        .subscriptions
        .iter()
        .map(|item| {
            let (issue, mut view) = subscription_view(item, reference_issue)?;
            view.delivery_warnings =
                crate::operations::subscription_delivery_conflicts(item, &record.distributions)?;
            view.active_deliveries = active_distributions(&item.id, &record.distributions)
                .into_iter()
                .map(|delivery| ActiveDeliveryView {
                    issue: delivery.issue.display_name(),
                    quantity: delivery.quantity,
                    distributed_at: delivery.distributed_at.clone(),
                })
                .collect();
            Ok::<_, ApplicationError>((issue, view))
        })
        .collect::<Result<Vec<_>, _>>()?;
    subscriptions.sort_by(|(left_issue, left), (right_issue, right)| {
        subscription_period_state_rank(left.period_state)
            .cmp(&subscription_period_state_rank(right.period_state))
            .then_with(|| right_issue.cmp(left_issue))
    });
    let subscriptions = subscriptions.into_iter().map(|(_, item)| item).collect();
    // Imported 2026 records often share the same 처리 시각. Sort by the QT
    // issue first so the history remains chronological even when timestamps
    // cannot distinguish the original handout order.
    let mut distributions = record.distributions.iter().collect::<Vec<_>>();
    distributions.sort_by(|left, right| {
        right
            .issue
            .cmp(&left.issue)
            .then_with(|| right.distributed_at.cmp(&left.distributed_at))
            .then_with(|| right.updated_at.cmp(&left.updated_at))
            .then_with(|| right.id.cmp(&left.id))
    });
    let cancelled_distributions: std::collections::HashSet<_> = record
        .distributions
        .iter()
        .filter_map(|d| d.reversal_of.as_ref())
        .collect();
    let mut distributions = distributions
        .into_iter()
        .map(|item| {
            (
                item.issue,
                DistributionView {
                    purchase_id: None,
                    id: item.id.clone(),
                    cancelled: cancelled_distributions.contains(&item.id),
                    issue: item.issue.display_name(),
                    quantity: item.quantity,
                    distributed_at: item.distributed_at.clone(),
                    reversed: item.reversal_of.is_some(),
                },
            )
        })
        .collect::<Vec<_>>();
    let mut purchases = repository.list_person_purchases(person_id)?;
    purchases.sort_by(|left, right| {
        right
            .issue
            .cmp(&left.issue)
            .then_with(|| right.purchased_at.cmp(&left.purchased_at))
            .then_with(|| right.updated_at.cmp(&left.updated_at))
            .then_with(|| right.id.cmp(&left.id))
    });
    let cancelled: std::collections::HashSet<_> = purchases
        .iter()
        .filter_map(|p| p.reversal_of.clone())
        .collect();
    for purchase in purchases.iter().filter(|p| {
        !p.is_group_distribution && p.reversal_of.is_none() && !cancelled.contains(&p.id)
    }) {
        let records = purchase.deliveries();
        for d in &records {
            distributions.push((
                d.issue,
                DistributionView {
                    purchase_id: Some(purchase.id.clone()),
                    id: d.id.clone(),
                    issue: d.issue.display_name(),
                    quantity: d.quantity,
                    distributed_at: d.distributed_at.clone(),
                    reversed: d.reversal_of.is_some(),
                    cancelled: records
                        .iter()
                        .any(|r| r.reversal_of.as_deref() == Some(&d.id)),
                },
            ));
        }
    }
    distributions.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then(b.1.distributed_at.cmp(&a.1.distributed_at))
            .then(b.1.id.cmp(&a.1.id))
    });
    let distributions = distributions.into_iter().map(|(_, d)| d).collect();
    let purchases = purchases
        .into_iter()
        .map(|item| PurchaseView {
            active_deliveries: if cancelled.contains(&item.id) {
                Vec::new()
            } else {
                item.active_deliveries()
                    .into_iter()
                    .map(|delivery| ActiveDeliveryView {
                        issue: delivery.issue.display_name(),
                        quantity: delivery.quantity,
                        distributed_at: delivery.distributed_at,
                    })
                    .collect()
            },
            revision: serde_json::to_string(&item).expect("purchase serializes"),
            cancelled: cancelled.contains(&item.id),
            id: item.id,
            correction_of: item.correction_of,
            note: item.note,
            payment_status: item.payment_status,
            is_group_distribution: item.is_group_distribution,
            issue: item.issue.display_name(),
            quantity: item.quantity,
            purchased_at: item.purchased_at,
            reversed: item.reversal_of.is_some(),
        })
        .collect::<Vec<_>>();
    let check_items = Vec::new();
    let memos = repository
        .list_person_memos(person_id)?
        .into_iter()
        .filter(|memo| memo.status == MemoStatus::Active)
        .map(|memo| LinkedMemoView {
            id: memo.id,
            content: memo.content,
            status: "활성".into(),
            updated_at: memo.updated_at,
        })
        .collect();
    Ok(PersonDetail {
        is_group: record.person.is_group,
        cohort_not_applicable: record.person.cohort_not_applicable,
        id: record.person.id,
        name: record.person.name,
        cohort: record.person.cohort,
        phone: record.person.phone,
        status: display_status,
        person_note: record.person.person_note,
        subscriptions,
        distributions,
        purchases,
        check_items,
        memos,
    })
}

fn subscription_view(
    subscription: &Subscription,
    reference_issue: Issue,
) -> Result<(Issue, SubscriptionView), ApplicationError> {
    let period_state = subscription_period_state(subscription, reference_issue)?;
    Ok((
        subscription.start_issue,
        SubscriptionView {
            active_deliveries: Vec::new(),
            delivery_warnings: Vec::new(),
            revision: serde_json::to_string(subscription).expect("subscription serializes"),
            payment_status: subscription.payment_status,
            id: subscription.id.clone(),
            start_issue: subscription.start_issue.display_name(),
            last_issue: subscription.last_issue()?.display_name(),
            quantity: subscription.quantity,
            applied_at: subscription.applied_at.clone(),
            source: source_label(subscription.source).into(),
            memo: subscription.memo.clone(),
            archived: subscription.archived_at.is_some(),
            period_state,
        },
    ))
}

fn subscription_period_state(
    subscription: &Subscription,
    reference_issue: Issue,
) -> Result<SubscriptionPeriodState, ApplicationError> {
    if subscription.archived_at.is_some() {
        return Ok(SubscriptionPeriodState::Archived);
    }
    Ok(match subscription.assess(reference_issue, false)?.status {
        SubscriptionStatus::Active => SubscriptionPeriodState::Current,
        SubscriptionStatus::Scheduled => SubscriptionPeriodState::Scheduled,
        SubscriptionStatus::Expired | SubscriptionStatus::NeedsReview => {
            SubscriptionPeriodState::Past
        }
    })
}

fn subscription_period_state_rank(state: SubscriptionPeriodState) -> u8 {
    match state {
        SubscriptionPeriodState::Current => 0,
        SubscriptionPeriodState::Scheduled => 1,
        SubscriptionPeriodState::Past => 2,
        SubscriptionPeriodState::Archived => 3,
    }
}

pub fn preview_duplicates<R: PeopleManagementRepository>(
    repository: &mut R,
    name: &str,
    cohort: Option<&str>,
    phone: Option<&str>,
    excluding_id: Option<&str>,
) -> Result<Vec<DuplicateCandidate>, ApplicationError> {
    repository.migrate()?;
    let normalized = phone.map(normalize_phone).filter(|item| !item.is_empty());
    Ok(repository
        .duplicate_candidates(
            name.trim(),
            clean(cohort),
            normalized.as_deref(),
            excluding_id,
        )?
        .into_iter()
        .map(|person| DuplicateCandidate {
            id: person.id,
            name: person.name,
            cohort: person.cohort,
            phone: person.phone,
            status: person_status(person.status).into(),
        })
        .collect())
}

pub fn register_person<R, C, I>(
    repository: &mut R,
    runtime: &RuntimeServices<C, I>,
    request: RegisterPersonRequest,
) -> Result<String, ApplicationError>
where
    R: PeopleManagementRepository,
    C: Clock,
    I: IdGenerator,
{
    repository.migrate()?;
    let operator = operator(repository)?;
    let now = runtime.clock.now();
    let phone = clean_phone(request.phone)?;
    let normalized_phone = phone.as_deref().map(normalize_phone);
    let duplicates = repository.duplicate_candidates(
        request.name.trim(),
        clean(request.cohort.as_deref()),
        normalized_phone.as_deref(),
        None,
    )?;
    if !duplicates.is_empty() && !request.confirm_duplicate {
        return Err(ApplicationError::DuplicatePersonConfirmationRequired);
    }
    let person = Person {
        cohort_not_applicable: request.cohort_not_applicable,
        is_group: false,
        id: runtime.ids.next_id(),
        name: request.name.trim().into(),
        cohort: clean_owned(request.cohort),
        phone,
        normalized_phone,
        status: PersonStatus::Active,
        person_note: clean_owned(request.person_note),
        created_at: now.clone(),
        updated_at: now.clone(),
    };
    person.validate()?;
    let subscription = annual_subscription(NewSubscription {
        id: runtime.ids.next_id(),
        person_id: person.id.clone(),
        start_issue: Issue::new(request.issue_year, request.issue_month)?,
        quantity: request.quantity,
        applied_at: clean_owned(request.applied_at),
        source: SubscriptionSource::Manual,
        memo: clean_owned(request.memo),
        now: &now,
    })?;
    let changes = vec![
        change(
            runtime.ids.next_id(),
            &now,
            &operator,
            "person_created",
            "person",
            &person.id,
            "QT 신청자 정식 등록",
        ),
        change(
            runtime.ids.next_id(),
            &now,
            &operator,
            "subscription_created",
            "subscription",
            &subscription.id,
            "연간 구독 생성",
        ),
    ];
    repository.save_person_with_subscription(&person, &subscription, &changes)?;
    Ok(person.id)
}

pub fn update_person<R, C, I>(
    repository: &mut R,
    runtime: &RuntimeServices<C, I>,
    request: UpdatePersonRequest,
) -> Result<(), ApplicationError>
where
    R: PeopleManagementRepository,
    C: Clock,
    I: IdGenerator,
{
    repository.migrate()?;
    let operator = operator(repository)?;
    let mut person = repository
        .load_person(&request.person_id)?
        .ok_or(ApplicationError::MissingDeskRecord)?
        .person;
    let phone = clean_phone(request.phone)?;
    let normalized_phone = phone.as_deref().map(normalize_phone);
    let duplicates = repository.duplicate_candidates(
        request.name.trim(),
        clean(request.cohort.as_deref()),
        normalized_phone.as_deref(),
        Some(&person.id),
    )?;
    if !duplicates.is_empty() && !request.confirm_duplicate {
        return Err(ApplicationError::DuplicatePersonConfirmationRequired);
    }
    let before = format!("status={}", person_status(person.status));
    person.name = request.name.trim().into();
    person.cohort_not_applicable = request.cohort_not_applicable;
    person.cohort = if request.cohort_not_applicable {
        None
    } else {
        clean_owned(request.cohort)
    };
    person.phone = phone;
    person.normalized_phone = normalized_phone;
    person.person_note = clean_owned(request.person_note);
    person.status = PersonStatus::Active;
    person.updated_at = runtime.clock.now();
    person.validate()?;
    let change = ChangeLog {
        before_json: Some(before),
        ..change(
            runtime.ids.next_id(),
            &person.updated_at,
            &operator,
            "person_updated",
            "person",
            &person.id,
            "QT 신청자 정보 수정",
        )
    };
    repository.update_person(&person, &change)?;
    Ok(())
}

pub fn set_person_archived<R, C, I>(
    repository: &mut R,
    runtime: &RuntimeServices<C, I>,
    person_id: &str,
    archived: bool,
) -> Result<(), ApplicationError>
where
    R: PeopleManagementRepository,
    C: Clock,
    I: IdGenerator,
{
    repository.migrate()?;
    let operator = operator(repository)?;
    let mut person = repository
        .load_person(person_id)?
        .ok_or(ApplicationError::MissingDeskRecord)?
        .person;
    person.status = if archived {
        PersonStatus::Archived
    } else {
        PersonStatus::Active
    };
    person.updated_at = runtime.clock.now();
    let change = change(
        runtime.ids.next_id(),
        &person.updated_at,
        &operator,
        if archived {
            "person_archived"
        } else {
            "person_restored"
        },
        "person",
        &person.id,
        if archived {
            "QT 신청자 보관"
        } else {
            "QT 신청자 복원"
        },
    );
    repository.update_person(&person, &change)?;
    Ok(())
}

/// Permanently removes only an applicant that has no operational history.
/// Historical applicants must be archived so subscriptions and distributions remain auditable.
pub fn delete_person<R, C, I>(
    repository: &mut R,
    runtime: &RuntimeServices<C, I>,
    person_id: &str,
) -> Result<(), ApplicationError>
where
    R: PeopleManagementRepository,
    C: Clock,
    I: IdGenerator,
{
    repository.migrate()?;
    let operator = operator(repository)?;
    repository
        .load_person(person_id)?
        .ok_or(ApplicationError::MissingDeskRecord)?;
    if repository.person_has_history(person_id)? {
        return Err(ApplicationError::PersonHasHistory);
    }
    let now = runtime.clock.now();
    let change = change(
        runtime.ids.next_id(),
        &now,
        &operator,
        "person_deleted",
        "person",
        person_id,
        "QT 신청자 영구 삭제",
    );
    repository.delete_person(person_id, &change)?;
    Ok(())
}

pub fn renew_subscription<R, C, I>(
    repository: &mut R,
    runtime: &RuntimeServices<C, I>,
    request: RenewSubscriptionRequest,
) -> Result<(), ApplicationError>
where
    R: PeopleManagementRepository,
    C: Clock,
    I: IdGenerator,
{
    repository.migrate()?;
    let operator = operator(repository)?;
    let record = repository
        .load_person(&request.person_id)?
        .ok_or(ApplicationError::MissingDeskRecord)?;
    let now = runtime.clock.now();
    let subscription = annual_subscription(NewSubscription {
        id: runtime.ids.next_id(),
        person_id: record.person.id,
        start_issue: Issue::new(request.issue_year, request.issue_month)?,
        quantity: request.quantity,
        applied_at: clean_owned(request.applied_at),
        source: SubscriptionSource::Manual,
        memo: clean_owned(request.memo),
        now: &now,
    })?;
    let overlap = record
        .subscriptions
        .iter()
        .filter(|item| item.archived_at.is_none())
        .any(|item| item.overlaps(&subscription).unwrap_or(true));
    if overlap && !request.confirm_overlap {
        return Err(ApplicationError::OverlappingSubscriptionConfirmationRequired);
    }
    let change = change(
        runtime.ids.next_id(),
        &now,
        &operator,
        "subscription_renewed",
        "subscription",
        &subscription.id,
        "연간 구독 갱신",
    );
    repository.save_subscription(&subscription, &change)?;
    Ok(())
}

struct NewSubscription<'a> {
    id: String,
    person_id: String,
    start_issue: Issue,
    quantity: u32,
    applied_at: Option<String>,
    source: SubscriptionSource,
    memo: Option<String>,
    now: &'a str,
}

fn annual_subscription(input: NewSubscription<'_>) -> Result<Subscription, ApplicationError> {
    let subscription = Subscription {
        payment_status: Some(qt_domain::PaymentStatus::Pending),
        id: input.id,
        person_id: input.person_id,
        start_issue: input.start_issue,
        issue_count: 6,
        quantity: input.quantity,
        applied_at: input.applied_at,
        source: input.source,
        source_reference: None,
        memo: input.memo,
        created_at: input.now.into(),
        updated_at: input.now.into(),
        archived_at: None,
    };
    subscription.validate()?;
    Ok(subscription)
}

fn operator<R: PeopleManagementRepository>(repository: &R) -> Result<String, ApplicationError> {
    repository
        .current_operator()?
        .filter(|item| !item.trim().is_empty())
        .ok_or(ApplicationError::MissingOperator)
}

fn change(
    id: String,
    now: &str,
    operator: &str,
    action_type: &str,
    entity_type: &str,
    entity_id: &str,
    summary: &str,
) -> ChangeLog {
    ChangeLog {
        id,
        occurred_at: now.into(),
        operator_name: operator.into(),
        action_type: action_type.into(),
        entity_type: entity_type.into(),
        entity_id: entity_id.into(),
        summary: summary.into(),
        before_json: None,
        after_json: None,
    }
}

fn clean(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|item| !item.is_empty())
}

fn clean_owned(value: Option<String>) -> Option<String> {
    value
        .map(|item| item.trim().to_owned())
        .filter(|item| !item.is_empty())
}

fn clean_phone(value: Option<String>) -> Result<Option<String>, ApplicationError> {
    Ok(format_phone(value.as_deref().unwrap_or_default())?)
}

fn person_status(status: PersonStatus) -> &'static str {
    match status {
        PersonStatus::Active => "정식 등록",
        PersonStatus::Draft => "정보 보완 필요",
        PersonStatus::Archived => "보관됨",
    }
}

fn needs_profile_completion(person: &Person) -> bool {
    person.needs_profile_completion()
}

fn management_person_status(person: &Person) -> &'static str {
    if needs_profile_completion(person) {
        "정보 보완 필요"
    } else if person.status == PersonStatus::Archived {
        "보관됨"
    } else {
        "정식 등록"
    }
}

fn source_label(source: SubscriptionSource) -> &'static str {
    match source {
        SubscriptionSource::GoogleForm => "스프레드시트",
        SubscriptionSource::OnSite => "현장 신청",
        SubscriptionSource::LegacyXlsx => "기존 XLSX",
        SubscriptionSource::Manual => "직접 등록",
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use qt_domain::{CheckItem, CheckItemStatus, OneTimePurchase};

    #[derive(Default)]
    struct MemoryRepository {
        operator: Option<String>,
        records: Vec<ManagedPersonRecord>,
        check_items: Vec<CheckItem>,
        purchases: Vec<OneTimePurchase>,
        changes: Vec<ChangeLog>,
    }

    impl PeopleManagementRepository for MemoryRepository {
        fn migrate(&mut self) -> Result<(), PortError> {
            Ok(())
        }
        fn current_operator(&self) -> Result<Option<String>, PortError> {
            Ok(self.operator.clone())
        }
        fn list_people(
            &self,
            _: &str,
            include_archived: bool,
        ) -> Result<Vec<ManagedPersonRecord>, PortError> {
            Ok(self
                .records
                .iter()
                .filter(|item| include_archived || item.person.status != PersonStatus::Archived)
                .cloned()
                .collect())
        }
        fn load_person(&self, id: &str) -> Result<Option<ManagedPersonRecord>, PortError> {
            Ok(self
                .records
                .iter()
                .find(|item| item.person.id == id)
                .cloned())
        }
        fn person_has_history(&self, id: &str) -> Result<bool, PortError> {
            Ok(self
                .records
                .iter()
                .find(|item| item.person.id == id)
                .map(|item| {
                    !item.subscriptions.is_empty()
                        || !item.distributions.is_empty()
                        || self
                            .purchases
                            .iter()
                            .any(|purchase| purchase.person_id.as_deref() == Some(id))
                        || self
                            .check_items
                            .iter()
                            .any(|check| check.person_id.as_deref() == Some(id))
                })
                .unwrap_or(false))
        }
        fn delete_person(&mut self, id: &str, change: &ChangeLog) -> Result<(), PortError> {
            self.records.retain(|item| item.person.id != id);
            self.changes.push(change.clone());
            Ok(())
        }
        fn list_person_check_items(&self, person_id: &str) -> Result<Vec<CheckItem>, PortError> {
            Ok(self
                .check_items
                .iter()
                .filter(|item| {
                    item.person_id.as_deref() == Some(person_id)
                        && item.status != CheckItemStatus::Archived
                })
                .cloned()
                .collect())
        }
        fn list_person_purchases(
            &self,
            person_id: &str,
        ) -> Result<Vec<OneTimePurchase>, PortError> {
            Ok(self
                .purchases
                .iter()
                .filter(|purchase| purchase.person_id.as_deref() == Some(person_id))
                .cloned()
                .collect())
        }
        fn duplicate_candidates(
            &self,
            name: &str,
            cohort: Option<&str>,
            phone: Option<&str>,
            excluding: Option<&str>,
        ) -> Result<Vec<Person>, PortError> {
            Ok(self
                .records
                .iter()
                .filter(|item| {
                    Some(item.person.id.as_str()) != excluding
                        && item.person.name == name
                        && item.person.cohort.as_deref() == cohort
                        && (phone.is_none() || item.person.normalized_phone.as_deref() == phone)
                })
                .map(|item| item.person.clone())
                .collect())
        }
        fn save_person_with_subscription(
            &mut self,
            person: &Person,
            subscription: &Subscription,
            changes: &[ChangeLog],
        ) -> Result<(), PortError> {
            self.records.push(ManagedPersonRecord {
                person: person.clone(),
                subscriptions: vec![subscription.clone()],
                distributions: vec![],
            });
            self.changes.extend_from_slice(changes);
            Ok(())
        }
        fn update_person(&mut self, person: &Person, change: &ChangeLog) -> Result<(), PortError> {
            self.records
                .iter_mut()
                .find(|item| item.person.id == person.id)
                .unwrap()
                .person = person.clone();
            self.changes.push(change.clone());
            Ok(())
        }
        fn save_subscription(
            &mut self,
            subscription: &Subscription,
            change: &ChangeLog,
        ) -> Result<(), PortError> {
            self.records
                .iter_mut()
                .find(|item| item.person.id == subscription.person_id)
                .unwrap()
                .subscriptions
                .push(subscription.clone());
            self.changes.push(change.clone());
            Ok(())
        }
    }

    struct FixedRuntime(Cell<u32>);
    impl Clock for FixedRuntime {
        fn now(&self) -> String {
            "2026-07-26T10:00:00+09:00".into()
        }
        fn today(&self) -> String {
            "2026-07-26".into()
        }
    }
    impl IdGenerator for FixedRuntime {
        fn next_id(&self) -> String {
            let next = self.0.get() + 1;
            self.0.set(next);
            format!("generated-{next}")
        }
    }

    fn services(runtime: &FixedRuntime) -> RuntimeServices<'_, FixedRuntime, FixedRuntime> {
        RuntimeServices {
            clock: runtime,
            ids: runtime,
        }
    }

    #[test]
    fn maps_today_to_the_issue_that_contains_the_calendar_month() {
        for (date, expected) in [
            ("2026-01-01", Issue::new(2026, 1).unwrap()),
            ("2026-02-28", Issue::new(2026, 1).unwrap()),
            ("2026-08-03", Issue::new(2026, 7).unwrap()),
            ("2026-12-31", Issue::new(2026, 11).unwrap()),
        ] {
            assert_eq!(issue_containing_date(date).unwrap(), expected);
        }
    }

    #[test]
    fn rejects_malformed_current_date() {
        for date in ["not-a-date", "2026-00-01"] {
            assert!(matches!(
                issue_containing_date(date),
                Err(ApplicationError::InvalidCurrentDate)
            ));
        }
    }

    #[test]
    fn requires_profile_completion_for_an_active_person_without_a_cohort() {
        let person = Person {
            cohort_not_applicable: false,
            is_group: false,
            id: "person-without-cohort".into(),
            name: "가상 신청자".into(),
            cohort: None,
            phone: Some("010-0000-0000".into()),
            normalized_phone: Some("01000000000".into()),
            status: PersonStatus::Active,
            person_note: None,
            created_at: "2026-07-26T10:00:00+09:00".into(),
            updated_at: "2026-07-26T10:00:00+09:00".into(),
        };

        assert!(needs_profile_completion(&person));
        assert_eq!(management_person_status(&person), "정보 보완 필요");
    }

    #[test]
    fn includes_an_active_person_without_a_cohort_in_profile_completion_total() {
        let now = "2026-07-26T10:00:00+09:00".to_owned();
        let person = Person {
            cohort_not_applicable: false,
            is_group: false,
            id: "person-without-cohort".into(),
            name: "가상 신청자".into(),
            cohort: None,
            phone: None,
            normalized_phone: None,
            status: PersonStatus::Active,
            person_note: None,
            created_at: now.clone(),
            updated_at: now,
        };
        let mut repository = MemoryRepository {
            records: vec![ManagedPersonRecord {
                person,
                subscriptions: vec![],
                distributions: vec![],
            }],
            ..Default::default()
        };

        let management = load_people_management(&mut repository, "", false).unwrap();

        assert_eq!(management.draft_count, 1);
        assert_eq!(management.people[0].status, "정보 보완 필요");
    }

    #[test]
    fn serializes_subscription_period_states_as_api_values() {
        for (state, expected) in [
            (SubscriptionPeriodState::Current, "\"current\""),
            (SubscriptionPeriodState::Scheduled, "\"scheduled\""),
            (SubscriptionPeriodState::Past, "\"past\""),
            (SubscriptionPeriodState::Archived, "\"archived\""),
        ] {
            assert_eq!(serde_json::to_string(&state).unwrap(), expected);
        }
    }

    #[test]
    fn loads_period_states_and_only_active_linked_check_items() {
        let runtime = FixedRuntime(Cell::new(0));
        let now = runtime.now();
        let person = Person {
            cohort_not_applicable: false,
            is_group: false,
            id: "person-1".into(),
            name: "가상상세".into(),
            cohort: Some("00".into()),
            phone: None,
            normalized_phone: None,
            status: PersonStatus::Active,
            person_note: None,
            created_at: now.clone(),
            updated_at: now.clone(),
        };
        let current = annual_subscription(NewSubscription {
            id: "current".into(),
            person_id: person.id.clone(),
            start_issue: Issue::new(2026, 7).unwrap(),
            quantity: 1,
            applied_at: None,
            source: SubscriptionSource::Manual,
            memo: None,
            now: &now,
        })
        .unwrap();
        let scheduled = annual_subscription(NewSubscription {
            id: "scheduled".into(),
            person_id: person.id.clone(),
            start_issue: Issue::new(2026, 9).unwrap(),
            quantity: 1,
            applied_at: None,
            source: SubscriptionSource::Manual,
            memo: None,
            now: &now,
        })
        .unwrap();
        let past = annual_subscription(NewSubscription {
            id: "past".into(),
            person_id: person.id.clone(),
            start_issue: Issue::new(2025, 7).unwrap(),
            quantity: 1,
            applied_at: None,
            source: SubscriptionSource::Manual,
            memo: None,
            now: &now,
        })
        .unwrap();
        let mut archived = annual_subscription(NewSubscription {
            id: "archived".into(),
            person_id: person.id.clone(),
            start_issue: Issue::new(2026, 11).unwrap(),
            quantity: 1,
            applied_at: None,
            source: SubscriptionSource::Manual,
            memo: None,
            now: &now,
        })
        .unwrap();
        archived.archived_at = Some(now.clone());
        let check_item = |id: &str, person_id: Option<&str>, status| CheckItem {
            id: id.into(),
            person_id: person_id.map(str::to_owned),
            content: format!("{id} 확인"),
            status,
            operator_name: "가상담당자".into(),
            created_at: now.clone(),
            updated_at: now.clone(),
            checked_at: None,
        };
        let mut repository = MemoryRepository {
            records: vec![ManagedPersonRecord {
                person,
                subscriptions: vec![archived, past, current, scheduled],
                distributions: vec![],
            }],
            check_items: vec![
                check_item("needs", Some("person-1"), CheckItemStatus::NeedsCheck),
                check_item("checked", Some("person-1"), CheckItemStatus::Checked),
                check_item("archived", Some("person-1"), CheckItemStatus::Archived),
                check_item("other", Some("person-2"), CheckItemStatus::NeedsCheck),
            ],
            ..Default::default()
        };

        let detail =
            load_person_detail(&mut repository, "person-1", Issue::new(2026, 7).unwrap()).unwrap();

        assert_eq!(
            detail
                .subscriptions
                .iter()
                .map(|item| item.period_state)
                .collect::<Vec<_>>(),
            vec![
                SubscriptionPeriodState::Current,
                SubscriptionPeriodState::Scheduled,
                SubscriptionPeriodState::Past,
                SubscriptionPeriodState::Archived,
            ],
        );
        assert!(detail.check_items.is_empty());
        assert_eq!(
            repository
                .list_person_check_items("person-1")
                .unwrap()
                .len(),
            2
        );
    }

    #[test]
    fn orders_distribution_history_by_issue_when_imported_timestamps_are_equal() {
        let runtime = FixedRuntime(Cell::new(0));
        let now = runtime.now();
        let person = Person {
            cohort_not_applicable: false,
            is_group: false,
            id: "person-history".into(),
            name: "가상 이력".into(),
            cohort: Some("00".into()),
            phone: None,
            normalized_phone: None,
            status: PersonStatus::Active,
            person_note: None,
            created_at: now.clone(),
            updated_at: now.clone(),
        };
        let subscription = annual_subscription(NewSubscription {
            id: "subscription-history".into(),
            person_id: person.id.clone(),
            start_issue: Issue::new(2026, 1).unwrap(),
            quantity: 1,
            applied_at: None,
            source: SubscriptionSource::Manual,
            memo: None,
            now: &now,
        })
        .unwrap();
        let subscription_id = subscription.id.clone();
        let distribution = |id: &str, issue: Issue, quantity: u32, at: &str| Distribution {
            id: id.into(),
            subscription_id: subscription_id.clone(),
            issue,
            quantity,
            distributed_at: at.into(),
            note: None,
            reversal_of: None,
            created_at: at.into(),
            updated_at: at.into(),
        };
        let imported_at = "2026-07-27T09:23:00+09:00";
        let mut repository = MemoryRepository {
            records: vec![ManagedPersonRecord {
                person,
                subscriptions: vec![subscription],
                distributions: vec![
                    distribution(
                        "distribution-1-2",
                        Issue::new(2026, 1).unwrap(),
                        1,
                        imported_at,
                    ),
                    distribution(
                        "distribution-7-8",
                        Issue::new(2026, 7).unwrap(),
                        1,
                        imported_at,
                    ),
                    distribution(
                        "distribution-5-6-old",
                        Issue::new(2026, 5).unwrap(),
                        1,
                        imported_at,
                    ),
                    distribution(
                        "distribution-5-6-new",
                        Issue::new(2026, 5).unwrap(),
                        2,
                        "2026-07-28T09:23:00+09:00",
                    ),
                    distribution(
                        "distribution-3-4",
                        Issue::new(2026, 3).unwrap(),
                        1,
                        imported_at,
                    ),
                ],
            }],
            ..Default::default()
        };

        let detail = load_person_detail(
            &mut repository,
            "person-history",
            Issue::new(2026, 7).unwrap(),
        )
        .unwrap();

        assert_eq!(
            detail
                .distributions
                .iter()
                .map(|item| item.issue.as_str())
                .collect::<Vec<_>>(),
            vec![
                "2026년 7~8월호",
                "2026년 5~6월호",
                "2026년 5~6월호",
                "2026년 3~4월호",
                "2026년 1~2월호",
            ],
        );
        assert_eq!(detail.distributions[1].quantity, 2);
    }

    #[test]
    fn includes_linked_one_time_purchases_in_person_detail() {
        let runtime = FixedRuntime(Cell::new(0));
        let person = Person {
            cohort_not_applicable: false,
            is_group: false,
            id: "person-purchase-history".into(),
            name: "가상 구매 이력".into(),
            cohort: Some("00".into()),
            phone: None,
            normalized_phone: None,
            status: PersonStatus::Active,
            person_note: None,
            created_at: runtime.now(),
            updated_at: runtime.now(),
        };
        let purchase = OneTimePurchase {
            delivery_records: None,
            correction_of: None,
            payment_status: None,
            is_group_distribution: false,
            id: "purchase-history-1".into(),
            person_id: Some(person.id.clone()),
            buyer_name: Some(person.name.clone()),
            issue: Issue::new(2026, 7).unwrap(),
            quantity: 2,
            purchased_at: "2026-07-27T09:23:00+09:00".into(),
            note: None,
            reversal_of: None,
            created_at: "2026-07-27T09:23:00+09:00".into(),
            updated_at: "2026-07-27T09:23:00+09:00".into(),
        };
        let mut repository = MemoryRepository {
            records: vec![ManagedPersonRecord {
                person,
                subscriptions: vec![],
                distributions: vec![],
            }],
            purchases: vec![purchase],
            ..Default::default()
        };

        let detail = load_person_detail(
            &mut repository,
            "person-purchase-history",
            Issue::new(2026, 7).unwrap(),
        )
        .unwrap();

        assert_eq!(detail.purchases.len(), 1);
        assert_eq!(detail.purchases[0].issue, "2026년 7~8월호");
        assert_eq!(detail.purchases[0].quantity, 2);
        assert!(!detail.purchases[0].reversed);
    }

    #[test]
    fn registers_full_person_and_six_issue_subscription_with_two_changes() {
        let mut repository = MemoryRepository {
            operator: Some("가상담당자".into()),
            ..Default::default()
        };
        let runtime = FixedRuntime(Cell::new(0));
        let id = register_person(
            &mut repository,
            &services(&runtime),
            RegisterPersonRequest {
                cohort_not_applicable: false,
                name: "가상정식".into(),
                cohort: Some("00".into()),
                phone: Some("010-0000-1234".into()),
                person_note: Some("두 권 신청".into()),
                issue_year: 2026,
                issue_month: 7,
                quantity: 2,
                applied_at: Some("2026-07-26".into()),
                memo: None,
                confirm_duplicate: false,
            },
        )
        .unwrap();
        let record = repository.load_person(&id).unwrap().unwrap();
        assert_eq!(record.person.status, PersonStatus::Active);
        assert_eq!(
            record.subscriptions[0].last_issue().unwrap(),
            Issue::new(2027, 5).unwrap()
        );
        assert_eq!(repository.changes.len(), 2);
    }

    #[test]
    fn completing_draft_and_renewing_preserves_history_and_warns_on_overlap() {
        let runtime = FixedRuntime(Cell::new(0));
        let now = runtime.now();
        let person = Person {
            cohort_not_applicable: false,
            is_group: false,
            id: "person-1".into(),
            name: "가상간이".into(),
            cohort: Some("00".into()),
            phone: None,
            normalized_phone: None,
            status: PersonStatus::Draft,
            person_note: None,
            created_at: now.clone(),
            updated_at: now.clone(),
        };
        let old = annual_subscription(NewSubscription {
            id: "sub-1".into(),
            person_id: person.id.clone(),
            start_issue: Issue::new(2026, 7).unwrap(),
            quantity: 1,
            applied_at: None,
            source: SubscriptionSource::OnSite,
            memo: None,
            now: &now,
        })
        .unwrap();
        let mut repository = MemoryRepository {
            operator: Some("가상담당자".into()),
            records: vec![ManagedPersonRecord {
                person,
                subscriptions: vec![old],
                distributions: vec![],
            }],
            check_items: vec![],
            purchases: vec![],
            changes: vec![],
        };
        update_person(
            &mut repository,
            &services(&runtime),
            UpdatePersonRequest {
                cohort_not_applicable: false,
                person_id: "person-1".into(),
                name: "가상정식".into(),
                cohort: Some("00".into()),
                phone: Some("010-0000-9999".into()),
                person_note: None,
                confirm_duplicate: false,
            },
        )
        .unwrap();
        assert_eq!(repository.records[0].person.status, PersonStatus::Active);

        let request = RenewSubscriptionRequest {
            person_id: "person-1".into(),
            issue_year: 2027,
            issue_month: 1,
            quantity: 1,
            applied_at: None,
            memo: None,
            confirm_overlap: false,
        };
        assert!(matches!(
            renew_subscription(&mut repository, &services(&runtime), request),
            Err(ApplicationError::OverlappingSubscriptionConfirmationRequired)
        ));
        assert_eq!(repository.records[0].subscriptions.len(), 1);
    }

    #[test]
    fn duplicate_registration_requires_explicit_confirmation() {
        let runtime = FixedRuntime(Cell::new(0));
        let now = runtime.now();
        let person = Person {
            cohort_not_applicable: false,
            is_group: false,
            id: "person-1".into(),
            name: "가상중복".into(),
            cohort: Some("00".into()),
            phone: Some("010-0000-1111".into()),
            normalized_phone: Some("01000001111".into()),
            status: PersonStatus::Active,
            person_note: None,
            created_at: now.clone(),
            updated_at: now,
        };
        let mut repository = MemoryRepository {
            operator: Some("가상담당자".into()),
            records: vec![ManagedPersonRecord {
                person,
                subscriptions: vec![],
                distributions: vec![],
            }],
            check_items: vec![],
            purchases: vec![],
            changes: vec![],
        };
        let result = register_person(
            &mut repository,
            &services(&runtime),
            RegisterPersonRequest {
                cohort_not_applicable: false,
                name: "가상중복".into(),
                cohort: Some("00".into()),
                phone: Some("01000001111".into()),
                person_note: None,
                issue_year: 2026,
                issue_month: 7,
                quantity: 1,
                applied_at: None,
                memo: None,
                confirm_duplicate: false,
            },
        );
        assert!(matches!(
            result,
            Err(ApplicationError::DuplicatePersonConfirmationRequired)
        ));
    }

    #[test]
    fn deletes_an_applicant_without_related_history() {
        let runtime = FixedRuntime(Cell::new(0));
        let now = runtime.now();
        let person = Person {
            cohort_not_applicable: false,
            is_group: false,
            id: "person-delete".into(),
            name: "가상삭제".into(),
            cohort: Some("00".into()),
            phone: None,
            normalized_phone: None,
            status: PersonStatus::Active,
            person_note: None,
            created_at: now.clone(),
            updated_at: now,
        };
        let mut repository = MemoryRepository {
            operator: Some("가상담당자".into()),
            records: vec![ManagedPersonRecord {
                person,
                subscriptions: vec![],
                distributions: vec![],
            }],
            check_items: vec![],
            purchases: vec![],
            changes: vec![],
        };

        delete_person(&mut repository, &services(&runtime), "person-delete").unwrap();

        assert!(repository.records.is_empty());
        assert_eq!(repository.changes[0].action_type, "person_deleted");
    }

    #[test]
    fn refuses_to_delete_an_applicant_with_subscription_history() {
        let runtime = FixedRuntime(Cell::new(0));
        let now = runtime.now();
        let person = Person {
            cohort_not_applicable: false,
            is_group: false,
            id: "person-history-delete".into(),
            name: "가상이력삭제".into(),
            cohort: Some("00".into()),
            phone: None,
            normalized_phone: None,
            status: PersonStatus::Active,
            person_note: None,
            created_at: now.clone(),
            updated_at: now.clone(),
        };
        let subscription = annual_subscription(NewSubscription {
            id: "subscription-history-delete".into(),
            person_id: person.id.clone(),
            start_issue: Issue::new(2026, 7).unwrap(),
            quantity: 1,
            applied_at: None,
            source: SubscriptionSource::Manual,
            memo: None,
            now: &now,
        })
        .unwrap();
        let mut repository = MemoryRepository {
            operator: Some("가상담당자".into()),
            records: vec![ManagedPersonRecord {
                person,
                subscriptions: vec![subscription],
                distributions: vec![],
            }],
            check_items: vec![],
            purchases: vec![],
            changes: vec![],
        };

        assert!(matches!(
            delete_person(
                &mut repository,
                &services(&runtime),
                "person-history-delete"
            ),
            Err(ApplicationError::PersonHasHistory)
        ));
        assert_eq!(repository.records.len(), 1);
    }
}
