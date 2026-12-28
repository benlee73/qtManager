use qt_application::*;
use qt_domain::{ChangeLog, Distribution, Issue, OneTimePurchase, Subscription};
use qt_infrastructure::{SqliteCoreRepository, SqliteStateTransfer, XlsxStateWorkbook};
use std::cell::Cell;
use std::path::Path;
use tempfile::{TempDir, tempdir};

struct Runtime(Cell<u32>);
impl Clock for Runtime {
    fn now(&self) -> String {
        "2026-12-28T12:00:00+09:00".into()
    }
    fn today(&self) -> String {
        "2026-12-28".into()
    }
}
impl IdGenerator for Runtime {
    fn next_id(&self) -> String {
        let n = self.0.get() + 1;
        self.0.set(n);
        format!("generated-{n}")
    }
}

/// 이름이 같은 사람에게 구독을 넣고 지우는 흐름을 짧게 쓰기 위한 테스트 전용 도구.
struct Fixture {
    dir: TempDir,
    repo: SqliteCoreRepository,
    rt: Runtime,
}
impl Fixture {
    fn new() -> Self {
        let dir = tempdir().unwrap();
        let mut repo = SqliteCoreRepository::open(&dir.path().join("state.sqlite")).unwrap();
        repo.migrate_core().unwrap();
        let rt = Runtime(Cell::new(0));
        save_operator(&mut repo, &rt, "가상담당").unwrap();
        Self { dir, repo, rt }
    }
    fn annual(&mut self, person_id: Option<&str>, distribute: bool) -> AnnualIntakeResult {
        annual_intake(
            &mut self.repo,
            &RuntimeServices {
                clock: &self.rt,
                ids: &self.rt,
            },
            AnnualIntakeRequest {
                request_id: None,
                person_id: person_id.map(Into::into),
                name: "가상신청자".into(),
                cohort: Some("00".into()),
                cohort_not_applicable: false,
                phone: None,
                issue_year: 2026,
                issue_month: 11,
                desk_year: 2026,
                desk_month: 11,
                quantity: 1,
                memo: None,
                applied_at: None,
                confirm_overlap: true,
                distribute,
                confirmed_memo_revisions: vec![],
            },
        )
        .unwrap()
    }
    fn purchase(&mut self, person_id: &str) -> OneTimePurchase {
        let known: Vec<_> = self
            .repo
            .list_person_purchases(person_id)
            .unwrap()
            .into_iter()
            .map(|p| p.id)
            .collect();
        record_purchase(
            &mut self.repo,
            &RuntimeServices {
                clock: &self.rt,
                ids: &self.rt,
            },
            RecordPurchaseRequest {
                person_id: Some(person_id.into()),
                buyer_name: None,
                issue_year: 2026,
                issue_month: 11,
                quantity: 1,
                note: None,
            },
        )
        .unwrap();
        self.repo
            .list_person_purchases(person_id)
            .unwrap()
            .into_iter()
            .find(|p| !known.contains(&p.id))
            .unwrap()
    }
    fn cancel_delivery(&mut self, person_id: &str, record_id: &str, purchase_id: Option<&str>) {
        change_delivery_history(
            &mut self.repo,
            &RuntimeServices {
                clock: &self.rt,
                ids: &self.rt,
            },
            DeliveryHistoryRequest {
                person_id: person_id.into(),
                record_id: record_id.into(),
                kind: if purchase_id.is_some() {
                    DeliveryHistoryKind::PurchaseDelivery
                } else {
                    DeliveryHistoryKind::Distribution
                },
                purchase_id: purchase_id.map(Into::into),
                restore: false,
            },
        )
        .unwrap();
    }
    fn subscription(&self, person_id: &str, id: &str) -> Subscription {
        self.repo
            .load_person(person_id)
            .unwrap()
            .unwrap()
            .subscriptions
            .into_iter()
            .find(|s| s.id == id)
            .unwrap()
    }
    fn delete(
        &mut self,
        request: DeleteSubscriptionRequest,
    ) -> Result<SubscriptionDeletion, ApplicationError> {
        delete_subscription(
            &mut self.repo,
            &RuntimeServices {
                clock: &self.rt,
                ids: &self.rt,
            },
            request,
        )
    }
    fn restore(&mut self, person_id: &str, change_id: &str) -> Result<(), ApplicationError> {
        restore_subscription(
            &mut self.repo,
            &RuntimeServices {
                clock: &self.rt,
                ids: &self.rt,
            },
            RestoreSubscriptionRequest {
                person_id: person_id.into(),
                change_id: change_id.into(),
            },
        )
    }
    fn state(&mut self) -> StateSnapshot {
        let mut state = SqliteStateTransfer::new(&mut self.repo)
            .load_state()
            .unwrap();
        state.subscriptions.sort_by(|a, b| a.id.cmp(&b.id));
        state.distributions.sort_by(|a, b| a.id.cmp(&b.id));
        state.purchases.sort_by(|a, b| a.id.cmp(&b.id));
        state
    }
    /// 업무 변경 이력은 삭제·복원마다 늘어나므로 운영 데이터만 비교한다.
    fn records(&mut self) -> StateSnapshot {
        StateSnapshot {
            changes: vec![],
            ..self.state()
        }
    }
    fn desk_totals(&mut self) -> (u32, u32) {
        let totals = load_distribution_desk(
            &mut self.repo,
            &self.rt,
            Issue::new(2026, 11).unwrap(),
            "",
            true,
        )
        .unwrap()
        .totals;
        (totals.target_quantity, totals.distributed_quantity)
    }
}
fn annual_request(person_id: &str, subscription: &Subscription) -> DeleteSubscriptionRequest {
    DeleteSubscriptionRequest {
        person_id: person_id.into(),
        kind: SubscriptionDeletionKind::Annual,
        record_id: subscription.id.clone(),
        expected_revision: serde_json::to_string(subscription).unwrap(),
    }
}
fn purchase_request(person_id: &str, purchase: &OneTimePurchase) -> DeleteSubscriptionRequest {
    DeleteSubscriptionRequest {
        person_id: person_id.into(),
        kind: SubscriptionDeletionKind::Purchase,
        record_id: purchase.id.clone(),
        expected_revision: serde_json::to_string(purchase).unwrap(),
    }
}
fn reopen(path: &Path) -> SqliteCoreRepository {
    let mut repo = SqliteCoreRepository::open(path).unwrap();
    repo.migrate_core().unwrap();
    repo
}

