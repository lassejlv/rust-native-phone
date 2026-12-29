use std::{collections::BTreeMap, fmt};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};
use url::Url;

use crate::{Commands, EffectKind, Reply};

#[cfg(test)]
mod tests;

/// A value from UserDefaults or SharedPreferences. These stores aren't encrypted.
#[derive(Clone, PartialEq)]
pub enum Preference {
    /// A switch.
    Bool(bool),
    /// An integer, without rounding through a float.
    Integer(i64),
    /// A floating-point number.
    Real(f64),
    /// A string.
    Text(String),
    /// Raw bytes.
    Data(Vec<u8>),
    /// An ordered array, or a sorted Android string set.
    List(Vec<Self>),
    /// A dictionary with string keys.
    Dictionary(BTreeMap<String, Self>),
}

/// Why a sign-in didn't complete.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignInError {
    /// The user dismissed the sheet.
    Cancelled,
    /// Another request is still open.
    Busy,
    /// The supplied configuration is invalid.
    InvalidRequest,
    /// The redirect or state didn't match, or the answer was malformed.
    InvalidCallback,
    /// The authorization server returned an OAuth error.
    Denied,
    /// The provider couldn't complete the operation.
    Unavailable,
}

impl fmt::Display for SignInError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Cancelled => "Sign-in cancelled",
            Self::Busy => "A sign-in is already open",
            Self::InvalidRequest => "Check the sign-in settings",
            Self::InvalidCallback => "The sign-in link didn't match the request",
            Self::Denied => "The provider declined sign-in",
            Self::Unavailable => "The sign-in service is unavailable",
        })
    }
}

impl std::error::Error for SignInError {}

/// A fresh, URL-safe 256-bit nonce. Verify it against the provider's signed token.
///
/// # Errors
/// Returns `Unavailable` if the system random source fails.
pub fn sign_in_nonce() -> Result<String, SignInError> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|_| SignInError::Unavailable)?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

/// Parameters sent to the native sign-in UI. Debug output omits the contents.
#[derive(Clone, PartialEq, Eq)]
pub enum SignInRequest {
    /// A PKCE authorization page and the base of its expected redirect.
    Browser {
        /// HTTPS URL with challenge, state and client parameters.
        url: String,
        /// App URL without query or fragment.
        redirect_uri: String,
    },
    /// A Sign in with Apple request carrying this nonce.
    #[cfg(not(target_os = "android"))]
    Apple(String),
    /// Ask Apple whether a user identifier is still authorized.
    #[cfg(not(target_os = "android"))]
    AppleCredentialState(String),
    /// Ask Credential Manager for a Google ID token.
    #[cfg(not(target_os = "ios"))]
    Google {
        /// Web client ID configured for the app's server.
        client_id: String,
        /// Value expected in the signed token.
        nonce: String,
    },
}

/// A callback URL from a system browser, before validation.
#[derive(Clone, PartialEq, Eq)]
pub struct BrowserLink(pub String);

/// A one-use authorization code request. Create a new one for every attempt.
pub struct OAuth {
    url: String,
    redirect_uri: String,
    state: String,
    verifier: String,
}

/// A redirect with a matching target and state. Exchange the code using the verifier.
#[derive(Clone, PartialEq, Eq)]
pub struct OAuthCallback {
    /// Full callback link, including any provider-specific query parameters.
    pub link: String,
    /// Decoded authorization code.
    pub code: String,
    /// The PKCE `code_verifier` for this request only.
    pub verifier: String,
}

/// A credential to verify with Apple on your server.
#[cfg(not(target_os = "android"))]
#[derive(Clone, PartialEq, Eq)]
pub struct AppleCredential {
    /// Opaque identifier for future credential checks.
    pub user: String,
    /// Signed identity token.
    pub identity_token: String,
    /// Short-lived code for the token exchange.
    pub authorization_code: String,
    /// Shared email address, typically only on the first sign-in.
    pub email: Option<String>,
    /// Shared given name, typically only on the first sign-in.
    pub given_name: Option<String>,
    /// Shared family name, typically only on the first sign-in.
    pub family_name: Option<String>,
}

