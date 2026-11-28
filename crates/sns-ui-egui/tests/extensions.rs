use egui_kittest::{Harness, kittest::Queryable as _};
use sns_i18n::Language;
use sns_ui_egui::Workbench;

fn harness(l: Language) -> Harness<'static, Workbench> {
    let mut app = Workbench::new().unwrap();
    app.choose_language(l);
    Harness::builder()
        .with_max_steps(60)
        .with_size((1440., 1000.))
        .build_ui_state(|ui, app| app.show(ui), app)
}

fn click(h: &mut Harness<'_, Workbench>, label: &str) {
    h.get_by_label(label).click();
    h.run();
}

fn replace(h: &mut Harness<'_, Workbench>, label: &str, value: &str) {
    h.get_all_by_label(label).last().unwrap().focus();
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run();
    h.get_all_by_label(label).last().unwrap().type_text(value);
    h.run();
}

fn settle(h: &mut Harness<'_, Workbench>) {
    h.step();
    h.state_mut().wait_for_worker().unwrap();
    h.run();
}

#[test]
fn author_reads_a_localized_source_error_then_installs_and_activates_the_repair() {
    let l = Language::Fr;
    let mut h = harness(l);
    h.run();
    assert!(h.query_by_label(l.text("extensions_open")).is_none());
    click(&mut h, l.text("level_expert"));
    click(&mut h, l.text("extensions_open"));
    click(&mut h, l.text("extension_server"));
    click(&mut h, "handler.sns");
    replace(&mut h, l.text("extension_source"), "input\nunknown\nreturn");
    click(&mut h, l.text("extension_publish"));
    h.get_by_label(&format!(
        "handler.sns:2 · {}",
        l.describe_error("extension.syntax")
    ));
    assert!(h.state().project().extensions.is_empty());

    #[cfg(feature = "ui-snapshots")]
    h.snapshot("j8-extensions-diagnostic");

    replace(
        &mut h,
        l.text("extension_source"),
        "input\nappend \" !\"\nreturn",
    );
    click(&mut h, l.text("extension_publish"));
    assert_eq!(h.state().project().extensions.len(), 1);
    let id = h.state().project().extensions[0].id.clone();
    // Students see the name; the identifier stays out of the label.
    let name = l.text("extension_server").to_owned();
    h.key_press(egui::Key::F3);
    settle(&mut h);
    click(&mut h, l.text("desktop"));
    let install = format!("{} · {name}", l.text("install"));
    h.get_by_label(&install).scroll_to_me();
    h.run();
    click(&mut h, &install);
    settle(&mut h);
    let installed = h
        .state()
        .project()
        .devices
        .iter()
        .flat_map(|d| &d.applications)
        .find(|app| {
            app.config
                .get(sns_model::EXTENSION_CONFIG_KEY)
                .is_some_and(|key| key == id.as_str())
        })
        .unwrap();
    assert!(!h.state().project().extensions[0].enabled);
    let application = installed.id.clone();
    h.get_by_label(l.text("extension_virtual_tcp"));
    let enable = format!("{} · {name}", l.text("extension_activate"));
    click(&mut h, &enable);
    settle(&mut h);
    h.get_by_label(&format!("{} · {name}", l.text("extension_deactivate")));
    h.get_by_label(l.text("extension_enabled"));
    assert!(
        h.state()
            .trace()
            .iter()
            .any(|e| e.kind == "extension.activation"
                && e.payload["application"] == application.as_str())
    );
}

#[test]
fn checkpoint_from_another_project_refreshes_the_extension_catalogue() {
    use sns_extension_host::{Manifest, Role};
    use sns_model::*;
    use sns_topology::{Edit, Editor};
    let l = Language::Fr;
    let mut h = harness(l);
    h.run();
    click(&mut h, l.text("level_expert"));
    click(&mut h, l.text("extensions_open"));
    // The catalogue of the empty document is cached at revision 0.
    assert!(h.query_by_label("Écho de la classe").is_none());

    let lan: Project =
        serde_json::from_str(include_str!("../../../fixtures/valid/lan.json")).unwrap();
    let mut editor = Editor::new(lan).unwrap();
    editor
        .apply(
            0,
            Edit::StoreExtension {
                id: None,
                manifest: Manifest::template(Role::Server, "Écho de la classe".into()),
            },
        )
        .unwrap();
    let mut engine =
        sns_engine::Engine::from_project(editor.project().clone(), 42, Default::default()).unwrap();
    engine.step().unwrap();
    let bytes = serde_json::to_vec(&engine.checkpoint().unwrap()).unwrap();
    h.state_mut().begin_checkpoint_restore(bytes).unwrap();
    for _ in 0..200 {
        h.step();
        if !h.state().runtime_busy() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    h.run();
    assert_eq!(h.state().project().extensions.len(), 1);
    h.key_press(egui::Key::F2);
    h.run();
    click(&mut h, l.text("extensions_open"));
    h.get_by_label("Écho de la classe");
}

#[test]
fn author_publishes_and_reopens_both_session_server_templates() {
    let l = Language::Fr;
    let mut h = harness(l);
    h.run();
    click(&mut h, l.text("level_expert"));
    click(&mut h, l.text("extensions_open"));
    #[cfg(feature = "ui-snapshots")]
    h.snapshot("j8-extensions-templates-fr");
    for key in ["extension_accumulator", "extension_broadcast"] {
        let label = l.text(key);
        click(&mut h, label);
        click(&mut h, l.text("extension_publish"));
        h.get_by_label(&format!("{} · {label}", l.text("extension_edit")));
    }
    let project = h.state().project();
    assert_eq!(project.extensions.len(), 2);
    for extension in &project.extensions {
        assert_eq!(extension.api_version, 2);
        assert!(!extension.enabled);
        assert!(
            sns_extension_host::Manifest::read(project, extension)
                .unwrap()
                .compile()
                .is_ok()
        );
    }
    click(
        &mut h,
        &format!(
            "{} · {}",
            l.text("extension_edit"),
            l.text("extension_accumulator")
        ),
    );
    h.get_by_label(l.text("extension_tcp_server"));
}
