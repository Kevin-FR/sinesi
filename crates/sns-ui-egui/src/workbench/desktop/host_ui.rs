//! Window for a simulated host. Application panels and commands are shared.
use super::*;
use crate::workbench::icons::Icon;
use sns_apps::HostView;

#[derive(Default)]
pub(super) struct HostDesktops {
    windows: BTreeMap<Id, HostWindow>,
    embedded: BTreeSet<Id>,
}

#[derive(Default)]
struct HostWindow {
    screen: Screen,
    raise: bool,
    return_focus: Option<egui::Id>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
enum Screen {
    #[default]
    Home,
    Catalogue,
    Network,
    Application(Id),
}

impl HostDesktops {
    pub(super) fn is_embedded(&self, app: &Id) -> bool {
        self.embedded.contains(app)
    }

    pub(super) fn retain_applications(&mut self, hosts: &[HostView]) {
        self.embedded.retain(|id| {
            hosts
                .iter()
                .any(|h| h.applications.iter().any(|a| &a.id == id))
        });
    }
}

impl Workbench {
    pub(in crate::workbench) fn open_host_desktop(&mut self, host: Id) {
        self.desktop
            .host_desktops
            .windows
            .entry(host)
            .or_default()
            .raise = true;
    }

    pub(super) fn open_application(&mut self, host: &Id, app: &Id, embedded: bool) {
        self.app_command(
            host,
            AppCommand::OpenView {
                application: app.clone(),
            },
        );
        let desktops = &mut self.desktop.host_desktops;
        match (embedded, desktops.windows.get(host)) {
            (true, Some(_)) => {
                desktops.embedded.insert(app.clone());
                self.set_host_screen(host, &Screen::Application(app.clone()));
            }
            (_, window) => {
                desktops.embedded.remove(app);
                if let Some(window) = window
                    && matches!(&window.screen, Screen::Application(current) if current == app)
                {
                    self.set_host_screen(host, &Screen::Home);
                }
            }
        }
    }

    fn set_host_screen(&mut self, host: &Id, screen: &Screen) {
        let current = &mut self
            .desktop
            .host_desktops
            .windows
            .get_mut(host)
            .unwrap()
            .screen;
        if current != screen {
            let previous = std::mem::replace(current, screen.clone());
            self.leave_host_screen(host, previous);
        }
    }

    fn leave_host_screen(&mut self, host: &Id, screen: Screen) {
        let Screen::Application(app) = screen else {
            return;
        };
        if let Some(import) = &mut self.desktop.file_import {
            import.cancel_for(host, &app);
        }
        if self.desktop.host_desktops.is_embedded(&app)
            && self
                .worker
                .view
                .hosts
                .iter()
                .find(|view| &view.device == host)
                .and_then(|view| view.applications.iter().find(|view| view.id == app))
                .is_some_and(|view| view.visible || self.worker.pending_commands())
        {
            self.app_command(host, AppCommand::CloseView { application: app });
        }
    }

    fn close_host_desktop(&mut self, host: &Id) -> Option<egui::Id> {
        let state = self.desktop.host_desktops.windows.remove(host)?;
        self.leave_host_screen(host, state.screen);
        state.return_focus
    }

    pub(in crate::workbench) fn host_desktop_windows(
        &mut self,
        ctx: &egui::Context,
        interactive: bool,
    ) {
        let ids: Vec<_> = self.desktop.host_desktops.windows.keys().cloned().collect();
        let hosts = self.worker.view.hosts.clone();
        for (index, host) in ids.into_iter().enumerate() {
            let current = self.worker.current();
            let projection = current
                .then(|| hosts.iter().find(|h| h.device == host))
                .flatten();
            let Some(title) = self
                .host_desktop_title(&host)
                .filter(|_| !current || projection.is_some())
            else {
                self.close_host_desktop(&host);
                continue;
            };

            let state = self.desktop.host_desktops.windows.get_mut(&host).unwrap();
            let raise = state.raise && interactive;
            if raise {
                state.return_focus = ctx.memory(|m| m.focused());
                state.raise = projection.is_none();
            }
            let open = if ctx.embed_viewports() {
                let offset = index.min(5) as f32 * 24.;
                self.host_desktop_embedded(ctx, &host, title, projection, raise, offset)
            } else {
                self.host_desktop_detached(ctx, &host, title, projection, raise, interactive)
            };
            if !open {
                if let Some(origin) = self.close_host_desktop(&host) {
                    ctx.memory_mut(|m| m.request_focus(origin));
                }
                ctx.request_repaint();
            }
        }
    }

