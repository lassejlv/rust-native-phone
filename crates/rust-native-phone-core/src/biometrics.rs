use std::fmt;

use crate::{Commands, EffectKind, Reply, Token};

/// Which ways the system may verify the device owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AuthenticationPolicy {
    /// Face ID or Touch ID on iOS, Class 3 (strong) biometrics on Android.
    BiometricsOnly,
    /// Also accept the device passcode, PIN, pattern or password, even without biometrics.
    /// Requires Android 11 or later on Android.
    BiometricsOrDeviceCredential,
}

/// Handle for cancelling a pending [`Commands::authenticate`] prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AuthenticationId(Token);

/// Why a local authentication policy couldn't be used or the prompt didn't succeed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AuthenticationError {
    /// The app didn't opt in to local authentication.
    NotConfigured,
    /// Hardware, OS support or access to the requested method is unavailable.
    Unavailable,
    /// The system can't determine availability without an actual prompt.
    #[cfg(not(target_os = "ios"))]
    Indeterminate,
    /// No suitable biometric or device credential is set up.
    NotEnrolled,
    /// The system has locked biometrics after too many failures.
    LockedOut,
    /// The system refused access or rejected authentication.
    Denied,
    /// The user dismissed the system prompt.
    Cancelled,
    /// The system interrupted or timed out the prompt.
    Interrupted,
    /// Another local authentication prompt is still active.
    Busy,
    /// A prompt needs a nonblank reason to show the user.
    InvalidReason,
}

impl fmt::Display for AuthenticationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotConfigured => "Local authentication isn't configured for this app",
            Self::Unavailable => "This authentication method is unavailable",
            #[cfg(not(target_os = "ios"))]
            Self::Indeterminate => "The device can't check availability without a prompt",
            Self::NotEnrolled => "No matching authentication method is set up",
            Self::LockedOut => "Biometrics are locked",
            Self::Denied => "Authentication denied",
            Self::Cancelled => "Authentication cancelled",
            Self::Interrupted => "Authentication interrupted",
            Self::Busy => "Another authentication prompt is open",
            Self::InvalidReason => "A reason is required for authentication",
        })
    }
}

impl std::error::Error for AuthenticationError {}

impl<M: 'static> Commands<M> {
    /// Check a policy without showing a prompt. Availability is not authentication.
    pub fn authentication_availability(
        &mut self,
        policy: AuthenticationPolicy,
        message: impl FnOnce(Result<(), AuthenticationError>) -> M + 'static,
    ) {
        self.ask(
            EffectKind::AuthenticationAvailability(policy),
            |reply| match reply {
                Reply::AuthenticationAvailability(result) => Some(message(result)),
                _ => None,
            },
        );
    }

    /// Ask the system to verify the device owner for a specific, localized reason.
    ///
    /// Success means the system accepted the selected policy, not that a particular
    /// account signed in or that a key was unlocked. User cancellation returns
    /// [`AuthenticationError::Cancelled`]. Keep the id to dismiss the prompt yourself.
    pub fn authenticate(
        &mut self,
        policy: AuthenticationPolicy,
        reason: impl Into<String>,
        message: impl FnOnce(Result<(), AuthenticationError>) -> M + 'static,
    ) -> AuthenticationId {
        AuthenticationId(self.ask(
            EffectKind::Authenticate {
                policy,
                reason: reason.into(),
            },
            |reply| match reply {
                Reply::Authentication(result) => Some(message(result)),
                _ => None,
            },
        ))
    }

    /// Dismiss this prompt without delivering a message, even if a result is in flight.
    /// Has no effect if the request already finished.
    pub fn cancel_authentication(&mut self, id: AuthenticationId) {
        self.push(EffectKind::CancelAuthentication(id.0));
    }
}
