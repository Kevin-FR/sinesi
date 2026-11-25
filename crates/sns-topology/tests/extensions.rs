//! R-EXT through the editor, project store, real simulated network and replay.
use base64::{Engine as _, engine::general_purpose::STANDARD};
use sns_engine::{Engine, Limits};
use sns_extension_host::{Capability, Manifest, Role};
use sns_model::*;
use sns_topology::{Edit, Editor};

fn id(value: &str) -> Id {
    Id::new(value).unwrap()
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
        self.sequence += 1;
        let envelope = CommandEnvelope {
            api_version: 1,
            command_id: id(&format!("request-{}", self.sequence)),
            project_id: self.engine.project().project_id.clone(),
            run_id: self.engine.run_id().clone(),
            expected_revision: Decimal(self.engine.revision()),
            command: Command::App {
                device: id(host),
                command,
            },
        };
        let Command::App { command, .. } = &envelope.command else {
            unreachable!()
        };
        if matches!(
            command,
            AppCommand::InstallExtension { .. } | AppCommand::SetExtensionActive { .. }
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
        self.app(
            "host-a",
            AppCommand::Connect {
                application: id("client"),
                target: "192.168.1.3".into(),
                port,
            },
        )
        .unwrap();
        self.advance();
    }
    fn send(&mut self, text: &str) {
        self.app(
            "host-a",
            AppCommand::Send {
                application: id("client"),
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
        self.app(
            "host-a",
            AppCommand::Install {
                application: id("client"),
                software: Software::TcpClient,
            },
        )
        .unwrap();
    }
    fn received(&self) -> Vec<u8> {
        let view = self
            .engine
            .apps()
            .views(self.engine.project())
            .into_iter()
            .find(|h| h.device == id("host-a"))
            .unwrap();
        STANDARD
            .decode(
                &view
                    .applications
                    .iter()
                    .find(|a| a.id == id("client"))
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
        .api_version = 2;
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