    fn host_desktop_title(&self, host: &Id) -> Option<String> {
        let mut title = self.project().device(host)?.label.clone();
        if self.worker.current()
            && let Some(device) = self.worker.view.effective.device(host)
        {
            let ip = device.interfaces.iter().find_map(|nic| match &nic.ipv4 {
                Some(Ipv4Config::Static { address, .. }) => Some(address.clone()),
                _ => None,
            });
            let ip = ip.or_else(|| {
                device.interfaces.iter().find_map(|nic| {
                    nic.ipv6
                        .as_ref()
                        .and_then(|config| config.addresses.first())
                        .map(|address| address.address.to_string())
                        .or_else(|| {
                            self.worker
                                .view
                                .ipv6_interfaces
                                .get(&nic.id)
                                .and_then(|state| state.autoconfigured.first())
                                .map(ToString::to_string)
                        })
                })
            });
            let ip = ip.or_else(|| {
                device
                    .interfaces
                    .iter()
                    .find_map(Interface::ipv6_link_local)
                    .map(|address| address.to_string())
            });
            if let Some(ip) = ip {
                title = format!("{title} · {ip}");
            }
        }
        Some(title)
    }

    fn host_desktop_detached(
        &mut self,
        ctx: &egui::Context,
        host: &Id,
        title: String,
        projection: Option<&HostView>,
        raise: bool,
        interactive: bool,
    ) -> bool {
        let id = egui::ViewportId::from_hash_of(("host-desktop", host));
        let builder = egui::ViewportBuilder::default()
            .with_title(title)
            .with_inner_size([720., 480.])
            .with_min_inner_size([320., 210.])
            .with_resizable(true);
        let open = ctx.show_viewport_immediate(id, builder, |ui, class| {
            if class == egui::ViewportClass::Immediate
                && ui.input(|input| input.viewport().close_requested())
            {
                return false;
            }
            // The native child has its own input and decoration, but uses the
            // parent workbench's current projection and command queue.
            egui::Frame::central_panel(ui.style())
                .show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    if interactive {
                        self.host_desktop_body(ui, projection, raise)
                    } else {
                        ui.spinner();
                        true
                    }
                })
                .inner
        });
        if open && raise {
            ctx.send_viewport_cmd_to(id, egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd_to(id, egui::ViewportCommand::Focus);
        }
        open
    }

    fn host_desktop_embedded(
        &mut self,
        ctx: &egui::Context,
        host: &Id,
        title: String,
        projection: Option<&HostView>,
        raise: bool,
        offset: f32,
    ) -> bool {
        let id = egui::Id::unique(("host-desktop", host));
        if raise {
            ctx.move_to_top(egui::LayerId::new(egui::Order::Middle, id));
        }
        let bounds = ctx.content_rect().shrink(8.);
        let max_size = (bounds.size() - Vec2::new(12., 46.)).max(Vec2::splat(1.));
        let size = Vec2::new(610., 404.).min(max_size);
        let mut open = true;
        let response = egui::Window::new(title)
            .id(id)
            .open(&mut open)
            .collapsible(false)
            .default_size(size)
            .default_pos(
                bounds.center() - Vec2::new(size.x / 2., size.y / 2. - 16.) + Vec2::splat(offset),
            )
            .min_size(Vec2::new(260., 132.).min(size))
            .max_size(max_size)
            .constrain_to(bounds)
            .show(ctx, |ui| self.host_desktop_body(ui, projection, raise));
        open && response.and_then(|shown| shown.inner).unwrap_or(true)
    }

    fn host_desktop_body(
        &mut self,
        ui: &mut egui::Ui,
        projection: Option<&HostView>,
        raise: bool,
    ) -> bool {
        if let Some(projection) = projection {
            self.host_desktop_content(ui, projection, raise)
        } else {
            ui.spinner();
            true
        }
    }

