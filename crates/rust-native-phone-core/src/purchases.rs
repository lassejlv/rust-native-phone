use std::fmt;

use crate::{Commands, EffectKind, Reply};

/// The catalog to search. A one-time item can be consumable or durable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    any(feature = "serde", feature = "json"),
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "snake_case")
)]
pub enum ProductKind {
    /// An in-app item.
    OneTime,
    /// A subscription.
    Subscription,
}

/// One purchasable option. Refresh before showing a new checkout screen.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    any(feature = "serde", feature = "json"),
    derive(serde::Serialize, serde::Deserialize)
)]
pub struct StoreProduct {
    /// Identifier in the store catalog.
    pub id: String,
    /// Catalog used to look up this item.
    pub kind: ProductKind,
    /// Localized display name.
    pub name: String,
    /// Store-formatted regular price, including currency.
    pub price: String,
    /// Subscription period, e.g. `P1M` for one month.
    pub period: Option<String>,
    /// Google Play base plan or one-time purchase option, if present.
    #[cfg(not(target_os = "ios"))]
    pub plan: Option<String>,
}

/// Client observations, never authorization to grant access.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    any(feature = "serde", feature = "json"),
    derive(serde::Deserialize),
    serde(rename_all = "snake_case")
)]
pub enum SubscriptionState {
    /// StoreKit reports a current subscription.
    #[cfg(not(target_os = "android"))]
    Subscribed,
    /// StoreKit reports a billing grace period.
    #[cfg(not(target_os = "android"))]
    GracePeriod,
    /// StoreKit is retrying a failed payment.
    #[cfg(not(target_os = "android"))]
    BillingRetry,
    /// StoreKit reports expiration.
    #[cfg(not(target_os = "android"))]
    Expired,
    /// StoreKit reports revocation.
    #[cfg(not(target_os = "android"))]
    Revoked,
    /// Google Play reports automatic renewal enabled.
    #[cfg(not(target_os = "ios"))]
    Renewing,
    /// Google Play reports no automatic renewal. This does not imply expiration.
    #[cfg(not(target_os = "ios"))]
    NotRenewing,
    /// Google Play reports suspended access, for example while on hold.
    #[cfg(not(target_os = "ios"))]
    Suspended,
}

/// Native purchase state. Even a purchased item needs independent verification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    any(feature = "serde", feature = "json"),
    derive(serde::Deserialize),
    serde(rename_all = "snake_case")
)]
pub enum PurchaseState {
    /// Payment has not completed.
    Pending,
    /// Payment completed according to the device.
    Purchased,
    /// StoreKit failed to verify the signed transaction.
    #[cfg(not(target_os = "android"))]
    Unverified,
    /// The store revoked or refunded this transaction.
    #[cfg(not(target_os = "android"))]
    Revoked,
    /// A different subscription replaced this one.
    #[cfg(not(target_os = "android"))]
    Upgraded,
}

/// Sensitive evidence to send to your trusted verifier. Omitted from debug output.
#[derive(Clone, PartialEq, Eq)]
#[cfg_attr(
    any(feature = "serde", feature = "json"),
    derive(serde::Deserialize),
    serde(rename_all = "snake_case")
)]
pub enum PurchaseProof {
    /// Apple transaction details.
    #[cfg(not(target_os = "android"))]
    StoreKit {
        /// Decimal transaction ID (not the original subscription ID).
        transaction_id: String,
        /// Signed transaction in compact JWS format.
        signed_transaction: String,
        /// StoreKit's local verification result, not your server's decision.
        verified: bool,
        /// Expiration time in Unix seconds, when applicable.
        expires_at: Option<i64>,
    },
    /// Google Play purchase details.
    #[cfg(not(target_os = "ios"))]
    Play {
        /// Purchase token for the Google Play Developer API.
        token: String,
        /// Whether the store already recorded delivery.
        acknowledged: bool,
    },
}

impl fmt::Debug for PurchaseProof {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PurchaseProof(..)")
    }
}

/// One item in a store transaction. Multiple items can share the same Play token.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(any(feature = "serde", feature = "json"), derive(serde::Deserialize))]
pub struct Purchase {
    /// Store catalog identifier.
    pub product_id: String,
    /// Reported unit count. Verify on your server before delivery.
    pub quantity: u32,
    /// What the device observed.
    pub state: PurchaseState,
    /// Optional subscription hint. Absence does not indicate expiration.
    pub subscription: Option<SubscriptionState>,
    /// Evidence for verification, not an entitlement.
    pub proof: PurchaseProof,
}

