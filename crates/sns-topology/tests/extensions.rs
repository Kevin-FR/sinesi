//! R-EXT through the editor, project store, real simulated network and replay.
use base64::{Engine as _, engine::general_purpose::STANDARD};
use sns_engine::{Engine, Limits};
use sns_extension_host::{Capability, Manifest, Role};
use sns_model::*;
use sns_topology::{Edit, Editor};

fn id(value: &str) -> Id {
    Id::new(value).unwrap()
}

fn client_id(host: &str) -> Id {
    if host == "host-a" {
        id("client")
    } else {
        id(&format!("client-{host}"))
    }
}

fn project() -> Project {
    serde_json::from_str(include_str!("../../../fixtures/valid/lan.json")).unwrap()
}

fn compile(schema: &str) -> jsonschema::Validator {
    jsonschema::validator_for(&serde_json::from_str(schema).unwrap()).unwrap()
}

fn store(editor: &mut Editor, manifest: Manifest) -> Id {
    editor
        .apply(
            editor.revision(),
            Edit::StoreExtension { id: None, manifest },
        )
        .unwrap();
    editor.project().extensions.last().unwrap().id.clone()
}

fn set_source(manifest: &mut Manifest, text: &str) {
    manifest.sources.insert("handler.sns".into(), text.into());
}

struct Exercise {
    engine: Engine,
    sequence: u64,
}
impl Exercise {
    fn new(project: Project) -> Self {
        Self {
            engine: Engine::from_project(project, 42, Limits::default()).unwrap(),
            sequence: 0,
        }
    }
    fn app(&mut self, host: &str, command: AppCommand) -> Result<(), Diagnostic> {
        self.command(Command::App {
            device: id(host),
            command,
        })
    }
    fn socket(&mut self, host: &str, command: SocketCommand) {
        self.command(Command::Socket {
            device: id(host),
            command,
        })
        .unwrap();
        self.advance();
    }
    fn command(&mut self, command: Command) -> Result<(), Diagnostic> {
        self.sequence += 1;
        let envelope = CommandEnvelope {
            api_version: 1,
            command_id: id(&format!("request-{}", self.sequence)),
            project_id: self.engine.project().project_id.clone(),
            run_id: self.engine.run_id().clone(),
            expected_revision: Decimal(self.engine.revision()),
            command,
        };
        if matches!(
            &envelope.command,
            Command::App {
                command: AppCommand::InstallExtension { .. }
                    | AppCommand::SetExtensionActive { .. },
                ..
            }
        ) {
            let schema = compile(include_str!(
                "../../../contracts/extension-command.schema.json"
            ));
            assert!(schema.is_valid(&serde_json::to_value(&envelope).unwrap()));
        }
        self.engine.command(envelope)
    }
    fn activate(&mut self, host: &str, application: &str, active: bool) -> Result<(), Diagnostic> {
        self.app(
            host,
            AppCommand::SetExtensionActive {
                application: id(application),
                active,
            },
        )
    }
    fn install(&mut self, host: &str, application: &str, extension: &Id) {
        self.app(
            host,
            AppCommand::InstallExtension {
                application: id(application),
                extension: extension.clone(),
            },
        )
        .unwrap();
    }
    fn start(&mut self, application: &str, port: u16) -> Result<(), Diagnostic> {
        self.app(
            "host-b",
            AppCommand::StartServer {
                application: id(application),
                port,
            },
        )
    }
    fn connect(&mut self, port: u16) {
        self.connect_at("host-a", port);
    }
    fn connect_at(&mut self, host: &str, port: u16) {
        self.app(
            host,
            AppCommand::Connect {
                application: client_id(host),
                target: "192.168.1.3".into(),
                port,
            },
        )
        .unwrap();
        self.advance();
    }
    fn send(&mut self, text: &str) {
        self.send_at("host-a", text);
    }
    fn send_at(&mut self, host: &str, text: &str) {
        self.app(
            host,
            AppCommand::Send {
                application: client_id(host),
                text: text.into(),
            },
        )
        .unwrap();
        self.advance();
    }
    fn advance(&mut self) {
        self.engine
            .run(10_000, Some(self.engine.now() + 500_000))
            .unwrap();
    }
    fn client(&mut self) {
        self.client_at("host-a");
    }
    fn client_at(&mut self, host: &str) {
        self.app(
            host,
            AppCommand::Install {
                application: client_id(host),
                software: Software::TcpClient,
            },
        )
        .unwrap();
    }
    fn received(&self) -> Vec<u8> {
        self.received_at("host-a")
    }
    fn received_at(&self, host: &str) -> Vec<u8> {
        let view = self
            .engine
            .apps()
            .views(self.engine.project())
            .into_iter()
            .find(|h| h.device == id(host))
            .unwrap();
        STANDARD
            .decode(
                &view
                    .applications
                    .iter()
                    .find(|a| a.id == client_id(host))
                    .unwrap()
                    .received_base64,
            )
            .unwrap()
    }
}

