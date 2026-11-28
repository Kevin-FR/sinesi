use super::{
    Code, Failure, Profile, private_address,
    secure::{self, ProtectedTransport},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sns_collab::{Envelope, MAX_FRAME_BYTES, MAX_SNAPSHOT_BYTES, Message, VERSION};
use sns_model::Id;
use std::{
    collections::BTreeMap,
    io::{ErrorKind, Read},
    net::{SocketAddr, TcpStream},
    time::{Duration, Instant},
};

const MAGIC: &str = "SNS-COLLAB/1";
const HANDSHAKE: Duration = Duration::from_secs(3);
const CHUNK: usize = 90 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(
    tag = "type",
    content = "payload",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub(super) enum Frame {
    Hello { magic: String, nonce: [u8; 32] },
    Challenge { nonce: [u8; 32], proof: [u8; 32] },
    Authenticate { proof: [u8; 32] },
    SecureHello(String),
    SecureReply(String),
    Ready(Profile),
    Packet(Envelope),
    SnapshotRequest,
    Joined(Id),
    Presence(BTreeMap<Id, String>),
    Split { bytes: usize, digest: [u8; 32] },
    Part(String),
    Bye(String),
}

pub(super) struct Connection {
    stream: TcpStream,
    input: Vec<u8>,
    assembly: Option<Transfer>,
    protected: Option<ProtectedTransport>,
}
struct Transfer {
    bytes: usize,
    digest: [u8; 32],
    buffer: Vec<u8>,
    deadline: Instant,
}

impl Connection {
    pub(super) fn new(stream: TcpStream) -> Result<Self, Failure> {
        stream
            .set_read_timeout(Some(Duration::from_millis(15)))
            .and_then(|()| stream.set_write_timeout(Some(Duration::from_millis(750))))
            .and_then(|()| stream.set_nodelay(true))
            .map_err(|_| "collab.io_error")?;
        Ok(Self {
            stream,
            input: Vec::new(),
            assembly: None,
            protected: None,
        })
    }

    pub(super) fn connect(endpoint: SocketAddr) -> Result<Self, Failure> {
        if !private_address(endpoint.ip()) {
            return Err("collab.address_not_private");
        }
        let stream = TcpStream::connect_timeout(&endpoint, HANDSHAKE)
            .map_err(|_| "collab.endpoint_unavailable")?;
        Self::new(stream)
    }

    pub(super) fn send(&mut self, frame: &Frame) -> Result<(), Failure> {
        let bytes = serde_json::to_vec(frame).map_err(|_| "collab.invalid_message")?;
        if bytes.len() > MAX_FRAME_BYTES {
            return Err("collab.message_too_large");
        }
        if let Some(protected) = &mut self.protected {
            protected.send(&mut self.stream, &bytes)
        } else {
            secure::write_record(&mut self.stream, &bytes)
        }
    }

    pub(super) fn version(&self) -> u32 {
        if self.protected.is_some() { VERSION } else { 1 }
    }

    pub(super) fn send_message(&mut self, message: Message) -> Result<(), Failure> {
        let envelope = Envelope {
            protocol_version: self.version(),
            message,
        };
        let bytes = envelope
            .encode(MAX_SNAPSHOT_BYTES)
            .map_err(|_| "collab.message_too_large")?;
        if bytes.len() + 64 <= MAX_FRAME_BYTES {
            return self.send(&Frame::Packet(envelope));
        }
        if matches!(
            envelope.message,
            Message::Accepted(_) | Message::Snapshot(_)
        ) {
            self.send(&Frame::Split {
                bytes: bytes.len(),
                digest: Sha256::digest(&bytes).into(),
            })?;
            for chunk in bytes.chunks(CHUNK) {
                self.send(&Frame::Part(STANDARD.encode(chunk)))?;
            }
            return Ok(());
        }
        Err("collab.message_too_large")
    }

    pub(super) fn receive(&mut self, allow_split: bool) -> Result<Option<Frame>, Failure> {
        if self
            .assembly
            .as_ref()
            .is_some_and(|t| Instant::now() >= t.deadline)
            || self
                .protected
                .as_ref()
                .is_some_and(ProtectedTransport::expired)
        {
            return Err("collab.io_error");
        }
        match self.read_frame()? {
            Some(Frame::Split { bytes, digest })
                if allow_split
                    && self.assembly.is_none()
                    && (MAX_FRAME_BYTES - 64..=MAX_SNAPSHOT_BYTES).contains(&bytes) =>
            {
                self.assembly = Some(Transfer {
                    bytes,
                    digest,
                    buffer: Vec::with_capacity(bytes),
                    deadline: Instant::now() + Duration::from_secs(15),
                });
                Ok(None)
            }
            Some(Frame::Part(part)) if allow_split => {
                let transfer = self.assembly.as_mut().ok_or("collab.invalid_message")?;
                let chunk = STANDARD
                    .decode(part)
                    .map_err(|_| "collab.invalid_message")?;
                if chunk.is_empty()
                    || chunk.len() > CHUNK
                    || transfer.buffer.len() + chunk.len() > transfer.bytes
                {
                    return Err("collab.invalid_message");
                }
                transfer.buffer.extend(chunk);
                if transfer.buffer.len() < transfer.bytes {
                    return Ok(None);
                }
                let transfer = self.assembly.take().expect("transfer has completed");
                if !secure_equal(&transfer.digest, &Sha256::digest(&transfer.buffer).into()) {
                    return Err("collab.desync");
                }
                let envelope =
                    Envelope::decode_version(&transfer.buffer, MAX_SNAPSHOT_BYTES, self.version())
                        .map_err(|_| "collab.invalid_message")?;
                if !matches!(
                    envelope.message,
                    Message::Accepted(_) | Message::Snapshot(_)
                ) {
                    return Err("collab.invalid_message");
                }
                Ok(Some(Frame::Packet(envelope)))
            }
            None => Ok(None),
            Some(Frame::Split { .. } | Frame::Part(_)) => Err("collab.invalid_message"),
            Some(_) if self.assembly.is_some() => Err("collab.invalid_message"),
            Some(frame) => Ok(Some(frame)),
        }
    }

    fn read_frame(&mut self) -> Result<Option<Frame>, Failure> {
        let mut buffer = [0; 16 * 1024];
        for _ in 0..9 {
            if self.input.len() >= 4 {
                let size = u32::from_be_bytes(self.input[..4].try_into().unwrap()) as usize;
                let limit = if self.protected.is_some() {
                    secure::MAX_RECORD_BYTES
                } else {
                    MAX_FRAME_BYTES
                };
                if !(1..=limit).contains(&size) {
                    return Err("collab.message_too_large");
                }
                if self.input.len() >= size + 4 {
                    let bytes = &self.input[4..size + 4];
                    let decode = |bytes: &[u8]| {
                        serde_json::from_slice(bytes).map_err(|_| "collab.invalid_message")
                    };
                    let frame = if let Some(protected) = &mut self.protected {
                        protected
                            .decode(bytes)?
                            .map(|bytes| decode(&bytes))
                            .transpose()?
                    } else {
                        Some(decode(bytes)?)
                    };
                    self.input.drain(..size + 4);
                    if frame.is_some() {
                        return Ok(frame);
                    }
                    continue;
                }
            }
            match self.stream.read(&mut buffer) {
                Ok(0) => return Err("collab.host_lost"),
                Ok(size) => self.input.extend_from_slice(&buffer[..size]),
                Err(error)
                    if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
                {
                    break;
                }
                Err(_) => return Err("collab.host_lost"),
            }
        }
        Ok(None)
    }

    fn awaited(&mut self, deadline: Instant) -> Result<Frame, Failure> {
        while Instant::now() < deadline {
            if let Some(frame) = self.receive(false)? {
                return Ok(frame);
            }
        }
        Err("collab.auth_timeout")
    }

    pub(super) fn server_authenticate(&mut self, code: &Code) -> Result<(), Failure> {
        let deadline = Instant::now() + HANDSHAKE;
        if let Some(secret) = &code.secret {
            return self.authenticate_secure_server(secret, deadline);
        }
        let Frame::Hello {
            magic,
            nonce: client,
        } = self.awaited(deadline)?
        else {
            return Err("collab.incompatible_version");
        };
        if magic != MAGIC {
            return Err("collab.incompatible_version");
        }
        let server = random()?;
        self.send(&Frame::Challenge {
            nonce: server,
            proof: proof(code, &client, &server, b"server"),
        })?;
        let Frame::Authenticate { proof: received } = self.awaited(deadline)? else {
            return Err("collab.auth_failed");
        };
        if !secure_equal(&received, &proof(code, &client, &server, b"client")) {
            return Err("collab.auth_failed");
        }
        Ok(())
    }

    pub(super) fn client_authenticate(&mut self, code: &Code) -> Result<Profile, Failure> {
        let deadline = Instant::now() + HANDSHAKE;
        if let Some(secret) = &code.secret {
            self.authenticate_secure_client(secret, deadline)?;
            return self.await_ready(deadline);
        }
        let client = random()?;
        self.send(&Frame::Hello {
            magic: MAGIC.into(),
            nonce: client,
        })?;
        let (server, received) = match self.awaited(deadline)? {
            Frame::Challenge { nonce, proof } => (nonce, proof),
            Frame::Bye(reason) => return Err(super::remote_failure(&reason)),
            _ => return Err("collab.incompatible_version"),
        };
        if !secure_equal(&received, &proof(code, &client, &server, b"server")) {
            return Err("collab.auth_failed");
        }
        self.send(&Frame::Authenticate {
            proof: proof(code, &client, &server, b"client"),
        })?;
        self.await_ready(deadline)
    }

    fn await_ready(&mut self, deadline: Instant) -> Result<Profile, Failure> {
        match self.awaited(deadline)? {
            Frame::Ready(profile) => Ok(profile),
            Frame::Bye(reason) => Err(super::remote_failure(&reason)),
            _ => Err("collab.incompatible_version"),
        }
    }

    fn authenticate_secure_server(
        &mut self,
        secret: &[u8; 32],
        deadline: Instant,
    ) -> Result<(), Failure> {
        let Frame::SecureHello(request) = self.awaited(deadline)? else {
            let _ = self.send(&Frame::Bye("collab.protection_required".into()));
            return Err("collab.incompatible_version");
        };
        let mut handshake = secure::handshake(secret, false)?;
        if let Err(error) = receive_handshake(&mut handshake, &request) {
            let _ = self.send(&Frame::Bye(error.into()));
            return Err(error);
        }
        self.send(&Frame::SecureReply(send_handshake(&mut handshake)?))?;
        self.protected = Some(ProtectedTransport::new(handshake)?);
        Ok(())
    }

    fn authenticate_secure_client(
        &mut self,
        secret: &[u8; 32],
        deadline: Instant,
    ) -> Result<(), Failure> {
        let mut handshake = secure::handshake(secret, true)?;
        self.send(&Frame::SecureHello(send_handshake(&mut handshake)?))?;
        let reply = match self.awaited(deadline)? {
            Frame::SecureReply(reply) => reply,
            Frame::Bye(code) => return Err(super::remote_failure(&code)),
            _ => return Err("collab.incompatible_version"),
        };
        receive_handshake(&mut handshake, &reply)?;
        self.protected = Some(ProtectedTransport::new(handshake)?);
        Ok(())
    }

    pub(super) fn await_join(&mut self) -> Result<(sns_collab::Join, bool), Failure> {
        let version = self.version();
        match self.awaited(Instant::now() + HANDSHAKE)? {
            Frame::Packet(Envelope {
                protocol_version,
                message: Message::Join(join),
            }) if protocol_version == version => Ok((join, false)),
            Frame::Packet(Envelope {
                protocol_version: VERSION,
                message: Message::Follow(join),
            }) if version == VERSION => Ok((join, true)),
            _ => Err("collab.incompatible_version"),
        }
    }
}

fn send_handshake(handshake: &mut snow::HandshakeState) -> Result<String, Failure> {
    let mut bytes = [0; 64];
    let written = handshake
        .write_message(&[], &mut bytes)
        .map_err(|_| "collab.auth_failed")?;
    Ok(STANDARD.encode(&bytes[..written]))
}

fn receive_handshake(handshake: &mut snow::HandshakeState, encoded: &str) -> Result<(), Failure> {
    if encoded.len() > 88 {
        return Err("collab.auth_failed");
    }
    let bytes = STANDARD.decode(encoded).map_err(|_| "collab.auth_failed")?;
    handshake
        .read_message(&bytes, &mut [])
        .map_err(|_| "collab.auth_failed")?;
    Ok(())
}

pub(super) fn random<const SIZE: usize>() -> Result<[u8; SIZE], Failure> {
    let mut bytes = [0; SIZE];
    getrandom::fill(&mut bytes).map_err(|_| "collab.entropy_unavailable")?;
    Ok(bytes)
}

fn proof(code: &Code, client: &[u8; 32], server: &[u8; 32], role: &[u8]) -> [u8; 32] {
    let mut inner_pad = [0x36_u8; 64];
    let mut outer_pad = [0x5c_u8; 64];
    for ((inner, outer), key) in inner_pad
        .iter_mut()
        .zip(&mut outer_pad)
        .zip(code.as_str().bytes())
    {
        *inner ^= key;
        *outer ^= key;
    }
    let inner = Sha256::new()
        .chain_update(inner_pad)
        .chain_update(MAGIC)
        .chain_update(client)
        .chain_update(server)
        .chain_update(role)
        .finalize();
    Sha256::new()
        .chain_update(outer_pad)
        .chain_update(inner)
        .finalize()
        .into()
}

fn secure_equal(left: &[u8; 32], right: &[u8; 32]) -> bool {
    left.iter()
        .zip(right)
        .fold(0, |difference, (a, b)| difference | (a ^ b))
        == 0
}
