use base64::{Engine as _, engine::general_purpose::STANDARD};
use sns_engine::Engine;
use sns_model::*;

fn id(value: &str) -> Id {
    Id::new(value).unwrap()
}

fn apply(engine: &mut Engine, serial: usize, command: AppCommand) -> Result<(), Diagnostic> {
    engine.command(CommandEnvelope {
        api_version: 1,
        command_id: id(&format!("crypto-{serial}")),
        project_id: engine.project().project_id.clone(),
        run_id: engine.run_id().clone(),
        expected_revision: Decimal(engine.revision()),
        command: Command::App {
            device: id("host-a"),
            command,
        },
    })
}

#[test]
fn workshop_applies_fixed_vectors_and_replays_virtual_file_results() {
    let project =
        serde_json::from_slice(include_bytes!("../../../fixtures/valid/lan.json")).unwrap();
    let mut engine = Engine::from_project(project, 42, Default::default()).unwrap();
    let application = id("workshop");
    apply(
        &mut engine,
        0,
        AppCommand::Install {
            application: application.clone(),
            software: Software::CryptoWorkshop,
        },
    )
    .unwrap();
    apply(
        &mut engine,
        1,
        AppCommand::Install {
            application: id("editor"),
            software: Software::TextEditor,
        },
    )
    .unwrap();
    apply(
        &mut engine,
        2,
        AppCommand::File {
            application: id("editor"),
            command: FileCommand::Write {
                path: "/source.txt".into(),
                data_base64: STANDARD.encode(b"BONJOUR"),
                media_type: "text/plain".into(),
                overwrite: false,
            },
        },
    )
    .unwrap();
    let cases: [(CryptoOperation, Option<&str>, &str, &[u8]); 10] = [
        (
            CryptoOperation::Caesar {
                shift: 3,
                decrypt: false,
            },
            Some("/source.txt"),
            "/cesar.txt",
            b"ERQMRXU",
        ),
        (
            CryptoOperation::Caesar {
                shift: 3,
                decrypt: true,
            },
            Some("/cesar.txt"),
            "/clair.txt",
            b"BONJOUR",
        ),
        (
            CryptoOperation::Vigenere {
                key: "CLE".into(),
                decrypt: false,
            },
            Some("/source.txt"),
            "/vigenere.txt",
            b"DZRLZYT",
        ),
        (
            CryptoOperation::Xor {
                key_base64: STANDARD.encode(b"K"),
            },
            Some("/source.txt"),
            "/xor",
            &[9, 4, 5, 1, 4, 30, 25],
        ),
        (
            CryptoOperation::DhPublic {
                prime: 23,
                base: 5,
                secret: 6,
            },
            None,
            "/a.txt",
            b"8",
        ),
        (
            CryptoOperation::DhPublic {
                prime: 23,
                base: 5,
                secret: 15,
            },
            None,
            "/b.txt",
            b"19",
        ),
        (
            CryptoOperation::DhShared {
                prime: 23,
                peer_public: 19,
                secret: 6,
            },
            None,
            "/shared-a.txt",
            b"2",
        ),
        (
            CryptoOperation::DhShared {
                prime: 23,
                peer_public: 8,
                secret: 15,
            },
            None,
            "/shared-b.txt",
            b"2",
        ),
        (
            CryptoOperation::Rsa {
                modulus: 3233,
                exponent: 17,
                decrypt: false,
            },
            Some("/source.txt"),
            "/rsa",
            &[],
        ),
        (
            CryptoOperation::Rsa {
                modulus: 3233,
                exponent: 2753,
                decrypt: true,
            },
            Some("/rsa"),
            "/rsa-clair.txt",
            b"BONJOUR",
        ),
    ];
    let run = |engine: &mut Engine, serial, crypto, input: Option<&str>, destination: &str| {
        apply(
            engine,
            serial,
            AppCommand::Crypto {
                application: application.clone(),
                crypto,
                input: input.map(str::to_owned),
                destination: destination.into(),
                overwrite: false,
            },
        )
    };
    for (index, (crypto, input, output, expected)) in cases.into_iter().enumerate() {
        run(&mut engine, index + 3, crypto, input, output).unwrap();
        let bytes = engine
            .apps()
            .files(&id("host-a"))
            .unwrap()
            .read(output)
            .unwrap();
        if output == "/rsa" {
            assert_eq!(bytes.len(), 14);
        } else {
            assert_eq!(bytes, expected, "{output}");
        }
    }
    run(
        &mut engine,
        13,
        CryptoOperation::Sign {
            modulus: 3233,
            exponent: 2753,
        },
        Some("/source.txt"),
        "/signature.txt",
    )
    .unwrap();
    let signature = std::str::from_utf8(
        engine
            .apps()
            .files(&id("host-a"))
            .unwrap()
            .read("/signature.txt")
            .unwrap(),
    )
    .unwrap()
    .parse()
    .unwrap();
    run(
        &mut engine,
        14,
        CryptoOperation::Verify {
            modulus: 3233,
            exponent: 17,
            signature,
        },
        Some("/source.txt"),
        "/verifie.txt",
    )
    .unwrap();
    assert_eq!(
        engine
            .apps()
            .files(&id("host-a"))
            .unwrap()
            .read("/verifie.txt")
            .unwrap(),
        b"true"
    );
    let revision = engine.revision();
    let error = run(
        &mut engine,
        15,
        CryptoOperation::Caesar {
            shift: 26,
            decrypt: false,
        },
        Some("/source.txt"),
        "/interdit.txt",
    )
    .unwrap_err();
    assert_eq!(error.code, "crypto.invalid_key");
    assert_eq!(engine.revision(), revision);
    assert_eq!(engine.project().schema_version, 11);
    assert_eq!(
        engine
            .trace()
            .iter()
            .filter(|fact| fact.kind == "crypto.toy.applied" && fact.event_schema_version == 13)
            .count(),
        12
    );
    let restored = engine.checkpoint().unwrap().restore().unwrap();
    assert_eq!(restored.project(), engine.project());
    assert_eq!(restored.canonical_trace(), engine.canonical_trace());
    assert_eq!(
        engine
            .recording()
            .unwrap()
            .replay()
            .unwrap()
            .canonical_trace(),
        engine.canonical_trace()
    );
}
