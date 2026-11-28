//! A classroom handshake on simulated TCP and deliberately small toy primitives.
use super::{
    crypto::{power, signature_digest},
    *,
};
use serde::Deserialize;

const PRIME: u16 = 257;
const GENERATOR: u16 = 3;
const CHUNK: usize = 8192;
const MAX_RECORD: usize = 12_288;
const MAX_MESSAGE: usize = 524_288;

#[derive(Serialize, Deserialize)]
#[serde(tag = "message", rename_all = "snake_case", deny_unknown_fields)]
enum Record {
    ClientHello { name: String, nonce: u16 },
    ServerHello { nonce: u16 },
    Certificate { certificate: TlsCertificate },
    KeyExchange { share: u16, proof: Option<u16> },
    Finished { verify: u16 },
    ApplicationData { ciphertext: String },
    Alert { code: String },
}

impl Record {
    fn kind(&self) -> &'static str {
        match self {
            Self::ClientHello { .. } => "client_hello",
            Self::ServerHello { .. } => "server_hello",
            Self::Certificate { .. } => "certificate",
            Self::KeyExchange { .. } => "key_exchange",
            Self::Finished { .. } => "finished",
            Self::ApplicationData { .. } => "application_data",
            Self::Alert { .. } => "alert",
        }
    }
    fn append(&self, bytes: &mut Vec<u8>) {
        let data = serde_json::to_vec(self).expect("bounded classroom record");
        bytes.extend((data.len() as u32).to_be_bytes());
        bytes.extend(data);
    }
}

#[derive(Clone, Default, Serialize)]
struct Decoder {
    bytes: Vec<u8>,
}

impl Decoder {
    fn receive(&mut self, bytes: &[u8]) -> Result<Vec<Record>, &'static str> {
        self.bytes.extend(bytes);
        let mut records = Vec::new();
        let mut used = 0;
        while let Some(header) = self.bytes.get(used..used + 4) {
            let size = u32::from_be_bytes(header.try_into().unwrap()) as usize;
            if !(1..=MAX_RECORD).contains(&size) {
                return Err("tls.invalid_handshake");
            }
            let Some(body) = self.bytes.get(used + 4..used + 4 + size) else {
                break;
            };
            records.push(serde_json::from_slice(body).map_err(|_| "tls.invalid_handshake")?);
            used += 4 + size;
        }
        self.bytes.drain(..used);
        Ok(records)
    }
}

#[derive(Clone, Copy, Serialize)]
struct LocalKey {
    nonce: u16,
    #[serde(skip)]
    secret: u16,
}

impl LocalKey {
    fn new(socket: &Id, now: u64, seed: u64, role: u16) -> Self {
        let mut value = (now ^ seed)
            .to_le_bytes()
            .chunks_exact(2)
            .fold(role, |n, bytes| {
                n.rotate_left(3) ^ u16::from_le_bytes([bytes[0], bytes[1]])
            });
        for b in socket.as_str().bytes() {
            value = value.rotate_left(3) ^ u16::from(b);
        }
        Self {
            nonce: value,
            secret: 2 + (value % 253),
        }
    }

    fn share(self) -> u16 {
        power(GENERATOR, self.secret, PRIME)
    }

    fn shared(self, share: u16) -> Result<u16, &'static str> {
        if !(2..PRIME).contains(&share) {
            return Err("tls.invalid_handshake");
        }
        Ok(power(share, self.secret, PRIME))
    }
}

fn verify(key: TlsPublicKey, message: &[u8], signature: u16) -> bool {
    key.validate()
        && signature < key.modulus
        && power(signature, key.exponent, key.modulus) == signature_digest(message, key.modulus)
}

fn exchange_message(name: &str, client: u16, server: u16, share: u16) -> Vec<u8> {
    format!("{name}\n{client}\n{server}\n{share}").into_bytes()
}

fn finished(client: u16, server: u16, key: u16, from_server: bool) -> u16 {
    let bytes = [
        client.to_be_bytes(),
        server.to_be_bytes(),
        key.to_be_bytes(),
    ]
    .concat();
    signature_digest(&bytes, 997) + u16::from(from_server)
}

fn send_handshake(n: &SocketNotice, out: &mut Output, records: &[Record]) {
    let mut bytes = Vec::new();
    for record in records {
        record.append(&mut bytes);
        fact(
            out,
            &n.device,
            &n.correlation,
            "tls.handshake.sent",
            json!({"socket":n.socket,"message":record.kind()}),
        );
    }
    send(n, out, bytes);
}

fn send(n: &SocketNotice, out: &mut Output, bytes: Vec<u8>) {
    socket(
        out,
        &n.device,
        &n.correlation,
        SocketCommand::Send {
            socket: n.socket.clone(),
            data_base64: STANDARD.encode(bytes),
        },
    );
}

fn transform(bytes: &[u8], key: u16) -> Vec<u8> {
    let [hi, lo] = key.to_be_bytes();
    let masks = [
        hi.wrapping_add(91).max(1),
        lo.rotate_left(3).wrapping_add(173).max(1),
    ];
    bytes
        .iter()
        .zip(masks.into_iter().cycle())
        .map(|(byte, mask)| byte ^ mask)
        .collect()
}