#[test]
fn deleting_a_duplicate_annual_subscription_leaves_only_the_other_one() {
    let mut fx = Fixture::new();
    let kept = fx.annual(None, true);
    let person = kept.person_id.clone();
    let duplicate = fx.annual(Some(&person), false);
    assert_eq!(fx.desk_totals(), (2, 1));
    assert_eq!(load_payments(&fx.repo).unwrap().len(), 2);

    let target = fx.subscription(&person, &duplicate.subscription_id);
    let deletion = fx.delete(annual_request(&person, &target)).unwrap();

    let state = fx.state();
    assert_eq!(state.subscriptions.len(), 1);
    assert_eq!(state.subscriptions[0].id, kept.subscription_id);
    assert_eq!(state.distributions.len(), 1);
    assert_eq!(fx.desk_totals(), (1, 1));
    assert_eq!(load_payments(&fx.repo).unwrap().len(), 1);
    let change = state
        .changes
        .iter()
        .find(|c| c.id == deletion.change_id)
        .unwrap();
    assert_eq!(
        (change.action_type.as_str(), change.entity_type.as_str()),
        ("subscription_deleted", "subscription")
    );
    assert_eq!(change.entity_id, duplicate.subscription_id);
    assert_eq!(change.operator_name, "가상담당");

    let file = fx.dir.path().join("backup.xlsx");
    XlsxStateWorkbook
        .write_state(&file, &state, "0.5.0", &fx.rt.now())
        .unwrap();
    let mut roundtrip = XlsxStateWorkbook.read_state(&file).unwrap().1;
    roundtrip.subscriptions.sort_by(|a, b| a.id.cmp(&b.id));
    assert_eq!(roundtrip, state);

    let path = fx.dir.path().join("state.sqlite");
    fx.repo = reopen(&path);
    assert_eq!(fx.state(), state);
}

