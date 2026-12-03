//! R-UX-001 to R-UX-004: one workbench, Student/Expert levels and three named workspaces.
use egui_kittest::{
    Harness,
    kittest::{NodeT as _, Queryable as _},
};
use sns_i18n::Language;
use sns_settings::display::Level;
use sns_ui_egui::{Mode, Workbench};

fn harness(app: Workbench) -> Harness<'static, Workbench> {
    Harness::builder()
        .with_max_steps(60)
        .with_size((1400., 900.))
        .build_ui_state(|ui, state| state.show(ui), app)
}
fn settle(h: &mut Harness<'_, Workbench>) {
    h.step();
    h.state_mut().wait_for_worker().unwrap();
    h.run();
}
const EXPERT_COMMANDS: [&str; 3] = ["import_filius", "runtime_menu", "export_network"];

#[test]
fn crypto_workshop_opens_from_expert_catalogue_and_executes_in_the_simulated_desktop() {
    let mut app = Workbench::new().unwrap();
    let l = Language::Fr;
    app.choose_language(l);
    app.choose_level(Level::Expert);
    let mut h = harness(app);
    h.run();
    h.get_by_label(&format!("{} · F3", l.text("mode_test")))
        .click();
    settle(&mut h);
    h.get_by_label(l.text("desktop")).click();
    h.run();
    h.get_by_label(&format!(
        "{} · {}",
        l.text("install"),
        l.text("crypto_workshop")
    ))
    .click();
    settle(&mut h);
    h.get_by_label(&format!(
        "{} · {}",
        l.text("open"),
        l.text("crypto_workshop")
    ))
    .click();
    settle(&mut h);
    h.get_by_label(l.text("crypto_illustrative"));
    h.get_by_role_and_label(egui::Role::ComboBox, l.text("crypto_method"))
        .click();
    h.run();
    h.get_by_label(l.text("crypto_dh_public")).click();
    h.run();
    h.get_by_label(l.text("crypto_apply")).click();
    settle(&mut h);
    assert!(h.state().trace().iter().any(|event| {
        event.kind == "crypto.toy.applied" && event.payload["method"] == "dh_public"
    }));
    assert_eq!(
        h.state().project().schema_version,
        sns_model::J9_EXTENDED_PROJECT_VERSION
    );
    #[cfg(feature = "ui-snapshots")]
    h.snapshot("j9-crypto-workshop-fr");
}

#[test]
fn student_level_is_default_and_expert_reveals_the_same_commands_without_touching_the_project() {
    for l in Language::ALL {
        let mut app = Workbench::new().unwrap();
        app.choose_language(l);
        assert_eq!(app.level(), Level::Student);
        let mut h = harness(app);
        h.run();
        let project = h.state().project().clone();
        for key in EXPERT_COMMANDS {
            assert!(
                h.query_by_label(l.text(key)).is_none(),
                "{key} visible to students"
            );
        }
        h.get_by_label(l.text("level_expert")).click();
        h.run();
        assert_eq!(h.state().level(), Level::Expert);
        for key in EXPERT_COMMANDS {
            h.get_by_label(l.text(key));
        }
        assert_eq!(h.state().project(), &project);
        assert_eq!(h.state().mode, Mode::Design);
        h.get_by_label(l.text("level_student")).click();
        h.run();
        assert!(h.query_by_label(l.text("runtime_menu")).is_none());
    }
}

#[test]
fn chosen_level_is_read_back_and_a_profile_without_level_means_student() {
    let dir = tempfile::tempdir().unwrap();
    let prefs = dir.path().join("settings.json");
    std::fs::write(
        &prefs,
        include_bytes!("../../../fixtures/valid/preferences-v2.json"),
    )
    .unwrap();
    let mut app = Workbench::with_preferences(Some(prefs.clone())).unwrap();
    assert_eq!(app.level(), Level::Student);
    app.choose_level(Level::Expert);
    app.wait_for_preferences().unwrap();
    assert_eq!(
        sns_settings::load(&prefs).unwrap().display.level,
        Level::Expert
    );
    let reopened = Workbench::with_preferences(Some(prefs)).unwrap();
    assert_eq!(reopened.level(), Level::Expert);
}

#[test]
fn three_workspaces_follow_clicks_and_function_keys_with_an_instruction_in_six_languages() {
    #[cfg(feature = "ui-snapshots")]
    let mut snapshots = egui_kittest::SnapshotResults::new();
    for l in Language::ALL {
        for diagram in [false, true] {
            let mut app = Workbench::new().unwrap();
            app.choose_language(l);
            let mut h = harness(app);
            h.run();
            h.get_by_label(l.text(if diagram {
                "view_diagram"
            } else {
                "view_icons"
            }))
            .click();
            h.run();
            for (mode, key, shortcut, hint, name) in [
                (
                    Mode::Simulation,
                    "mode_test",
                    egui::Key::F3,
                    "hint_test",
                    "test",
                ),
                (
                    Mode::Documentation,
                    "mode_annotate",
                    egui::Key::F4,
                    "hint_annotate",
                    "annotate",
                ),
                (
                    Mode::Design,
                    "mode_build",
                    egui::Key::F2,
                    "hint_build",
                    "build",
                ),
            ] {
                let label = format!("{} · {:?}", l.text(key), shortcut);
                h.get_by_label(&label).click();
                settle(&mut h);
                assert_eq!(h.state().mode, mode);
                h.get_by_label(l.text(hint));
                #[cfg(feature = "ui-snapshots")]
                {
                    let view = if diagram { "diagram" } else { "icons" };
                    h.snapshot(format!("j8-student-{name}-{view}-{}", l.code()));
                    snapshots.extend_harness(&mut h);
                }
                #[cfg(not(feature = "ui-snapshots"))]
                let _ = name;
            }
            for (mode, key) in [
                (Mode::Simulation, egui::Key::F3),
                (Mode::Documentation, egui::Key::F4),
                (Mode::Design, egui::Key::F2),
            ] {
                h.key_press(key);
                settle(&mut h);
                assert_eq!(h.state().mode, mode);
            }
        }
    }
}

#[test]
fn light_theme_keeps_the_guided_cable_readable_in_both_views() {
    #[cfg(feature = "ui-snapshots")]
    let mut snapshots = egui_kittest::SnapshotResults::new();
    let l = Language::Fr;
    for diagram in [false, true] {
        let mut app = Workbench::new().unwrap();
        app.choose_language(l);
        let mut h = harness(app);
        h.ctx.set_theme(egui::ThemePreference::Light);
        h.run();
        assert_eq!(h.ctx.theme(), egui::Theme::Light);
        // The light workbench uses the dedicated tool surface.
        assert_eq!(
            h.ctx.style_of(egui::Theme::Light).visuals.panel_fill,
            egui::Color32::from_rgb(0xEF, 0xF3, 0xF8)
        );
        h.get_by_label(l.text(if diagram {
            "view_diagram"
        } else {
            "view_icons"
        }))
        .click();
        h.run();
        h.get_by_label(l.text("add_workstation")).click();
        h.run();
        let added = h.state().project().devices.last().unwrap().clone();
        h.get_by_label(&format!("{} · C", l.text("cable_tool")))
            .click();
        h.run();
        h.get_by_label(
            &l.format("canvas_device", &[("label", &added.label)])
                .unwrap(),
        )
        .click();
        h.run();
        h.get_by_label(
            &l.format("cable_step_second", &[("device", &added.label)])
                .unwrap(),
        );
        #[cfg(feature = "ui-snapshots")]
        {
            let view = if diagram { "diagram" } else { "icons" };
            h.snapshot(format!("j9-light-cable-{view}-{}", l.code()));
            snapshots.extend_harness(&mut h);
        }
        h.get_by_label(l.text("fit")).click();
        h.run();
        h.get_by_label(&format!("{} · F3", l.text("mode_test")))
            .click();
        settle(&mut h);
        assert_eq!(h.state().mode, Mode::Simulation);
        let source = &h.state().project().devices[0].label;
        // A modified click keeps this capture on the inspector.
        h.get_by_label(&l.format("canvas_device", &[("label", source)]).unwrap())
            .click_modifiers(egui::Modifiers::CTRL);
        h.run();
        h.get_by_label(l.text("resume"));
        h.get_by_label(l.text("send_ping"));
        h.get_by_label(l.text("story_title"));
        #[cfg(feature = "ui-snapshots")]
        {
            let view = if diagram { "diagram" } else { "icons" };
            h.snapshot(format!("j9-light-test-{view}-{}", l.code()));
            snapshots.extend_harness(&mut h);
        }
    }
    #[cfg(feature = "ui-snapshots")]
    snapshots.unwrap();
}

