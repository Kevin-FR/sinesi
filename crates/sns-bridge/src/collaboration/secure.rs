use super::Failure;
use snow::{Builder, HandshakeState, TransportState};
use sns_collab::MAX_FRAME_BYTES;
use std::{
    io::Write,
    net::TcpStream,
    time::{Duration, Instant},
};

const PATTERN: &str = "Noise_NNpsk0_25519_ChaChaPoly_SHA256";
const DOMAIN: &[u8] = b"SNS-COLLAB/2";
const CHUNK_BYTES: usize = 16 * 1024 - 1;
pub(super) const MAX_RECORD_BYTES: usize = CHUNK_BYTES + 1 + 16;

pub(super) fn handshake(secret: &[u8; 32], initiator: bool) -> Result<HandshakeState, Failure> {
    let builder = Builder::new(PATTERN.parse().map_err(|_| "collab.io_error")?)
        .prologue(DOMAIN)
        .map_err(|_| "collab.io_error")?
        .psk(0, secret)
        .map_err(|_| "collab.io_error")?;
    if initiator {
        builder.build_initiator()
    } else {
        builder.build_responder()
    }
    .map_err(|_| "collab.io_error")
}

pub(super) struct ProtectedTransport {
    noise: TransportState,
    input: Vec<u8>,
    started: Option<Instant>,
}

impl ProtectedTransport {
    pub(super) fn new(handshake: HandshakeState) -> Result<Self, Failure> {
        let noise = handshake
            .into_transport_mode()
            .map_err(|_| "collab.auth_failed")?;
        Ok(Self {
            noise,
            input: Vec::new(),
            started: None,
        })
    }

    pub(super) fn expired(&self) -> bool {
        self.started
            .is_some_and(|start| start.elapsed() >= Duration::from_secs(15))
    }

    pub(super) fn send(&mut self, stream: &mut TcpStream, cleartext: &[u8]) -> Result<(), Failure> {
        let mut plaintext = [0; CHUNK_BYTES + 1];
        let mut ciphertext = [0; MAX_RECORD_BYTES];
        let mut chunks = cleartext.chunks(CHUNK_BYTES).peekable();
        while let Some(chunk) = chunks.next() {
            plaintext[0] = u8::from(chunks.peek().is_none());
            plaintext[1..=chunk.len()].copy_from_slice(chunk);
            let bytes = self
                .noise
                .write_message(&plaintext[..=chunk.len()], &mut ciphertext)
                .map_err(|_| "collab.io_error")?;
            write_record(stream, &ciphertext[..bytes])?;
        }
        Ok(())
    }

    pub(super) fn decode(&mut self, ciphertext: &[u8]) -> Result<Option<Vec<u8>>, Failure> {
        if ciphertext.len() > MAX_RECORD_BYTES {
            return Err("collab.message_too_large");
        }
        let mut plaintext = [0; CHUNK_BYTES + 1];
        let bytes = self
            .noise
            .read_message(ciphertext, &mut plaintext)
            .map_err(|_| "collab.auth_failed")?;
        if bytes <= 1 || plaintext[0] > 1 || self.input.len() + bytes - 1 > MAX_FRAME_BYTES {
            return Err("collab.message_too_large");
        }
        self.input.extend_from_slice(&plaintext[1..bytes]);
        if plaintext[0] == 1 {
            self.started = None;
            return Ok(Some(std::mem::take(&mut self.input)));
        }
        self.started.get_or_insert_with(Instant::now);
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn established() -> (ProtectedTransport, ProtectedTransport) {
        let secret = [41; 32];
        let mut first = handshake(&secret, true).unwrap();
        let mut second = handshake(&secret, false).unwrap();
        let mut buffer = [0; 64];
        let n = first.write_message(&[], &mut buffer).unwrap();
        second.read_message(&buffer[..n], &mut []).unwrap();
        let n = second.write_message(&[], &mut buffer).unwrap();
        first.read_message(&buffer[..n], &mut []).unwrap();
        (
            ProtectedTransport::new(first).unwrap(),
            ProtectedTransport::new(second).unwrap(),
        )
    }

    #[test]
    fn encrypted_records_reject_tampering_replay_and_overlong_frames() {
        let (mut first, mut second) = established();
        let cleartext = b"\x01mission work is private";
        let mut ciphertext = [0; MAX_RECORD_BYTES];
        let n = first
            .noise
            .write_message(cleartext, &mut ciphertext)
            .unwrap();
        assert!(
            !ciphertext[..n]
                .windows(cleartext.len() - 1)
                .any(|bytes| bytes == &cleartext[1..])
        );
        ciphertext[3] ^= 8;
        assert_eq!(second.decode(&ciphertext[..n]), Err("collab.auth_failed"));
        ciphertext[3] ^= 8;
        assert_eq!(
            second.decode(&ciphertext[..n]).unwrap().unwrap(),
            &cleartext[1..]
        );
        assert_eq!(second.decode(&ciphertext[..n]), Err("collab.auth_failed"));
        assert_eq!(
            second.decode(&[0; MAX_RECORD_BYTES + 1]),
            Err("collab.message_too_large")
        );

        let chunk = [0; CHUNK_BYTES + 1];
        for _ in 0..MAX_FRAME_BYTES / CHUNK_BYTES {
            let n = first.noise.write_message(&chunk, &mut ciphertext).unwrap();
            assert!(second.decode(&ciphertext[..n]).unwrap().is_none());
        }
        let n = first.noise.write_message(&chunk, &mut ciphertext).unwrap();
        assert_eq!(
            second.decode(&ciphertext[..n]),
            Err("collab.message_too_large")
        );
    }
}

pub(super) fn write_record(stream: &mut TcpStream, bytes: &[u8]) -> Result<(), Failure> {
    stream
        .write_all(&(bytes.len() as u32).to_be_bytes())
        .and_then(|()| stream.write_all(bytes))
        .map_err(|_| "collab.host_lost")
}