pub fn preview(ciphertext: &str, key: u16) -> Option<Vec<u8>> {
    if ciphertext.len() > CHUNK.div_ceil(3) * 4 {
        return None;
    }
    let data = STANDARD.decode(ciphertext).ok()?;
    (data.len() <= CHUNK).then(|| transform(&data, key))
}

pub(super) fn send_data(
    n: &SocketNotice,
    out: &mut Output,
    payload: &[u8],
    key: u16,
) -> Result<(), &'static str> {
    if payload.len() > MAX_MESSAGE {
        return Err("tls.message_too_large");
    }
    let mut wire = Vec::new();
    out.effects.push(Effect::ClassroomKey {
        device: n.device.clone(),
        socket: n.socket.clone(),
        key,
    });
    for chunk in payload.chunks(CHUNK) {
        let ciphertext = STANDARD.encode(transform(chunk, key));
        fact(
            out,
            &n.device,
            &n.correlation,
            "tls.application_data",
            json!({"socket":n.socket,"length":chunk.len(),"ciphertext_base64":ciphertext}),
        );
        Record::ApplicationData { ciphertext }.append(&mut wire);
    }
    send(n, out, wire);
    Ok(())
}

fn receive_data(ciphertext: &str, payload: &mut Vec<u8>, key: u16) -> Result<(), &'static str> {
    let bytes = preview(ciphertext, key).ok_or("tls.invalid_handshake")?;
    if payload.len() + bytes.len() > MAX_MESSAGE {
        return Err("tls.message_too_large");
    }
    payload.extend(bytes);
    Ok(())
}

pub(super) fn alert(n: &SocketNotice, out: &mut Output, code: &'static str) {
    fact(
        out,
        &n.device,
        &n.correlation,
        "tls.alert",
        json!({"socket":n.socket,"code":code}),
    );
    send_handshake(n, out, &[Record::Alert { code: code.into() }]);
}

#[derive(Clone, Copy, Serialize)]
enum ClientStage {
    Hello,
    Certificate,
    Exchange(TlsPublicKey),
    Finished,
    Established,
}

#[derive(Clone, Serialize)]
pub(super) struct Client {
    local: LocalKey,
    server_nonce: u16,
    stage: ClientStage,
    #[serde(skip)]
    session_key: Option<u16>,
    decoder: Decoder,
}

impl Client {
    pub(super) fn start(
        n: &SocketNotice,
        out: &mut Output,
        host: &str,
        now: u64,
        seed: u64,
    ) -> Self {
        let local = LocalKey::new(&n.socket, now, seed, 0x19a);
        send_handshake(
            n,
            out,
            &[Record::ClientHello {
                name: host.into(),
                nonce: local.nonce,
            }],
        );
        Self {
            local,
            server_nonce: 0,
            stage: ClientStage::Hello,
            session_key: None,
            decoder: Decoder::default(),
        }
    }

    pub(super) fn established(&self) -> bool {
        matches!(self.stage, ClientStage::Established)
    }

    pub(super) fn receive(&mut self, ctx: ClientInput<'_>) -> Result<(), &'static str> {
        let ClientInput {
            n,
            out,
            bytes,
            hostname,
            request,
            plaintext,
            trust,
            now,
        } = ctx;
        for record in self.decoder.receive(bytes)? {
            self.stage = match (self.stage, record) {
                (ClientStage::Hello, Record::ServerHello { nonce }) => {
                    self.server_nonce = nonce;
                    ClientStage::Certificate
                }
                (ClientStage::Certificate, Record::Certificate { certificate }) => {
                    if !certificate.validate() {
                        return Err("tls.invalid_certificate");
                    }
                    if certificate.name != hostname {
                        return Err("tls.name_mismatch");
                    }
                    if now < certificate.valid_from_us.0 {
                        return Err("tls.not_yet_valid");
                    }
                    if now >= certificate.valid_until_us.0 {
                        return Err("tls.expired");
                    }
                    let key = trust.get(&certificate.issuer).ok_or("tls.unknown_issuer")?;
                    if !verify(
                        *key,
                        &certificate.signature_message(),
                        certificate.signature,
                    ) {
                        return Err("tls.invalid_signature");
                    }
                    fact(
                        out,
                        &n.device,
                        &n.correlation,
                        "tls.certificate.accepted",
                        json!({"socket":n.socket,"name":hostname,"issuer":certificate.issuer}),
                    );
                    ClientStage::Exchange(certificate.public_key)
                }
                (
                    ClientStage::Exchange(key),
                    Record::KeyExchange {
                        share,
                        proof: Some(proof),
                    },
                ) => {
                    if !verify(
                        key,
                        &exchange_message(hostname, self.local.nonce, self.server_nonce, share),
                        proof,
                    ) {
                        return Err("tls.invalid_signature");
                    }
                    let shared = self.local.shared(share)?;
                    send_handshake(
                        n,
                        out,
                        &[
                            Record::KeyExchange {
                                share: self.local.share(),
                                proof: None,
                            },
                            Record::Finished {
                                verify: finished(
                                    self.local.nonce,
                                    self.server_nonce,
                                    shared,
                                    false,
                                ),
                            },
                        ],
                    );
                    self.session_key = Some(shared);
                    ClientStage::Finished
                }
                (ClientStage::Finished, Record::Finished { verify }) => {
                    let key = self
                        .session_key
                        .filter(|key| {
                            verify == finished(self.local.nonce, self.server_nonce, *key, true)
                        })
                        .ok_or("tls.invalid_handshake")?;
                    fact(
                        out,
                        &n.device,
                        &n.correlation,
                        "tls.handshake.established",
                        json!({"socket":n.socket,"role":"client"}),
                    );
                    send_data(n, out, request, key)?;
                    ClientStage::Established
                }
                (ClientStage::Established, Record::ApplicationData { ciphertext }) => {
                    let key = self.session_key.ok_or("tls.invalid_handshake")?;
                    receive_data(&ciphertext, plaintext, key)?;
                    ClientStage::Established
                }
                (_, Record::Alert { .. }) => return Err("tls.peer_alert"),
                _ => return Err("tls.invalid_handshake"),
            };
        }
        Ok(())
    }
}

pub(super) struct ClientInput<'a> {
    pub n: &'a SocketNotice,
    pub out: &'a mut Output,
    pub bytes: &'a [u8],
    pub hostname: &'a str,
    pub request: &'a [u8],
    pub plaintext: &'a mut Vec<u8>,
    pub trust: &'a BTreeMap<Id, TlsPublicKey>,
    pub now: u64,
}

