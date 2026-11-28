//! Authoring state for extensions embedded in the current document.
use super::*;
use sns_extension_host::{Capability, Manifest, Role, is_format};
use sns_model::Diagnostic;

#[derive(Clone)]
pub(super) struct CatalogueEntry {
    pub id: Id,
    /// Display name; the identifier is appended only when two names collide.
    pub label: String,
    /// The manifest can be read back into the editor.
    pub editable: bool,
    /// The extension compiles, so it can be installed and activated.
    pub supported: bool,
    pub capabilities: Vec<Capability>,
}

/// Bounded display form of an author-supplied name, without control or format characters.
fn display_name(name: &str) -> String {
    const MAX: usize = 64;
    let clean: String = name
        .chars()
        .filter(|c| !c.is_control() && !is_format(*c))
        .collect();
    let clean = clean.trim();
    if clean.chars().count() > MAX {
        format!("{}…", clean.chars().take(MAX).collect::<String>())
    } else {
        clean.to_owned()
    }
}

struct Draft {
    id: Option<Id>,
    previous: Option<Manifest>,
    manifest: Manifest,
    file: String,
    new_file: String,
}

impl Draft {
    fn new(id: Option<Id>, manifest: Manifest) -> Self {
        let previous = id.as_ref().map(|_| manifest.clone());
        Self {
            id,
            previous,
            file: manifest.entry.clone(),
            manifest,
            new_file: String::new(),
        }
    }

    fn apply(&self, workbench: &mut Workbench) -> Result<(), Diagnostic> {
        if let Some(id) = &self.id {
            let project = workbench.project();
            let current = project
                .extensions
                .iter()
                .find(|e| &e.id == id)
                .and_then(|e| Manifest::read(project, e).ok());
            if current != self.previous {
                return Err(Diagnostic::new("state.revision_conflict", id.as_str()));
            }
        }
        workbench.commit_edit(Edit::StoreExtension {
            id: self.id.clone(),
            manifest: self.manifest.clone(),
        })
    }
}

#[derive(Default)]
pub(super) struct ExtensionsUi {
    pub open: bool,
    revision: Option<u64>,
    catalogue: Vec<CatalogueEntry>,
    draft: Option<Draft>,
    diagnostic: Option<Diagnostic>,
}

impl Workbench {
    pub(super) fn extension_catalogue(&mut self) -> &[CatalogueEntry] {
        if self.extensions.revision != Some(self.editor.revision()) {
            let project = self.project();
            self.extensions.catalogue = project
                .extensions
                .iter()
                .filter_map(|extension| {
                    if !project.resources.iter().any(|r| {
                        r.id == extension.resource_id
                            && r.media_type == sns_model::EXTENSION_MEDIA_TYPE
                    }) {
                        return None;
                    }
                    let manifest = Manifest::read(project, extension).ok();
                    let supported = manifest.as_ref().is_some_and(|m| m.compile().is_ok());
                    Some(CatalogueEntry {
                        id: extension.id.clone(),
                        label: manifest
                            .as_ref()
                            .map(|m| display_name(&m.name))
                            .filter(|name| !name.is_empty())
                            .unwrap_or_else(|| extension.id.as_str().into()),
                        editable: manifest.is_some(),
                        supported,
                        capabilities: manifest
                            .filter(|_| supported)
                            .into_iter()
                            .flat_map(|m| m.capabilities)
                            .collect(),
                    })
                })
                .collect::<Vec<_>>();
            let catalogue = &mut self.extensions.catalogue;
            let names: Vec<String> = catalogue.iter().map(|e| e.label.clone()).collect();
            for entry in catalogue.iter_mut() {
                if names.iter().filter(|n| **n == entry.label).count() > 1 {
                    entry.label = format!("{} · {}", entry.label, entry.id.as_str());
                }
            }
            self.extensions.revision = Some(self.editor.revision());
        }
        &self.extensions.catalogue
    }

