use egui_kittest::{Harness, kittest::Queryable as _};
use sns_i18n::Language;
use sns_model::{Id, J9_EXTENDED_PROJECT_VERSION};
use sns_ui_egui::Workbench;

fn expert_project(bytes: &[u8], device: &str) -> Harness<'static, Workbench> {
    let project = sns_project::parse_project(bytes).unwrap();
    let mut workbench = Workbench::from_project(project).unwrap();
    workbench.choose_language(Language::En);
    let mut h = Harness::builder()
        .with_size((1500., 1000.))
        .build_ui_state(|ui, app| app.show(ui), workbench);
    let l = Language::En;
    h.run();
    h.get_by_label(l.text("level_expert")).click();
    h.run();
    h.get_by_label(&l.format("canvas_device", &[("label", device)]).unwrap())
        .click();
    h.run();
    h
}

#[test]
fn expert_switch_panel_enables_rstp_edges_or_a_bounded_loop() {
    let l = Language::En;
    let mut h = expert_project(
        include_bytes!("../../../fixtures/valid/stp-triangle.json"),
        "SWC",
    );
    h.get_by_label(l.text("stp.configure")).click_accesskit();
    h.run();
    h.get_by_label(l.text("stp.enable_rstp")).click_accesskit();
    h.run();
    h.get_by_label(&format!("{} · switch-c-p0", l.text("stp.edge")))
        .click_accesskit();
    assert!(
        h.query_by_label(&format!("{} · switch-c-p1", l.text("stp.edge")))
            .is_none()
    );
    h.run();
    h.get_by_label(l.text("stp.apply")).click_accesskit();
    h.run();
    let project = h.state().project();
    assert_eq!(project.schema_version, J9_EXTENDED_PROJECT_VERSION);
    let tree = project.switching.as_ref().unwrap().stp.as_ref().unwrap();
    assert!(tree.rapid);
    assert!(tree.edge_ports.contains(&Id::new("switch-c-p0").unwrap()));

    h.get_by_label(l.text("stp.enable")).click_accesskit();
    h.run();
    h.get_by_label(l.text("switch.demo")).click_accesskit();
    h.run();
    h.get_by_label(l.text("stp.apply")).click_accesskit();
    h.run();
    let project = h.state().project();
    assert!(project.switching.as_ref().unwrap().loop_demo);
    assert!(project.switching.as_ref().unwrap().stp.is_none());
}

#[test]
fn expert_router_and_modem_panels_edit_the_persisted_vlan_configuration() {
    let l = Language::En;
    let mut h = expert_project(
        include_bytes!("../../../fixtures/valid/vlan-router-on-stick.json"),
        "R1",
    );
    h.get_by_label(l.text("vlan.router_subinterfaces"))
        .click_accesskit();
    h.run();
    #[cfg(feature = "ui-snapshots")]
    if let Some(path) = std::env::var_os("SNS_SWITCHING_UI_CAPTURE") {
        h.render().unwrap().save(path).unwrap();
    }
    h.get_by_label(l.text("vlan.remove_subinterface"))
        .click_accesskit();
    h.run();
    let project = h.state().project();
    let config = project.switching.as_ref().unwrap();
    assert_eq!(config.router_subinterfaces.len(), 1);
    assert!(
        config
            .router_subinterfaces
            .contains_key(&Id::new("r1-p1").unwrap())
    );

    let mut h = expert_project(
        include_bytes!("../../../fixtures/valid/modem-connect.json"),
        "Modem pont",
    );
    h.get_by_label(l.text("vlan.tagged_bridge"))
        .click_accesskit();
    h.run();
    h.get_by_label(l.text("vlan.bridge_enable"))
        .click_accesskit();
    h.run();
    let project = h.state().project();
    assert_eq!(project.schema_version, J9_EXTENDED_PROJECT_VERSION);
    assert!(
        project
            .switching
            .as_ref()
            .unwrap()
            .tagged_modems
            .contains(&Id::new("modem").unwrap())
    );
    assert!(h.state().trace().is_empty());
}
