//! Versioned authoring format and bounded, deterministic extension interpreter.
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use sns_model::{
    CryptoOperation, Diagnostic, EXTENSION_TRANSFORM_API_VERSION, Extension, Id,
    J9_EXTENDED_PROJECT_VERSION, Project, Resource, Software, virtual_path_valid,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

const BASE_API_VERSION: u32 = 1;
const SERVER_API_VERSION: u32 = 2;
const MAX_SOURCES: usize = 8;
const MAX_SOURCE_BYTES: usize = 32_768;
const MAX_INSTRUCTIONS: u32 = 1024;
const MAX_MEMORY: usize = 65_536;
const MAX_EVENTS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Client,
    Server,
    Page,
}

impl Role {
    pub const ALL: [Self; 3] = [Self::Client, Self::Server, Self::Page];

    pub fn software(self) -> Software {
        match self {
            Self::Client => Software::TcpClient,
            Self::Server => Software::TcpServer,
            Self::Page => Software::WebServer,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    Tcp,
    Http,
    ReadFiles,
    Events,
    Transform,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub version: u32,
    pub name: String,
    pub role: Role,
    pub entry: String,
    pub route: Option<String>,
    pub capabilities: BTreeSet<Capability>,
    pub instructions: u32,
    pub memory_bytes: usize,
    pub sources: BTreeMap<String, String>,
}

impl Manifest {
    pub fn template(role: Role, name: String) -> Self {
        let (capability, route, code) = match role {
            Role::Client | Role::Server => (Capability::Tcp, None, "input\nreturn\n"),
            Role::Page => (
                Capability::Http,
                Some("/extension".into()),
                "text \"<h1>Sinesi</h1><p>Extension HTTP</p>\"\nreturn\n",
            ),
        };
        Self {
            version: BASE_API_VERSION,
            name,
            role,
            entry: "main.sns".into(),
            route,
            capabilities: [capability].into(),
            instructions: 128,
            memory_bytes: MAX_MEMORY,
            sources: [
                ("main.sns".into(), "jump handler.sns\n".into()),
                ("handler.sns".into(), code.into()),
            ]
            .into(),
        }
    }

    pub fn accumulator(name: String, invalid_input: &str) -> Self {
        let literal = serde_json::Value::String(invalid_input.into());
        Self::server_template(name, format!("input\naccumulate {literal}\nreturn\n"))
    }

    pub fn broadcast(name: String) -> Self {
        Self::server_template(name, "input\nbroadcast\nreturn\n".into())
    }

    pub fn caesar(name: String) -> Self {
        let mut manifest = Self::template(Role::Server, name);
        manifest.version = EXTENSION_TRANSFORM_API_VERSION;
        manifest.capabilities.insert(Capability::Transform);
        manifest.sources.insert(
            "handler.sns".into(),
            "input\ntransform {\"method\":\"caesar\",\"shift\":3,\"decrypt\":false}\nreturn\n"
                .into(),
        );
        manifest
    }

    fn server_template(name: String, code: String) -> Self {
        let mut manifest = Self::template(Role::Server, name);
        manifest.version = SERVER_API_VERSION;
        manifest.sources.insert("handler.sns".into(), code);
        manifest
    }

    fn supports_version(version: u32) -> bool {
        matches!(
            version,
            BASE_API_VERSION | SERVER_API_VERSION | EXTENSION_TRANSFORM_API_VERSION
        )
    }

    pub fn read(project: &Project, extension: &Extension) -> Result<Self, Diagnostic> {
        let resource = project
            .resources
            .iter()
            .find(|r| r.id == extension.resource_id)
            .filter(|r| r.media_type == sns_model::EXTENSION_MEDIA_TYPE)
            .ok_or_else(|| {
                Diagnostic::new("extension.unsupported_format", extension.id.as_str())
            })?;
        if !Self::supports_version(extension.api_version) {
            return Err(Diagnostic::new(
                "extension.unsupported_version",
                extension.id.as_str(),
            ));
        }
        if extension.api_version == EXTENSION_TRANSFORM_API_VERSION
            && project.schema_version < J9_EXTENDED_PROJECT_VERSION
        {
            return Err(Diagnostic::new(
                "project.unsupported_version",
                extension.id.as_str(),
            ));
        }
        if resource.data_base64.len() > sns_model::MAX_EXTENSION_RESOURCE_BASE64 {
            return Err(Diagnostic::new(
                "resource.limit_exceeded",
                extension.id.as_str(),
            ));
        }
        let bytes = STANDARD
            .decode(&resource.data_base64)
            .map_err(|_| Diagnostic::new("extension.invalid_manifest", extension.id.as_str()))?;
        let manifest: Self = serde_json::from_slice(&bytes)
            .map_err(|_| Diagnostic::new("extension.invalid_manifest", extension.id.as_str()))?;
        if manifest.version != extension.api_version {
            return Err(Diagnostic::new(
                "extension.unsupported_version",
                extension.id.as_str(),
            ));
        }
        Ok(manifest)
    }

    pub fn package(&self, id: Id, resource_id: Id) -> Result<(Extension, Resource), Diagnostic> {
        self.compile()?;
        let json = serde_json::to_vec(self)
            .map_err(|_| Diagnostic::new("extension.invalid_manifest", id.as_str()))?;
        let data_base64 = STANDARD.encode(json);
        if data_base64.len() > sns_model::MAX_EXTENSION_RESOURCE_BASE64 {
            return Err(Diagnostic::new("resource.limit_exceeded", id.as_str()));
        }
        Ok((
            Extension {
                id,
                api_version: self.version,
                resource_id: resource_id.clone(),
                enabled: false,
            },
            Resource {
                id: resource_id,
                media_type: sns_model::EXTENSION_MEDIA_TYPE.into(),
                data_base64,
            },
        ))
    }

    pub fn compile(&self) -> Result<Program, Diagnostic> {
        if !Self::supports_version(self.version) {
            return Err(Diagnostic::new("extension.unsupported_version", "manifest"));
        }
        if (self.version == SERVER_API_VERSION && self.role != Role::Server)
            || self.name.trim().is_empty()
            || self.name.chars().count() > 128
            || self.name.chars().any(|c| c.is_control() || is_format(c))
            || !self.sources.contains_key(&self.entry)
            || !match (&self.role, &self.route) {
                (Role::Page, Some(path)) => virtual_path_valid(path) && !path.contains('?'),
                (Role::Page, None) | (_, Some(_)) => false,
                _ => true,
            }
        {
            return Err(Diagnostic::new("extension.invalid_manifest", "manifest"));
        }
        if self.version != EXTENSION_TRANSFORM_API_VERSION
            && self.capabilities.contains(&Capability::Transform)
        {
            return Err(Diagnostic::new("extension.capability_denied", "manifest"));
        }
        let role_capability = if self.role == Role::Page {
            Capability::Http
        } else {
            Capability::Tcp
        };
        if !self.capabilities.contains(&role_capability) {
            return Err(Diagnostic::new("extension.capability_denied", "manifest"));
        }
        if !(1..=MAX_INSTRUCTIONS).contains(&self.instructions)
            || !(1..=MAX_MEMORY).contains(&self.memory_bytes)
            || self.sources.len() > MAX_SOURCES
            || self.sources.values().map(String::len).sum::<usize>() > MAX_SOURCE_BYTES
        {
            return Err(Diagnostic::new("extension.quota", "manifest"));
        }

        let mut modules = BTreeMap::new();
        for (file, source) in &self.sources {
            if !(5..=64).contains(&file.len())
                || !file.ends_with(".sns")
                || !file
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
            {
                return Err(Diagnostic::new("extension.invalid_manifest", file));
            }
            let mut code = Vec::new();
            for (index, line) in source.lines().enumerate() {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                let (op, arg) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
                let arg = arg.trim();
                let err = |code| source_error(code, file, index + 1);
                let literal =
                    || serde_json::from_str::<String>(arg).map_err(|_| err("extension.syntax"));
                let require = |capability| {
                    if self.capabilities.contains(&capability) {
                        Ok(())
                    } else {
                        Err(err("extension.capability_denied"))
                    }
                };
                let instruction = match op {
                    "input" if arg.is_empty() => Instruction::Input,
                    "text" => Instruction::Text(literal()?),
                    "append" => Instruction::Append(literal()?),
                    "accumulate"
                        if self.role == Role::Server && self.version >= SERVER_API_VERSION =>
                    {
                        Instruction::Accumulate(literal()?)
                    }
                    "broadcast"
                        if self.role == Role::Server
                            && self.version >= SERVER_API_VERSION
                            && arg.is_empty() =>
                    {
                        Instruction::Broadcast
                    }
                    "transform" if self.version == EXTENSION_TRANSFORM_API_VERSION => {
                        require(Capability::Transform)?;
                        let operation: CryptoOperation =
                            serde_json::from_str(arg).map_err(|_| err("extension.syntax"))?;
                        if !operation.requires_input() {
                            return Err(err("extension.syntax"));
                        }
                        Instruction::Transform(operation)
                    }
                    "read" => {
                        require(Capability::ReadFiles)?;
                        let path = literal()?;
                        if !virtual_path_valid(&path) {
                            return Err(err("extension.syntax"));
                        }
                        Instruction::Read(path)
                    }
                    "event" => {
                        require(Capability::Events)?;
                        let event = literal()?;
                        if event.len() > 256 {
                            return Err(err("extension.quota"));
                        }
                        if event.chars().any(|c| c.is_control() || is_format(c)) {
                            return Err(err("extension.syntax"));
                        }
                        Instruction::Event(event)
                    }
                    "jump" if self.sources.contains_key(arg) => Instruction::Jump(arg.into()),
                    "return" if arg.is_empty() => Instruction::Return,
                    _ => return Err(err("extension.syntax")),
                };
                code.push(instruction);
                if code.len() > MAX_INSTRUCTIONS as usize {
                    return Err(err("extension.quota"));
                }
            }
            if !matches!(
                code.last(),
                Some(Instruction::Return | Instruction::Jump(_))
            ) {
                return Err(source_error(
                    "extension.syntax",
                    file,
                    source.lines().count().max(1),
                ));
            }
            modules.insert(file.clone(), code);
        }
        Ok(Program(Arc::new(Compiled {
            modules,
            entry: self.entry.clone(),
            version: self.version,
            role: self.role,
            route: self.route.clone(),
            instructions: self.instructions,
            memory_bytes: self.memory_bytes,
        })))
    }
}

fn source_error(code: &str, file: &str, line: usize) -> Diagnostic {
    let mut error = Diagnostic::new(code, file);
    error.details.insert("line".into(), line.to_string());
    error
}

#[derive(Debug, Serialize)]
enum Instruction {
    Input,
    Text(String),
    Append(String),
    Accumulate(String),
    Broadcast,
    Transform(CryptoOperation),
    Read(String),
    Event(String),
    Jump(String),
    Return,
}

/// Unicode format characters (category Cf) that can reorder or hide displayed text.
pub fn is_format(c: char) -> bool {
    matches!(c,
        '\u{00AD}' | '\u{0600}'..='\u{0605}' | '\u{061C}' | '\u{06DD}' | '\u{070F}'
        | '\u{180E}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}'
        | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{206F}' | '\u{FEFF}'
        | '\u{FFF9}'..='\u{FFFB}' | '\u{E0001}' | '\u{E0020}'..='\u{E007F}')
}

/// Bytes an invocation may copy, as a multiple of its memory limit.
const COPY_FACTOR: usize = 4;

#[derive(Clone, Debug)]
pub struct Program(Arc<Compiled>);

impl Serialize for Program {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("Program", 5)?;
        state.serialize_field("entry", &self.0.entry)?;
        state.serialize_field("role", &self.0.role)?;
        state.serialize_field("route", &self.0.route)?;
        state.serialize_field("instructions", &self.0.instructions)?;
        state.serialize_field("memory_bytes", &self.0.memory_bytes)?;
        state.end()
    }
}

#[derive(Debug)]
struct Compiled {
    modules: BTreeMap<String, Vec<Instruction>>,
    entry: String,
    version: u32,
    role: Role,
    route: Option<String>,
    instructions: u32,
    memory_bytes: usize,
}

pub struct ResultData {
    pub bytes: Vec<u8>,
    pub events: Vec<String>,
    pub accumulator: Option<i32>,
    pub broadcast: bool,
}

impl Program {
    /// The instruction representation used by full historical checkpoints.
    pub fn checkpoint_modules(&self) -> impl Serialize + '_ {
        &self.0.modules
    }