    pub(super) fn extensions_window(&mut self, ctx: &egui::Context) {
        if !self.extensions.open || !self.expert() || self.mode != Mode::Design {
            return;
        }
        let l = self.language;
        let mut open = self.extensions.open;
        egui::Window::new(l.text("extensions_title"))
            .id(egui::Id::unique("extensions-workbench"))
            .default_width(590.)
            .vscroll(true)
            .open(&mut open)
            .show(ctx, |ui| {
                if let Some(mut draft) = self.extensions.draft.take() {
                    draft_ui(ui, l, &mut draft);
                    let mut keep = true;
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(l.text("extension_publish")).clicked() {
                            match draft.apply(self) {
                                Ok(()) => {
                                    self.extensions.diagnostic = None;
                                    keep = false;
                                }
                                Err(error) => self.extensions.diagnostic = Some(error),
                            }
                        }
                        if ui.button(l.text("discard")).clicked() {
                            self.extensions.diagnostic = None;
                            keep = false;
                        }
                    });
                    self.extensions.draft = keep.then_some(draft);
                } else {
                    ui.label(l.text("extension_template"));
                    ui.horizontal_wrapped(|ui| {
                        for role in Role::ALL {
                            let label = l.text(role_key(role));
                            if ui.button(label).clicked() {
                                self.extensions.diagnostic = None;
                                self.extensions.draft =
                                    Some(Draft::new(None, Manifest::template(role, label.into())));
                            }
                        }
                        let accumulator = l.text("extension_accumulator");
                        if ui.button(accumulator).clicked() {
                            self.extensions.diagnostic = None;
                            self.extensions.draft = Some(Draft::new(
                                None,
                                Manifest::accumulator(
                                    accumulator.into(),
                                    l.text("extension_accumulator_invalid"),
                                ),
                            ));
                        }
                        let broadcast = l.text("extension_broadcast");
                        if ui.button(broadcast).clicked() {
                            self.extensions.diagnostic = None;
                            self.extensions.draft =
                                Some(Draft::new(None, Manifest::broadcast(broadcast.into())));
                        }
                        if self.project().schema_version >= J9_EXTENDED_PROJECT_VERSION {
                            let label = l.text("extension_transform");
                            if ui.button(label).clicked() {
                                self.extensions.diagnostic = None;
                                self.extensions.draft =
                                    Some(Draft::new(None, Manifest::caesar(label.into())));
                            }
                        }
                    });
                    for entry in self.extension_catalogue().to_vec() {
                        ui.push_id(entry.id.as_str(), |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.strong(&entry.label).on_hover_text(entry.id.as_str());
                                if ui
                                    .add_enabled(
                                        entry.editable,
                                        egui::Button::new(format!(
                                            "{} · {}",
                                            l.text("extension_edit"),
                                            entry.label
                                        )),
                                    )
                                    .clicked()
                                {
                                    let project = self.project();
                                    if let Some(extension) =
                                        project.extensions.iter().find(|e| e.id == entry.id)
                                    {
                                        match Manifest::read(project, extension) {
                                            Ok(manifest) => {
                                                self.extensions.diagnostic = None;
                                                self.extensions.draft = Some(Draft::new(
                                                    Some(entry.id.clone()),
                                                    manifest,
                                                ));
                                            }
                                            Err(error) => self.extensions.diagnostic = Some(error),
                                        }
                                    }
                                }
                                if ui
                                    .button(format!("{} · {}", l.text("delete"), entry.label))
                                    .clicked()
                                {
                                    self.extensions.diagnostic = self
                                        .commit_edit(Edit::RemoveExtension(entry.id.clone()))
                                        .err();
                                }
                            });
                        });
                    }
                }
                if let Some(error) = &self.extensions.diagnostic {
                    let text = l.describe_error(&error.code);
                    let text = if let (Some(file), Some(line)) =
                        (&error.target, error.details.get("line"))
                    {
                        format!("{file}:{line} · {text}")
                    } else {
                        text
                    };
                    ui.colored_label(Color32::LIGHT_RED, text);
                }
            });
        self.extensions.open = open;
    }
}

pub(super) fn capability_key(capability: Capability) -> &'static str {
    match capability {
        Capability::Tcp => "extension_virtual_tcp",
        Capability::Http => "extension_virtual_http",
        Capability::ReadFiles => "extension_files",
        Capability::Events => "extension_events",
        Capability::Transform => "extension_transform",
    }
}