#[test]
fn simulation_controls_keep_their_identity_on_system_theme_change() {
    let app = Workbench::new().unwrap();
    let l = app.language();
    let device = l
        .format(
            "canvas_device",
            &[("label", &app.project().devices[0].label)],
        )
        .unwrap();
    let mut h = harness(app);
    h.ctx.set_theme(egui::ThemePreference::System);
    h.input_mut().system_theme = Some(egui::Theme::Light);
    h.run();
    h.get_by_label(&device).click();
    h.run();
    h.key_press(egui::Key::F3);
    settle(&mut h);

    let controls = |h: &Harness<'_, Workbench>| {
        [
            h.get_by_label(l.text("ping_target")).accesskit_node().id(),
            h.get_by_role_and_label(egui::Role::Slider, l.text("speed"))
                .accesskit_node()
                .id(),
            h.get_by_label(l.text("drop_hold")).accesskit_node().id(),
        ]
    };
    let light = controls(&h);
    h.get_by_label(l.text("ping_target")).focus();
    h.run();
    assert!(h.get_by_label(l.text("ping_target")).is_focused());

    h.input_mut().system_theme = Some(egui::Theme::Dark);
    h.run();
    assert_eq!(h.ctx.theme(), egui::Theme::Dark);
    assert_eq!(controls(&h), light);
    assert!(h.get_by_label(l.text("ping_target")).is_focused());
}

#[test]
fn light_canvas_shows_the_full_label_of_a_device_at_minimum_zoom() {
    let app = Workbench::new().unwrap();
    let language = app.language();
    let mut project = app.project().clone();
    let label = project.devices[2].label.clone();
    // Keep devices in view when changing zoom around the canvas origin.
    let origin = project.layout.devices[2].clone();
    for position in &mut project.layout.devices {
        position.x -= origin.x;
        position.y -= origin.y;
    }
    let mut h = harness(Workbench::from_project(project).unwrap());
    h.ctx.set_theme(egui::Theme::Light);
    h.ctx
        .global_style_mut(|style| style.interaction.tooltip_delay = 0.);
    h.run();
    h.get_by_role_and_label(egui::Role::Slider, language.text("zoom"))
        .set_value_accesskit(0.25);
    h.run();
    for view in ["view_icons", "view_diagram"] {
        h.get_by_label(language.text(view)).click();
        h.run();
        let device_label = language
            .format("canvas_device", &[("label", &label)])
            .unwrap();
        h.get_by_label(&device_label).hover();
        h.run();
        h.get_by_label(&device_label)
            .get_by_role(egui::Role::Tooltip)
            .get_by_label(&label);
    }
}

#[test]
fn illustrated_palette_and_guided_cable_connect_a_new_computer_in_six_languages() {
    #[cfg(feature = "ui-snapshots")]
    let mut snapshots = egui_kittest::SnapshotResults::new();
    for l in Language::ALL {
        for diagram in [false, true] {
            let mut app = Workbench::new().unwrap();
            app.choose_language(l);
            let mut h = harness(app);
            h.run();
            h.get_by_label(l.text(if diagram {
                "view_diagram"
            } else {
                "view_icons"
            }))
            .click();
            h.run();
            let devices = h.state().project().devices.len();
            let links = h.state().project().links.len();
            h.get_by_label(l.text("add_workstation")).click();
            h.run();
            assert_eq!(h.state().project().devices.len(), devices + 1);
            let added = h.state().project().devices.last().unwrap().clone();
            let switch = h
                .state()
                .project()
                .devices
                .iter()
                .find(|d| d.kind == sns_model::DeviceKind::Switch)
                .unwrap()
                .clone();
            h.get_by_label(&format!("{} · C", l.text("cable_tool")))
                .click();
            h.run();
            h.get_by_label(l.text("cable_step_first"));
            let device = |name: &str| l.format("canvas_device", &[("label", name)]).unwrap();
            h.get_by_label(&device(&added.label)).click();
            h.run();
            h.get_by_label(
                &l.format("cable_step_second", &[("device", &added.label)])
                    .unwrap(),
            );
            #[cfg(feature = "ui-snapshots")]
            {
                let view = if diagram { "diagram" } else { "icons" };
                h.snapshot(format!("j8-cable-{view}-{}", l.code()));
                snapshots.extend_harness(&mut h);
            }
            h.get_by_label(&device(&switch.label)).click();
            h.run();
            assert_eq!(h.state().project().links.len(), links + 1);
            h.get_by_label(
                &l.format("cable_done", &[("a", &added.label), ("b", &switch.label)])
                    .unwrap(),
            );
            assert_eq!(h.state().mode, Mode::Design);
            if l == Language::Fr {
                h.state_mut().choose_language(Language::De);
                h.run();
                h.get_by_label(
                    &Language::De
                        .format("cable_done", &[("a", &added.label), ("b", &switch.label)])
                        .unwrap(),
                );
                assert_eq!(h.state().project().links.len(), links + 1);
            }
        }
    }
}

fn routed(gateway: bool) -> sns_model::Project {
    let mut project =
        sns_project::parse_project(include_bytes!("../../../fixtures/valid/routed.json")).unwrap();
    if !gateway {
        project.devices[0].network.default_gateway = None;
    }
    project
}

/// Select A, ping B through two routers, and step until the trace holds `kind`.
fn ping_from_a(h: &mut Harness<'_, Workbench>, l: Language, kind: &str) -> usize {
    h.get_by_label(&l.format("canvas_device", &[("label", "A")]).unwrap())
        .click();
    h.run();
    h.get_by_label(&format!("{} · F3", l.text("mode_test")))
        .click();
    settle(h);
    h.get_by_label(l.text("ping_target"))
        .set_text_value_accesskit("192.168.30.2");
    h.run();
    h.get_by_label(l.text("send_ping")).click();
    settle(h);
    let mut most_in_flight = 0;
    for _ in 0..80 {
        if h.state().trace().iter().any(|e| e.kind == kind) {
            break;
        }
        h.get_by_label(l.text("step")).click();
        h.step();
        h.state_mut().wait_for_worker().unwrap();
        h.step();
        // Flights last a fraction of a second; measure before the harness settles.
        let in_flight = h.state().packets_in_flight();
        #[cfg(feature = "ui-snapshots")]
        if in_flight > 0 && most_in_flight == 0 && kind == "icmp.echo.reply" {
            // One harness step (a quarter second) puts the first packet mid-cable.
            h.step();
            let view = if h.state().display_preferences().representation
                == sns_settings::display::Representation::Diagram
            {
                "diagram"
            } else {
                "icons"
            };
            h.snapshot(format!("j8-packet-{view}-{}", l.code()));
        }
        most_in_flight = most_in_flight.max(in_flight);
        h.run();
    }
    assert!(h.state().trace().iter().any(|e| e.kind == kind), "{kind}");
    most_in_flight
}