#[test]
fn compile_install_save_reopen_echo_replay_and_remove() {
    let mut editor = Editor::new(project()).unwrap();
    let mut manifest = Manifest::template(Role::Server, "Écho de la classe".into());
    set_source(&mut manifest, "input\nreceive\nreturn\n");
    let error = editor
        .apply(
            0,
            Edit::StoreExtension {
                id: None,
                manifest: manifest.clone(),
            },
        )
        .unwrap_err();
    assert_eq!(error.code, "extension.syntax");
    assert_eq!(error.target.as_deref(), Some("handler.sns"));
    assert_eq!(error.details["line"], "2");
    assert_eq!(editor.revision(), 0);
    assert!(editor.project().extensions.is_empty());

    manifest.capabilities.insert(Capability::Events);
    set_source(
        &mut manifest,
        "input\nappend \"!\"\nevent \"Écho renvoyé\"\nreturn\n",
    );
    assert!(
        compile(include_str!("../../../contracts/extension.schema.json"))
            .is_valid(&serde_json::to_value(&manifest).unwrap())
    );
    let extension = store(&mut editor, manifest.clone());
    let mut run = Exercise::new(editor.project().clone());
    run.install("host-b", "server", &extension);
    run.client();
    assert_eq!(
        run.start("server", 7777).unwrap_err().code,
        "extension.inactive"
    );
    run.activate("host-b", "server", true).unwrap();
    run.start("server", 7777).unwrap();
    run.connect(7777);
    run.send("Bonjour");
    assert_eq!(run.received(), b"Bonjour!");

    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("Réseau de classe.sinesi");
    sns_project::save_project(&file, run.engine.project()).unwrap();
    let saved = sns_project::load_project(&file).unwrap();
    assert_eq!(&saved, run.engine.project());
    assert!(!saved.extensions[0].enabled);
    assert_eq!(
        Manifest::read(&saved, &saved.extensions[0]).unwrap(),
        manifest
    );

    let mut reopened = Exercise::new(saved.clone());
    assert_eq!(
        reopened.start("server", 7777).unwrap_err().code,
        "extension.inactive"
    );
    reopened.activate("host-b", "server", true).unwrap();
    reopened.start("server", 7777).unwrap();
    reopened.connect(7777);
    reopened.send("Relecture");
    assert_eq!(reopened.received(), b"Relecture!");
    reopened.activate("host-b", "server", false).unwrap();
    assert_eq!(
        reopened.start("server", 7777).unwrap_err().code,
        "extension.inactive"
    );
    reopened
        .app(
            "host-b",
            AppCommand::Uninstall {
                application: id("server"),
            },
        )
        .unwrap();

    let events = compile(include_str!(
        "../../../contracts/extension-event.schema.json"
    ));
    let trace = reopened.engine.trace();
    assert!(trace.iter().any(|event| event.kind == "extension.event"));
    assert!(
        trace
            .iter()
            .filter(|e| e.kind.starts_with("extension."))
            .all(|e| events.is_valid(&serde_json::to_value(e).unwrap()))
    );
    let point = reopened.engine.checkpoint().unwrap();
    let restored = point.restore().unwrap();
    assert_eq!(
        restored.canonical_trace(),
        reopened.engine.canonical_trace()
    );
    assert!(
        compile(include_str!("../../../contracts/checkpoint.schema.json"))
            .is_valid(&serde_json::to_value(&point).unwrap())
    );

    let mut editor = Editor::new(saved).unwrap();
    assert_eq!(
        editor
            .apply(0, Edit::RemoveExtension(extension.clone()))
            .unwrap_err()
            .code,
        "extension.in_use"
    );
    editor
        .accept_applications(reopened.engine.project().clone())
        .unwrap();
    editor
        .apply(editor.revision(), Edit::RemoveExtension(extension))
        .unwrap();
    assert!(editor.project().extensions.is_empty());
    assert!(editor.project().resources.is_empty());
    editor.undo();
    assert_eq!(editor.project().extensions.len(), 1);

    if let Some(path) = std::env::var_os("SNS_RECORD_J8_EXTENSION_PROJECT") {
        let project = sns_project::load_project(&file).unwrap();
        sns_project::save_project(std::path::Path::new(&path), &project).unwrap();
    }
}

