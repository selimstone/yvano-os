//! Bounded single-user account record for YVANO OS persistent storage.
//! Passwords are never stored in plaintext. The platform must supply a fresh
//! per-account salt from an entropy source before creating a password account.

use crate::sha256;
const MAGIC: &[u8; 8] = b"YVACCT01";
/// Maximum username length in UTF-8 bytes.
pub const USERNAME_CAPACITY: usize = 32;
/// Size in bytes of the per-account password salt.
pub const PASSWORD_SALT_SIZE: usize = 16;
/// Maximum avatar payload size in bytes.
pub const AVATAR_CAPACITY: usize = 8 * 1024;
const PASSWORD_KDF_ROUNDS: usize = 4096;
const HEADER_SIZE: usize = 8 + 1 + 1 + 1 + USERNAME_CAPACITY + PASSWORD_SALT_SIZE + 32 + 4;

/// Fixed-capacity local account and profile record.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct AccountRecord {
    username: [u8; USERNAME_CAPACITY],
    username_len: u8,
    password_enabled: bool,
    password_salt: [u8; PASSWORD_SALT_SIZE],
    password_digest: [u8; 32],
    avatar: [u8; AVATAR_CAPACITY],
    avatar_len: u32,
}

impl AccountRecord {
    /// Create a passwordless account.
    pub fn passwordless(username: &str) -> Option<Self> {
        let name = valid_username(username)?;
        let mut value = Self::empty();
        value.username[..name.len()].copy_from_slice(name);
        value.username_len = name.len() as u8;
        Some(value)
    }

    /// Create a password account; salt must come from a platform entropy source.
    pub fn with_password(
        username: &str,
        password: &[u8],
        salt: [u8; PASSWORD_SALT_SIZE],
    ) -> Option<Self> {
        if !(8..=128).contains(&password.len()) {
            return None;
        }
        let name = valid_username(username)?;
        let mut value = Self::empty();
        value.username[..name.len()].copy_from_slice(name);
        value.username_len = name.len() as u8;
        value.password_enabled = true;
        value.password_salt = salt;
        value.password_digest = password_digest(&salt, password);
        Some(value)
    }

    /// Verify a password without exposing the stored digest.
    pub fn verify_password(&self, password: &[u8]) -> bool {
        if !self.password_enabled {
            return password.is_empty();
        }
        if password.len() > 128 {
            return false;
        }
        let candidate = password_digest(&self.password_salt, password);
        let mut difference = 0u8;
        for index in 0..32 {
            difference |= candidate[index] ^ self.password_digest[index];
        }
        difference == 0
    }

    /// Whether this account requires a password.
    pub const fn password_enabled(&self) -> bool {
        self.password_enabled
    }

    /// Return the validated UTF-8 username.
    pub fn username(&self) -> &str {
        core::str::from_utf8(&self.username[..usize::from(self.username_len)])
            .expect("username validated at construction or decode")
    }

    /// Replace the avatar with a bounded opaque image payload.
    pub fn set_avatar(&mut self, image: &[u8]) -> bool {
        if image.is_empty() || image.len() > AVATAR_CAPACITY {
            return false;
        }
        self.avatar.fill(0);
        self.avatar[..image.len()].copy_from_slice(image);
        self.avatar_len = image.len() as u32;
        true
    }

    /// Borrow the stored avatar bytes, if set.
    pub fn avatar(&self) -> Option<&[u8]> {
        let len = self.avatar_len as usize;
        (len > 0 && len <= AVATAR_CAPACITY).then_some(&self.avatar[..len])
    }

    /// Encode into a caller-owned persistent-store buffer.
    pub fn encode(&self, output: &mut [u8]) -> Option<usize> {
        let avatar_len = self.avatar_len as usize;
        if avatar_len > AVATAR_CAPACITY || output.len() < HEADER_SIZE + avatar_len {
            return None;
        }
        let mut cursor = 0;
        output[cursor..cursor + 8].copy_from_slice(MAGIC);
        cursor += 8;
        output[cursor] = 1;
        cursor += 1;
        output[cursor] = u8::from(self.password_enabled);
        cursor += 1;
        output[cursor] = self.username_len;
        cursor += 1;
        output[cursor..cursor + USERNAME_CAPACITY].copy_from_slice(&self.username);
        cursor += USERNAME_CAPACITY;
        output[cursor..cursor + PASSWORD_SALT_SIZE].copy_from_slice(&self.password_salt);
        cursor += PASSWORD_SALT_SIZE;
        output[cursor..cursor + 32].copy_from_slice(&self.password_digest);
        cursor += 32;
        output[cursor..cursor + 4].copy_from_slice(&self.avatar_len.to_le_bytes());
        cursor += 4;
        output[cursor..cursor + avatar_len].copy_from_slice(&self.avatar[..avatar_len]);
        Some(cursor + avatar_len)
    }

