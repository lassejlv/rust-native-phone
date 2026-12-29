//! Synthetic checkout, reconciliation, and store bridge contracts.

use rust_native_phone_core::{
    App, Commands, EffectKind, ProductKind, Purchase, PurchaseOutcome, PurchaseProof,
    PurchaseState, Reply, StoreError, StoreProduct, StoreReply, StoreRequest, SubscriptionState,
    Tester,
};

enum Msg {
    Buy,
    Outcome(Result<PurchaseOutcome, StoreError>),
    Updated(Result<Vec<Purchase>, StoreError>),
    Delivered,
    Finished(Result<(), StoreError>),
}

#[derive(Default)]
struct State {
    pending: bool,
    purchase: Option<Purchase>,
    finished: bool,
}

fn update(state: &mut State, msg: Msg, commands: &mut Commands<Msg>) {
    match msg {
        Msg::Buy => commands.purchase(
            &StoreProduct {
                id: "monthly".into(),
                kind: ProductKind::Subscription,
                name: "Monthly".into(),
                price: "€2.99".into(),
                period: Some("P1M".into()),
                plan: Some("monthly-plan".into()),
            },
            Msg::Outcome,
        ),
        Msg::Outcome(result) => state.pending = result == Ok(PurchaseOutcome::Pending),
        Msg::Updated(items) => state.purchase = items.unwrap().pop(),
        Msg::Delivered => {
            commands
                .finish_purchase(state.purchase.as_ref().unwrap(), Msg::Finished)
                .unwrap();
        }
        Msg::Finished(result) => state.finished = result.is_ok(),
    }
}

#[test]
fn pending_then_completed_outside_checkout_requires_explicit_delivery() {
    let mut app = Tester::new(
        App::new(
            State::default(),
            |_, v| {
                v.button("Subscribe", Msg::Buy);
                v.button("Delivered", Msg::Delivered);
            },
            update,
        )
        .on_purchase_update(Msg::Updated),
    );
    assert_eq!(
        app.take_effects(),
        [EffectKind::Store(StoreRequest::Observe)]
    );
    app.tap("Subscribe");
    app.reply(Reply::Store(StoreReply::Purchase(PurchaseOutcome::Pending)));
    assert!(app.state().pending);
    app.purchase_update(Ok(vec![Purchase {
        product_id: "monthly".into(),
        quantity: 1,
        state: PurchaseState::Purchased,
        subscription: Some(SubscriptionState::Renewing),
        proof: PurchaseProof::Play {
            token: "synthetic-token".into(),
            acknowledged: false,
        },
    }]));
    assert!(app.take_effects().is_empty());
    app.tap("Delivered");
    let requests = app.take_store_requests();
    assert!(matches!(
        requests[0].kind,
        EffectKind::Store(StoreRequest::Finish { .. })
    ));
    assert!(!format!("{requests:?}").contains("synthetic-token"));
    app.answer(&requests[0], Reply::Store(StoreReply::Finished));
    assert!(app.state().finished);
}

fn sample(proof: PurchaseProof) -> Purchase {
    Purchase {
        product_id: "prints".into(),
        quantity: 1,
        state: PurchaseState::Purchased,
        subscription: None,
        proof,
    }
}

#[test]
fn pending_and_unverified_purchases_cannot_be_completed() {
    let mut pending = sample(PurchaseProof::Play {
        token: "pending".into(),
        acknowledged: false,
    });
    pending.state = PurchaseState::Pending;
    let mut suspended = sample(PurchaseProof::Play {
        token: "suspended".into(),
        acknowledged: false,
    });
    suspended.subscription = Some(SubscriptionState::Suspended);
    let unverified = sample(PurchaseProof::StoreKit {
        transaction_id: "123".into(),
        signed_transaction: "untrusted".into(),
        verified: false,
        expires_at: None,
    });
    let mut app = Tester::new(
        App::new(
            (),
            |_, _| {},
            move |_, (), commands| {
                for purchase in [&pending, &suspended, &unverified] {
                    assert_eq!(
                        commands.finish_purchase(purchase, |_| ()),
                        Err(StoreError::NotFinishable)
                    );
                    assert_eq!(
                        commands.consume_purchase(purchase, |_| ()),
                        Err(StoreError::NotFinishable)
                    );
                }
            },
        )
        .on_start(()),
    );
    assert!(app.take_effects().is_empty());
}