#[test]
fn an_annual_subscription_with_a_real_handover_is_kept_until_the_handover_is_cancelled() {
    let mut fx = Fixture::new();
    let intake = fx.annual(None, true);
    let person = intake.person_id;
    let target = fx.subscription(&person, &intake.subscription_id);
    let before = fx.state();

    let error = fx.delete(annual_request(&person, &target)).unwrap_err();
    assert!(matches!(error, ApplicationError::SubscriptionHasDeliveries));
    assert!(error.to_string().contains("배부를 먼저 취소"));
    assert_eq!(fx.state(), before);

    let delivered = before.distributions[0].id.clone();
    fx.cancel_delivery(&person, &delivered, None);
    fx.delete(annual_request(&person, &target)).unwrap();
    let after = fx.state();
    assert!(after.subscriptions.is_empty());
    assert!(after.distributions.is_empty());
    assert_eq!(after.people, before.people);
    assert_eq!(fx.desk_totals(), (0, 0));
}

#[test]
fn undo_restores_the_exact_annual_rows_and_redo_deletes_them_again() {
    let mut fx = Fixture::new();
    let intake = fx.annual(None, true);
    let person = intake.person_id;
    let delivered = fx.state().distributions[0].id.clone();
    fx.cancel_delivery(&person, &delivered, None);
    let before = fx.records();
    let request = annual_request(&person, &fx.subscription(&person, &intake.subscription_id));

    let deletion = fx.delete(request.clone()).unwrap();
    fx.restore(&person, &deletion.change_id).unwrap();
    assert_eq!(fx.records(), before);
    assert!(
        fx.state()
            .changes
            .iter()
            .any(|c| c.action_type == "subscription_restored")
    );

    let restored = fx.state();
    assert!(fx.restore(&person, &deletion.change_id).is_err());
    assert_eq!(fx.state(), restored);

    let again = fx.delete(request).unwrap();
    assert!(fx.records().subscriptions.is_empty());
    fx.restore(&person, &again.change_id).unwrap();
    assert_eq!(fx.records(), before);
}

#[test]
fn a_monthly_subscription_follows_the_same_rule_and_restores_payment_and_deliveries() {
    let mut fx = Fixture::new();
    let person = fx.annual(None, true).person_id;
    let kept = fx.purchase(&person);
    let duplicate = fx.purchase(&person);
    assert!(matches!(
        fx.delete(purchase_request(&person, &duplicate)),
        Err(ApplicationError::SubscriptionHasDeliveries)
    ));
    let delivery = duplicate.deliveries()[0].id.clone();
    fx.cancel_delivery(&person, &delivery, Some(&duplicate.id));
    set_payment_confirmed(
        &mut fx.repo,
        &RuntimeServices {
            clock: &fx.rt,
            ids: &fx.rt,
        },
        vec![PaymentSelection {
            id: duplicate.id.clone(),
            kind: PaymentKind::Purchase,
        }],
        true,
    )
    .unwrap();
    let before = fx.records();
    let current = before
        .purchases
        .iter()
        .find(|p| p.id == duplicate.id)
        .unwrap()
        .clone();

    let deletion = fx.delete(purchase_request(&person, &current)).unwrap();
    let after = fx.records();
    assert_eq!(after.purchases.len(), 1);
    assert_eq!(after.purchases[0].id, kept.id);
    assert_eq!(after.subscriptions, before.subscriptions);
    assert!(
        fx.state()
            .changes
            .iter()
            .any(|c| c.id == deletion.change_id && c.action_type == "purchase_deleted")
    );

    fx.restore(&person, &deletion.change_id).unwrap();
    assert_eq!(fx.records(), before);
}