    /// Decode and validate a record without partially mutating existing state.
    pub fn decode(input: &[u8]) -> Option<Self> {
        if input.len() < HEADER_SIZE
            || &input[..8] != MAGIC
            || input[8] != 1
            || input[9] > 1
            || input[10] == 0
            || input[10] as usize > USERNAME_CAPACITY
        {
            return None;
        }
        let mut cursor = 11;
        let username_len = input[10] as usize;
        let mut username = [0; USERNAME_CAPACITY];
        username.copy_from_slice(&input[cursor..cursor + USERNAME_CAPACITY]);
        cursor += USERNAME_CAPACITY;
        let username_text = core::str::from_utf8(&username[..username_len]).ok()?;
        valid_username(username_text)?;
        let mut password_salt = [0; PASSWORD_SALT_SIZE];
        password_salt.copy_from_slice(&input[cursor..cursor + PASSWORD_SALT_SIZE]);
        cursor += PASSWORD_SALT_SIZE;
        let mut password_digest = [0; 32];
        password_digest.copy_from_slice(&input[cursor..cursor + 32]);
        cursor += 32;
        let avatar_len = u32::from_le_bytes(input[cursor..cursor + 4].try_into().ok()?);
        cursor += 4;
        let avatar_size = avatar_len as usize;
        if avatar_size > AVATAR_CAPACITY || input.len() != cursor.checked_add(avatar_size)? {
            return None;
        }
        let mut avatar = [0; AVATAR_CAPACITY];
        avatar[..avatar_size].copy_from_slice(&input[cursor..]);
        Some(Self {
            username,
            username_len: username_len as u8,
            password_enabled: input[9] == 1,
            password_salt,
            password_digest,
            avatar,
            avatar_len,
        })
    }

    fn empty() -> Self {
        Self {
            username: [0; USERNAME_CAPACITY],
            username_len: 0,
            password_enabled: false,
            password_salt: [0; PASSWORD_SALT_SIZE],
            password_digest: [0; 32],
            avatar: [0; AVATAR_CAPACITY],
            avatar_len: 0,
        }
    }
}

fn valid_username(username: &str) -> Option<&[u8]> {
    let bytes = username.as_bytes();
    (!bytes.is_empty()
        && bytes.len() <= USERNAME_CAPACITY
        && username.trim() == username
        && !username.chars().any(char::is_control))
    .then_some(bytes)
}

fn password_digest(salt: &[u8; PASSWORD_SALT_SIZE], password: &[u8]) -> [u8; 32] {
    let mut salt_block = [0u8; PASSWORD_SALT_SIZE + 4];
    salt_block[..PASSWORD_SALT_SIZE].copy_from_slice(salt);
    salt_block[PASSWORD_SALT_SIZE..].copy_from_slice(&1u32.to_be_bytes());
    let mut u = hmac_sha256(password, &salt_block);
    let mut result = u;
    for _ in 1..PASSWORD_KDF_ROUNDS {
        u = hmac_sha256(password, &u);
        for index in 0..32 {
            result[index] ^= u[index];
        }
    }
    result
}

fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    let mut normalized_key = [0u8; 64];
    if key.len() > 64 {
        normalized_key[..32].copy_from_slice(&sha256::digest(key));
    } else {
        normalized_key[..key.len()].copy_from_slice(key);
    }
    let mut inner = [0u8; 64 + 32];
    for index in 0..64 {
        inner[index] = normalized_key[index] ^ 0x36;
    }
    let inner_len = 64 + message.len();
    inner[64..inner_len].copy_from_slice(message);
    let inner_digest = sha256::digest(&inner[..inner_len]);
    let mut outer = [0u8; 96];
    for index in 0..64 {
        outer[index] = normalized_key[index] ^ 0x5c;
    }
    outer[64..].copy_from_slice(&inner_digest);
    sha256::digest(&outer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_derivation_matches_pbkdf2_hmac_sha256_vector() {
        let digest = password_digest(&[0x5a; 16], b"long-test-password");
        assert_eq!(
            sha256::hex_lower(&digest),
            *b"40b7e947c82eecc34ab1309e24875c462c23dbdce5f4afa8744e9e587e8c29f5"
        );
    }

    #[test]
    fn password_account_round_trips_and_verifies() {
        let account =
            AccountRecord::with_password("selim", b"long-test-password", [0x5a; 16]).unwrap();
        let mut bytes = [0; HEADER_SIZE + 16];
        let length = account.encode(&mut bytes).unwrap();
        let restored = AccountRecord::decode(&bytes[..length]).unwrap();
        assert_eq!(restored.username(), "selim");
        assert!(restored.password_enabled());
        assert!(restored.verify_password(b"long-test-password"));
        assert!(!restored.verify_password(b"wrong-password"));
    }

    #[test]
    fn passwordless_account_and_avatar_round_trip() {
        let mut account = AccountRecord::passwordless("guest").unwrap();
        assert!(account.verify_password(b""));
        assert!(!account.verify_password(b"not-empty"));
        assert!(account.set_avatar(b"bounded-image-data"));
        let mut bytes = [0; HEADER_SIZE + 64];
        let length = account.encode(&mut bytes).unwrap();
        let restored = AccountRecord::decode(&bytes[..length]).unwrap();
        assert_eq!(restored.avatar(), Some(&b"bounded-image-data"[..]));
    }

    #[test]
    fn rejects_invalid_names_passwords_and_corrupt_records() {
        assert!(AccountRecord::passwordless("").is_none());
        assert!(AccountRecord::passwordless(" leading").is_none());
        assert!(AccountRecord::with_password("user", b"short", [1; 16]).is_none());
        let account = AccountRecord::passwordless("user").unwrap();
        let mut bytes = [0; HEADER_SIZE];
        let length = account.encode(&mut bytes).unwrap();
        bytes[0] ^= 0xff;
        assert!(AccountRecord::decode(&bytes[..length]).is_none());
    }
}
