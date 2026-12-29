use std::cell::RefCell;

use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::{rc::Retained, runtime::Bool};
use objc2_foundation::{NSBundle, NSError, NSString, ns_string};
use objc2_local_authentication::{LAContext, LAError, LAErrorDomain, LAPolicy};
use rust_native_phone_core::{AuthenticationError as Error, AuthenticationPolicy, Reply, Token};

use crate::effects::reply;

thread_local! {
    static ACTIVE: RefCell<Option<(Token, Retained<LAContext>)>> = const { RefCell::new(None) };
}

fn failure(error: &NSError) -> Error {
    // SAFETY: LocalAuthentication exports this immutable error domain on iOS.
    if !error.domain().isEqualToString(unsafe { LAErrorDomain }) {
        return Error::Unavailable;
    }
    match LAError(error.code()) {
        LAError::AuthenticationFailed => Error::Denied,
        LAError::BiometryNotEnrolled | LAError::PasscodeNotSet => Error::NotEnrolled,
        LAError::BiometryLockout => Error::LockedOut,
        LAError::UserCancel | LAError::UserFallback => Error::Cancelled,
        LAError::AppCancel | LAError::SystemCancel | LAError::NotInteractive => Error::Interrupted,
        _ => Error::Unavailable,
    }
}

fn prepare(policy: AuthenticationPolicy) -> Result<(Retained<LAContext>, LAPolicy), Error> {
    let configured = NSBundle::mainBundle()
        .objectForInfoDictionaryKey(ns_string!("NSFaceIDUsageDescription"))
        .is_some_and(|value| {
            value
                .downcast_ref::<NSString>()
                .is_some_and(|s| !s.to_string().trim().is_empty())
        });
    if !configured {
        return Err(Error::NotConfigured);
    }
    let policy = match policy {
        AuthenticationPolicy::BiometricsOnly => LAPolicy::DeviceOwnerAuthenticationWithBiometrics,
        AuthenticationPolicy::BiometricsOrDeviceCredential => LAPolicy::DeviceOwnerAuthentication,
    };
    // SAFETY: This is a fresh context with a supported policy, outside any LA reply block.
    let context = unsafe {
        let context = LAContext::new();
        context
            .canEvaluatePolicy_error(policy)
            .map_err(|error| failure(&error))?;
        context
    };
    Ok((context, policy))
}

pub(crate) fn check(token: Token, policy: AuthenticationPolicy) {
    reply(
        token,
        Reply::AuthenticationAvailability(prepare(policy).map(|_| ())),
    );
}

fn take(token: Token) -> Option<Retained<LAContext>> {
    ACTIVE.with_borrow_mut(|active| active.take_if(|(id, _)| *id == token).map(|(_, ctx)| ctx))
}

pub(crate) fn cancel(token: Token) {
    if let Some(context) = take(token) {
        // SAFETY: The matching retained context is alive until invalidation returns.
        unsafe { context.invalidate() };
    }
}

pub(crate) fn authenticate(token: Token, policy: AuthenticationPolicy, reason: &str) {
    let ready = if reason.trim().is_empty() {
        Err(Error::InvalidReason)
    } else if ACTIVE.with_borrow(Option::is_some) {
        Err(Error::Busy)
    } else {
        prepare(policy)
    };
    let (context, policy) = match ready {
        Ok(ready) => ready,
        Err(error) => return reply(token, Reply::Authentication(Err(error))),
    };
    let completion = RcBlock::new(move |success: Bool, error: *mut NSError| {
        // SAFETY: The nullable error is borrowed only for the duration of this callback.
        let error = unsafe { error.as_ref() };
        let result = match error {
            Some(error) => Err(failure(error)),
            None if success.as_bool() => Ok(()),
            None => Err(Error::Unavailable),
        };
        DispatchQueue::main().exec_async(move || {
            if take(token).is_some() {
                reply(token, Reply::Authentication(result));
            }
        });
    });
    ACTIVE.set(Some((token, context.clone())));
    // SAFETY: The reason is nonblank. LA copies the block, which captures only a token;
    // the retained context and runtime are accessed exclusively on the main queue.
    unsafe {
        if policy == LAPolicy::DeviceOwnerAuthenticationWithBiometrics {
            context.setLocalizedFallbackTitle(Some(ns_string!("")));
        }
        context.evaluatePolicy_localizedReason_reply(
            policy,
            &NSString::from_str(reason),
            &completion,
        );
    }
}