#[derive(Clone, Copy, Serialize)]
enum ServerStage {
    Hello,
    Exchange,
    Finished,
    Established,
}

#[derive(Clone, Serialize)]
pub(super) struct Server {
    local: LocalKey,
    client_nonce: u16,
    stage: ServerStage,
    #[serde(skip)]
    session_key: Option<u16>,
    decoder: Decoder,
}

impl Server {
    pub(super) fn new(socket: &Id, now: u64, seed: u64) -> Self {
        Self {
            local: LocalKey::new(socket, now, seed, 0x247),
            client_nonce: 0,
            stage: ServerStage::Hello,
            session_key: None,
            decoder: Decoder::default(),
        }
    }

    pub(super) fn key(&self) -> Option<u16> {
        self.session_key
            .filter(|_| matches!(self.stage, ServerStage::Established))
    }

    pub(super) fn receive(
        &mut self,
        n: &SocketNotice,
        out: &mut Output,
        bytes: &[u8],
        plaintext: &mut Vec<u8>,
        project: &Project,
        config: &TlsServerConfig,
    ) -> Result<(), &'static str> {
        for record in self.decoder.receive(bytes)? {
            self.stage = match (self.stage, record) {
                (ServerStage::Hello, Record::ClientHello { name, nonce }) => {
                    if dns_name(&name).ok().as_ref() != Some(&name) || name.is_empty() {
                        return Err("tls.invalid_handshake");
                    }
                    self.client_nonce = nonce;
                    let certificate = TlsCertificate::read(project, &config.certificate)
                        .map_err(|_| "tls.invalid_certificate")?;
                    let share = self.local.share();
                    let modulus = certificate.public_key.modulus;
                    let proof = power(
                        signature_digest(
                            &exchange_message(&name, nonce, self.local.nonce, share),
                            modulus,
                        ),
                        config.private_exponent,
                        modulus,
                    );
                    send_handshake(
                        n,
                        out,
                        &[
                            Record::ServerHello {
                                nonce: self.local.nonce,
                            },
                            Record::Certificate { certificate },
                            Record::KeyExchange {
                                share,
                                proof: Some(proof),
                            },
                        ],
                    );
                    ServerStage::Exchange
                }
                (ServerStage::Exchange, Record::KeyExchange { share, proof: None }) => {
                    self.session_key = Some(self.local.shared(share)?);
                    ServerStage::Finished
                }
                (ServerStage::Finished, Record::Finished { verify }) => {
                    let key = self
                        .session_key
                        .filter(|key| {
                            verify == finished(self.client_nonce, self.local.nonce, *key, false)
                        })
                        .ok_or("tls.invalid_handshake")?;
                    send_handshake(
                        n,
                        out,
                        &[Record::Finished {
                            verify: finished(self.client_nonce, self.local.nonce, key, true),
                        }],
                    );
                    fact(
                        out,
                        &n.device,
                        &n.correlation,
                        "tls.handshake.established",
                        json!({"socket":n.socket,"role":"server"}),
                    );
                    ServerStage::Established
                }
                (ServerStage::Established, Record::ApplicationData { ciphertext }) => {
                    let key = self.session_key.ok_or("tls.invalid_handshake")?;
                    receive_data(&ciphertext, plaintext, key)?;
                    ServerStage::Established
                }
                (_, Record::Alert { .. }) => return Err("tls.peer_alert"),
                _ => return Err("tls.invalid_handshake"),
            };
        }
        Ok(())
    }
}
