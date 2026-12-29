use rust_native_phone::{
    ButtonStyle, Color, Commands, ProductKind, PurchaseState, StoreError, TextStyle, View,
};

use crate::state::Msg;

#[derive(Debug, Default)]
pub struct Store {
    loading: bool,
    results: Vec<String>,
}

#[derive(Debug)]
pub enum Action {
    Lookup(ProductKind),
    Owned,
    Results(Result<Vec<String>, StoreError>),
}

impl Store {
    pub fn view(&self, v: &mut View<Msg>) {
        v.label("Sample catalog").style(TextStyle::Headline);
        v.label("Look up prices in the store. Gallery can’t start a purchase.")
            .color(Color::Secondary);
        for (title, kind) in [
            ("Print pack · one time", ProductKind::OneTime),
            ("Studio · monthly", ProductKind::Subscription),
        ] {
            v.button(title, Msg::Purchases(Action::Lookup(kind)))
                .style(ButtonStyle::Tonal)
                .enabled(!self.loading);
        }
        v.divider();
        v.label("On this account").style(TextStyle::Headline);
        v.label("These store records still need verification.")
            .color(Color::Secondary);
        v.button("Check owned items", Msg::Purchases(Action::Owned))
            .style(ButtonStyle::Tonal)
            .enabled(!self.loading);
        if self.loading {
            v.label("Checking the store…");
        }
        for result in &self.results {
            v.label(result).style(TextStyle::Callout);
        }
    }

    pub fn update(&mut self, action: Action, commands: &mut Commands<Msg>) {
        self.results.clear();
        self.loading = true;
        match action {
            Action::Lookup(kind) => {
                let id = match kind {
                    ProductKind::OneTime => "sample.prints",
                    ProductKind::Subscription => "sample.studio",
                };
                commands.store_products(kind, [id], |result| {
                    Msg::Purchases(Action::Results(result.map(|items| {
                        if items.is_empty() {
                            return vec!["This sample isn’t in the store catalog.".into()];
                        }
                        items
                            .into_iter()
                            .map(|item| format!("{} · {}", item.name, item.price))
                            .collect()
                    })))
                });
            }
            Action::Owned => commands.owned_purchases(|result| {
                Msg::Purchases(Action::Results(result.map(|items| {
                    if items.is_empty() {
                        return vec!["No owned items found.".into()];
                    }
                    items
                        .into_iter()
                        .map(|item| {
                            let status = if item.state == PurchaseState::Pending {
                                "Payment pending"
                            } else {
                                "Not verified"
                            };
                            format!("{} · {status}", item.product_id)
                        })
                        .collect()
                })))
            }),
            Action::Results(result) => {
                self.loading = false;
                self.results = result.unwrap_or_else(|error| {
                    vec![
                        match error {
                            StoreError::Unsupported => "Purchases aren’t supported in this build.",
                            _ => "Couldn’t reach the store. Try again later.",
                        }
                        .into(),
                    ]
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{pages, state};
    use rust_native_phone::{
        App, EffectKind, Reply, StoreProduct, StoreReply, StoreRequest, Tester,
    };

    #[test]
    fn catalog_is_read_only_and_waits_for_a_tap() {
        let mut app = Tester::new(App::new(state::State::default(), pages::app, state::update));
        app.tap("Purchases and subscriptions");
        assert!(app.take_store_requests().is_empty());
        app.tap("Studio · monthly");
        let requests = app.take_store_requests();
        assert_eq!(
            requests[0].kind,
            EffectKind::Store(StoreRequest::Products {
                kind: ProductKind::Subscription,
                ids: vec!["sample.studio".into()],
            })
        );
        app.answer(
            &requests[0],
            Reply::Store(StoreReply::Products(vec![StoreProduct {
                id: "sample.studio".into(),
                name: "Studio".into(),
                price: "29,00 kr.".into(),
                kind: ProductKind::Subscription,
                period: Some("P1M".into()),
                plan: None,
            }])),
        );
        assert!(app.shows("Studio · 29,00 kr."));
        app.tap("Check owned items");
        app.reply(Reply::Store(StoreReply::Error(StoreError::Unavailable)));
        assert!(app.shows("Couldn’t reach the store. Try again later."));
        assert!(app.take_store_requests().is_empty());
    }
}