/// Result of the purchase sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    any(feature = "serde", feature = "json"),
    derive(serde::Deserialize),
    serde(rename_all = "snake_case")
)]
pub enum PurchaseOutcome {
    /// Check the proof before granting anything.
    Purchased(Purchase),
    /// StoreKit rejected the evidence. Do not deliver or finish this transaction.
    #[cfg(not(target_os = "android"))]
    Unverified(Purchase),
    /// Wait for updates or query owned purchases later.
    Pending,
    /// The user dismissed the sheet.
    Cancelled,
}

/// Store failures never indicate a successful purchase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    any(feature = "serde", feature = "json"),
    derive(serde::Deserialize),
    serde(rename_all = "snake_case")
)]
pub enum StoreError {
    /// The app was built without purchases or the store isn't supported.
    Unsupported,
    /// Store service unavailable or disconnected.
    Unavailable,
    /// The requested item or price is no longer available.
    ProductUnavailable,
    /// Another checkout is in progress.
    Busy,
    /// Query owned purchases instead.
    AlreadyOwned,
    /// No matching actionable transaction was found.
    NotFinishable,
    /// Unexpected response or store failure.
    Failed,
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unsupported => "Purchases are not supported",
            Self::Unavailable => "The store is unavailable",
            Self::ProductUnavailable => "This product or price is no longer available",
            Self::Busy => "Another checkout is in progress",
            Self::AlreadyOwned => "This item is already owned",
            Self::NotFinishable => "No matching purchase can be completed",
            Self::Failed => "The store request failed",
        })
    }
}

impl std::error::Error for StoreError {}

/// Redacted transaction reference for the native backend.
#[derive(Clone, PartialEq, Eq)]
#[cfg_attr(any(feature = "serde", feature = "json"), derive(serde::Serialize))]
pub struct PurchaseId(String);

impl fmt::Debug for PurchaseId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PurchaseId(..)")
    }
}

/// Native store work requested by the app.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    any(feature = "serde", feature = "json"),
    derive(serde::Serialize),
    serde(tag = "operation", rename_all = "snake_case")
)]
pub enum StoreRequest {
    /// Listen for transactions outside the immediate purchase flow.
    Observe,
    /// Request localized prices.
    Products {
        /// Catalog to search.
        kind: ProductKind,
        /// Product identifiers.
        ids: Vec<String>,
    },
    /// Launch checkout for this option.
    Purchase {
        /// The option the user saw.
        product: StoreProduct,
    },
    /// Query current purchases without prompting.
    Owned,
    /// User-initiated restore, including App Store sync on iOS.
    Restore,
    /// Query the StoreKit subscription group containing this product.
    #[cfg(not(target_os = "android"))]
    SubscriptionStatus {
        /// An auto-renewable subscription identifier.
        id: String,
    },
    /// Finish on StoreKit or acknowledge on Play.
    Finish {
        /// The transaction to complete.
        id: PurchaseId,
    },
    /// Consume an already delivered one-time purchase on Play.
    #[cfg(not(target_os = "ios"))]
    Consume {
        /// The transaction to consume.
        id: PurchaseId,
    },
}

/// Native answer to a store request, also used with [`crate::Tester`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    any(feature = "serde", feature = "json"),
    derive(serde::Deserialize),
    serde(rename_all = "snake_case")
)]
pub enum StoreReply {
    /// Available catalog options.
    Products(Vec<StoreProduct>),
    /// Result of a purchase attempt.
    Purchase(PurchaseOutcome),
    /// Owned purchases, restore results or updates.
    Purchases(Vec<Purchase>),
    /// Store accepted completion.
    Finished,
    /// Store request failed.
    Error(StoreError),
}

impl StoreReply {
    /// Extract an owned-purchases list or batch of updates.
    pub fn into_purchases(self) -> Result<Vec<Purchase>, StoreError> {
        match self {
            Self::Purchases(items) => Ok(items),
            Self::Error(error) => Err(error),
            _ => Err(StoreError::Failed),
        }
    }
}