#[test]
fn expired_subscription_is_not_completed_by_a_status_lookup() {
    let mut app = Tester::new(
        App::new(
            None,
            |_, _| {},
            |state, msg, commands| match msg {
                None => commands.subscription_status("monthly", Some),
                Some(result) => *state = result.unwrap()[0].subscription,
            },
        )
        .on_start(None),
    );
    let requests = app.take_store_requests();
    assert_eq!(
        requests[0].kind,
        EffectKind::Store(StoreRequest::SubscriptionStatus {
            id: "monthly".into(),
        })
    );
    let mut expired = sample(PurchaseProof::StoreKit {
        transaction_id: "456".into(),
        signed_transaction: "expired".into(),
        verified: true,
        expires_at: Some(10),
    });
    expired.product_id = "monthly".into();
    expired.subscription = Some(SubscriptionState::Expired);
    app.answer(
        &requests[0],
        Reply::Store(StoreReply::Purchases(vec![expired])),
    );
    assert_eq!(*app.state(), Some(SubscriptionState::Expired));
    assert!(app.take_effects().is_empty());
}

#[test]
fn restore_and_owned_answers_keep_their_callbacks_when_reordered() {
    enum Action {
        Query,
        Answer(&'static str, Result<Vec<Purchase>, StoreError>),
    }
    let mut app = Tester::new(
        App::new(
            Vec::new(),
            |_, _| {},
            |log, action, commands| match action {
                Action::Query => {
                    commands.restore_purchases(|result| Action::Answer("restore", result));
                    commands.owned_purchases(|result| Action::Answer("owned", result));
                }
                Action::Answer(source, result) => log.push((source, result)),
            },
        )
        .on_start(Action::Query),
    );
    let requests = app.take_store_requests();
    assert_eq!(requests[0].kind, EffectKind::Store(StoreRequest::Restore));
    assert_eq!(requests[1].kind, EffectKind::Store(StoreRequest::Owned));
    let restored = sample(PurchaseProof::StoreKit {
        transaction_id: "original".into(),
        signed_transaction: "sample-jws".into(),
        verified: true,
        expires_at: None,
    });
    app.answer(
        &requests[1],
        Reply::Store(StoreReply::Error(StoreError::Unsupported)),
    );
    app.answer(
        &requests[0],
        Reply::Store(StoreReply::Purchases(vec![restored.clone()])),
    );
    app.answer(&requests[0], Reply::Store(StoreReply::Purchases(vec![])));
    assert_eq!(
        app.state().as_slice(),
        &[
            ("owned", Err(StoreError::Unsupported)),
            ("restore", Ok(vec![restored]))
        ]
    );
    assert!(!format!("{:?}", app.state()).contains("sample-jws"));
    assert!(app.take_effects().is_empty());
}

#[cfg(feature = "json")]
#[test]
fn bridge_payloads_preserve_evidence_and_send_only_transaction_references_back() {
    use serde_json::{from_value, json, to_value};
    let reply: StoreReply = from_value(json!({"purchases": [
        {"product_id":"pro","state":"purchased","quantity":1,"subscription":"grace_period",
            "proof":{"store_kit":{"transaction_id":"18446744073709551615","signed_transaction":"proof","verified":true,"expires_at":42}}},
        {"product_id":"prints","state":"purchased","quantity":2,
            "proof":{"play":{"token":"play-proof","acknowledged":false}}}
    ]})).unwrap();
    let records = reply.into_purchases().unwrap();
    assert_eq!(
        records[0].subscription,
        Some(SubscriptionState::GracePeriod)
    );
    assert_eq!(records[1].quantity, 2);
    let mut app = Tester::new(
        App::new(
            (),
            |_, _| {},
            move |_, (), commands| {
                commands.finish_purchase(&records[0], |_| ()).unwrap();
                commands.consume_purchase(&records[1], |_| ()).unwrap();
            },
        )
        .on_start(()),
    );
    let payloads: Vec<_> = app
        .take_store_requests()
        .into_iter()
        .map(|effect| {
            let EffectKind::Store(request) = effect.kind else {
                unreachable!()
            };
            to_value(request).unwrap()
        })
        .collect();
    assert_eq!(
        payloads,
        [
            json!({"operation":"finish","id":"18446744073709551615"}),
            json!({"operation":"consume","id":"play-proof"}),
        ]
    );
    assert_eq!(
        from_value::<StoreReply>(json!({"purchase":"cancelled"})).unwrap(),
        StoreReply::Purchase(PurchaseOutcome::Cancelled)
    );
    assert!(
        from_value::<StoreReply>(json!({"purchase":{"purchased":{"product_id":"missing-proof"}}}))
            .is_err()
    );
}