#[test]
fn packet_journey_is_animated_and_told_from_the_trace_including_a_missing_gateway() {
    fn press(h: &mut Harness<'_, Workbench>, key: egui::Key) {
        h.key_press(key);
        h.run();
    }

    fn tab_to(h: &mut Harness<'_, Workbench>, label: &str) {
        for _ in 0..160 {
            if h.get_by_label(label).accesskit_node().is_focused() {
                return;
            }
            press(h, egui::Key::Tab);
        }
        panic!("not reachable with Tab: {label}");
    }

    #[cfg(feature = "ui-snapshots")]
    let mut snapshots = egui_kittest::SnapshotResults::new();
    for l in Language::ALL {
        for diagram in [false, true] {
            #[cfg(feature = "ui-snapshots")]
            let view = if diagram { "diagram" } else { "icons" };
            let mut app = Workbench::from_project(routed(true)).unwrap();
            app.choose_language(l);
            let mut h = harness(app);
            h.run();
            h.get_by_label(l.text(if diagram {
                "view_diagram"
            } else {
                "view_icons"
            }))
            .click();
            h.run();
            assert!(h.query_by_label(l.text("story_title")).is_none());
            let flights = ping_from_a(&mut h, l, "icmp.echo.reply");
            h.get_by_label(l.text("story_title"));
            assert!(flights > 0, "no packet was animated");
            let trace = h.state().trace().to_vec();
            h.run();
            let rtt = trace
                .iter()
                .find(|e| e.kind == "icmp.echo.reply")
                .and_then(|e| e.payload.get("rtt_us"))
                .and_then(|v| v.as_str())
                .unwrap()
                .parse::<u64>()
                .unwrap();
            for (key, params) in [
                (
                    "story_ping_sent",
                    vec![("device", "A"), ("target", "192.168.30.2")],
                ),
                (
                    "story_forwarded",
                    vec![("device", "R1"), ("next_hop", "192.168.20.2")],
                ),
                (
                    "story_echo_received",
                    vec![("device", "B"), ("source", "192.168.10.2")],
                ),
            ] {
                h.get_by_label(&l.format(key, &params).unwrap());
            }
            let ms = rtt.div_ceil(1000).to_string();
            h.get_by_label(
                &l.format(
                    "story_echo_reply",
                    &[("device", "A"), ("source", "192.168.30.2"), ("ms", &ms)],
                )
                .unwrap(),
            );
            // The story never adds facts: the trace is unchanged by drawing it.
            assert_eq!(h.state().trace(), trace.as_slice());
            #[cfg(feature = "ui-snapshots")]
            {
                h.snapshot(format!("j8-story-success-{view}-{}", l.code()));
                snapshots.extend_harness(&mut h);
            }

            let time = h.state().now();
            let start = l
                .format(
                    "story_ping_sent",
                    &[("device", "A"), ("target", "192.168.30.2")],
                )
                .unwrap();
            tab_to(&mut h, l.text("story_review"));
            press(&mut h, egui::Key::Enter);
            h.get_by_label(&start);
            let steps = sns_ui_egui::story::recent(h.state().project(), l, &trace, trace.len());
            let progress = l
                .format(
                    "story_progress",
                    &[("current", "1"), ("total", &steps.len().to_string())],
                )
                .unwrap();
            h.get_by_label(&progress);
            let started_at = trace[steps[0].event_index].time_us.0.to_string();
            h.get_by_label(
                &l.format("story_simulated_at", &[("time", &started_at)])
                    .unwrap(),
            );
            press(&mut h, egui::Key::Tab);
            assert!(
                h.get_by_label(l.text("story_next"))
                    .accesskit_node()
                    .is_focused()
            );
            press(&mut h, egui::Key::Enter);
            assert!(h.query_by_label(&start).is_none());
            #[cfg(feature = "ui-snapshots")]
            if l == Language::Fr {
                let mut options = egui_kittest::SnapshotOptions::default();
                if cfg!(target_os = "macos") && !diagram {
                    // Metal differs by one antialiased pixel at the edge of a device icon.
                    options.max_failed_pixels = 1;
                }
                h.snapshot_options(format!("j8-story-review-{view}-fr"), &options);
                snapshots.extend_harness(&mut h);
            }
            for _ in 2..steps.len() {
                press(&mut h, egui::Key::Enter);
            }
            let last = steps.last().unwrap();
            h.get_by_label(&last.text);
            assert!(
                h.get_by_label(l.text("story_previous"))
                    .accesskit_node()
                    .is_focused()
            );
            for _ in 1..steps.len() {
                press(&mut h, egui::Key::Enter);
            }
            h.get_by_label(&start);
            assert!(
                h.get_by_label(l.text("story_next"))
                    .accesskit_node()
                    .is_focused()
            );
            assert_eq!(h.state().trace(), trace.as_slice());
            assert_eq!(h.state().now(), time);
            let new_ping = l
                .format(
                    "story_ping_sent",
                    &[("device", "A"), ("target", "192.168.10.1")],
                )
                .unwrap();
            if l == Language::Fr {
                h.get_by_label(l.text("ping_target"))
                    .set_text_value_accesskit("192.168.10.1");
                h.run();
                h.get_by_label(l.text("send_ping")).click_accesskit();
                settle(&mut h);
                let next_ping = |h: &Harness<'_, Workbench>| {
                    h.state().trace()[trace.len()..]
                        .iter()
                        .any(|fact| fact.kind == "icmp.echo.requested")
                };
                for _ in 0..4 {
                    if next_ping(&h) {
                        break;
                    }
                    h.get_by_label(l.text("step")).click_accesskit();
                    settle(&mut h);
                }
                assert!(next_ping(&h));
                h.get_by_label(&progress);
                h.get_by_label(&start);
                assert!(h.query_by_label(&new_ping).is_none());
            }
            tab_to(&mut h, l.text("story_live"));
            press(&mut h, egui::Key::Enter);
            h.get_by_label(l.text("story_review"));
            assert!(h.query_by_label(l.text("story_next")).is_none());
            if l == Language::Fr {
                h.get_by_label(&new_ping);
            }

            let mut app = Workbench::from_project(routed(false)).unwrap();
            app.choose_language(l);
            let mut h = harness(app);
            h.run();
            h.get_by_label(l.text(if diagram {
                "view_diagram"
            } else {
                "view_icons"
            }))
            .click();
            h.run();
            ping_from_a(&mut h, l, "icmp.error");
            h.run();
            h.get_by_label(&l.format("story_no_route", &[("device", "A")]).unwrap());
            #[cfg(feature = "ui-snapshots")]
            {
                h.snapshot(format!("j8-story-no-gateway-{view}-{}", l.code()));
                snapshots.extend_harness(&mut h);
            }
        }
    }
}

fn terminal(h: &mut Harness<'_, Workbench>, l: Language, command: &str) {
    h.get_by_label(l.text("terminal_input")).focus();
    h.run();
    h.get_by_label(l.text("terminal_input")).type_text(command);
    h.run();
    h.key_press(egui::Key::Enter);
    settle(h);
}

fn finish_terminal_job(h: &mut Harness<'_, Workbench>, language: Language) {
    for _ in 0..62 {
        if h.get_by_label(language.text("interrupt"))
            .accesskit_node()
            .is_disabled()
        {
            return;
        }
        h.get_by_label(language.text("step")).click_accesskit();
        settle(h);
    }
    panic!("terminal still busy at {} µs", h.state().now());
}