    pub fn role(&self) -> Role {
        self.0.role
    }
    pub fn route(&self) -> Option<&str> {
        self.0.route.as_deref()
    }
    pub fn uses_server_api(&self) -> bool {
        self.0.role == Role::Server && self.0.version >= SERVER_API_VERSION
    }

    pub fn run<'a>(
        &self,
        input: &[u8],
        accumulator: i32,
        read: impl Fn(&str) -> Option<&'a [u8]>,
        transform: impl Fn(&CryptoOperation, &[u8]) -> Result<Vec<u8>, &'static str>,
    ) -> Result<ResultData, &'static str> {
        let mut code = &self.0.modules[&self.0.entry];
        let mut pc = 0;
        let mut result = ResultData {
            bytes: Vec::new(),
            events: Vec::new(),
            accumulator: None,
            broadcast: false,
        };
        let mut events_bytes = 0;
        let mut copied = 0usize;
        for _ in 0..self.0.instructions {
            let mut replace = true;
            let number;
            let bytes = match &code[pc] {
                Instruction::Input => input,
                Instruction::Text(text) => text.as_bytes(),
                Instruction::Append(text) => {
                    replace = false;
                    text.as_bytes()
                }
                Instruction::Accumulate(invalid_input) => {
                    let value = std::str::from_utf8(&result.bytes)
                        .ok()
                        .and_then(|text| text.parse::<i32>().ok());
                    if let Some(value) = value {
                        let sum = result
                            .accumulator
                            .unwrap_or(accumulator)
                            .wrapping_add(value)
                            .wrapping_add(1);
                        result.accumulator = Some(sum);
                        number = sum.to_string();
                        number.as_bytes()
                    } else {
                        invalid_input.as_bytes()
                    }
                }
                Instruction::Broadcast => {
                    result.broadcast = true;
                    pc += 1;
                    continue;
                }
                Instruction::Transform(operation) => {
                    copied += result.bytes.len();
                    let remaining = self
                        .0
                        .memory_bytes
                        .saturating_mul(COPY_FACTOR)
                        .checked_sub(copied)
                        .ok_or("extension.quota")?;
                    let bytes = transform(operation, &result.bytes)?;
                    if bytes.len() > remaining || bytes.len() + events_bytes > self.0.memory_bytes {
                        return Err("extension.quota");
                    }
                    copied += bytes.len();
                    result.bytes = bytes;
                    pc += 1;
                    continue;
                }
                Instruction::Read(path) => read(path).ok_or("extension.file_unavailable")?,
                Instruction::Event(event) => {
                    events_bytes += event.len();
                    if result.events.len() == MAX_EVENTS
                        || result.bytes.len() + events_bytes > self.0.memory_bytes
                    {
                        return Err("extension.quota");
                    }
                    result.events.push(event.clone());
                    pc += 1;
                    continue;
                }
                Instruction::Jump(file) => {
                    code = &self.0.modules[file];
                    pc = 0;
                    continue;
                }
                Instruction::Return => return Ok(result),
            };
            let retained = if replace { 0 } else { result.bytes.len() };
            copied += bytes.len();
            if retained + bytes.len() + events_bytes > self.0.memory_bytes
                || copied > self.0.memory_bytes.saturating_mul(COPY_FACTOR)
            {
                return Err("extension.quota");
            }
            result.bytes.truncate(retained);
            result.bytes.extend_from_slice(bytes);
            pc += 1;
        }
        Err("extension.quota")
    }
}