#[test]
fn deleting_a_corrected_monthly_subscription_removes_its_whole_correction_chain() {
    let mut fx = Fixture::new();
    let person = fx.annual(None, true).person_id;
    let kept = fx.purchase(&person);
    let original = fx.purchase(&person);
    let delivery = original.deliveries()[0].id.clone();
    fx.cancel_delivery(&person, &delivery, Some(&original.id));
    for quantity in [2, 3] {
        let current = fx
            .repo
            .list_person_purchases(&person)
            .unwrap()
            .into_iter()
            .find(|p| p.quantity == quantity - 1 && p.reversal_of.is_none() && p.id != kept.id)
            .unwrap();
        correct_purchase(
            &mut fx.repo,
            &RuntimeServices {
                clock: &fx.rt,
                ids: &fx.rt,
            },
            CorrectPurchaseRequest {
                confirm_conflicts: true,
                person_id: person.clone(),
                purchase_id: current.id.clone(),
                expected_revision: serde_json::to_string(&current).unwrap(),
                issue_year: 2026,
                issue_month: 11,
                quantity,
                purchased_at: current.purchased_at.clone(),
                note: None,
            },
        )
        .unwrap();
    }
    let before = fx.records();
    assert_eq!(before.purchases.len(), 6);
    let latest = before.purchases.iter().find(|p| p.quantity == 3).unwrap();

    let deletion = fx.delete(purchase_request(&person, latest)).unwrap();
    let after = fx.records();
    assert_eq!(after.purchases.len(), 1);
    assert_eq!(after.purchases[0].id, kept.id);

    fx.restore(&person, &deletion.change_id).unwrap();
    assert_eq!(fx.records(), before);
}

#[test]
fn rejects_wrong_owner_kind_stale_revision_cancelled_purchase_and_archived_person() {
    let mut fx = Fixture::new();
    let first = fx.annual(None, false);
    let other = fx.annual(None, false);
    let person = first.person_id.clone();
    let target = fx.subscription(&person, &first.subscription_id);
    let cancelled = fx.purchase(&person);
    cancel_latest_purchase(
        &mut fx.repo,
        &RuntimeServices {
            clock: &fx.rt,
            ids: &fx.rt,
        },
        Issue::new(2026, 11).unwrap(),
    )
    .unwrap();
    let valid = annual_request(&person, &target);
    let rejected = [
        DeleteSubscriptionRequest {
            person_id: other.person_id,
            ..valid.clone()
        },
        DeleteSubscriptionRequest {
            kind: SubscriptionDeletionKind::Purchase,
            ..valid.clone()
        },
        DeleteSubscriptionRequest {
            expected_revision: "{}".into(),
            ..valid.clone()
        },
        purchase_request(&person, &cancelled),
    ];
    let before = fx.state();
    for request in rejected {
        assert!(fx.delete(request).is_err());
        assert_eq!(fx.state(), before);
    }

    set_person_archived(
        &mut fx.repo,
        &RuntimeServices {
            clock: &fx.rt,
            ids: &fx.rt,
        },
        &person,
        true,
    )
    .unwrap();
    let archived = fx.state();
    let error = fx.delete(valid).unwrap_err();
    assert!(error.to_string().contains("보관"));
    assert_eq!(fx.state(), archived);
}

#[test]
fn a_group_delivery_record_is_not_a_deletable_monthly_subscription() {
    let mut fx = Fixture::new();
    let person = fx.annual(None, false).person_id;
    let mut group = fx.repo.find_person(&person).unwrap().unwrap();
    group.is_group = true;
    fx.repo
        .save_operation(&OperationBatch {
            people: vec![group],
            ..Default::default()
        })
        .unwrap();
    record_group_distribution(
        &mut fx.repo,
        &RuntimeServices {
            clock: &fx.rt,
            ids: &fx.rt,
        },
        &person,
        Issue::new(2026, 11).unwrap(),
        24,
    )
    .unwrap();
    let record = fx.repo.list_person_purchases(&person).unwrap().remove(0);
    let before = fx.state();
    assert!(fx.delete(purchase_request(&person, &record)).is_err());
    assert_eq!(fx.state(), before);
}