#[test]
fn dual_stack_terminal_inspector_story_and_cache_use_the_same_ipv6_facts() {
    use sns_model::{Application, Id, Software};

    #[cfg(feature = "ui-snapshots")]
    let mut snapshots = egui_kittest::SnapshotResults::new();
    for l in Language::ALL {
        for diagram in [false, true] {
            let mut project =
                sns_project::parse_project(include_bytes!("../../../fixtures/valid/ipv6-lan.json"))
                    .unwrap();
            project.devices[0].applications.push(Application {
                id: Id::new("term").unwrap(),
                kind: Software::Terminal.id().into(),
                config: Default::default(),
                data: None,
                service: None,
            });
            let host_label = project.devices[0].label.clone();
            let mut app = Workbench::from_project(project).unwrap();
            app.choose_language(l);
            let mut h = harness(app);
            h.get_by_label(l.text(if diagram {
                "view_diagram"
            } else {
                "view_icons"
            }))
            .click();
            h.run();
            h.get_by_label(
                &l.format("canvas_device", &[("label", &host_label)])
                    .unwrap(),
            )
            .click();
            h.run();
            h.get_by_label(l.text("ipv6.configured_addresses"));
            h.get_by_label("fe80::ff:fe00:1/64");

            // The same Apply transaction rejects invalid input and commits valid edits.
            let field = l.text("ipv6.configured_addresses");
            h.get_by_label(field)
                .set_text_value_accesskit("2001:db8:1::");
            h.run();
            let before = h.state().project().clone();
            h.get_by_label(field)
                .set_text_value_accesskit("2001:db8:zz::2");
            h.run();
            h.get_by_label(l.text("validation.invalid_ipv6"));
            assert!(
                h.get_by_label(l.text("apply"))
                    .accesskit_node()
                    .is_disabled()
            );
            assert_eq!(h.state().project(), &before);
            h.get_by_label(field).set_text_value_accesskit(
                "2001:db8:1::2\n2001:db8:1234:5678:90ab:cdef:5678:90ab/64",
            );
            h.run();
            let apply = h.get_by_label(l.text("apply"));
            assert!(!apply.accesskit_node().is_disabled(), "{:?}", l.code());
            apply.focus();
            h.run();
            h.key_press(egui::Key::Enter);
            h.run();
            let config = h.state().project().devices[0].interfaces[0]
                .ipv6
                .as_ref()
                .unwrap();
            assert_eq!(config.addresses.len(), 2);
            assert_eq!(config.addresses[0].prefix_length, 64);

            h.key_press(egui::Key::F3);
            settle(&mut h);
            h.get_by_label(l.text("desktop")).click();
            h.run();
            h.get_by_label(&format!("{} · {}", l.text("open"), l.text("terminal")))
                .click();
            settle(&mut h);
            terminal(&mut h, l, "ipconfig");
            h.get_by_label_contains("2001:db8:1234:5678:90ab:cdef:5678:90ab/64");
            terminal(&mut h, l, "ping -c 1 192.168.1.3");
            let step_until =
                |h: &mut Harness<'_, Workbench>,
                 predicate: &dyn Fn(&Harness<'_, Workbench>) -> bool| {
                    for _ in 0..62 {
                        if predicate(h) {
                            return;
                        }
                        h.get_by_label(l.text("step")).click();
                        settle(h);
                    }
                    panic!("step limit for {} at {} µs", l.code(), h.state().now());
                };
            finish_terminal_job(&mut h, l);
            assert!(
                h.state()
                    .trace()
                    .iter()
                    .any(|fact| fact.kind == "icmp.echo.reply")
            );
            terminal(&mut h, l, "ping -c 1 2001:db8:1::3");
            finish_terminal_job(&mut h, l);
            assert!(
                h.state().trace().iter().any(|fact| {
                    fact.kind == "icmpv6.echo.reply" && fact.payload["source"] == "2001:db8:1::3"
                }),
                "{:?}",
                h.state()
                    .trace()
                    .iter()
                    .map(|fact| (&fact.kind, fact.time_us.0))
                    .collect::<Vec<_>>()
            );
            terminal(&mut h, l, "ndp");
            h.get_by_label_contains("host-a-p0 · 2001:db8:1::3");
            terminal(&mut h, l, "ping -c 1 2001:db8:1::99");
            finish_terminal_job(&mut h, l);
            h.get_by_label_contains(l.text("ndp.timeout"));
            h.get_by_label(l.text("close_view")).click();
            settle(&mut h);
            h.get_by_label(l.text("topology")).click();
            h.run();
            let failure = l
                .format(
                    "story_ndp_timeout",
                    &[("device", &host_label), ("target", "2001:db8:1::99")],
                )
                .unwrap();
            h.get_by_label(&failure).focus();
            h.run();
            #[cfg(feature = "ui-snapshots")]
            {
                let view = if diagram { "diagram" } else { "icons" };
                h.snapshot(format!("j9-ipv6-neighbor-absent-{view}-{}", l.code()));
                snapshots.extend_harness(&mut h);
            }
            h.key_press(egui::Key::Enter);
            h.run();
            let journey = h
                .state()
                .journey_event()
                .expect("keyboard opens the fact's journey");
            assert_eq!(journey.kind, "ndp.timeout");
            assert_eq!(journey.payload["interface"], "host-a-p0");
            assert_eq!(journey.payload["address"], "2001:db8:1::99");
            h.state_mut().choose_level(Level::Expert);
            h.run();
            h.get_by_label(l.text("tables")).click();
            h.run();
            h.get_by_label(l.text("ipv6.neighbor_cache"));
            h.get_by_label_contains("host-a-p0 · 2001:db8:1::3");
            // Expiration of both learned entries is driven by virtual events.
            step_until(&mut h, &|h| {
                h.state()
                    .trace()
                    .iter()
                    .filter(|fact| fact.kind == "ndp.cache.expired")
                    .count()
                    == 2
            });
            h.get_by_label(l.text("ipv6.neighbor_empty"));
        }
    }
}

#[test]
fn routed_ipv6_controls_commit_and_show_the_learned_address() {
    let mut scenario = sns_project::parse_scenario(include_bytes!(
        "../../../fixtures/valid/ipv6-routed-scenario.json"
    ))
    .unwrap();
    scenario.project.devices[0]
        .applications
        .push(sns_model::Application {
            id: sns_model::Id::new("term").unwrap(),
            kind: sns_model::Software::Terminal.id().into(),
            config: Default::default(),
            data: None,
            service: None,
        });
    let l = Language::Fr;
    let mut app = Workbench::from_project(scenario.project).unwrap();
    app.choose_language(l);
    app.choose_level(Level::Expert);
    let mut h = harness(app);
    let select = |h: &mut Harness<'_, Workbench>, label| {
        h.get_by_label(&l.format("canvas_device", &[("label", label)]).unwrap())
            .click();
        h.run();
    };
    select(&mut h, "R1");
    h.get_by_label(l.text("ipv6.forwarding"));
    let routes = l.text("ipv6.static_routes");
    let before = h.state().project().clone();
    h.get_by_label(routes)
        .set_text_value_accesskit("2001:db8:2::/64 erreur r1-transit");
    h.run();
    assert!(
        h.get_by_label(l.text("apply"))
            .accesskit_node()
            .is_disabled()
    );
    assert_eq!(h.state().project(), &before);
    h.get_by_label(routes).set_text_value_accesskit(
        "2001:db8:2::/64 fe80::12 r1-transit\n2001:db8:3::/64 fe80::12 r1-transit",
    );
    h.run();
    h.get_by_label(l.text("apply")).click_accesskit();
    settle(&mut h);
    assert_eq!(h.state().project().devices[1].network.ipv6_routes.len(), 2);

    select(&mut h, "A");
    h.get_by_label(l.text("ipv6.advanced")).click_accesskit();
    h.run();
    h.get_by_label(l.text("ipv6.link_local_manual"))
        .set_text_value_accesskit("fe80::a");
    h.run();
    h.get_by_label(l.text("apply")).click_accesskit();
    settle(&mut h);
    assert_eq!(
        h.state().project().devices[0].interfaces[0]
            .ipv6_link_local()
            .unwrap()
            .to_string(),
        "fe80::a"
    );

    h.key_press(egui::Key::F3);
    settle(&mut h);
    for _ in 0..32 {
        if h.state()
            .trace()
            .iter()
            .any(|fact| fact.kind == "ipv6.slaac.configured")
        {
            break;
        }
        h.get_by_label(l.text("step")).click_accesskit();
        settle(&mut h);
    }
    h.get_by_label(l.text("ipv6.learned_gateway"));
    h.get_by_label("2001:db8:1::ff:fe00:1/64");
    #[cfg(feature = "ui-snapshots")]
    {
        let mut snapshots = egui_kittest::SnapshotResults::new();
        h.snapshot("j9-ipv6-routed-inspector-fr");
        snapshots.extend_harness(&mut h);
    }
    h.get_by_label(l.text("desktop")).click();
    h.run();
    h.get_by_label(&format!("{} · {}", l.text("open"), l.text("terminal")))
        .click();
    settle(&mut h);
    terminal(&mut h, l, "ping -c 1 2001:db8:2::2");
    finish_terminal_job(&mut h, l);
    assert!(
        h.state()
            .trace()
            .iter()
            .any(|fact| fact.kind == "icmpv6.echo.reply"
                && fact.payload["source"] == "2001:db8:2::2")
    );
}