#[test]
fn incompatible_or_undeclared_capabilities_and_limits_leave_other_apps_live() {
    let mut editor = Editor::new(project()).unwrap();
    let mut looping = Manifest::template(Role::Server, "Boucle".into());
    set_source(&mut looping, "jump handler.sns\n");
    let looping = store(&mut editor, looping);
    let mut large = Manifest::template(Role::Server, "Mémoire".into());
    large.memory_bytes = 3;
    set_source(&mut large, "text \"trop long\"\nreturn\n");
    let large = store(&mut editor, large);

    let mut denied = Manifest::template(Role::Server, "Refus".into());
    set_source(&mut denied, "read \"/etc/passwd\"\nreturn\n");
    assert_eq!(
        denied.compile().unwrap_err().code,
        "extension.capability_denied"
    );
    set_source(&mut denied, "connect \"https://example.org/\"\nreturn\n");
    assert_eq!(denied.compile().unwrap_err().code, "extension.syntax");
    set_source(&mut denied, "read \"/../etc/passwd\"\nreturn\n");
    denied.capabilities.insert(Capability::ReadFiles);
    assert_eq!(denied.compile().unwrap_err().code, "extension.syntax");

    let mut run = Exercise::new(editor.project().clone());
    for (name, extension, port) in [("loop", looping, 7777), ("memory", large.clone(), 7778)] {
        run.install("host-b", name, &extension);
        run.activate("host-b", name, true).unwrap();
        run.start(name, port).unwrap();
    }
    let mut incompatible = run.engine.project().clone();
    incompatible
        .extensions
        .iter_mut()
        .find(|e| e.id == large)
        .unwrap()
        .api_version = 4;
    let mut other_run = Exercise::new(incompatible);
    assert_eq!(
        other_run
            .activate("host-b", "memory", true)
            .unwrap_err()
            .code,
        "extension.unsupported_version"
    );

    run.client();
    run.connect(7777);
    run.send("x");
    run.connect(7778);
    run.send("y");
    let faults: Vec<_> = run
        .engine
        .trace()
        .iter()
        .filter(|e| e.kind == "extension.stopped")
        .collect();
    assert_eq!(faults.len(), 2);
    assert!(
        faults
            .iter()
            .all(|e| e.payload["code"] == "extension.quota")
    );
    assert!(
        run.engine
            .network()
            .transport
            .views()
            .iter()
            .all(|socket| socket.owner != id("loop") && socket.owner != id("memory"))
    );

    run.app(
        "host-b",
        AppCommand::Install {
            application: id("normal"),
            software: Software::TcpServer,
        },
    )
    .unwrap();
    run.start("normal", 7777).unwrap();
    run.connect(7777);
    run.send("other app still works");
    assert_eq!(run.received(), b"other app still works");
}

#[test]
fn amplifying_server_stops_instead_of_stalling_virtual_time() {
    let mut editor = Editor::new(project()).unwrap();
    let mut amplifier = Manifest::template(Role::Server, "Amplificateur".into());
    set_source(
        &mut amplifier,
        &format!("text \"{}\"\nreturn\n", "x".repeat(30_000)),
    );
    let amplifier = store(&mut editor, amplifier);
    let mut run = Exercise::new(editor.project().clone());
    run.install("host-b", "amplifier", &amplifier);
    run.activate("host-b", "amplifier", true).unwrap();
    run.start("amplifier", 7777).unwrap();
    run.client();
    run.connect(7777);
    // Each one-byte request asks for 30 000 bytes faster than the link drains them.
    for _ in 0..60 {
        if run
            .app(
                "host-a",
                AppCommand::Send {
                    application: id("client"),
                    text: "a".into(),
                },
            )
            .is_err()
        {
            break;
        }
        let now = run.engine.now();
        run.engine.run(100_000, Some(now + 2_000)).unwrap();
    }
    let before = run.engine.now();
    run.engine.run(1_000_000, Some(before + 5_000_000)).unwrap();
    assert!(
        run.engine.now() > before,
        "virtual time must keep advancing"
    );
    let stopped: Vec<_> = run
        .engine
        .trace()
        .iter()
        .filter(|e| e.kind == "extension.stopped")
        .collect();
    assert_eq!(stopped.len(), 1);
    assert_eq!(stopped[0].payload["code"], "extension.quota");
    assert_eq!(
        run.start("amplifier", 7777).unwrap_err().code,
        "extension.inactive"
    );
}

