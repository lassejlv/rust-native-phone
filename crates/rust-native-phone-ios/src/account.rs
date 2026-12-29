use std::cell::RefCell;

use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class,
    encode::Encoding,
    extern_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, NSObjectProtocol, ProtocolObject},
};
use objc2_authentication_services::{
    ASAuthorization, ASAuthorizationAppleIDButtonStyle, ASAuthorizationAppleIDButtonType,
    ASAuthorizationAppleIDCredential, ASAuthorizationAppleIDProvider,
    ASAuthorizationAppleIDProviderCredentialState as Status, ASAuthorizationController,
    ASAuthorizationControllerDelegate, ASAuthorizationControllerPresentationContextProviding,
    ASAuthorizationError, ASAuthorizationRequest, ASAuthorizationScopeEmail,
    ASAuthorizationScopeFullName, ASWebAuthenticationPresentationContextProviding,
    ASWebAuthenticationSession, ASWebAuthenticationSessionErrorCode,
};
use objc2_foundation::{
    NSArray, NSData, NSDictionary, NSError, NSNumber, NSObject, NSString, NSURL, NSUserDefaults,
};
use objc2_ui_kit::{UIControl, UIResponder, UIView, UIViewController, UIWindow};
use rust_native_phone_core::{
    AppleCredential, AppleCredentialState, BrowserLink, Preference, Reply, SignInError,
    SignInRequest, Token,
};

use crate::{
    backend::Uikit,
    effects::{reply, reply_from_any_thread},
};

#[link(name = "SafariServices", kind = "framework")]
unsafe extern "C" {}

extern_class!(
    #[unsafe(super(UIViewController, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    struct SFSafariViewController;
);

extern_class!(
    #[unsafe(super(UIControl, UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    struct ASAuthorizationAppleIDButton;
);

pub(crate) fn apple_button(mtm: MainThreadMarker) -> Retained<UIControl> {
    // SAFETY: This is the iOS UIControl initializer; the generated class is macOS-only.
    let button: Retained<ASAuthorizationAppleIDButton> = unsafe {
        msg_send![ASAuthorizationAppleIDButton::alloc(mtm),
            initWithAuthorizationButtonType: ASAuthorizationAppleIDButtonType::SignIn,
            authorizationButtonStyle: ASAuthorizationAppleIDButtonStyle::Black]
    };
    Retained::into_super(button)
}

pub(crate) fn web_page(backend: &Uikit, token: Token, url: &str, mtm: MainThreadMarker) {
    let front = backend.front();
    let Some(url) = NSURL::URLWithString(&NSString::from_str(url))
        .filter(|_| url.starts_with("https://") && front.view().and_then(|v| v.window()).is_some())
    else {
        reply(token, Reply::Flag(false));
        return;
    };
    // SAFETY: Safari requires an absolute HTTP(S) URL. Core has checked and normalized it.
    let page: Retained<SFSafariViewController> =
        unsafe { msg_send![SFSafariViewController::alloc(mtm), initWithURL: &*url] };
    front.presentViewController_animated_completion(&page, true, None);
    reply(token, Reply::Flag(true));
}

struct Context {
    token: Token,
    window: Retained<UIWindow>,
}

struct Session {
    listener: Retained<Listener>,
    _controller: Retained<NSObject>,
}

thread_local! {
    static ACTIVE: RefCell<Option<Session>> = const { RefCell::new(None) };
}

define_class!(
    // SAFETY: NSObject allows subclassing, and the delegate lives on the main thread.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RNPAuthorizationListener"]
    #[ivars = Context]
    struct Listener;

    // SAFETY: NSObject provides the protocol's methods.
    unsafe impl NSObjectProtocol for Listener {}

    impl Listener {
        #[unsafe(method_id(presentationAnchorForAuthorizationController:))]
        fn apple_anchor(&self, _: &ASAuthorizationController) -> Retained<UIWindow> {
            self.ivars().window.clone()
        }

        #[unsafe(method_id(presentationAnchorForWebAuthenticationSession:))]
        fn web_anchor(&self, _: &ASWebAuthenticationSession) -> Retained<UIWindow> {
            self.ivars().window.clone()
        }
    }

    // SAFETY: apple_anchor implements the iOS selector omitted by the macOS bindings.
    unsafe impl ASAuthorizationControllerPresentationContextProviding for Listener {}

    // SAFETY: web_anchor implements the matching iOS selector returning UIWindow.
    unsafe impl ASWebAuthenticationPresentationContextProviding for Listener {}

    // SAFETY: Both signatures match the delegate protocol.
    unsafe impl ASAuthorizationControllerDelegate for Listener {
        #[unsafe(method(authorizationController:didCompleteWithAuthorization:))]
        fn authorized(&self, _: &ASAuthorizationController, authorization: &ASAuthorization) {
            let result = credential(authorization).ok_or(SignInError::Unavailable);
            finish(self.ivars().token, Reply::AppleSignIn(result));
        }

        #[unsafe(method(authorizationController:didCompleteWithError:))]
        fn failed(&self, _: &ASAuthorizationController, error: &NSError) {
            let reason = if error.code() == ASAuthorizationError::Canceled.0 {
                SignInError::Cancelled
            } else {
                SignInError::Unavailable
            };
            finish(self.ivars().token, Reply::AppleSignIn(Err(reason)));
        }
    }
);