#[test]
fn a_handover_recorded_after_reading_blocks_the_stale_deletion() {
    let mut fx = Fixture::new();
    let intake = fx.annual(None, false);
    let person = fx.repo.load_person(&intake.person_id).unwrap().unwrap();
    let stale = SubscriptionRecords {
        subscriptions: person.subscriptions.clone(),
        distributions: vec![],
        purchases: vec![],
    };
    let now = fx.rt.now();
    let change = ChangeLog {
        id: "concurrent".into(),
        occurred_at: now.clone(),
        operator_name: "가상담당".into(),
        action_type: "distribution_recorded".into(),
        entity_type: "distribution".into(),
        entity_id: "concurrent".into(),
        summary: "익명 검증".into(),
        before_json: None,
        after_json: None,
    };
    fx.repo
        .record_distribution(
            &Distribution {
                id: "concurrent".into(),
                subscription_id: intake.subscription_id,
                issue: Issue::new(2026, 11).unwrap(),
                quantity: 1,
                distributed_at: now.clone(),
                note: None,
                reversal_of: None,
                created_at: now.clone(),
                updated_at: now,
            },
            &change,
        )
        .unwrap();
    let before = fx.state();
    assert!(
        fx.repo
            .delete_subscription_records(&person.person, &stale, &change)
            .is_err()
    );
    assert_eq!(fx.state(), before);
}

#[test]
fn restoring_after_the_applicant_was_deleted_fails_without_partial_rows() {
    let mut fx = Fixture::new();
    let intake = fx.annual(None, false);
    let person = intake.person_id;
    let target = fx.subscription(&person, &intake.subscription_id);
    let deletion = fx.delete(annual_request(&person, &target)).unwrap();
    // 마지막 구독까지 지운 사람은 이력이 없으므로 신청자 삭제도 가능하다.
    delete_person(
        &mut fx.repo,
        &RuntimeServices {
            clock: &fx.rt,
            ids: &fx.rt,
        },
        &person,
    )
    .unwrap();
    let before = fx.state();
    assert!(fx.restore(&person, &deletion.change_id).is_err());
    assert_eq!(fx.state(), before);
}

#[test]
fn merging_a_backup_made_before_the_deletion_brings_the_subscription_back() {
    let mut fx = Fixture::new();
    let intake = fx.annual(None, false);
    let person = intake.person_id;
    let backup = fx.state();
    let target = fx.subscription(&person, &intake.subscription_id);
    fx.delete(annual_request(&person, &target)).unwrap();
    let merged = merge_snapshots(&fx.state(), &backup, &[]);
    assert_eq!(merged.subscriptions, backup.subscriptions);
}

#[test]
fn detail_lists_the_handovers_that_must_be_cancelled_before_deletion() {
    let mut fx = Fixture::new();
    let kept = fx.annual(None, true);
    let person = kept.person_id;
    let duplicate = fx.annual(Some(&person), false);
    let purchase = fx.purchase(&person);
    let detail = load_person_detail(&mut fx.repo, &person, Issue::new(2026, 11).unwrap()).unwrap();
    let blocking = |id: &str| {
        detail
            .subscriptions
            .iter()
            .find(|s| s.id == id)
            .unwrap()
            .active_deliveries
            .clone()
    };
    assert_eq!(blocking(&duplicate.subscription_id), vec![]);
    let expected = vec![ActiveDeliveryView {
        issue: "2026년 11~12월호".into(),
        quantity: 1,
        distributed_at: fx.rt.now(),
    }];
    assert_eq!(blocking(&kept.subscription_id), expected);
    assert_eq!(detail.purchases[0].active_deliveries, expected);

    let delivery = purchase.deliveries()[0].id.clone();
    fx.cancel_delivery(&person, &delivery, Some(&purchase.id));
    let detail = load_person_detail(&mut fx.repo, &person, Issue::new(2026, 11).unwrap()).unwrap();
    assert_eq!(detail.purchases[0].active_deliveries, vec![]);
}