    fn host_desktop_content(&mut self, ui: &mut egui::Ui, host: &HostView, focus: bool) -> bool {
        let l = self.language;
        let mut current = self.desktop.host_desktops.windows[&host.device]
            .screen
            .clone();
        let close = ui
            .horizontal_wrapped(|ui| {
                for (screen, icon, key) in [
                    (Screen::Home, Icon::Desktop, "host_desktop.home"),
                    (Screen::Catalogue, Icon::Folder, "host_desktop.catalogue"),
                    (Screen::Network, Icon::Network, "host_desktop.network"),
                ] {
                    let response = ui.add(
                        egui::Button::selectable(current == screen, (icon.atom(), l.text(key)))
                            .min_size(Vec2::new(0., 32.)),
                    );
                    if focus && screen == Screen::Home {
                        response.request_focus();
                    }
                    if response.clicked() {
                        current = screen;
                    }
                }
                ui.button(l.text("host_desktop.close")).clicked()
            })
            .inner;
        if close {
            return false;
        }
        ui.separator();

        self.set_host_screen(&host.device, &current);
        egui::ScrollArea::vertical()
            .id_salt(("host-screen", &host.device, &current))
            .auto_shrink([false, false])
            .show(ui, |ui| match current {
                Screen::Home => self.host_home(ui, host),
                Screen::Catalogue => self.desktop_catalogue(ui, host, true),
                Screen::Network => self.host_network(ui, &host.device),
                Screen::Application(id) => {
                    self.host_application(ui, host, &id);
                }
            });
        true
    }