#[test]
fn vlan_ports_are_keyboard_reachable_and_the_applied_network_survives_reopen() {
    #[cfg(feature = "ui-snapshots")]
    let mut snapshots = egui_kittest::SnapshotResults::new();
    for language in Language::ALL {
        for diagram in [false, true] {
            let original = sns_project::parse_project(include_bytes!(
                "../../../fixtures/valid/vlan-access.json"
            ))
            .unwrap();
            let mut app = Workbench::from_project(original).unwrap();
            app.choose_language(language);
            let mut h = harness(app);
            h.get_by_label(language.text(if diagram {
                "view_diagram"
            } else {
                "view_icons"
            }))
            .click_accesskit();
            h.run();
            let access = language.text("vlan.access");
            h.get_by_label(&format!("switch-a-p0 · {access} · VLAN 10"))
                .focus();
            h.run();
            h.key_press(egui::Key::Enter);
            h.run();
            assert!(
                h.state()
                    .selected()
                    .iter()
                    .any(|id| id.as_str() == "switch-a")
            );
            assert!(h.query_by_label(language.text("vlan.configure")).is_none());
            h.state_mut().choose_level(Level::Expert);
            h.run();
            h.get_by_label(language.text("vlan.configure"))
                .click_accesskit();
            h.run();
            let initial = h.state().project().clone();
            h.get_by_label(language.text("vlan.vid"))
                .set_text_value_accesskit("4095");
            h.run();
            h.get_by_label(language.text("vlan.apply"))
                .click_accesskit();
            h.run();
            h.get_by_label_contains(language.text("validation.invalid_vlan"));
            assert_eq!(h.state().project(), &initial);
            h.get_by_label(language.text("vlan.vid"))
                .set_text_value_accesskit("20");
            h.run();
            h.get_by_label(language.text("vlan.apply"))
                .click_accesskit();
            h.run();
            h.get_by_label(&format!("switch-a-p0 · {access} · VLAN 20"));
            #[cfg(feature = "ui-snapshots")]
            {
                let view = if diagram { "diagram" } else { "icons" };
                h.snapshot(format!("j9-vlan-port-{view}-{}", language.code()));
                snapshots.extend_harness(&mut h);
            }
            h.get_by_label(language.text("vlan.trunk"))
                .click_accesskit();
            h.run();
            h.get_by_label(language.text("vlan.allowed"))
                .set_text_value_accesskit("1, 20");
            h.get_by_label(language.text("vlan.native"))
                .set_text_value_accesskit("20");
            h.run();
            h.get_by_label(language.text("vlan.apply"))
                .click_accesskit();
            h.run();
            assert_eq!(
                h.state()
                    .project()
                    .switching
                    .as_ref()
                    .unwrap()
                    .port(&sns_model::Id::new("switch-a-p0").unwrap())
                    .unwrap()
                    .vlan,
                sns_model::VlanPort::Trunk {
                    allowed: vec![1, 20],
                    native: 20
                }
            );
            let folder = tempfile::tempdir().unwrap();
            let path = folder.path().join("atelier.json");
            h.state_mut().save_project_to(path.clone()).unwrap();
            let mut reopened =
                Workbench::from_project(sns_project::load_project(&path).unwrap()).unwrap();
            reopened.choose_language(language);
            reopened.choose_level(Level::Expert);
            let mut h = harness(reopened);
            h.get_by_label(&language.format("canvas_device", &[("label", "A")]).unwrap())
                .click_accesskit();
            h.run();
            h.key_press(egui::Key::F3);
            settle(&mut h);
            h.get_by_label(language.text("ping_target"))
                .set_text_value_accesskit("192.168.1.4");
            h.run();
            h.get_by_label(language.text("send_ping")).click_accesskit();
            settle(&mut h);
            for _ in 0..40 {
                if h.state()
                    .trace()
                    .iter()
                    .any(|event| event.kind == "icmp.echo.reply")
                {
                    break;
                }
                h.get_by_label(language.text("step")).click_accesskit();
                settle(&mut h);
            }
            assert!(
                h.state()
                    .trace()
                    .iter()
                    .any(|event| event.kind == "icmp.echo.reply")
            );
            h.get_by_label(language.text("tables")).click_accesskit();
            h.run();
            h.get_by_label(language.text("vlan.sat"));
            h.get_by_label("switch-a · VLAN 20 · 02:00:00:00:00:01")
                .click_accesskit();
            h.run();
            assert!(!h.state().filtered_event_ids().is_empty());
            for id in h.state().filtered_event_ids() {
                let fact = h
                    .state()
                    .trace()
                    .iter()
                    .find(|event| event.event_id == id)
                    .unwrap();
                assert_eq!(sns_trace::vlan(fact), Some(20));
            }
        }
    }
}

#[test]
fn stp_blocked_port_opens_the_originating_fact_in_both_views() {
    #[cfg(feature = "ui-snapshots")]
    let mut snapshots = egui_kittest::SnapshotResults::new();
    for language in Language::ALL {
        for diagram in [false, true] {
            let project = sns_project::parse_project(include_bytes!(
                "../../../fixtures/valid/stp-triangle.json"
            ))
            .unwrap();
            let mut app = Workbench::from_project(project).unwrap();
            app.choose_language(language);
            let mut h = harness(app);
            h.get_by_label(language.text(if diagram {
                "view_diagram"
            } else {
                "view_icons"
            }))
            .click_accesskit();
            h.run();
            h.key_press(egui::Key::F3);
            settle(&mut h);
            for _ in 0..45 {
                if h.state().trace().iter().any(|event| {
                    event.kind == "stp.port_state"
                        && event.payload["interface"] == "switch-c-p1"
                        && event.payload["role"] == "blocked"
                }) {
                    break;
                }
                h.get_by_label(language.text("step")).click_accesskit();
                settle(&mut h);
            }
            h.get_by_label(language.text("fit")).click_accesskit();
            h.run();
            let marker = format!("switch-c-p1 · {}", language.text("stp.role.blocked"));
            h.get_by_label(&marker).focus();
            h.run();
            #[cfg(feature = "ui-snapshots")]
            {
                let view = if diagram { "diagram" } else { "icons" };
                h.snapshot(format!("j9-stp-blocked-{view}-{}", language.code()));
                snapshots.extend_harness(&mut h);
            }
            h.key_press(egui::Key::Enter);
            h.run();
            let fact = h.state().journey_event().unwrap();
            assert_eq!(fact.kind, "stp.port_state");
            assert_eq!(fact.payload["interface"], "switch-c-p1");
            assert_eq!(fact.payload["role"], "blocked");
            h.state_mut().choose_level(Level::Expert);
            h.run();
            h.get_by_label(language.text("tables")).click_accesskit();
            h.run();
            h.get_by_label(language.text("stp.table"));
            h.get_by_label(language.text("stp.role.blocked"));
            h.get_by_label(language.text("exchanges")).click_accesskit();
            h.run();
            let count = h.state().filtered_event_ids().len();
            h.get_by_label(language.text("stp.show_bpdu"))
                .click_accesskit();
            h.run();
            assert!(h.state().filtered_event_ids().len() > count);
            h.state_mut().choose_level(Level::Student);
            h.run();
            assert_eq!(h.state().filtered_event_ids().len(), count);
        }
    }
}

