use super::*;
use crate::{App, Tester};

type Answer = Result<OAuthCallback, SignInError>;

enum Msg {
    Begin,
    Finished(Answer),
}

fn launch() -> Tester<Vec<Answer>, Msg> {
    Tester::new(App::new(
        Vec::new(),
        |_, v| {
            v.button("Login", Msg::Begin);
        },
        |answers, msg, commands| match msg {
            Msg::Begin => {
                let oauth = OAuth::new(
                    "https://example.org/authorize?prompt=select_account",
                    "public & mobile",
                    "sample://callback",
                    "openid email",
                )
                .unwrap();
                commands.sign_in_with_browser(oauth, Msg::Finished);
            }
            Msg::Finished(answer) => answers.push(answer),
        },
    ))
}

#[test]
fn delivers_the_link_and_the_verifier_that_matches_the_outgoing_challenge() {
    let mut app = launch();
    app.tap("Login");
    let request = app.take_sign_ins().pop().unwrap();
    let EffectKind::SignIn(SignInRequest::Browser { url, redirect_uri }) = &request.kind else {
        panic!("expected browser sign-in")
    };
    let url = Url::parse(url).unwrap();
    let parameters = url.query_pairs().collect::<BTreeMap<_, _>>();
    assert_eq!(parameters["response_type"], "code");
    assert_eq!(parameters["prompt"], "select_account");
    assert_eq!(parameters["client_id"], "public & mobile");
    assert_eq!(parameters["redirect_uri"], "sample://callback");
    assert_eq!(parameters["scope"], "openid email");
    assert_eq!(parameters["code_challenge_method"], "S256");
    let state = &parameters["state"];
    assert!(!format!("{request:?}").contains(state.as_ref()));
    let link = format!("{redirect_uri}?code=one%2Btwo&state={state}&session_state=ok");
    let reply = Reply::BrowserSignIn(Ok(BrowserLink(link.clone())));
    assert!(!format!("{reply:?}").contains("one"));
    app.answer(&request, reply.clone());
    app.answer(&request, reply);
    let answers = app.state();
    assert_eq!(answers.len(), 1);
    let callback = answers[0].as_ref().unwrap();
    assert_eq!(callback.link, link);
    assert_eq!(callback.code, "one+two");
    assert_eq!(callback.verifier.len(), 43);
    assert!(!url.as_str().contains(&callback.verifier));
    assert!(!format!("{callback:?}").contains(&callback.verifier));
    assert_eq!(
        URL_SAFE_NO_PAD.encode(Sha256::digest(callback.verifier.as_bytes())),
        parameters["code_challenge"]
    );
}

#[test]
fn callback_needs_one_matching_state_target_and_code() {
    let answer = |link: &str| {
        callback(
            BrowserLink(link.into()),
            "sample://login",
            "abc",
            "verifier".into(),
        )
    };
    for link in [
        "sample://login/extra?state=abc&code=test",
        "sample://login?code=test",
        "sample://login?state=abc&state=abc&code=test",
        "sample://login?state=abc&code=test&code=two",
        "sample://login?state=abc&code=",
        "sample://login?state=abc&code=test#error",
        "sample://login?state=abc&code=test&error=denied",
        "sample://login?state=other&error=denied",
    ] {
        assert_eq!(answer(link), Err(SignInError::InvalidCallback), "{link}");
    }
    assert_eq!(
        answer("sample://login?state=abc&error=access_denied"),
        Err(SignInError::Denied)
    );
}

#[test]
fn every_attempt_has_fresh_state_and_verifier() {
    let new = || OAuth::new("https://example.org/auth", "public", "demo:/login", "").unwrap();
    let first = new();
    let second = new();
    assert_ne!(first.state, second.state);
    assert_ne!(first.verifier, second.verifier);
    assert_ne!(first.verifier, first.state);
    let mut app = launch();
    app.tap("Login");
    app.reply(Reply::BrowserSignIn(Err(SignInError::Cancelled)));
    assert_eq!(*app.state(), [Err(SignInError::Cancelled)]);
}

#[test]
fn rejects_non_https_pages_and_conflicting_authorization_parameters() {
    for url in [
        "http://example.org",
        "file:///note",
        "javascript:void(0)",
        "https://",
    ] {
        assert!(web_url(url).is_none());
    }
    for url in [
        "https://example.org/?state=old",
        "https://example.org/?code_challenge=old",
        "https://example.org/?client_secret=bad",
        "https://example.org/#fragment",
    ] {
        assert!(OAuth::new(url, "demo", "sample://login", "").is_err());
    }
    for redirect in [
        "https://example.org",
        "sample://login?a=b",
        "javascript:test",
    ] {
        assert!(OAuth::new("https://example.org", "demo", redirect, "").is_err());
    }
}