#[test]
fn one_installation_per_host_and_no_administration_on_an_extension_page() {
    let mut editor = Editor::new(project()).unwrap();
    let echo = store(&mut editor, Manifest::template(Role::Server, "Écho".into()));
    let page = store(&mut editor, Manifest::template(Role::Page, "Page".into()));
    let mut run = Exercise::new(editor.project().clone());
    run.install("host-b", "echo", &echo);
    run.install("host-b", "page", &page);

    let mut duplicated = run.engine.project().clone();
    let host = duplicated
        .devices
        .iter_mut()
        .find(|d| d.id == id("host-b"))
        .unwrap();
    let mut copy = host
        .applications
        .iter()
        .find(|a| a.id == id("echo"))
        .unwrap()
        .clone();
    copy.id = id("echo-2");
    host.applications.push(copy);
    assert_eq!(
        duplicated.validate().unwrap_err().code,
        "application.already_installed"
    );

    let config = HttpConfig {
        administration: true,
        ..Default::default()
    };
    assert_eq!(
        run.app(
            "host-b",
            AppCommand::ConfigureService {
                application: id("page"),
                config: ServiceConfig::Http(config),
            },
        )
        .unwrap_err()
        .code,
        "application.invalid_operation"
    );
}

#[test]
fn accumulator_preserves_each_connection_through_checkpoint_and_resets_on_reconnect() {
    let mut editor = Editor::new(project()).unwrap();
    let manifest = Manifest::accumulator("Cumul".into(), "Saisie invalide");
    assert!(
        compile(include_str!("../../../contracts/extension.schema.json"))
            .is_valid(&serde_json::to_value(&manifest).unwrap())
    );
    let extension = store(&mut editor, manifest.clone());
    let mut exercise = Exercise::new(editor.project().clone());
    exercise.install("host-b", "accumulator", &extension);
    exercise.activate("host-b", "accumulator", true).unwrap();
    exercise.start("accumulator", 7777).unwrap();
    for host in ["host-a", "host-c"] {
        exercise.client_at(host);
        exercise.connect_at(host, 7777);
    }
    exercise.send("2");
    exercise.send_at("host-c", "8");
    assert_eq!(exercise.received(), b"3");
    assert_eq!(exercise.received_at("host-c"), b"9");

    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("cumul.sinesi");
    sns_project::save_project(&file, exercise.engine.project()).unwrap();
    let saved = sns_project::load_project(&file).unwrap();
    assert!(!saved.extensions[0].enabled);
    assert_eq!(saved.extensions[0].api_version, 2);
    assert_eq!(
        Manifest::read(&saved, &saved.extensions[0]).unwrap(),
        manifest
    );
    assert_eq!(
        Exercise::new(saved)
            .start("accumulator", 7777)
            .unwrap_err()
            .code,
        "extension.inactive"
    );

    let checkpoint = exercise.engine.checkpoint().unwrap();
    exercise.engine = checkpoint.restore().unwrap();
    exercise.send("abc");
    exercise.send("-2");
    exercise.send_at("host-c", "-3");
    assert_eq!(exercise.received(), b"3Saisie invalide2");
    assert_eq!(exercise.received_at("host-c"), b"97");
    exercise
        .app(
            "host-a",
            AppCommand::Stop {
                application: id("client"),
            },
        )
        .unwrap();
    exercise.advance();
    exercise.connect(7777);
    exercise.send("4");
    assert_eq!(exercise.received(), b"3Saisie invalide25");

    let replayed = exercise.engine.recording().unwrap().replay().unwrap();
    assert_eq!(
        exercise.engine.canonical_trace(),
        replayed.canonical_trace()
    );
}

