//! Portable certificates and trust for the bounded classroom HTTPS exercise.
use super::*;

pub const TLS_CERTIFICATE_MEDIA_TYPE: &str = "application/vnd.sinesi.certificate+json";
const MAX_CERTIFICATE_BASE64: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TlsPublicKey {
    pub modulus: u16,
    pub exponent: u16,
}

impl TlsPublicKey {
    pub fn validate(self) -> bool {
        self.modulus > 255 && (1..self.modulus).contains(&self.exponent)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TlsCertificate {
    pub name: String,
    pub issuer: Id,
    pub valid_from_us: Decimal,
    pub valid_until_us: Decimal,
    pub public_key: TlsPublicKey,
    pub signature: u16,
}

impl TlsCertificate {
    pub fn read(project: &Project, id: &Id) -> Result<Self, Diagnostic> {
        let bad = || Diagnostic::new("tls.invalid_certificate", id.as_str());
        let resource = project
            .resources
            .iter()
            .find(|resource| {
                &resource.id == id
                    && resource.media_type == TLS_CERTIFICATE_MEDIA_TYPE
                    && resource.data_base64.len() <= MAX_CERTIFICATE_BASE64
            })
            .ok_or_else(bad)?;
        let bytes = STANDARD.decode(&resource.data_base64).map_err(|_| bad())?;
        let cert: Self = serde_json::from_slice(&bytes).map_err(|_| bad())?;
        if !cert.validate() {
            return Err(bad());
        }
        Ok(cert)
    }

    pub fn validate(&self) -> bool {
        !self.name.is_empty()
            && dns_name(&self.name).is_ok_and(|name| name == self.name)
            && self.valid_from_us.0 < self.valid_until_us.0
            && self.public_key.validate()
    }

    pub fn signature_message(&self) -> Vec<u8> {
        format!(
            "{}\n{}\n{}\n{}\n{}\n{}",
            self.name,
            self.issuer.as_str(),
            self.valid_from_us.0,
            self.valid_until_us.0,
            self.public_key.modulus,
            self.public_key.exponent
        )
        .into_bytes()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TlsServerConfig {
    pub certificate: Id,
    pub private_exponent: u16,
}
