use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Method {
    Caesar,
    Vigenere,
    Xor,
    Rsa,
    DhPublic,
    DhShared,
    Sign,
    Verify,
}

impl Method {
    const ALL: [Self; 8] = [
        Self::Caesar,
        Self::Vigenere,
        Self::Xor,
        Self::Rsa,
        Self::DhPublic,
        Self::DhShared,
        Self::Sign,
        Self::Verify,
    ];

    fn key(self) -> &'static str {
        match self {
            Self::Caesar => "crypto_caesar",
            Self::Vigenere => "crypto_vigenere",
            Self::Xor => "crypto_xor",
            Self::Rsa => "crypto_rsa",
            Self::DhPublic => "crypto_dh_public",
            Self::DhShared => "crypto_dh_shared",
            Self::Sign => "crypto_sign",
            Self::Verify => "crypto_verify",
        }
    }
}

pub(super) struct CryptoDraft {
    method: Method,
    loaded: bool,
    decrypt: bool,
    shift: u8,
    rsa_modulus: u16,
    rsa_exponent: u16,
    signature: u16,
    prime: u16,
    base: u16,
    peer_public: u16,
    secret: u16,
    key: String,
    input: String,
    destination: String,
    overwrite: bool,
}

impl Default for CryptoDraft {
    fn default() -> Self {
        Self {
            method: Method::Caesar,
            loaded: false,
            decrypt: false,
            shift: 3,
            rsa_modulus: 3233,
            rsa_exponent: 17,
            signature: 0,
            prime: 23,
            base: 5,
            peer_public: 19,
            secret: 6,
            key: String::new(),
            input: String::new(),
            destination: "/resultat.txt".into(),
            overwrite: false,
        }
    }
}

impl CryptoDraft {
    fn load_operation(&mut self, operation: CryptoOperation) {
        self.method = match operation {
            CryptoOperation::Caesar { shift, decrypt } => {
                self.shift = shift;
                self.decrypt = decrypt;
                Method::Caesar
            }
            CryptoOperation::Vigenere { key, decrypt } => {
                self.key = key;
                self.decrypt = decrypt;
                Method::Vigenere
            }
            CryptoOperation::Xor { key_base64 } => {
                self.key = key_base64;
                Method::Xor
            }
            CryptoOperation::Rsa {
                modulus,
                exponent,
                decrypt,
            } => {
                self.rsa_modulus = modulus;
                self.rsa_exponent = exponent;
                self.decrypt = decrypt;
                Method::Rsa
            }
            CryptoOperation::DhPublic {
                prime,
                base,
                secret,
            } => {
                self.prime = prime;
                self.base = base;
                self.secret = secret;
                Method::DhPublic
            }
            CryptoOperation::DhShared {
                prime,
                peer_public,
                secret,
            } => {
                self.prime = prime;
                self.peer_public = peer_public;
                self.secret = secret;
                Method::DhShared
            }
            CryptoOperation::Sign { modulus, exponent } => {
                self.rsa_modulus = modulus;
                self.rsa_exponent = exponent;
                Method::Sign
            }
            CryptoOperation::Verify {
                modulus,
                exponent,
                signature,
            } => {
                self.rsa_modulus = modulus;
                self.rsa_exponent = exponent;
                self.signature = signature;
                Method::Verify
            }
        };
    }

    fn operation(&self) -> CryptoOperation {
        let modulus = self.rsa_modulus;
        let exponent = self.rsa_exponent;
        let prime = self.prime;
        let secret = self.secret;
        let decrypt = self.decrypt;
        match self.method {
            Method::Caesar => CryptoOperation::Caesar {
                shift: self.shift,
                decrypt,
            },
            Method::Vigenere => CryptoOperation::Vigenere {
                key: self.key.clone(),
                decrypt,
            },
            Method::Xor => CryptoOperation::Xor {
                key_base64: self.key.clone(),
            },
            Method::Rsa => CryptoOperation::Rsa {
                modulus,
                exponent,
                decrypt,
            },
            Method::DhPublic => CryptoOperation::DhPublic {
                prime,
                base: self.base,
                secret,
            },
            Method::DhShared => CryptoOperation::DhShared {
                prime,
                peer_public: self.peer_public,
                secret,
            },
            Method::Sign => CryptoOperation::Sign { modulus, exponent },
            Method::Verify => CryptoOperation::Verify {
                modulus,
                exponent,
                signature: self.signature,
            },
        }
    }
}

