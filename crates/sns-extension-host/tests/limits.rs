//! Bounds of the pedagogical host that do not need a simulated network.
use sns_extension_host::{Capability, Manifest, Role};
use sns_model::EXTENSION_TRANSFORM_API_VERSION;

fn server(source: &str) -> Manifest {
    let mut manifest = Manifest::template(Role::Server, "Écho".into());
    manifest.sources.insert("handler.sns".into(), source.into());
    manifest
}

#[test]
fn names_count_characters_and_refuse_format_characters() {
    let mut manifest = server("input\nreturn\n");
    manifest.name = "é".repeat(128);
    assert!(manifest.compile().is_ok(), "128 accented characters fit");
    manifest.name = "é".repeat(129);
    assert_eq!(
        manifest.compile().unwrap_err().code,
        "extension.invalid_manifest"
    );
    manifest.name = "abc\u{202E}gpj.exe".into();
    assert_eq!(
        manifest.compile().unwrap_err().code,
        "extension.invalid_manifest"
    );
}

#[test]
fn events_refuse_format_characters() {
    let mut manifest = server("event \"ok\u{200F}\"\nreturn\n");
    manifest
        .capabilities
        .insert(sns_extension_host::Capability::Events);
    assert_eq!(manifest.compile().unwrap_err().code, "extension.syntax");
}

#[test]
fn copied_bytes_are_bounded_by_the_memory_budget() {
    let mut manifest = server("input\ninput\ninput\ninput\ninput\nreturn\n");
    manifest.memory_bytes = 1000;
    let program = manifest.compile().unwrap();
    // Four copies of 250 bytes fit in 4 × 1000; five copies of 900 do not.
    let small = program
        .run(&[b'a'; 250], 0, |_| None, |_, _| unreachable!())
        .unwrap();
    assert_eq!(small.bytes.len(), 250);
    assert_eq!(
        program
            .run(&[b'a'; 900], 0, |_| None, |_, _| unreachable!())
            .err(),
        Some("extension.quota")
    );
}

#[test]
fn checkpoint_form_names_the_program_without_its_body() {
    let program = server(&format!("text \"{}\"\nreturn\n", "x".repeat(20_000)))
        .compile()
        .unwrap();
    let json = serde_json::to_string(&program).unwrap();
    assert!(json.len() < 200, "{json}");
    assert!(json.contains("\"entry\":"), "{json}");
}

#[test]
fn session_instructions_require_a_tcp_server_and_a_supported_api() {
    for source in [
        "input\naccumulate \"invalid\"\nreturn",
        "input\nbroadcast\nreturn",
    ] {
        let mut manifest = server(source);
        assert_eq!(manifest.compile().unwrap_err().code, "extension.syntax");
        manifest.version = 2;
        assert!(manifest.compile().is_ok());
        manifest.version = EXTENSION_TRANSFORM_API_VERSION;
        assert!(manifest.compile().is_ok());
        manifest.role = Role::Client;
        assert_eq!(manifest.compile().unwrap_err().code, "extension.syntax");
        manifest.version = 2;
        assert_eq!(
            manifest.compile().unwrap_err().code,
            "extension.invalid_manifest"
        );
    }
}

#[test]
fn transformation_checks_version_declared_capability_and_copy_budget() {
    let transform = r#"transform {"method":"caesar","shift":3,"decrypt":false}"#;
    let mut manifest = server(&format!("input\n{transform}\n{transform}\nreturn"));
    for version in [1, 2] {
        manifest.version = version;
        assert_eq!(manifest.compile().unwrap_err().code, "extension.syntax");
        manifest.capabilities.insert(Capability::Transform);
        assert_eq!(
            manifest.compile().unwrap_err().code,
            "extension.capability_denied"
        );
        manifest.capabilities.remove(&Capability::Transform);
    }
    manifest.version = EXTENSION_TRANSFORM_API_VERSION;
    assert_eq!(
        manifest.compile().unwrap_err().code,
        "extension.capability_denied"
    );
    manifest.capabilities.insert(Capability::Transform);
    manifest.memory_bytes = 256;
    let program = manifest.compile().unwrap();
    let copy = |_: &sns_model::CryptoOperation, bytes: &[u8]| Ok(bytes.to_vec());
    assert_eq!(
        program.run(&[b'x'; 200], 0, |_| None, copy).unwrap().bytes,
        [b'x'; 200]
    );
    assert_eq!(
        program.run(&[b'x'; 250], 0, |_| None, copy).err(),
        Some("extension.quota")
    );

    manifest.sources.insert(
        "handler.sns".into(),
        "transform {\"method\":\"dh_public\",\"prime\":257,\"base\":3,\"secret\":9}\nreturn".into(),
    );
    assert_eq!(manifest.compile().unwrap_err().code, "extension.syntax");
}
