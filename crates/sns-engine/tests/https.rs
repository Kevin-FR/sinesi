//! HTTPS lesson runs over the same simulated TCP and browser as HTTP.
use base64::{Engine as _, engine::general_purpose::STANDARD};
use sns_apps::{BrowserView, TlsView};
use sns_engine::{Engine, Limits};
use sns_model::*;

fn scenario() -> Scenario {
    serde_json::from_str(include_str!(
        "../../../fixtures/valid/https-classroom-scenario.json"
    ))
    .unwrap()
}

fn engine(scenario: Scenario) -> Engine {
    Engine::new(scenario, None, Limits::default()).unwrap()
}

fn view(engine: &Engine, host: &str) -> BrowserView {
    engine
        .apps()
        .views(engine.project())
        .into_iter()
        .find(|view| view.device.as_str() == host)
        .unwrap()
        .applications
        .into_iter()
        .find(|app| app.software == "web_browser")
        .unwrap()
        .browser
}

#[test]
fn https_uses_simulated_tcp_and_keeps_application_bytes_opaque() {
    let mut engine = engine(scenario());
    engine.run(100_000, Some(3_000_000)).unwrap();
    let trusted = view(&engine, "host-a");
    assert_eq!(trusted.tls, Some(TlsView::Established));
    assert_eq!(trusted.status, 200);
    assert!(trusted.html.contains("École"));
    assert!(trusted.images.keys().any(|url| url.starts_with("https://")));
    let untrusted = view(&engine, "host-c");
    assert_eq!(
        untrusted.tls,
        Some(TlsView::Rejected("tls.unknown_issuer".into()))
    );
    assert_eq!(untrusted.status, 0);
    assert!(!untrusted.loading);

    let all_handshake_messages = [
        "client_hello",
        "server_hello",
        "certificate",
        "key_exchange",
        "finished",
    ];
    for message in all_handshake_messages {
        assert!(engine.trace().iter().any(|fact| fact.kind == "tls.handshake.sent" && fact.payload["message"] == message));
    }
    let encrypted = engine
        .trace()
        .iter()
        .find(|fact| {
            fact.kind == "tls.application_data" && fact.correlation_id.as_str() == "trusted-client"
        })
        .unwrap();
    let ciphertext = encrypted.payload["ciphertext_base64"].as_str().unwrap();
    assert!(!encrypted.payload.contains_key("classroom_key"));
    let socket = Id::new(encrypted.payload["socket"].as_str().unwrap()).unwrap();
    let keys = engine.apps().classroom_keys();
    let key = keys[&(encrypted.device_id.clone(), socket)];
    assert_eq!(encrypted.event_schema_version, 13);
    assert!(!STANDARD.decode(ciphertext).unwrap().starts_with(b"GET /"));
    assert!(
        sns_apps::preview_tls_classroom(ciphertext, key)
            .unwrap()
            .starts_with(b"GET /")
    );
    assert!(
        !engine
            .trace()
            .iter()
            .any(|fact| fact.kind.starts_with("http."))
    );
    let checkpoint = engine.checkpoint().unwrap();
    let restored = checkpoint.restore().unwrap();
    assert_eq!(keys, restored.apps().classroom_keys());
    assert_eq!(engine.canonical_trace(), restored.canonical_trace());
    assert_eq!(
        engine.canonical_trace(),
        engine
            .recording()
            .unwrap()
            .replay()
            .unwrap()
            .canonical_trace()
    );
}

#[test]
fn https_synthetic_certificate_failures_have_distinct_reasons() {
    for code in [
        "tls.name_mismatch",
        "tls.expired",
        "tls.not_yet_valid",
        "tls.invalid_signature",
    ] {
        let mut scenario = scenario();
        let certificate = scenario
            .project
            .resources
            .iter_mut()
            .find(|resource| resource.id.as_str() == "certificate-ecole")
            .unwrap();
        let mut decoded: TlsCertificate =
            serde_json::from_slice(&STANDARD.decode(&certificate.data_base64).unwrap()).unwrap();
        match code {
            "tls.name_mismatch" => decoded.name = "autre.ecole.test".into(),
            "tls.expired" => decoded.valid_until_us = Decimal(100),
            "tls.not_yet_valid" => decoded.valid_from_us = Decimal(10_000_000),
            _ => decoded.signature = decoded.signature.wrapping_add(1),
        }
        certificate.data_base64 = STANDARD.encode(serde_json::to_vec(&decoded).unwrap());
        let mut engine = engine(scenario);
        engine.run(100_000, Some(2_000_000)).unwrap();
        let browser = view(&engine, "host-a");
        assert_eq!(browser.tls, Some(TlsView::Rejected(code.into())));
        assert_eq!(browser.status, 0);
        assert!(
            !engine
                .trace()
                .iter()
                .any(|fact| fact.kind == "tls.application_data"
                    && fact.correlation_id.as_str() == "trusted-client")
        );
        assert!(
            engine
                .trace()
                .iter()
                .any(|fact| fact.kind == "tls.connection.rejected"
                    && fact.correlation_id.as_str() == "trusted-client"
                    && fact.payload["reason"] == code)
        );
    }
}

#[test]
fn https_resumes_an_open_session_without_serializing_toy_private_values() {
    let mut original = engine(scenario());
    while !original
        .trace()
        .iter()
        .any(|fact| fact.kind == "tls.handshake.established" && fact.payload["role"] == "server")
    {
        assert_eq!(original.pump(1, Some(2_000_000)).unwrap().0, 1);
    }
    let checkpoint = original.checkpoint().unwrap();
    let state = serde_json::to_string(&checkpoint.runtime_state).unwrap();
    for key in ["secret", "session_key", "classroom_key", "classroom_keys"] {
        assert!(!state.contains(&format!("\"{key}\"")), "{key}");
    }
    let mut restored = checkpoint.restore().unwrap();
    for engine in [&mut original, &mut restored] {
        engine.run(10_000, Some(3_000_000)).unwrap();
        assert_eq!(view(engine, "host-a").status, 200);
    }
    assert_eq!(
        original.apps().classroom_keys(),
        restored.apps().classroom_keys()
    );
    assert_eq!(original.canonical_trace(), restored.canonical_trace());
}