fn number(ui: &mut egui::Ui, label: &str, value: &mut impl egui::emath::Numeric) {
    let label = ui.label(label);
    ui.add(egui::DragValue::new(value)).labelled_by(label.id);
}

impl Workbench {
    pub(super) fn crypto_ui(
        &mut self,
        ui: &mut egui::Ui,
        host: &Id,
        app: &AppView,
        draft: &mut CryptoDraft,
    ) {
        let l = self.language;
        ui.label(l.text("crypto_illustrative"));
        if !self.expert() {
            ui.label(l.text("crypto_expert"));
            return;
        }
        if !draft.loaded {
            draft.loaded = true;
            if let Some(operation) = self
                .project()
                .device(host)
                .and_then(|device| device.applications.iter().find(|a| a.id == app.id))
                .and_then(|application| application.config.get("toy_crypto"))
                .and_then(|data| serde_json::from_str(data).ok())
            {
                draft.load_operation(operation);
            }
        }
        ui.horizontal(|ui| {
            let label = ui.label(l.text("crypto_method"));
            egui::ComboBox::from_id_salt("crypto-method")
                .selected_text(l.text(draft.method.key()))
                .show_ui(ui, |ui| {
                    for method in Method::ALL {
                        ui.selectable_value(&mut draft.method, method, l.text(method.key()));
                    }
                })
                .response
                .labelled_by(label.id);
        });
        egui::Grid::new("crypto-fields")
            .min_col_width(126.)
            .show(ui, |ui| {
                match draft.method {
                    Method::Caesar => {
                        number(ui, l.text("crypto_shift"), &mut draft.shift);
                        ui.end_row();
                    }
                    Method::Vigenere | Method::Xor => {
                        field(
                            ui,
                            l.text(if draft.method == Method::Xor {
                                "crypto_key_base64"
                            } else {
                                "crypto_key"
                            }),
                            &mut draft.key,
                        );
                        ui.end_row();
                    }
                    Method::Rsa | Method::Sign | Method::Verify => {
                        number(ui, l.text("crypto_modulus"), &mut draft.rsa_modulus);
                        ui.end_row();
                        number(ui, l.text("crypto_exponent"), &mut draft.rsa_exponent);
                        ui.end_row();
                        if draft.method == Method::Verify {
                            number(ui, l.text("crypto_signature"), &mut draft.signature);
                            ui.end_row();
                        }
                    }
                    Method::DhPublic | Method::DhShared => {
                        number(ui, l.text("crypto_prime"), &mut draft.prime);
                        ui.end_row();
                        if draft.method == Method::DhPublic {
                            number(ui, l.text("crypto_base"), &mut draft.base);
                        } else {
                            number(ui, l.text("crypto_other_public"), &mut draft.peer_public);
                        }
                        ui.end_row();
                        number(ui, l.text("crypto_private"), &mut draft.secret);
                        ui.end_row();
                    }
                }
                if matches!(
                    draft.method,
                    Method::Caesar | Method::Vigenere | Method::Rsa
                ) {
                    ui.checkbox(&mut draft.decrypt, l.text("crypto_decrypt"));
                    ui.end_row();
                }
                let operation = draft.operation();
                if operation.requires_input() {
                    field(ui, l.text("crypto_input_file"), &mut draft.input);
                    ui.end_row();
                }
                field(ui, l.text("crypto_output_file"), &mut draft.destination);
                ui.end_row();
                ui.checkbox(&mut draft.overwrite, l.text("crypto_replace"));
                ui.end_row();
                if ui.button(l.text("crypto_apply")).clicked() {
                    self.app_command(
                        host,
                        AppCommand::Crypto {
                            application: app.id.clone(),
                            input: operation.requires_input().then(|| draft.input.clone()),
                            crypto: operation,
                            destination: draft.destination.clone(),
                            overwrite: draft.overwrite,
                        },
                    );
                }
            });
    }
}