fn finish(token: Token, result: Reply) {
    DispatchQueue::main().exec_async(move || {
        if ACTIVE.with_borrow(|slot| {
            slot.as_ref()
                .is_some_and(|s| s.listener.ivars().token == token)
        }) {
            ACTIVE.take();
            reply(token, result);
        }
    });
}

pub(crate) fn sign_in(
    backend: &Uikit,
    token: Token,
    request: SignInRequest,
    mtm: MainThreadMarker,
) {
    let listener = || {
        if ACTIVE.with_borrow(Option::is_some) {
            return Err(SignInError::Busy);
        }
        let window = backend
            .front()
            .view()
            .and_then(|v| v.window())
            .ok_or(SignInError::Unavailable)?;
        let this = Listener::alloc(mtm).set_ivars(Context { token, window });
        // SAFETY: Initialize NSObject after installing the ivars.
        Ok(unsafe { msg_send![super(this), init] })
    };
    match request {
        SignInRequest::Apple(nonce) => {
            if let Err(error) = listener().and_then(|listener| apple(listener, &nonce)) {
                reply(token, Reply::AppleSignIn(Err(error)));
            }
        }
        SignInRequest::Browser { url, redirect_uri } => {
            if let Err(error) =
                listener().and_then(|listener| browser(listener, &url, &redirect_uri))
            {
                reply(token, Reply::BrowserSignIn(Err(error)));
            }
        }
        SignInRequest::AppleCredentialState(user) => check_apple(token, &user),
    }
}

fn apple(listener: Retained<Listener>, nonce: &str) -> Result<(), SignInError> {
    if nonce.trim().is_empty() {
        return Err(SignInError::InvalidRequest);
    }
    // SAFETY: Apple supplies the scopes. ACTIVE owns the weak delegate and provider until completion.
    unsafe {
        let request = ASAuthorizationAppleIDProvider::new().createRequest();
        request.setNonce(Some(&NSString::from_str(nonce)));
        request.setRequestedScopes(Some(&NSArray::from_slice(&[
            ASAuthorizationScopeEmail,
            ASAuthorizationScopeFullName,
        ])));
        let requests = NSArray::<ASAuthorizationRequest>::from_slice(&[&request]);
        let controller = ASAuthorizationController::initWithAuthorizationRequests(
            ASAuthorizationController::alloc(),
            &requests,
        );
        controller.setDelegate(Some(ProtocolObject::from_ref(&*listener)));
        controller.setPresentationContextProvider(Some(ProtocolObject::from_ref(&*listener)));
        ACTIVE.replace(Some(Session {
            listener,
            _controller: Retained::into_super(controller.clone()),
        }));
        controller.performRequests();
    }
    Ok(())
}

fn credential(authorization: &ASAuthorization) -> Option<AppleCredential> {
    // SAFETY: The credential's class is checked before accessing its immutable properties.
    unsafe {
        let raw = authorization.credential();
        let object: &AnyObject = raw.as_ref();
        let credential = object.downcast_ref::<ASAuthorizationAppleIDCredential>()?;
        let name = credential.fullName();
        Some(AppleCredential {
            user: credential.user().to_string(),
            identity_token: String::from_utf8(credential.identityToken()?.to_vec()).ok()?,
            authorization_code: String::from_utf8(credential.authorizationCode()?.to_vec()).ok()?,
            email: credential.email().map(|s| s.to_string()),
            given_name: name
                .as_ref()
                .and_then(|n| n.givenName())
                .map(|s| s.to_string()),
            family_name: name
                .as_ref()
                .and_then(|n| n.familyName())
                .map(|s| s.to_string()),
        })
    }
}

fn check_apple(token: Token, user: &str) {
    let completion = RcBlock::new(move |status: Status, error: *mut NSError| {
        let result = match status {
            Status::NotFound => Ok(AppleCredentialState::NotFound),
            _ if !error.is_null() => Err(SignInError::Unavailable),
            Status::Authorized => Ok(AppleCredentialState::Authorized),
            Status::Transferred => Ok(AppleCredentialState::Transferred),
            Status::Revoked => Ok(AppleCredentialState::Revoked),
            _ => Err(SignInError::Unavailable),
        };
        reply_from_any_thread(token, Reply::AppleCredentialState(result));
    });
    // SAFETY: The provider copies the block, which only captures a token.
    unsafe {
        ASAuthorizationAppleIDProvider::new()
            .getCredentialStateForUserID_completion(&NSString::from_str(user), &completion);
    }
}