fn role_key(role: Role) -> &'static str {
    match role {
        Role::Client => "extension_client",
        Role::Server => "extension_server",
        Role::Page => "extension_page",
    }
}

fn draft_ui(ui: &mut egui::Ui, l: Language, draft: &mut Draft) {
    let manifest = &mut draft.manifest;
    ui.heading(
        l.text(if manifest.version >= 2 && manifest.role == Role::Server {
            "extension_tcp_server"
        } else {
            role_key(manifest.role)
        }),
    );
    ui.horizontal(|ui| {
        let label = ui.label(l.text("extension_name"));
        ui.add(
            egui::TextEdit::singleline(&mut manifest.name)
                .id_salt("extension-name")
                .hint_text(l.text("extension_name"))
                .char_limit(128),
        )
        .labelled_by(label.id);
    });
    if let Some(route) = &mut manifest.route {
        ui.horizontal(|ui| {
            let label = ui.label(l.text("extension_route"));
            ui.add(
                egui::TextEdit::singleline(route)
                    .id_salt("extension-route")
                    .char_limit(2048),
            )
            .labelled_by(label.id);
        });
    }
    ui.horizontal_wrapped(|ui| {
        for capability in [Capability::ReadFiles, Capability::Events] {
            let mut enabled = manifest.capabilities.contains(&capability);
            if ui
                .checkbox(&mut enabled, l.text(capability_key(capability)))
                .changed()
            {
                if enabled {
                    manifest.capabilities.insert(capability);
                } else {
                    manifest.capabilities.remove(&capability);
                }
            }
        }
        if manifest.version == EXTENSION_TRANSFORM_API_VERSION {
            let mut enabled = manifest.capabilities.contains(&Capability::Transform);
            if ui
                .checkbox(&mut enabled, l.text(capability_key(Capability::Transform)))
                .changed()
            {
                if enabled {
                    manifest.capabilities.insert(Capability::Transform);
                } else {
                    manifest.capabilities.remove(&Capability::Transform);
                }
            }
        }
    });
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        for file in manifest.sources.keys() {
            ui.selectable_value(&mut draft.file, file.clone(), file);
        }
    });
    ui.horizontal_wrapped(|ui| {
        let is_entry = manifest.entry == draft.file;
        if is_entry {
            ui.label(l.text("extension_entry"));
        } else {
            if ui.button(l.text("extension_set_entry")).clicked() {
                manifest.entry.clone_from(&draft.file);
            }
            if ui.button(l.text("extension_remove_source")).clicked() {
                manifest.sources.remove(&draft.file);
                draft.file.clone_from(&manifest.entry);
            }
        }
    });
    if let Some(source) = manifest.sources.get_mut(&draft.file) {
        let label = ui.label(l.text("extension_source"));
        egui::ScrollArea::vertical()
            .id_salt("extension-source-scroll")
            .max_height(260.)
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(source)
                        .id_salt(("extension-source", &draft.file))
                        .hint_text(l.text("extension_source"))
                        .desired_rows(7)
                        .desired_width(f32::INFINITY)
                        .font(egui::TextStyle::Monospace)
                        .char_limit(32_768),
                )
                .labelled_by(label.id);
            });
    }
    ui.horizontal_wrapped(|ui| {
        let label = ui.label(l.text("extension_file_name"));
        ui.add(
            egui::TextEdit::singleline(&mut draft.new_file)
                .id_salt("extension-new-file")
                .hint_text("module.sns")
                .desired_width(155.)
                .char_limit(64),
        )
        .labelled_by(label.id);
        if ui
            .add_enabled(
                !draft.new_file.trim().is_empty()
                    && manifest.sources.len() < 8
                    && !manifest.sources.contains_key(&draft.new_file),
                egui::Button::new(l.text("extension_add_source")),
            )
            .clicked()
        {
            draft.file = std::mem::take(&mut draft.new_file);
            manifest
                .sources
                .insert(draft.file.clone(), "return\n".into());
        }
    });
    ui.weak(l.text("extension_edit_hint"));
}