#[test]
fn broadcast_replies_only_to_established_clients_of_its_server() {
    let mut editor = Editor::new(project()).unwrap();
    let extension = store(&mut editor, Manifest::broadcast("Diffusion".into()));
    let mut exercise = Exercise::new(editor.project().clone());
    exercise.install("host-b", "broadcast", &extension);
    exercise.activate("host-b", "broadcast", true).unwrap();
    exercise.start("broadcast", 7777).unwrap();
    exercise
        .app(
            "host-b",
            AppCommand::Install {
                application: id("echo"),
                software: Software::TcpServer,
            },
        )
        .unwrap();
    exercise.start("echo", 7778).unwrap();
    for host in ["host-a", "host-c"] {
        exercise.client_at(host);
        exercise.connect_at(host, 7777);
    }
    exercise.socket(
        "host-b",
        SocketCommand::Bind {
            socket: id("other-listener"),
            owner: id("broadcast"),
            protocol: TransportProtocol::Tcp,
            interface: None,
            address: None,
            port: 7779,
        },
    );
    exercise.socket(
        "host-a",
        SocketCommand::Connect {
            socket: id("other-client"),
            owner: id("other-client"),
            destination: "192.168.1.3".parse().unwrap(),
            port: 7779,
            local_address: None,
            local_port: None,
        },
    );
    exercise.socket(
        "host-a",
        SocketCommand::Send {
            socket: id("other-client"),
            data_base64: STANDARD.encode("hors diffusion"),
        },
    );
    assert!(exercise.received().is_empty());
    assert!(exercise.received_at("host-c").is_empty());

    exercise.send("un");
    exercise.send_at("host-c", " deux");
    assert_eq!(exercise.received(), b"un deux");
    assert_eq!(exercise.received_at("host-c"), b"un deux");
    exercise
        .app(
            "host-c",
            AppCommand::Stop {
                application: client_id("host-c"),
            },
        )
        .unwrap();
    exercise.advance();
    exercise.connect_at("host-c", 7778);
    exercise.send(" trois");
    assert_eq!(exercise.received(), b"un deux trois");
    assert_eq!(exercise.received_at("host-c"), b"un deux");
    exercise.send_at("host-c", " echo");
    assert_eq!(exercise.received_at("host-c"), b"un deux echo");
    assert_eq!(exercise.received(), b"un deux trois");
    let foreign_peer = exercise
        .engine
        .network()
        .transport
        .views()
        .into_iter()
        .find(|socket| socket.socket == id("other-client"))
        .unwrap()
        .local;
    assert!(!exercise.engine.trace().iter().any(|event| {
        event.kind == "tcp.segment.received"
            && event.device_id == id("host-a")
            && event.payload["packet"]["destination_port"] == foreign_peer.port
            && event.payload["packet"]["data_base64"] != ""
    }));

    let replayed = exercise.engine.recording().unwrap().replay().unwrap();
    assert_eq!(
        exercise.engine.canonical_trace(),
        replayed.canonical_trace()
    );
}

#[test]
fn broadcast_rejects_a_batch_over_quota_before_publishing_effects() {
    let mut editor = Editor::new(project()).unwrap();
    let mut manifest = Manifest::broadcast("Diffusion".into());
    manifest.capabilities.insert(Capability::Events);
    set_source(&mut manifest, "event \"Publié\"\ninput\nbroadcast\nreturn");
    let extension = store(&mut editor, manifest);
    let mut exercise = Exercise::new(editor.project().clone());
    exercise.install("host-b", "broadcast", &extension);
    exercise.activate("host-b", "broadcast", true).unwrap();
    exercise.start("broadcast", 7777).unwrap();
    for index in 0..33 {
        exercise.socket(
            "host-a",
            SocketCommand::Connect {
                socket: id(&format!("test-peer-{index}")),
                owner: id("raw-client"),
                destination: "192.168.1.3".parse().unwrap(),
                port: 7777,
                local_address: None,
                local_port: None,
            },
        );
    }
    exercise.socket(
        "host-a",
        SocketCommand::Send {
            socket: id("test-peer-0"),
            data_base64: STANDARD.encode("bonjour"),
        },
    );
    let trace = exercise.engine.trace();
    assert!(trace.iter().any(|event| {
        event.kind == "extension.stopped" && event.payload["code"] == "extension.quota"
    }));
    assert!(!trace.iter().any(|event| event.kind == "extension.event"));
    assert!(!trace.iter().any(|event| {
        event.kind == "tcp.segment.received"
            && event.device_id == id("host-a")
            && event.payload["packet"]["data_base64"] == STANDARD.encode("bonjour")
    }));
}