#[expect(
    deprecated,
    reason = "the callback object initializer requires iOS 17.4"
)]
fn browser(listener: Retained<Listener>, url: &str, redirect: &str) -> Result<(), SignInError> {
    let token = listener.ivars().token;
    let url = NSURL::URLWithString(&NSString::from_str(url)).ok_or(SignInError::InvalidRequest)?;
    let (scheme, _) = redirect
        .split_once(':')
        .ok_or(SignInError::InvalidRequest)?;
    let completion = RcBlock::new(move |url: *mut NSURL, error: *mut NSError| {
        // SAFETY: Both pointers are valid or null until this callback returns.
        let (url, error) = unsafe { (url.as_ref(), error.as_ref()) };
        let result = if let Some(error) = error {
            if error.code() == ASWebAuthenticationSessionErrorCode::CanceledLogin.0 {
                Err(SignInError::Cancelled)
            } else {
                Err(SignInError::Unavailable)
            }
        } else {
            url.and_then(NSURL::absoluteString)
                .map(|url| BrowserLink(url.to_string()))
                .ok_or(SignInError::InvalidCallback)
        };
        finish(token, Reply::BrowserSignIn(result));
    });
    // SAFETY: The session copies completion. ACTIVE keeps its weak presentation provider alive.
    unsafe {
        let session = ASWebAuthenticationSession::initWithURL_callbackURLScheme_completionHandler(
            ASWebAuthenticationSession::alloc(),
            &url,
            Some(&NSString::from_str(scheme)),
            RcBlock::as_ptr(&completion),
        );
        session.setPresentationContextProvider(Some(ProtocolObject::from_ref(&*listener)));
        ACTIVE.replace(Some(Session {
            listener,
            _controller: Retained::into_super(session.clone()),
        }));
        if !session.start() {
            ACTIVE.take();
            return Err(SignInError::Unavailable);
        }
    }
    Ok(())
}

pub(crate) fn preference(key: &str) -> Option<Preference> {
    let value = NSUserDefaults::standardUserDefaults().objectForKey(&NSString::from_str(key))?;
    decode(&value, 0)
}

fn decode(value: &AnyObject, depth: usize) -> Option<Preference> {
    if depth > 64 {
        return None;
    }
    if let Some(text) = value.downcast_ref::<NSString>() {
        return Some(Preference::Text(text.to_string()));
    }
    if let Some(data) = value.downcast_ref::<NSData>() {
        return Some(Preference::Data(data.to_vec()));
    }
    if let Some(number) = value.downcast_ref::<NSNumber>() {
        return Some(
            if std::ptr::eq(number, &*NSNumber::new_bool(number.boolValue())) {
                Preference::Bool(number.boolValue())
            } else if matches!(number.encoding(), Encoding::Float | Encoding::Double) {
                Preference::Real(number.doubleValue())
            } else {
                Preference::Integer(number.longLongValue())
            },
        );
    }
    if let Some(list) = value.downcast_ref::<NSArray>() {
        return list
            .iter()
            .map(|item| decode(&item, depth + 1))
            .collect::<Option<_>>()
            .map(Preference::List);
    }
    let dictionary = value.downcast_ref::<NSDictionary>()?;
    let mut entries = std::collections::BTreeMap::new();
    for key in dictionary.allKeys().iter() {
        let name = key.downcast_ref::<NSString>()?;
        let item = dictionary.objectForKey(&key)?;
        entries.insert(name.to_string(), decode(&item, depth + 1)?);
    }
    Some(Preference::Dictionary(entries))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_property_list_distinguishes_one_from_true_and_preserves_bytes() {
        let list = NSArray::<AnyObject>::from_slice(&[
            &NSNumber::new_bool(true),
            &NSNumber::new_i64(1),
            &NSNumber::new_f64(1.25),
            &NSData::with_bytes(&[0, 255]),
        ]);
        let dictionary = NSDictionary::<NSString, NSArray>::from_slices(
            &[&*NSString::from_str("values")],
            &[&list],
        );
        assert_eq!(
            decode(&dictionary, 0),
            Some(Preference::Dictionary(
                [(
                    "values".into(),
                    Preference::List(vec![
                        Preference::Bool(true),
                        Preference::Integer(1),
                        Preference::Real(1.25),
                        Preference::Data(vec![0, 255]),
                    ])
                )]
                .into()
            ))
        );
    }
}