    fn host_home(&mut self, ui: &mut egui::Ui, host: &HostView) {
        let l = self.language;
        egui::Frame::new()
            .fill(ui.visuals().faint_bg_color)
            .corner_radius(8.)
            .inner_margin(16)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.heading(l.text("software_installed"));
                let installed = host
                    .applications
                    .iter()
                    .filter_map(|app| {
                        let software = Software::parse(&app.software)?;
                        Some((app, software))
                    })
                    .collect::<Vec<_>>();
                if installed.is_empty() {
                    ui.label(l.text("host_desktop.empty"));
                    return;
                }
                ui.add_space(6.);
                let columns = (ui.available_width() / 176.).floor().clamp(1., 3.) as usize;
                let scope = ui.scope_id();
                for row in installed.chunks(columns) {
                    ui.columns(columns, |cells| {
                        for (cell, &(app, software)) in cells.iter_mut().zip(row) {
                            cell.scope_builder(
                                egui::UiBuilder::new()
                                    .scope_id(scope.with((&host.device, &app.id))),
                                |ui| {
                                    if self.host_app_tile(ui, app, software) {
                                        self.open_application(&host.device, &app.id, true);
                                    }
                                },
                            );
                        }
                    });
                    ui.add_space(6.);
                }
            });
    }

    fn host_app_tile(&mut self, ui: &mut egui::Ui, app: &AppView, software: Software) -> bool {
        let l = self.language;
        let name = self.host_app_name(app, software);
        let (icon, description) = catalogue::presentation(software);
        let enabled = software.available();
        let response = ui.add_enabled(
            enabled,
            egui::Button::new((icon.atom(), name.as_str()))
                .min_size(Vec2::new(ui.available_width(), 46.))
                .wrap(),
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::Button,
                enabled,
                format!("{} · {name}", l.text("open")),
            )
        });
        response.on_hover_text(l.text(description)).clicked()
    }

    pub(super) fn host_app_name(&mut self, app: &AppView, software: Software) -> String {
        let default_name = self.language.text(software.label_key());
        app.extension
            .as_ref()
            .and_then(|id| {
                self.extension_catalogue()
                    .iter()
                    .find(|entry| &entry.id == id)
                    .map(|entry| entry.label.clone())
            })
            .unwrap_or_else(|| default_name.into())
    }

    fn host_application(&mut self, ui: &mut egui::Ui, host: &HostView, id: &Id) {
        let Some((app, software)) = host
            .applications
            .iter()
            .find(|app| &app.id == id)
            .and_then(|app| Software::parse(&app.software).map(|software| (app, software)))
        else {
            self.set_host_screen(&host.device, &Screen::Home);
            ui.ctx().request_repaint();
            return;
        };
        if !app.visible {
            if self.worker.pending_commands() {
                ui.spinner();
            } else {
                self.set_host_screen(&host.device, &Screen::Home);
                ui.ctx().request_repaint();
            }
            return;
        }
        ui.heading(self.host_app_name(app, software));
        let mut draft = self.take_application_draft(&host.device, &app.id);
        let mut panel = |ui: &mut egui::Ui| {
            self.application_panel(ui, &host.device, app, &mut draft, software);
        };
        if software == Software::Terminal {
            egui::Frame::new()
                .fill(Color32::from_rgb(19, 28, 43))
                .inner_margin(12)
                .corner_radius(8.)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    *ui.visuals_mut() = ui.ctx().style_of(egui::Theme::Dark).visuals.clone();
                    panel(ui);
                });
        } else {
            panel(ui);
        }
        self.desktop
            .drafts
            .insert((host.device.clone(), app.id.clone()), draft);
    }

    fn host_network(&self, ui: &mut egui::Ui, host: &Id) {
        let l = self.language;
        let Some(device) = self.worker.view.effective.device(host) else {
            return;
        };
        ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
            node.set_role(egui::Role::Group);
            node.set_label(l.text("host_desktop.network_configuration"));
        });
        let scope = ui.scope_id();
        for nic in &device.interfaces {
            let interface = scope.with(("interface", &nic.id));
            ui.scope_builder(egui::UiBuilder::new().scope_id(interface), |ui| {
                ui.strong(l.format("interface", &[("id", nic.id.as_str())]).unwrap());
                let ipv4 = match &nic.ipv4 {
                    Some(Ipv4Config::Static {
                        address,
                        prefix_length,
                    }) => format!("{address}/{prefix_length}"),
                    _ => "—".into(),
                };
                ui.label(format!("{} · {ipv4}", l.text("ipv4_address")));
                ui.label(format!("{} · {}", l.text("mac_address"), nic.mac));
                crate::workbench::ipv6_ui::show_interface(ui, l, nic);
                if let Some(state) = self.worker.view.ipv6_interfaces.get(&nic.id) {
                    for address in &state.autoconfigured {
                        ui.monospace(address.to_string());
                    }
                }
            });
            ui.separator();
        }
        for (key, address) in [
            ("gateway", &device.network.default_gateway),
            ("dns_server", &device.network.dns_server),
        ] {
            ui.scope_builder(egui::UiBuilder::new().scope_id(scope.with(key)), |ui| {
                ui.label(format!(
                    "{} · {}",
                    l.text(key),
                    address.as_deref().unwrap_or("—")
                ));
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{
        EventQueue, Node,
        kittest::{NodeT as _, Queryable as _, State as AccessibilityTree},
    };
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
    };

    fn accessibility_root<'a>(tree: &'a AccessibilityTree, events: &'a EventQueue) -> Node<'a> {
        Node::new(tree.root(), events, 1.)
    }

    #[test]
    fn detached_desktop_publishes_its_own_accessibility_tree() {
        let project =
            sns_project::parse_project(include_bytes!("../../../../../fixtures/valid/hosts.json"))
                .unwrap();
        let host = Id::new("host-a").unwrap();
        let child = egui::ViewportId::from_hash_of(("host-desktop", &host));
        let ctx = egui::Context::default();
        ctx.set_embed_viewports(false);
        ctx.enable_accesskit();
        let width = Rc::new(Cell::new(720.));
        let events = Rc::new(EventQueue::default());
        let child_output = Rc::new(RefCell::new(None));
        egui::Context::set_immediate_viewport_renderer({
            let (width, events, child_output) =
                (width.clone(), events.clone(), child_output.clone());
            move |ctx, mut viewport| {
                assert_eq!(viewport.ids.this, child);
                let mut input = egui::RawInput {
                    viewport_id: child,
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width.get(), 680.),
                    )),
                    events: std::mem::take(&mut *events.lock()),
                    ..Default::default()
                };
                input.viewports.entry(child).or_default().parent = Some(viewport.ids.parent);
                let mut output = ctx.run_ui(input, |ui| (viewport.viewport_ui_cb)(ui));
                output.textures_delta.clear();
                child_output.replace(output.platform_output.accesskit_update);
            }
        });
        let render = |app: &mut Workbench| {
            let frame = |app: &mut Workbench| {
                let mut output = ctx.run_ui(Default::default(), |ui| app.show(ui));
                output.textures_delta.clear();
                output.platform_output.accesskit_update.unwrap()
            };
            // Newly visible controls may need a pass for sizing before they are exposed.
            frame(app);
            AccessibilityTree::new(frame(app))
        };
        let tree = || AccessibilityTree::new(child_output.take().unwrap());
        let click = |node: &Node<'_>, label: &str| {
            node.get_by_role_and_label(egui::Role::Button, label)
                .click_accesskit();
        };

        for language in Language::ALL {
            let mut app = Workbench::from_project(project.clone()).unwrap();
            app.choose_language(language);
            app.set_mode(Mode::Simulation);
            app.wait_for_worker().unwrap();
            app.open_host_desktop(host.clone());
            width.set(720.);
            let root = render(&mut app);
            let home_tree = tree();
            let home_controls = accessibility_root(&home_tree, &events);
            let home = language.text("host_desktop.home");
            let catalogue = language.text("host_desktop.catalogue");
            let network = language.text("host_desktop.network");
            let terminal = format!("{} · {}", language.text("open"), language.text("terminal"));
            let explorer = format!(
                "{} · {}",
                language.text("open"),
                language.text(Software::FileExplorer.label_key())
            );
            for label in [
                home,
                catalogue,
                network,
                language.text("host_desktop.close"),
            ] {
                home_controls.get_by_role_and_label(egui::Role::Button, label);
            }
            assert!(
                accessibility_root(&root, &events)
                    .query_by_label(&terminal)
                    .is_none()
            );
            home_controls.get_by_label(language.text("software_installed"));
            let explorer_id = home_controls.get_by_label(&explorer).accesskit_node().id();
            width.set(360.);
            render(&mut app);
            let compact_tree = tree();
            let compact_home = accessibility_root(&compact_tree, &events);
            assert_eq!(
                compact_home.get_by_label(&explorer).accesskit_node().id(),
                explorer_id
            );
            width.set(720.);

            click(&compact_home, catalogue);
            render(&mut app);
            let catalogue_tree = tree();
            let catalogue_controls = accessibility_root(&catalogue_tree, &events);
            catalogue_controls.get_by_role_and_label(egui::Role::Button, &terminal);
            catalogue_controls.get_by_label(language.text("software_available"));

            click(&catalogue_controls, network);
            render(&mut app);
            let network_tree = tree();
            let network_controls = accessibility_root(&network_tree, &events);
            network_controls
                .get_by_role_and_label(
                    egui::Role::Group,
                    language.text("host_desktop.network_configuration"),
                )
                .get_by_label(&format!(
                    "{} · 192.168.1.2/24",
                    language.text("ipv4_address")
                ));
            click(&network_controls, home);
            render(&mut app);
            click(&accessibility_root(&tree(), &events), &terminal);
            render(&mut app);
            app.wait_for_worker().unwrap();
            render(&mut app);
            let terminal_tree = tree();
            let terminal_controls = accessibility_root(&terminal_tree, &events);
            terminal_controls
                .get_by_role_and_label(egui::Role::TextInput, language.text("terminal_input"));
            terminal_controls.get_by_role_and_label(egui::Role::Button, language.text("send"));
            terminal_controls.get_by_role_and_label(egui::Role::Button, language.text("interrupt"));
            terminal_controls
                .get_by_role_and_label(egui::Role::Log, language.text("terminal_output"));
        }
    }

    #[test]
    fn host_desktop_reports_the_effective_link_local_address() {
        let mut project = sns_project::parse_project(include_bytes!(
            "../../../../../fixtures/valid/ipv6-lan.json"
        ))
        .unwrap();
        promote_extended_j9(&mut project);
        let first = Id::new("host-a").unwrap();
        let second = Id::new("host-b").unwrap();
        let link_local_only = Id::new("host-c").unwrap();
        for device in &mut project.devices {
            if device.id == second || device.id == link_local_only {
                device.interfaces[0].ipv4 = None;
            }
        }
        let mut workbench = Workbench::from_project(project).unwrap();
        workbench.set_mode(Mode::Simulation);
        workbench.wait_for_worker().unwrap();
        for (host, title) in [
            (&first, "Poste A · 192.168.1.2"),
            (&second, "Portable B · 2001:db8:1::3"),
            (&link_local_only, "Poste C · fe80::ff:fe00:201"),
        ] {
            assert_eq!(workbench.host_desktop_title(host).as_deref(), Some(title));
        }
        let harness = egui_kittest::Harness::builder()
            .with_size((740., 400.))
            .build_ui_state(
                |ui, state| state.host_network(ui, &link_local_only),
                workbench,
            );
        harness.get_by_label("fe80::ff:fe00:201/64");
    }

    #[test]
    fn leaving_the_host_application_closes_its_view_without_stopping_the_service() {
        let project =
            sns_project::parse_project(include_bytes!("../../../../../fixtures/valid/lan.json"))
                .unwrap();
        let mut workbench = Workbench::from_project(project).unwrap();
        workbench.set_mode(Mode::Simulation);
        workbench.wait_for_worker().unwrap();
        let host = Id::new("host-a").unwrap();
        let server = Id::new("echo-server").unwrap();
        workbench.app_command(
            &host,
            AppCommand::Install {
                application: server.clone(),
                software: Software::TcpServer,
            },
        );
        workbench.open_host_desktop(host.clone());
        workbench.open_application(&host, &server, true);
        workbench.app_command(
            &host,
            AppCommand::StartServer {
                application: server.clone(),
                port: 7777,
            },
        );
        let view = |workbench: &mut Workbench| {
            workbench.wait_for_worker().unwrap();
            let app = workbench
                .worker
                .view
                .hosts
                .iter()
                .find(|view| view.device == host)
                .unwrap()
                .applications
                .iter()
                .find(|view| view.id == server)
                .unwrap();
            assert!(app.running);
            assert!(workbench.worker.view.error.is_none());
            app.visible
        };
        assert!(view(&mut workbench));
        workbench.set_host_screen(&host, &Screen::Home);
        assert!(!view(&mut workbench));
        workbench.open_application(&host, &server, true);
        workbench.open_application(&host, &server, false);
        assert!(view(&mut workbench));
        workbench.open_application(&host, &server, true);
        workbench.close_host_desktop(&host);
        assert!(!view(&mut workbench));
    }

    #[test]
    fn terminal_history_navigation_handles_a_restarted_run() {
        let project =
            sns_project::parse_project(include_bytes!("../../../../../fixtures/valid/lan.json"))
                .unwrap();
        let mut workbench = Workbench::from_project(project).unwrap();
        workbench.set_mode(Mode::Simulation);
        workbench.wait_for_worker().unwrap();
        let host = Id::new("host-a").unwrap();
        let terminal = Id::new("history-terminal").unwrap();
        workbench.app_command(
            &host,
            AppCommand::Install {
                application: terminal.clone(),
                software: Software::Terminal,
            },
        );
        workbench.open_host_desktop(host.clone());
        workbench.open_application(&host, &terminal, true);
        for line in ["pwd", "ipconfig"] {
            workbench.app_command(
                &host,
                AppCommand::Terminal {
                    application: terminal.clone(),
                    line: line.into(),
                },
            );
        }
        workbench.wait_for_worker().unwrap();
        let input = workbench.language.text("terminal_input");
        let mut harness = egui_kittest::Harness::builder()
            .with_size((1400., 980.))
            .build_ui_state(|ui, state| state.show(ui), workbench);
        harness.run();
        let workbench = harness.state_mut();
        let draft = workbench
            .desktop
            .drafts
            .get_mut(&(host.clone(), terminal.clone()))
            .unwrap();
        draft.history = 2;
        draft.input = "pwd".into();
        workbench.set_mode(Mode::Design);
        workbench.set_mode(Mode::Simulation);
        workbench.wait_for_worker().unwrap();
        workbench.open_host_desktop(host.clone());
        workbench.open_application(&host, &terminal, true);
        workbench.wait_for_worker().unwrap();
        harness.run();
        assert_eq!(harness.get_by_label(input).value().as_deref(), Some("pwd"));
        harness.get_by_label(input).focus();
        harness.step();
        harness.key_press(egui::Key::ArrowDown);
        harness.run();
        assert_eq!(harness.get_by_label(input).value().as_deref(), Some(""));
    }

    #[test]
    fn installed_software_tile_keeps_its_id_when_the_columns_change() {
        let project =
            sns_project::parse_project(include_bytes!("../../../../../fixtures/valid/lan.json"))
                .unwrap();
        let mut workbench = Workbench::from_project(project).unwrap();
        workbench.set_mode(Mode::Simulation);
        workbench.wait_for_worker().unwrap();
        let host = Id::new("host-a").unwrap();
        for software in [Software::FileExplorer, Software::Terminal] {
            workbench.app_command(
                &host,
                AppCommand::Install {
                    application: Id::new(software.id()).unwrap(),
                    software,
                },
            );
        }
        workbench.wait_for_worker().unwrap();
        let hosts = workbench.worker.view.hosts.clone();
        let host = hosts
            .iter()
            .find(|projection| projection.device == host)
            .unwrap();
        let language = workbench.language;
        let label = format!("{} · {}", language.text("open"), language.text("terminal"));
        let mut harness = egui_kittest::Harness::builder()
            .with_size((740., 400.))
            .build_ui_state(|ui, state| state.host_home(ui, host), workbench);
        let tile = harness.get_by_label(&label);
        let wide_id = tile.accesskit_node().id();
        let wide_pos = tile.rect().min;
        harness.set_size(Vec2::new(320., 400.));
        harness.run();
        let tile = harness.get_by_label(&label);
        assert_ne!(tile.rect().min, wide_pos);
        assert_eq!(tile.accesskit_node().id(), wide_id);
    }

    #[test]
    fn detached_desktops_keep_distinct_viewports_and_close_independently() {
        let project =
            sns_project::parse_project(include_bytes!("../../../../../fixtures/valid/lan.json"))
                .unwrap();
        let mut workbench = Workbench::from_project(project).unwrap();
        workbench.set_mode(Mode::Simulation);
        workbench.wait_for_worker().unwrap();

        let ctx = egui::Context::default();
        ctx.set_embed_viewports(false);
        let closing = Rc::new(Cell::new(None));
        let close_request = closing.clone();
        egui::Context::set_immediate_viewport_renderer(move |ctx, mut viewport| {
            let id = viewport.ids.this;
            let mut input = egui::RawInput {
                viewport_id: id,
                ..Default::default()
            };
            let info = input.viewports.entry(id).or_default();
            info.parent = Some(viewport.ids.parent);
            if close_request.get() == Some(id) {
                info.events.push(egui::ViewportEvent::Close);
            }
            let mut output = ctx.run_ui(input, |ui| (viewport.viewport_ui_cb)(ui));
            output.textures_delta.clear();
        });
        let render = |app: &mut Workbench| {
            let mut output = ctx.run_ui(Default::default(), |ui| app.show(ui));
            output.textures_delta.clear();
            output.viewport_output
        };
        let id_for = |output: &egui::OrderedViewportIdMap<egui::ViewportOutput>, title: &str| {
            *output
                .iter()
                .find(|(_, viewport)| viewport.builder.title.as_deref() == Some(title))
                .unwrap()
                .0
        };
        let a = Id::new("host-a").unwrap();
        let b = Id::new("host-b").unwrap();
        workbench.open_host_desktop(a.clone());
        let first = id_for(&render(&mut workbench), "Poste A · 192.168.1.2");
        workbench.open_host_desktop(b);
        let simultaneous = render(&mut workbench);
        let second = id_for(&simultaneous, "Portable B · 192.168.1.3");
        assert_ne!(first, second);
        assert_eq!(simultaneous.len(), 3); // Topology and two host desktops.

        workbench.open_host_desktop(a);
        let reopened = render(&mut workbench);
        assert_eq!(reopened.len(), 3);
        assert_eq!(id_for(&reopened, "Poste A · 192.168.1.2"), first);

        closing.set(Some(second));
        let _ = render(&mut workbench);
        closing.set(None);
        let remaining = render(&mut workbench);
        assert_eq!(remaining.len(), 2);
        assert!(remaining.contains_key(&first));
        assert!(!remaining.contains_key(&second));
        assert_eq!(workbench.mode, Mode::Simulation);
    }
}