#[test]
fn tracked_classroom_connection_links_the_table_to_the_firewall_fact() {
    let scenario = sns_project::parse_scenario(include_bytes!(
        "../../../fixtures/valid/stateful-firewall-scenario.json"
    ))
    .unwrap();
    let project = scenario.project.clone();
    let mut engine = sns_engine::Engine::new(scenario, None, Default::default()).unwrap();
    engine.run(20_000, Some(750_000)).unwrap();
    let checkpoint = serde_json::to_vec(&engine.checkpoint().unwrap()).unwrap();
    #[cfg(feature = "ui-snapshots")]
    let mut snapshots = egui_kittest::SnapshotResults::new();
    for language in Language::ALL {
        for diagram in [false, true] {
            let mut app = Workbench::from_project(project.clone()).unwrap();
            app.choose_language(language);
            let mut preferences = app.display_preferences().clone();
            preferences.representation = if diagram {
                sns_settings::display::Representation::Diagram
            } else {
                sns_settings::display::Representation::Icons
            };
            app.set_display_preferences(preferences).unwrap();
            app.begin_checkpoint_restore(checkpoint.clone()).unwrap();
            let mut h = harness(app);
            for _ in 0..200 {
                h.step();
                if !h.state().runtime_busy() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            h.run();
            assert!(!h.state().runtime_busy());
            assert_eq!(h.state().mode, Mode::Simulation);
            h.get_by_label(language.text("close_view"))
                .click_accesskit();
            h.run();
            h.get_by_label(language.text("tables")).click_accesskit();
            h.run();
            h.get_by_label(language.text("conntrack.table"));
            let connection = format!(
                "{} · 192.168.10.2:40000 → 198.51.100.10:7777",
                language.text("conntrack.established")
            );
            h.get_by_label(&connection).focus();
            h.run();
            #[cfg(feature = "ui-snapshots")]
            if (language == Language::Fr && diagram) || (language == Language::De && !diagram) {
                let view = if diagram { "diagram" } else { "icons" };
                h.snapshot(format!("j9-conntrack-{view}-{}", language.code()));
                snapshots.extend_harness(&mut h);
            }
            h.key_press(egui::Key::Enter);
            h.run();
            let event = h.state().journey_event().unwrap();
            assert_eq!(event.kind, "conntrack.verdict");
            assert_eq!(event.payload["classification"], "conntrack.established");
            assert_eq!(event.payload["verdict"], "accept");
        }
    }
}

#[test]
fn terminal_results_read_as_sentences_for_students_and_stay_structured_for_experts() {
    #[cfg(feature = "ui-snapshots")]
    let mut snapshots = egui_kittest::SnapshotResults::new();
    for l in Language::ALL {
        let mut app = Workbench::from_project(
            sns_project::parse_project(include_bytes!("../../../fixtures/valid/hosts.json"))
                .unwrap(),
        )
        .unwrap();
        app.choose_language(l);
        let mut h = Harness::builder()
            .with_max_steps(20)
            .with_size((1440., 1000.))
            .build_ui_state(|ui, state| state.show(ui), app);
        h.run();
        h.get_by_label(&format!("{} · F3", l.text("mode_test")))
            .click();
        settle(&mut h);
        h.get_by_label(l.text("desktop")).click();
        h.run();
        h.get_by_label(&format!("{} · {}", l.text("open"), l.text("terminal")))
            .click();
        settle(&mut h);
        terminal(&mut h, l, "ipconfig");
        let card = l
            .format(
                "term_ip_card",
                &[
                    ("id", "host-a-p0"),
                    ("address", "192.168.1.2"),
                    ("prefix", "24"),
                    ("mode", l.text("term_mode_static")),
                    ("mac", "02:00:00:00:00:01"),
                ],
            )
            .unwrap();
        let expected = [
            card.as_str(),
            l.text("term_gateway_none"),
            l.text("term_dns_none"),
        ]
        .join("\n");
        h.get_by_label(&expected);
        assert!(h.query_by_label_contains("\"interfaces\"").is_none());
        terminal(&mut h, l, "arp");
        h.get_by_label(l.text("term_arp_empty"));
        terminal(&mut h, l, "ping -c 1 192.168.1.3");
        let summary = l
            .format(
                "term_ping_summary_ok",
                &[("sent", "1"), ("received", "1"), ("lost", "0")],
            )
            .unwrap();
        // Stop as soon as ping reports: further steps would let the ARP cache expire.
        for _ in 0..60 {
            if h.query_by_label_contains(&summary).is_some() {
                break;
            }
            h.get_by_label(l.text("step")).click();
            settle(&mut h);
        }
        h.get_by_label_contains(&summary);
        let reply_prefix = l
            .format("term_ping_reply", &[("source", "192.168.1.3"), ("ms", "")])
            .unwrap();
        let reply_prefix = reply_prefix.split("  ").next().unwrap().trim_end();
        h.get_by_label_contains(reply_prefix);
        terminal(&mut h, l, "arp");
        let host_b_mac = h
            .state()
            .project()
            .devices
            .iter()
            .find(|d| d.id.as_str() == "host-b")
            .unwrap()
            .interfaces[0]
            .mac
            .to_string();
        h.get_by_label(
            &l.format(
                "term_arp_row",
                &[
                    ("address", "192.168.1.3"),
                    ("mac", &host_b_mac),
                    ("interface", "host-a-p0"),
                ],
            )
            .unwrap(),
        );
        #[cfg(feature = "ui-snapshots")]
        {
            h.snapshot(format!("j8-terminal-student-{}", l.code()));
            snapshots.extend_harness(&mut h);
        }
        h.state_mut().choose_level(Level::Expert);
        h.run();
        h.get_by_label_contains("\"interfaces\"");
        assert!(h.query_by_label(&expected).is_none());
        #[cfg(feature = "ui-snapshots")]
        {
            h.snapshot(format!("j8-terminal-expert-{}", l.code()));
            snapshots.extend_harness(&mut h);
        }
    }
}

#[test]
fn equipment_sheet_explains_fields_and_judges_the_gateway_while_typing() {
    #[cfg(feature = "ui-snapshots")]
    let mut snapshots = egui_kittest::SnapshotResults::new();
    for l in Language::ALL {
        let mut app = Workbench::from_project(routed(false)).unwrap();
        app.choose_language(l);
        let mut h = harness(app);
        h.run();
        h.get_by_label(&l.format("canvas_device", &[("label", "A")]).unwrap())
            .click();
        h.run();
        h.get_by_label(l.text("help_gateway"));
        h.get_by_label(l.text("help_ipv4"));
        h.get_by_label(l.text("advice_gateway_missing"));
        let gateway = |h: &mut Harness<'_, Workbench>, value: &str| {
            h.get_by_label(l.text("gateway"))
                .set_text_value_accesskit(value);
            h.run();
        };
        gateway(&mut h, "192.168.1.1");
        h.get_by_label(
            &l.format("advice_gateway_outside", &[("network", "192.168.10.0/24")])
                .unwrap(),
        );
        gateway(&mut h, "192.168.10");
        h.get_by_label(l.text("advice_gateway_invalid"));
        gateway(&mut h, "192.168.10.1");
        h.get_by_label(l.text("advice_gateway_ok"));
        #[cfg(feature = "ui-snapshots")]
        {
            h.snapshot(format!("j8-sheet-{}", l.code()));
            snapshots.extend_harness(&mut h);
        }
        // Advice reads the draft: nothing is applied until the existing Apply command.
        assert_eq!(h.state().project().devices[0].network.default_gateway, None);
        h.get_by_label(l.text("apply")).click();
        h.run();
        assert_eq!(
            h.state().project().devices[0]
                .network
                .default_gateway
                .as_deref(),
            Some("192.168.10.1")
        );
        h.state_mut().choose_level(Level::Expert);
        h.run();
        assert!(h.query_by_label(l.text("help_gateway")).is_none());
        h.get_by_label(l.text("advice_gateway_ok"));
    }
}