/// Apple's current status for a previously returned user identifier.
#[cfg(not(target_os = "android"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppleCredentialState {
    /// Still authorized.
    Authorized,
    /// Access was revoked.
    Revoked,
    /// No credential for this user.
    NotFound,
    /// The app moved to another team. Migrate the user identifier.
    Transferred,
}

/// An ID token to verify on your server.
#[cfg(not(target_os = "ios"))]
#[derive(Clone, PartialEq, Eq)]
pub struct GoogleCredential {
    /// Signed JWT from Google.
    pub id_token: String,
}

macro_rules! redacted {
    ($($ty:ident),+) => {
        $(impl fmt::Debug for $ty {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_struct(stringify!($ty)).finish_non_exhaustive()
            }
        })+
    };
}

redacted!(Preference, SignInRequest, OAuth, OAuthCallback, BrowserLink);
#[cfg(not(target_os = "android"))]
redacted!(AppleCredential);
#[cfg(not(target_os = "ios"))]
redacted!(GoogleCredential);

fn web_url(url: &str) -> Option<Url> {
    let parsed = Url::parse(url).ok()?;
    (url.starts_with("https://")
        && parsed.host().is_some()
        && parsed.username().is_empty()
        && parsed.password().is_none()
        && !url.contains(['\\', '\n', '\r', '\t']))
    .then_some(parsed)
}

impl OAuth {
    /// Prepare an HTTPS authorization endpoint and an app redirect such as `notes://login`.
    /// Extra provider parameters can go in `endpoint`'s query.
    ///
    /// # Errors
    /// Fails for invalid configuration or if secure randomness isn't available.
    pub fn new(
        endpoint: &str,
        client_id: &str,
        redirect_uri: &str,
        scope: &str,
    ) -> Result<Self, SignInError> {
        let mut url = web_url(endpoint).ok_or(SignInError::InvalidRequest)?;
        let redirect = Url::parse(redirect_uri).map_err(|_| SignInError::InvalidRequest)?;
        if client_id.trim().is_empty()
            || url.fragment().is_some()
            || url.query_pairs().any(|(key, _)| {
                matches!(
                    key.as_ref(),
                    "client_id"
                        | "response_type"
                        | "redirect_uri"
                        | "scope"
                        | "state"
                        | "code_challenge"
                        | "code_challenge_method"
                        | "code_verifier"
                        | "client_secret"
                )
            })
            || redirect.as_str() != redirect_uri
            || matches!(
                redirect.scheme(),
                "about"
                    | "content"
                    | "data"
                    | "file"
                    | "http"
                    | "https"
                    | "intent"
                    | "javascript"
                    | "mailto"
            )
            || redirect.cannot_be_a_base()
            || !redirect.username().is_empty()
            || redirect.password().is_some()
            || redirect.query().is_some()
            || redirect.fragment().is_some()
        {
            return Err(SignInError::InvalidRequest);
        }
        let state = sign_in_nonce()?;
        let verifier = sign_in_nonce()?;
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        url.query_pairs_mut()
            .append_pair("response_type", "code")
            .append_pair("client_id", client_id)
            .append_pair("redirect_uri", redirect_uri)
            .append_pair("state", &state)
            .append_pair("code_challenge", &challenge)
            .append_pair("code_challenge_method", "S256");
        if !scope.is_empty() {
            url.query_pairs_mut().append_pair("scope", scope);
        }
        Ok(Self {
            url: url.into(),
            redirect_uri: redirect_uri.into(),
            state,
            verifier,
        })
    }
}

