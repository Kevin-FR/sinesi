use super::{Code, Failure, Profile, private_address};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sns_collab::{Envelope, MAX_FRAME_BYTES, MAX_SNAPSHOT_BYTES, Message, VERSION};
use sns_model::Id;
use std::{
    collections::BTreeMap,
    io::{ErrorKind, Read, Write},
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
        self.stream
            .write_all(&(bytes.len() as u32).to_be_bytes())
            .and_then(|()| self.stream.write_all(&bytes))
            .map_err(|_| "collab.host_lost")
    }

    pub(super) fn send_message(&mut self, message: Message) -> Result<(), Failure> {
        let envelope = Envelope::new(message);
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
                let envelope = Envelope::decode(&transfer.buffer, MAX_SNAPSHOT_BYTES)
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
                if !(1..=MAX_FRAME_BYTES).contains(&size) {
                    return Err("collab.message_too_large");
                }
                if self.input.len() >= size + 4 {
                    let frame = serde_json::from_slice(&self.input[4..size + 4])
                        .map_err(|_| "collab.invalid_message")?;
                    self.input.drain(..size + 4);
                    return Ok(Some(frame));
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
        match self.awaited(deadline)? {
            Frame::Ready(profile) => Ok(profile),
            Frame::Bye(reason) => Err(super::remote_failure(&reason)),
            _ => Err("collab.incompatible_version"),
        }
    }

    pub(super) fn await_join(&mut self) -> Result<sns_collab::Join, Failure> {
        match self.awaited(Instant::now() + HANDSHAKE)? {
            Frame::Packet(Envelope {
                protocol_version: VERSION,
                message: Message::Join(join),
            }) => Ok(join),
            _ => Err("collab.incompatible_version"),
        }
    }
}

pub(super) fn random<const SIZE: usize>() -> Result<[u8; SIZE], Failure> {
    let mut bytes = [0; SIZE];
    getrandom::fill(&mut bytes).map_err(|_| "collab.entropy_unavailable")?;
    Ok(bytes)
}

fn proof(code: &Code, client: &[u8; 32], server: &[u8; 32], role: &[u8]) -> [u8; 32] {
    let mut inner_pad = [0x36_u8; 64];
    let mut outer_pad = [0x5c_u8; 64];
    for ((inner, outer), key) in inner_pad.iter_mut().zip(&mut outer_pad).zip(code.0.bytes()) {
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