#[test]
fn a_mission_is_started_explained_repaired_scored_and_unlocks_the_next() {
    #[cfg(feature = "ui-snapshots")]
    let mut snapshots = egui_kittest::SnapshotResults::new();
    let catalog = sns_missions::builtin();
    let title = |i: usize, code: &str| sns_missions::text(&catalog[i].title, code).to_owned();
    for l in Language::ALL {
        let code = l.code();
        let mut app = Workbench::new().unwrap();
        app.choose_language(l);
        let mut h = harness(app);
        h.run();
        h.get_by_label(l.text("missions")).click();
        h.run();
        let start = |i: usize| format!("{} · {}", l.text("mission_start"), title(i, code));
        h.get_by_label(&start(0));
        assert!(h.get_by_label(&start(1)).accesskit_node().is_disabled());
        h.get_by_label(&start(0)).click();
        settle(&mut h);
        assert_eq!(h.state().project(), &catalog[0].project);
        let heading = l
            .format("mission_heading", &[("title", &title(0, code))])
            .unwrap();
        h.get_by_label(&heading);
        let objective = |i: usize, done: bool| {
            format!(
                "{} · {}",
                l.text(if done { "mission_done" } else { "mission_todo" }),
                sns_missions::text(&catalog[0].objectives[i].text, code)
            )
        };
        h.get_by_label(&objective(0, false));
        // "Check" explains the first unmet objective with the author's words.
        h.get_by_label(l.text("mission_check")).click();
        h.run();
        h.get_by_label(sns_missions::text(&catalog[0].objectives[0].explain, code));
        h.get_by_label(l.text("mission_hint_button")).click();
        h.run();
        h.get_by_label(&format!(
            "{} · {}",
            l.text("mission_hint"),
            sns_missions::text(&catalog[0].hints[0], code)
        ));
        // Repair with the guided cable, through the regular topology transaction.
        h.get_by_label(&format!("{} · C", l.text("cable_tool")))
            .click();
        h.run();
        for device in ["Poste C", "Commutateur"] {
            h.get_by_label(&l.format("canvas_device", &[("label", device)]).unwrap())
                .click();
            h.run();
        }
        h.get_by_label(&objective(0, true));
        // Once repaired, the explanation of that objective disappears.
        assert!(
            h.query_by_label(sns_missions::text(&catalog[0].objectives[0].explain, code))
                .is_none()
        );
        h.get_by_label(&format!("{} · C", l.text("cable_tool")))
            .click();
        h.run();
        h.get_by_label(&l.format("canvas_device", &[("label", "Poste A")]).unwrap())
            .click();
        h.run();
        h.get_by_label(&format!("{} · F3", l.text("mode_test")))
            .click();
        settle(&mut h);
        h.get_by_label(l.text("ping_target"))
            .set_text_value_accesskit("192.168.1.4");
        h.run();
        h.get_by_label(l.text("send_ping")).scroll_to_me();
        h.run();
        h.get_by_label(l.text("send_ping")).click();
        settle(&mut h);
        for _ in 0..40 {
            if h.query_by_label(l.text("mission_complete")).is_some() {
                break;
            }
            h.get_by_label(l.text("step")).click();
            settle(&mut h);
        }
        h.get_by_label(l.text("mission_complete"));
        h.get_by_label(&objective(1, true));
        h.get_by_label(&l.format("mission_stars", &[("count", "2")]).unwrap());
        assert_eq!(h.state().mission_stars("forgotten-cable"), 2);
        let report = h.state_mut().mission_report().unwrap();
        assert!(report.complete);
        assert_eq!(report.stars, Some(2));
        #[cfg(feature = "ui-snapshots")]
        {
            // Let transient cable highlights and packets finish before capturing.
            for _ in 0..4 {
                h.step();
            }
            h.run();
            h.snapshot(format!("j8-mission-complete-{code}"));
            snapshots.extend_harness(&mut h);
        }
        // Leaving Test resets the trace; the observed reply keeps the mission complete.
        h.get_by_label(&format!("{} · F2", l.text("mode_build")))
            .click();
        settle(&mut h);
        h.get_by_label(l.text("mission_complete"));
        h.get_by_label(l.text("mission_next")).click();
        h.run();
        // The repaired network is unsaved: the usual confirmation protects it.
        h.get_by_label(l.text("discard")).click();
        settle(&mut h);
        assert_eq!(h.state().project(), &catalog[1].project);
        h.get_by_label(
            &l.format("mission_heading", &[("title", &title(1, code))])
                .unwrap(),
        );
        h.get_by_label(l.text("missions")).click();
        h.run();
        assert!(!h.get_by_label(&start(1)).accesskit_node().is_disabled());
        #[cfg(feature = "ui-snapshots")]
        {
            h.snapshot(format!("j8-mission-map-{code}"));
            snapshots.extend_harness(&mut h);
        }
        // Close the map, which overlaps the card, then leave the mission.
        h.get_by_role_and_label(egui::Role::Button, l.text("missions"))
            .click();
        h.run();
        h.get_by_label(l.text("mission_quit")).click();
        h.run();
        assert!(h.state_mut().mission_report().is_none());
    }
}