impl<M: 'static> Commands<M> {
    fn store(&mut self, request: StoreRequest, message: impl FnOnce(StoreReply) -> M + 'static) {
        self.ask(EffectKind::Store(request), |reply| match reply {
            Reply::Store(answer) => Some(message(answer)),
            _ => None,
        });
    }

    /// Look up available options for these identifiers in one catalog.
    pub fn store_products(
        &mut self,
        kind: ProductKind,
        ids: impl IntoIterator<Item = impl Into<String>>,
        message: impl FnOnce(Result<Vec<StoreProduct>, StoreError>) -> M + 'static,
    ) {
        let ids = ids.into_iter().map(Into::into).collect();
        self.store(StoreRequest::Products { kind, ids }, |reply| {
            message(match reply {
                StoreReply::Products(items) => Ok(items),
                StoreReply::Error(error) => Err(error),
                _ => Err(StoreError::Failed),
            })
        });
    }

    /// Present native checkout for an option returned by [`Self::store_products`].
    pub fn purchase(
        &mut self,
        product: &StoreProduct,
        message: impl FnOnce(Result<PurchaseOutcome, StoreError>) -> M + 'static,
    ) {
        self.store(
            StoreRequest::Purchase {
                product: product.clone(),
            },
            |reply| {
                message(match reply {
                    StoreReply::Purchase(outcome) => Ok(outcome),
                    StoreReply::Error(error) => Err(error),
                    _ => Err(StoreError::Failed),
                })
            },
        );
    }

    /// Query current entitlements or unconsumed purchases without prompting.
    pub fn owned_purchases(
        &mut self,
        message: impl FnOnce(Result<Vec<Purchase>, StoreError>) -> M + 'static,
    ) {
        self.store(StoreRequest::Owned, |reply| message(reply.into_purchases()));
    }

    /// Restore in response to a user action. May prompt for App Store authentication.
    pub fn restore_purchases(
        &mut self,
        message: impl FnOnce(Result<Vec<Purchase>, StoreError>) -> M + 'static,
    ) {
        self.store(StoreRequest::Restore, |reply| {
            message(reply.into_purchases())
        });
    }

    /// Check the StoreKit subscription group for a product, including inactive subscriptions.
    #[cfg(not(target_os = "android"))]
    pub fn subscription_status(
        &mut self,
        product_id: impl Into<String>,
        message: impl FnOnce(Result<Vec<Purchase>, StoreError>) -> M + 'static,
    ) {
        self.store(
            StoreRequest::SubscriptionStatus {
                id: product_id.into(),
            },
            |reply| message(reply.into_purchases()),
        );
    }

    /// Finish (iOS) or acknowledge (Android) **only after** verification and durable delivery.
    /// For Play consumables use `consume_purchase` instead.
    ///
    /// # Errors
    /// Rejects ineligible local states without sending an effect. This check is not verification.
    pub fn finish_purchase(
        &mut self,
        purchase: &Purchase,
        message: impl FnOnce(Result<(), StoreError>) -> M + 'static,
    ) -> Result<(), StoreError> {
        let id = match &purchase.proof {
            #[cfg(not(target_os = "android"))]
            PurchaseProof::StoreKit {
                transaction_id,
                verified: true,
                ..
            } => transaction_id,
            #[cfg(not(target_os = "ios"))]
            PurchaseProof::Play {
                token,
                acknowledged: false,
            } if purchase.subscription != Some(SubscriptionState::Suspended) => token,
            _ => return Err(StoreError::NotFinishable),
        };
        if purchase.state != PurchaseState::Purchased || id.is_empty() {
            return Err(StoreError::NotFinishable);
        }
        self.complete(
            StoreRequest::Finish {
                id: PurchaseId(id.clone()),
            },
            message,
        );
        Ok(())
    }

    /// Consume a verified and delivered Play consumable. This also acknowledges it.
    ///
    /// # Errors
    /// Rejects pending, non-Play or known subscription purchases without sending an effect.
    #[cfg(not(target_os = "ios"))]
    pub fn consume_purchase(
        &mut self,
        purchase: &Purchase,
        message: impl FnOnce(Result<(), StoreError>) -> M + 'static,
    ) -> Result<(), StoreError> {
        match &purchase.proof {
            PurchaseProof::Play { token, .. }
                if !token.is_empty()
                    && purchase.state == PurchaseState::Purchased
                    && purchase.subscription.is_none() =>
            {
                self.complete(
                    StoreRequest::Consume {
                        id: PurchaseId(token.clone()),
                    },
                    message,
                );
                Ok(())
            }
            _ => Err(StoreError::NotFinishable),
        }
    }

    fn complete(
        &mut self,
        request: StoreRequest,
        message: impl FnOnce(Result<(), StoreError>) -> M + 'static,
    ) {
        self.store(request, |reply| {
            message(match reply {
                StoreReply::Finished => Ok(()),
                StoreReply::Error(error) => Err(error),
                _ => Err(StoreError::Failed),
            })
        });
    }
}