fn callback(
    BrowserLink(link): BrowserLink,
    redirect: &str,
    state: &str,
    verifier: String,
) -> Result<OAuthCallback, SignInError> {
    let invalid = SignInError::InvalidCallback;
    let (target, query) = link.split_once('?').ok_or(invalid)?;
    if target != redirect || link.contains('#') || link.chars().any(char::is_control) {
        return Err(invalid);
    }
    let mut returned_state = None;
    let mut code = None;
    let mut error = None;
    for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
        let slot = match key.as_ref() {
            "state" => &mut returned_state,
            "code" => &mut code,
            "error" => &mut error,
            _ => continue,
        };
        if value.is_empty() || slot.replace(value).is_some() {
            return Err(invalid);
        }
    }
    if returned_state.as_deref() != Some(state) || (error.is_some() && code.is_some()) {
        return Err(invalid);
    }
    if error.is_some() {
        return Err(SignInError::Denied);
    }
    let code = code.ok_or(invalid)?.into_owned();
    Ok(OAuthCallback {
        link,
        code,
        verifier,
    })
}

impl<M: 'static> Commands<M> {
    /// Present an HTTPS page in Safari View Controller or a Custom Tab.
    /// The message reports whether presentation started, not whether the page loaded.
    pub fn open_web_page(&mut self, url: &str, message: impl FnOnce(bool) -> M + 'static) {
        let url = web_url(url).map(String::from).unwrap_or_default();
        self.ask(EffectKind::OpenWebPage(url), |reply| match reply {
            Reply::Flag(opened) => Some(message(opened)),
            _ => None,
        });
    }

    /// Start an authorization code flow in the system browser and check its callback.
    pub fn sign_in_with_browser(
        &mut self,
        oauth: OAuth,
        message: impl FnOnce(Result<OAuthCallback, SignInError>) -> M + 'static,
    ) {
        let request = SignInRequest::Browser {
            url: oauth.url,
            redirect_uri: oauth.redirect_uri.clone(),
        };
        self.ask(EffectKind::SignIn(request), move |reply| match reply {
            Reply::BrowserSignIn(result) => Some(message(result.and_then(|link| {
                callback(link, &oauth.redirect_uri, &oauth.state, oauth.verifier)
            }))),
            _ => None,
        });
    }

    /// Send this nonce verbatim to Apple. Check the token and nonce on your server.
    #[cfg(not(target_os = "android"))]
    pub fn sign_in_with_apple(
        &mut self,
        nonce: impl Into<String>,
        message: impl FnOnce(Result<AppleCredential, SignInError>) -> M + 'static,
    ) {
        self.ask(
            EffectKind::SignIn(SignInRequest::Apple(nonce.into())),
            |reply| match reply {
                Reply::AppleSignIn(result) => Some(message(result)),
                _ => None,
            },
        );
    }

    /// Check an earlier Apple credential by its `user` identifier.
    #[cfg(not(target_os = "android"))]
    pub fn apple_credential_state(
        &mut self,
        user: impl Into<String>,
        message: impl FnOnce(Result<AppleCredentialState, SignInError>) -> M + 'static,
    ) {
        self.ask(
            EffectKind::SignIn(SignInRequest::AppleCredentialState(user.into())),
            |reply| match reply {
                Reply::AppleCredentialState(result) => Some(message(result)),
                _ => None,
            },
        );
    }

    /// Ask Android Credential Manager for a Google ID token for this web client ID.
    #[cfg(not(target_os = "ios"))]
    pub fn sign_in_with_google(
        &mut self,
        client_id: impl Into<String>,
        nonce: impl Into<String>,
        message: impl FnOnce(Result<GoogleCredential, SignInError>) -> M + 'static,
    ) {
        self.ask(
            EffectKind::SignIn(SignInRequest::Google {
                client_id: client_id.into(),
                nonce: nonce.into(),
            }),
            |reply| match reply {
                Reply::GoogleSignIn(result) => Some(message(result)),
                _ => None,
            },
        );
    }

    /// Read a value without changing its native type. Missing or unsupported values yield `None`.
    pub fn read_preference(
        &mut self,
        key: impl Into<String>,
        message: impl FnOnce(Option<Preference>) -> M + 'static,
    ) {
        self.ask(
            EffectKind::ReadPreference(key.into()),
            |reply| match reply {
                Reply::Preference(value) => Some(message(value)),
                _ => None,
            },
        );
    }
}