fn transform_manifest(instruction: &str) -> Manifest {
    let mut manifest = Manifest::template(Role::Server, "Transformation jouet".into());
    manifest.version = EXTENSION_TRANSFORM_API_VERSION;
    manifest.capabilities.insert(Capability::Transform);
    set_source(
        &mut manifest,
        &format!("input\ntransform {instruction}\nreturn\n"),
    );
    manifest
}

#[test]
fn version_three_extension_transforms_only_with_activation_and_replays_fixed_bytes() {
    let mut editor = Editor::new(project()).unwrap();
    let manifest = transform_manifest(r#"{"method":"caesar","shift":3,"decrypt":false}"#);
    let contract = compile(include_str!("../../../contracts/extension.schema.json"));
    let value = serde_json::to_value(&manifest).unwrap();
    assert!(contract.is_valid(&value));
    let mut downgraded = value.clone();
    downgraded["version"] = 2.into();
    assert!(!contract.is_valid(&downgraded));

    let extension = store(&mut editor, manifest.clone());
    let project = editor.project().clone();
    assert_eq!(project.schema_version, J9_EXTENDED_PROJECT_VERSION);
    let mut invalid = project.clone();
    invalid.schema_version = J9_PROJECT_VERSION;
    invalid.semantic_profile = J9_PROJECT_PROFILE.into();
    assert_eq!(
        invalid.validate().unwrap_err().code,
        "project.unsupported_version"
    );
    assert_eq!(
        Manifest::read(&invalid, &invalid.extensions[0])
            .unwrap_err()
            .code,
        "project.unsupported_version"
    );
    let project_contract = compile(include_str!("../../../contracts/project-j9.schema.json"));
    assert!(project_contract.is_valid(&serde_json::to_value(&project).unwrap()));
    assert!(!project_contract.is_valid(&serde_json::to_value(&invalid).unwrap()));

    let source = project.resources[0].data_base64.clone();
    let mut exercise = Exercise::new(project);
    exercise.install("host-b", "caesar", &extension);
    assert_eq!(
        exercise.start("caesar", 7777).unwrap_err().code,
        "extension.inactive"
    );
    exercise.activate("host-b", "caesar", true).unwrap();
    exercise.start("caesar", 7777).unwrap();
    exercise.client();
    exercise.connect(7777);
    exercise.send("Abc xyz !");
    assert_eq!(exercise.received(), b"Def abc !");
    assert_eq!(exercise.engine.project().resources[0].data_base64, source);
    let replay = exercise.engine.recording().unwrap().replay().unwrap();
    assert_eq!(exercise.engine.canonical_trace(), replay.canonical_trace());
    assert_eq!(replay.project().resources[0].data_base64, source);
    assert_eq!(
        Manifest::read(replay.project(), &replay.project().extensions[0]).unwrap(),
        manifest
    );
}

#[test]
fn transformed_bytes_and_invalid_keys_never_escape_guest_budgets() {
    for (instruction, memory_bytes, expected) in [
        (
            r#"{"method":"rsa","modulus":3233,"exponent":17,"decrypt":false}"#,
            4,
            "extension.quota",
        ),
        (
            r#"{"method":"caesar","shift":26,"decrypt":false}"#,
            64,
            "extension.transform_failed",
        ),
    ] {
        let mut manifest = transform_manifest(instruction);
        manifest.memory_bytes = memory_bytes;
        let mut editor = Editor::new(project()).unwrap();
        let extension = store(&mut editor, manifest);
        let mut exercise = Exercise::new(editor.project().clone());
        exercise.install("host-b", "transformation", &extension);
        exercise.activate("host-b", "transformation", true).unwrap();
        exercise.start("transformation", 7777).unwrap();
        exercise.client();
        exercise.connect(7777);
        exercise.send("abc");
        assert!(exercise.received().is_empty());
        assert!(
            exercise.engine.trace().iter().any(|fact| {
                fact.kind == "extension.stopped" && fact.payload["code"] == expected
            })
        );
    }
}
