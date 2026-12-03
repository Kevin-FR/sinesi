use egui_kittest::{Harness, kittest::Queryable as _};
use sns_i18n::Language;
use sns_model::{Id, Software};
use sns_ui_egui::{Mode, Workbench};

fn settle(harness: &mut Harness<'_, Workbench>) {
    harness.step();
    harness.state_mut().wait_for_worker().unwrap();
    harness.run();
}

#[test]
fn host_desktop_installs_and_runs_software_inside_the_selected_computer() {
    let first = Id::new("host-a").unwrap();
    let second = Id::new("host-b").unwrap();
    let first_title = "Poste A · 192.168.1.2";
    let second_title = "Portable B · 192.168.1.3";
    for (language, representation, size) in [
        (Language::Fr, "view_icons", (1400., 900.)),
        (Language::De, "view_diagram", (840., 600.)),
    ] {
        let project =
            sns_project::parse_project(include_bytes!("../../../fixtures/valid/lan.json")).unwrap();
        let mut app = Workbench::from_project(project.clone()).unwrap();
        app.choose_language(language);
        let mut harness = Harness::builder()
            .with_max_steps(60)
            .with_size(size)
            .build_ui_state(|ui, state| state.show(ui), app);
        harness.ctx.set_theme(egui::ThemePreference::Light);
        harness.run();
        if let Some(tools) = harness.query_by_label(language.text("preferences_tools")) {
            tools.click();
            harness.run();
        }
        harness.get_by_label(language.text(representation)).click();
        harness.run();
        if let Some(canvas) = harness.query_by_label(language.text("preferences_canvas")) {
            canvas.click();
        }
        harness.run();

        let node_label = |device| {
            language
                .format(
                    "canvas_device",
                    &[("label", &project.device(device).unwrap().label)],
                )
                .unwrap()
        };
        let first_node = node_label(&first);
        let second_node = node_label(&second);
        harness.get_by_label(&first_node).click();
        harness.run();
        assert!(harness.state().selected().contains(&first));
        assert!(
            harness
                .query_by_role_and_label(egui::Role::Window, first_title)
                .is_none()
        );
        harness.get_by_label(language.text("fit")).click();
        harness.run();

        harness
            .get_by_label(&format!("{} · F3", language.text("mode_test")))
            .click();
        settle(&mut harness);
        let now = harness.state().now();
        harness.get_by_label(&first_node).click();
        harness.run();
        let window = harness.get_by_role_and_label(egui::Role::Window, first_title);
        assert_eq!(harness.state().mode, Mode::Simulation);
        assert_eq!(harness.state().now(), now);
        assert_eq!(harness.state().project(), &project);

        let catalogue = language.text("host_desktop.catalogue");
        let home = language.text("host_desktop.home");
        let close = language.text("host_desktop.close");
        let network = language.text("host_desktop.network");
        let terminal = language.text("terminal");
        let install = format!("{} · {terminal}", language.text("install"));
        let open = format!("{} · {terminal}", language.text("open"));
        window.get_by_label(network).click();
        harness.run();
        harness
            .get_by_role_and_label(egui::Role::Window, first_title)
            .get_by_label_contains("192.168.1.2/24");
        harness
            .get_by_role_and_label(egui::Role::Window, first_title)
            .get_by_label(catalogue)
            .click();
        harness.run();
        harness
            .get_by_role_and_label(egui::Role::Window, first_title)
            .get_by_label(&install)
            .click();
        settle(&mut harness);
        let applied = harness.state().project();
        assert!(
            applied
                .device(&first)
                .unwrap()
                .applications
                .iter()
                .any(|app| app.kind == Software::Terminal.id())
        );
        assert_eq!(applied.device(&second), project.device(&second));

        #[cfg(feature = "ui-snapshots")]
        if language == Language::Fr {
            harness.snapshot("j9-host-catalogue-fr");
        }
        harness
            .get_by_role_and_label(egui::Role::Window, first_title)
            .get_by_label(home)
            .click();
        harness.run();
        #[cfg(feature = "ui-snapshots")]
        if language == Language::Fr {
            harness.snapshot("j9-host-desktop-fr");
        }
        harness
            .get_by_role_and_label(egui::Role::Window, first_title)
            .get_by_label(&open)
            .click();
        settle(&mut harness);
        let input = language.text("terminal_input");
        harness
            .get_by_role_and_label(egui::Role::Window, first_title)
            .get_by_label(input)
            .focus();
        harness.run();
        harness.get_by_label(input).type_text("ipconfig");
        harness.run();
        harness.key_press(egui::Key::Enter);
        settle(&mut harness);
        let address_line = language
            .format(
                "term_ip_card",
                &[
                    ("id", "host-a-p0"),
                    ("address", "192.168.1.2"),
                    ("prefix", "24"),
                    ("mode", language.text("term_mode_static")),
                    ("mac", "02:00:00:00:00:01"),
                ],
            )
            .unwrap();
        harness
            .get_by_role_and_label(egui::Role::Window, first_title)
            .get_by_label_contains(&address_line);
        #[cfg(feature = "ui-snapshots")]
        if language == Language::Fr {
            harness.snapshot("j9-host-terminal-fr");
        }

        harness
            .get_by_role_and_label(egui::Role::Window, first_title)
            .get_by_label(home)
            .click();
        harness.run();
        assert!(harness.query_by_label(input).is_none());
        harness
            .get_by_role_and_label(egui::Role::Window, first_title)
            .get_by_label(&open)
            .click();
        settle(&mut harness);
        harness
            .get_by_role_and_label(egui::Role::Window, first_title)
            .get_by_label_contains(&address_line);

        let initialized = harness.state().project().clone();
        harness.get_by_label(&second_node).focus();
        harness.run();
        harness.key_press(egui::Key::Enter);
        harness.run();
        assert!(harness.state().selected().contains(&second));
        if let Some(inspector) = harness.query_by_label(language.text("preferences_inspector")) {
            inspector.click();
            harness.run();
        }
        harness.get_by_label(language.text("open_desktop")).focus();
        harness.run();
        harness.key_press(egui::Key::Enter);
        harness.run();
        let window = harness.get_by_role_and_label(egui::Role::Window, second_title);
        assert!(window.query_by_label(&open).is_none());
        window.get_by_label(catalogue);
        harness
            .get_by_role_and_label(egui::Role::Window, first_title)
            .get_by_label_contains(&address_line);

        // Opening the same host again raises its existing window.
        harness.get_by_label(language.text("open_desktop")).focus();
        harness.run();
        harness.key_press(egui::Key::Enter);
        harness.run();
        harness
            .get_by_role_and_label(egui::Role::Window, second_title)
            .get_by_label(close)
            .click();
        harness.run();
        assert!(
            harness
                .query_by_role_and_label(egui::Role::Window, second_title)
                .is_none()
        );
        harness
            .get_by_role_and_label(egui::Role::Window, first_title)
            .get_by_label_contains(&address_line);
        assert_eq!(harness.state().project(), &initialized);

        harness.get_by_label(language.text("open_desktop")).focus();
        harness.run();
        harness.key_press(egui::Key::Enter);
        harness.run();
        harness.get_by_role_and_label(egui::Role::Window, second_title);
        harness.key_press(egui::Key::F2);
        settle(&mut harness);
        assert_eq!(harness.state().mode, Mode::Design);
        assert!(
            harness
                .query_by_role_and_label(egui::Role::Window, second_title)
                .is_none()
        );
        assert!(
            harness
                .query_by_role_and_label(egui::Role::Window, first_title)
                .is_none()
        );
        assert_eq!(harness.state().project(), &initialized);
    }
}