#[test]
fn dns_mission_from_the_map_reports_each_stage_and_persists_stars() {
    let dir = tempfile::tempdir().unwrap();
    let preferences = dir.path().join("settings.json");
    let mut profile = sns_settings::Settings::default();
    profile.missions.insert("forgotten-cable".into(), 3);
    profile.missions.insert("forgotten-gateway".into(), 3);
    sns_settings::save(&preferences, &profile).unwrap();
    let app = Workbench::with_preferences(Some(preferences.clone())).unwrap();
    let l = Language::Fr;
    let mission = sns_missions::builtin()
        .into_iter()
        .find(|mission| mission.id == "broken-directory")
        .unwrap();
    let mut h = harness(app);
    let capture = |h: &mut Harness<'_, Workbench>, stage: &str, expected: [bool; 3]| {
        let report = h.state_mut().mission_report().unwrap();
        assert_eq!(
            report
                .objectives
                .iter()
                .map(|item| item.done)
                .collect::<Vec<_>>(),
            expected
        );
        for (objective, done) in mission.objectives.iter().zip(expected) {
            h.get_by_label(&format!(
                "{} · {}",
                l.text(if done { "mission_done" } else { "mission_todo" }),
                sns_missions::text(&objective.text, l.code())
            ));
        }
        if let Some(path) = std::env::var_os("SNS_RECORD_S05") {
            let path = std::path::PathBuf::from(path).join(stage);
            std::fs::create_dir_all(&path).unwrap();
            sns_project::save_project(&path.join("project.json"), h.state().project()).unwrap();
            std::fs::write(
                path.join("workbench.json"),
                serde_json::to_vec_pretty(&report).unwrap(),
            )
            .unwrap();
            let mut trace = Vec::new();
            for event in h.state().trace() {
                serde_json::to_writer(&mut trace, event).unwrap();
                trace.push(b'\n');
            }
            std::fs::write(path.join("trace.jsonl"), trace).unwrap();
        }
    };
    let start_dns = |h: &mut Harness<'_, Workbench>| {
        h.get_by_label("Tester · F3").click();
        settle(h);
        h.get_by_label(l.text("desktop")).click();
        h.run();
        h.get_by_label("Serveur école").click();
        h.run();
        h.get_by_label(&format!("{} · {}", l.text("open"), l.text("dns_software")))
            .click();
        settle(h);
        h.get_by_label(l.text("start_service")).click();
        settle(h);
        h.get_by_label(l.text("close_view")).click();
        settle(h);
    };

    h.run();
    h.get_by_label(l.text("missions")).click();
    h.run();
    h.get_by_label(&format!(
        "{} · {}",
        l.text("mission_start"),
        sns_missions::text(&mission.title, l.code())
    ))
    .click_accesskit();
    settle(&mut h);
    h.get_by_label(l.text("mission_check")).click();
    h.run();
    h.get_by_label(sns_missions::text(&mission.objectives[0].explain, l.code()));
    capture(&mut h, "initial", [false, false, false]);

    start_dns(&mut h);
    capture(&mut h, "service", [true, false, false]);

    h.get_by_label("Construire · F2").click();
    settle(&mut h);
    h.get_by_label(l.text("topology")).click();
    h.run();
    h.get_by_label(&l.format("canvas_device", &[("label", "Poste A")]).unwrap())
        .click();
    h.run();
    h.get_by_label(l.text("dns_server"))
        .set_text_value_accesskit("192.168.1.3");
    h.run();
    h.get_by_label(l.text("apply")).click_accesskit();
    settle(&mut h);
    assert_eq!(
        h.state().project().devices[0].network.dns_server.as_deref(),
        Some("192.168.1.3")
    );
    start_dns(&mut h);
    h.get_by_label("Poste A").click();
    h.run();
    h.get_by_label(&format!("{} · {}", l.text("open"), l.text("terminal")))
        .click();
    settle(&mut h);
    terminal(&mut h, l, "host www.ecole.test");
    for _ in 0..180 {
        if h.state_mut().mission_report().unwrap().complete {
            break;
        }
        h.get_by_label(l.text("step")).click();
        settle(&mut h);
    }
    capture(&mut h, "repaired", [true, true, true]);
    h.get_by_label(l.text("mission_complete"));
    h.state_mut().wait_for_preferences().unwrap();
    let reopened = Workbench::with_preferences(Some(preferences)).unwrap();
    assert_eq!(reopened.mission_stars(&mission.id), 3);
}

#[test]
fn ipv6_mission_reports_a_failed_solicitation_then_the_repaired_dual_stack() {
    let dir = tempfile::tempdir().unwrap();
    let preferences = dir.path().join("settings.json");
    let mut profile = sns_settings::Settings::default();
    for prerequisite in ["forgotten-cable", "forgotten-gateway", "broken-directory"] {
        profile.missions.insert(prerequisite.into(), 3);
    }
    sns_settings::save(&preferences, &profile).unwrap();
    let l = Language::Fr;
    let mission = sns_missions::builtin()
        .into_iter()
        .find(|mission| mission.id == "absent-ipv6-neighbor")
        .unwrap();
    let mut h = harness(Workbench::with_preferences(Some(preferences.clone())).unwrap());
    let start_terminal = |h: &mut Harness<'_, Workbench>| {
        h.get_by_label("Tester · F3").click_accesskit();
        settle(h);
        h.get_by_label(l.text("desktop")).click_accesskit();
        h.run();
        h.get_by_role_and_label(egui::Role::Button, "A")
            .click_accesskit();
        h.run();
        h.get_by_label(&format!("{} · {}", l.text("open"), l.text("terminal")))
            .click_accesskit();
        settle(h);
    };
    let capture = |h: &mut Harness<'_, Workbench>, stage: &str| {
        let report = h.state_mut().mission_report().unwrap();
        if let Some(path) = std::env::var_os("SNS_RECORD_S21") {
            let path = std::path::PathBuf::from(path).join(stage);
            std::fs::create_dir_all(&path).unwrap();
            sns_project::save_project(&path.join("project.json"), h.state().project()).unwrap();
            let mut json = serde_json::to_vec_pretty(&report).unwrap();
            json.push(b'\n');
            std::fs::write(path.join("workbench.json"), json).unwrap();
            let trace = std::fs::File::create(path.join("trace.jsonl")).unwrap();
            let mut trace = std::io::BufWriter::new(trace);
            for event in h.state().trace() {
                use std::io::Write;
                serde_json::to_writer(&mut trace, event).unwrap();
                trace.write_all(b"\n").unwrap();
            }
        }
        report
    };
    h.get_by_role_and_label(egui::Role::Button, l.text("missions"))
        .click_accesskit();
    h.run();
    h.get_by_label(&format!(
        "{} · {}",
        l.text("mission_start"),
        sns_missions::text(&mission.title, l.code())
    ))
    .click_accesskit();
    settle(&mut h);
    start_terminal(&mut h);
    terminal(&mut h, l, "ping -c 1 2001:db8:1::3");
    finish_terminal_job(&mut h, l);
    h.get_by_label_contains(l.text("ndp.timeout"));
    let failed = capture(&mut h, "absent");
    assert!(!failed.complete);
    assert!(
        failed
            .objectives
            .iter()
            .all(|objective| objective.explanation.is_some())
    );
    h.get_by_label(l.text("close_view")).click_accesskit();
    settle(&mut h);
    h.get_by_label(l.text("topology")).click_accesskit();
    h.run();
    h.get_by_label(l.text("mission_check")).click_accesskit();
    h.run();
    h.get_by_label(sns_missions::text(&mission.objectives[0].explain, l.code()));

    h.get_by_label("Construire · F2").click_accesskit();
    settle(&mut h);
    h.get_by_label(&l.format("canvas_device", &[("label", "B")]).unwrap())
        .click_accesskit();
    h.run();
    h.get_by_label(l.text("ipv6.configured_addresses"))
        .set_text_value_accesskit("2001:db8:1::3/64");
    h.run();
    h.get_by_label(l.text("apply")).click_accesskit();
    settle(&mut h);
    assert!(h.state_mut().mission_report().unwrap().objectives[0].done);

    start_terminal(&mut h);
    for target in ["2001:db8:1::3", "192.168.1.3"] {
        terminal(&mut h, l, &format!("ping -c 1 {target}"));
        finish_terminal_job(&mut h, l);
    }
    let repaired = capture(&mut h, "repaired");
    assert!(repaired.complete);
    assert_eq!(repaired.stars, Some(3));
    h.get_by_label(l.text("mission_complete"));
    h.state_mut().wait_for_preferences().unwrap();
    assert_eq!(
        Workbench::with_preferences(Some(preferences))
            .unwrap()
            .mission_stars(&mission.id),
        3
    );
}
