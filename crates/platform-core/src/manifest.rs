//! Allocation-free parser for the stable YVANO update manifest.

use crate::update::Version;

const MAX_DEPTH: usize = 16;

/// Errors produced while parsing or validating a release manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManifestError {
    /// The input is not a complete JSON object.
    InvalidJson,
    /// A required object key occurs more than once.
    DuplicateField,
    /// A required key is absent.
    MissingField,
    /// A field has an invalid type or unsupported value.
    InvalidField,
    /// A version is not strict MAJOR.MINOR.PATCH.
    InvalidVersion,
    /// The package URL is not the expected HTTPS release asset.
    InvalidDownloadUrl,
    /// The package SHA-256 value is malformed.
    InvalidSha256,
}

/// Validated metadata required before offering a release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParsedManifest<'a> {
    /// Release version.
    pub version: Version,
    /// Minimum installed version supported by this release.
    pub minimum_supported_version: Version,
    /// Whether the release is marked critical.
    pub critical: bool,
    /// Target architecture.
    pub architecture: &'a str,
    /// Target firmware.
    pub firmware: &'a str,
    /// Boot protocol version.
    pub boot_protocol_version: u32,
    /// Release tag.
    pub release_tag: &'a str,
    /// ZIP asset filename.
    pub package_file: &'a str,
    /// HTTPS URL of the ZIP asset.
    pub download_url: &'a str,
    /// ZIP asset size in bytes.
    pub package_size_bytes: u64,
    /// ZIP asset SHA-256 digest.
    pub package_sha256: [u8; 32],
    /// SHA-256 metadata for the three payload files in the release archive.
    pub payload: [PayloadEntry<'a>; 3],
}

/// One payload file with its manifest-declared size and SHA-256 digest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PayloadEntry<'a> {
    /// Relative path inside the package.
    pub path: &'a str,
    /// Expected file size in bytes.
    pub size_bytes: u64,
    /// Expected SHA-256 digest.
    pub sha256: [u8; 32],
}

/// Verify both the exact archive length and its SHA-256 digest.
impl ParsedManifest<'_> {
    /// Check both exact archive length and its SHA-256 digest.
    pub fn verify_package_bytes(&self, bytes: &[u8]) -> bool {
        bytes.len() as u64 == self.package_size_bytes
            && crate::sha256::matches(bytes, &self.package_sha256)
    }

    /// Verify a payload file by its fixed manifest slot (bootloader, kernel, version marker).
    pub fn verify_payload_bytes(&self, index: usize, bytes: &[u8]) -> bool {
        let Some(entry) = self.payload.get(index) else {
            return false;
        };
        bytes.len() as u64 == entry.size_bytes && crate::sha256::matches(bytes, &entry.sha256)
    }
}

/// Parse the stable YVANO release manifest.
///
/// This validates repository identity and metadata. It does not authenticate
/// the publisher; the caller must separately validate HTTPS and provenance.
pub fn parse_manifest(input: &[u8]) -> Result<ParsedManifest<'_>, ManifestError> {
    validate_json(input)?;
    let root = Object::new(input)?;

    if number(required(root, b"schema_version")?)? != 1
        || string(required(root, b"product")?)? != b"YVANO OS"
        || string(required(root, b"repository")?)? != b"selimstone/yvano-os"
        || string(required(root, b"channel")?)? != b"stable"
    {
        return Err(ManifestError::InvalidField);
    }

    let version = parse_version(string(required(root, b"version")?)?)?;
    let minimum_supported_version =
        parse_version(string(required(root, b"minimum_supported_version")?)?)?;
    if minimum_supported_version > version {
        return Err(ManifestError::InvalidVersion);
    }
    let release_tag = ascii_str(required(root, b"release_tag")?)?;
    if !tag_matches(release_tag, version) {
        return Err(ManifestError::InvalidField);
    }
    let expected_release_url = "https://github.com/selimstone/yvano-os/releases/tag/";
    let release_url = ascii_str(required(root, b"release_url")?)?;
    let release_notes_url = ascii_str(required(root, b"release_notes_url")?)?;
    if release_url.len() != expected_release_url.len() + release_tag.len()
        || release_url.get(..expected_release_url.len()) != Some(expected_release_url)
        || release_url.get(expected_release_url.len()..) != Some(release_tag)
        || release_notes_url != release_url
    {
        return Err(ManifestError::InvalidField);
    }

    let architecture = ascii_str(required(root, b"architecture")?)?;
    let firmware = ascii_str(required(root, b"firmware")?)?;
    let boot_protocol_version = u32::try_from(number(required(root, b"boot_protocol_version")?)?)
        .map_err(|_| ManifestError::InvalidField)?;
    if architecture != "x86_64" || firmware != "UEFI" || boot_protocol_version != 1 {
        return Err(ManifestError::InvalidField);
    }
    let critical = boolean(required(root, b"critical")?)?;

    let compatibility = Object::from_value(required(root, b"compatibility")?)?;
    if parse_version(string(required(
        compatibility,
        b"minimum_supported_version",
    )?)?)?
        != minimum_supported_version
        || string(required(compatibility, b"architecture")?)? != b"x86_64"
        || string(required(compatibility, b"firmware")?)? != b"UEFI"
        || number(required(compatibility, b"boot_protocol_version")?)? != 1
        || string(required(compatibility, b"update_target")?)? != b"UEFI removable USB"
    {
        return Err(ManifestError::InvalidField);
    }

    let package = Object::from_value(required(root, b"package")?)?;
    let package_file = ascii_str(required(package, b"file")?)?;
    let download_url = ascii_str(required(package, b"download_url")?)?;
    let package_size_bytes = number(required(package, b"size_bytes")?)?;
    let package_sha256 = parse_sha256(string(required(package, b"sha256")?)?)?;
    if package_size_bytes == 0 || !valid_package_file(package_file, version) {
        return Err(ManifestError::InvalidField);
    }
    if !valid_download_url(download_url, release_tag, package_file) {
        return Err(ManifestError::InvalidDownloadUrl);
    }

    let payload = parse_payload(required(root, b"payload")?)?;

    let security = Object::from_value(required(root, b"security")?)?;
    if string(required(security, b"provenance")?)? != b"github-artifact-attestation"
        || !boolean(required(security, b"attestation_required")?)?
        || string(required(security, b"attestation_workflow")?)? != b".github/workflows/release.yml"
        || string(required(security, b"secure_boot_signing")?)?
            != b"target-usb-mok-private-key-required"
    {
        return Err(ManifestError::InvalidField);
    }

    let changelog = Object::from_value(required(root, b"changelog")?)?;
    for key in [b"features".as_slice(), b"fixes", b"security"] {
        if !trim(required(changelog, key)?).starts_with(b"[") {
            return Err(ManifestError::InvalidField);
        }
    }

    Ok(ParsedManifest {
        version,
        minimum_supported_version,
        critical,
        architecture,
        firmware,
        boot_protocol_version,
        release_tag,
        package_file,
        download_url,
        package_size_bytes,
        package_sha256,
        payload,
    })
}

#[derive(Clone, Copy)]
struct Object<'a> {
    input: &'a [u8],
    end: usize,
}

impl<'a> Object<'a> {
    fn new(input: &'a [u8]) -> Result<Self, ManifestError> {
        Self::from_value(input)
    }

    fn from_value(value: &'a [u8]) -> Result<Self, ManifestError> {
        let value = trim(value);
        if value.first() != Some(&b'{') || value.last() != Some(&b'}') {
            return Err(ManifestError::InvalidField);
        }
        Ok(Self {
            input: value,
            end: value.len() - 1,
        })
    }

    fn get(self, key: &[u8]) -> Result<Option<&'a [u8]>, ManifestError> {
        let mut cursor = 1usize;
        let mut found = None;
        loop {
            skip_ws(self.input, &mut cursor);
            if cursor >= self.end {
                break;
            }
            let actual_key = json_string(self.input, &mut cursor)?;
            skip_ws(self.input, &mut cursor);
            expect(self.input, &mut cursor, b':')?;
            skip_ws(self.input, &mut cursor);
            let start = cursor;
            skip_value(self.input, &mut cursor, 0)?;
            let value = trim(&self.input[start..cursor]);
            if actual_key == key {
                if found.is_some() {
                    return Err(ManifestError::DuplicateField);
                }
                found = Some(value);
            }
            skip_ws(self.input, &mut cursor);
            match self.input.get(cursor) {
                Some(b',') => cursor += 1,
                Some(b'}') if cursor == self.end => break,
                _ if cursor == self.end => break,
                _ => return Err(ManifestError::InvalidJson),
            }
        }
        Ok(found)
    }
}

fn parse_payload(value: &[u8]) -> Result<[PayloadEntry<'_>; 3], ManifestError> {
    let value = trim(value);
    if value.first() != Some(&b'[') || value.last() != Some(&b']') {
        return Err(ManifestError::InvalidField);
    }
    let empty = PayloadEntry {
        path: "",
        size_bytes: 0,
        sha256: [0; 32],
    };
    let mut entries = [empty; 3];
    let mut seen = 0u8;
    let mut cursor = 1usize;
    let end = value.len() - 1;

    loop {
        skip_ws(value, &mut cursor);
        if cursor == end {
            break;
        }
        let start = cursor;
        skip_value(value, &mut cursor, 0)?;
        let item = Object::from_value(&value[start..cursor])?;
        let path = ascii_str(required(item, b"path")?)?;
        let index = match path {
            "payload/yvano-bootloader.efi" => 0,
            "payload/yvano-kernel.efi" => 1,
            "payload/YVANO.VERSION" => 2,
            _ => return Err(ManifestError::InvalidField),
        };
        let mask = 1u8 << index;
        if seen & mask != 0 {
            return Err(ManifestError::DuplicateField);
        }
        let size_bytes = number(required(item, b"size_bytes")?)?;
        if size_bytes == 0 {
            return Err(ManifestError::InvalidField);
        }
        let sha256 = parse_sha256(string(required(item, b"sha256")?)?)?;
        entries[index] = PayloadEntry {
            path,
            size_bytes,
            sha256,
        };
        seen |= mask;

        skip_ws(value, &mut cursor);
        match value.get(cursor) {
            Some(b',') => cursor += 1,
            Some(b']') if cursor == end => break,
            _ if cursor == end => break,
            _ => return Err(ManifestError::InvalidJson),
        }
    }

    if seen != 0b111 {
        return Err(ManifestError::MissingField);
    }
    Ok(entries)
}

fn required<'a>(object: Object<'a>, key: &[u8]) -> Result<&'a [u8], ManifestError> {
    object.get(key)?.ok_or(ManifestError::MissingField)
}

fn validate_json(input: &[u8]) -> Result<(), ManifestError> {
    let mut cursor = 0;
    skip_ws(input, &mut cursor);
    if input.get(cursor) != Some(&b'{') {
        return Err(ManifestError::InvalidJson);
    }
    skip_value(input, &mut cursor, 0)?;
    skip_ws(input, &mut cursor);
    if cursor != input.len() {
        return Err(ManifestError::InvalidJson);
    }
    Ok(())
}

fn skip_value(input: &[u8], cursor: &mut usize, depth: usize) -> Result<(), ManifestError> {
    if depth > MAX_DEPTH {
        return Err(ManifestError::InvalidJson);
    }
    skip_ws(input, cursor);
    match input.get(*cursor).copied() {
        Some(b'"') => {
            let _ = json_string(input, cursor)?;
        }
        Some(b'{') => {
            *cursor += 1;
            skip_ws(input, cursor);
            if input.get(*cursor) == Some(&b'}') {
                *cursor += 1;
                return Ok(());
            }
            loop {
                skip_ws(input, cursor);
                let _ = json_string(input, cursor)?;
                skip_ws(input, cursor);
                expect(input, cursor, b':')?;
                skip_value(input, cursor, depth + 1)?;
                skip_ws(input, cursor);
                match input.get(*cursor) {
                    Some(b',') => *cursor += 1,
                    Some(b'}') => {
                        *cursor += 1;
                        break;
                    }
                    _ => return Err(ManifestError::InvalidJson),
                }
            }
        }
        Some(b'[') => {
            *cursor += 1;
            skip_ws(input, cursor);
            if input.get(*cursor) == Some(&b']') {
                *cursor += 1;
                return Ok(());
            }
            loop {
                skip_value(input, cursor, depth + 1)?;
                skip_ws(input, cursor);
                match input.get(*cursor) {
                    Some(b',') => *cursor += 1,
                    Some(b']') => {
                        *cursor += 1;
                        break;
                    }
                    _ => return Err(ManifestError::InvalidJson),
                }
            }
        }
        Some(b't') => literal(input, cursor, b"true")?,
        Some(b'f') => literal(input, cursor, b"false")?,
        Some(b'n') => literal(input, cursor, b"null")?,
        Some(b'-' | b'0'..=b'9') => {
            let start = *cursor;
            while matches!(
                input.get(*cursor),
                Some(b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9')
            ) {
                *cursor += 1;
            }
            if start == *cursor {
                return Err(ManifestError::InvalidJson);
            }
        }
        _ => return Err(ManifestError::InvalidJson),
    }
    Ok(())
}

fn json_string<'a>(input: &'a [u8], cursor: &mut usize) -> Result<&'a [u8], ManifestError> {
    expect(input, cursor, b'"')?;
    let start = *cursor;
    while let Some(byte) = input.get(*cursor).copied() {
        match byte {
            b'"' => {
                let value = &input[start..*cursor];
                *cursor += 1;
                return Ok(value);
            }
            b'\\' => {
                *cursor += 1;
                match input.get(*cursor).copied() {
                    Some(b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't') => *cursor += 1,
                    Some(b'u') => {
                        *cursor += 1;
                        for _ in 0..4 {
                            if !input.get(*cursor).is_some_and(u8::is_ascii_hexdigit) {
                                return Err(ManifestError::InvalidJson);
                            }
                            *cursor += 1;
                        }
                    }
                    _ => return Err(ManifestError::InvalidJson),
                }
            }
            0..=0x1f => return Err(ManifestError::InvalidJson),
            _ => *cursor += 1,
        }
    }
    Err(ManifestError::InvalidJson)
}

fn expect(input: &[u8], cursor: &mut usize, expected: u8) -> Result<(), ManifestError> {
    if input.get(*cursor) != Some(&expected) {
        return Err(ManifestError::InvalidJson);
    }
    *cursor += 1;
    Ok(())
}

fn literal(input: &[u8], cursor: &mut usize, expected: &[u8]) -> Result<(), ManifestError> {
    let end = (*cursor)
        .checked_add(expected.len())
        .ok_or(ManifestError::InvalidJson)?;
    if input.get(*cursor..end) != Some(expected) {
        return Err(ManifestError::InvalidJson);
    }
    *cursor = end;
    Ok(())
}

fn skip_ws(input: &[u8], cursor: &mut usize) {
    while matches!(input.get(*cursor), Some(b' ' | b'\n' | b'\r' | b'\t')) {
        *cursor += 1;
    }
}

fn trim(mut value: &[u8]) -> &[u8] {
    while matches!(value.first(), Some(b' ' | b'\n' | b'\r' | b'\t')) {
        value = &value[1..];
    }
    while matches!(value.last(), Some(b' ' | b'\n' | b'\r' | b'\t')) {
        value = &value[..value.len() - 1];
    }
    value
}

fn string(value: &[u8]) -> Result<&[u8], ManifestError> {
    let value = trim(value);
    if value.len() < 2 || value[0] != b'"' || value[value.len() - 1] != b'"' {
        return Err(ManifestError::InvalidField);
    }
    let inner = &value[1..value.len() - 1];
    if inner.contains(&b'\\') {
        return Err(ManifestError::InvalidField);
    }
    Ok(inner)
}

fn ascii_str(value: &[u8]) -> Result<&str, ManifestError> {
    let inner = string(value)?;
    if inner.is_empty() || !inner.is_ascii() {
        return Err(ManifestError::InvalidField);
    }
    core::str::from_utf8(inner).map_err(|_| ManifestError::InvalidField)
}

fn number(value: &[u8]) -> Result<u64, ManifestError> {
    let value = trim(value);
    if value.is_empty() || !value.iter().all(u8::is_ascii_digit) {
        return Err(ManifestError::InvalidField);
    }
    core::str::from_utf8(value)
        .map_err(|_| ManifestError::InvalidField)?
        .parse()
        .map_err(|_| ManifestError::InvalidField)
}

fn boolean(value: &[u8]) -> Result<bool, ManifestError> {
    match trim(value) {
        b"true" => Ok(true),
        b"false" => Ok(false),
        _ => Err(ManifestError::InvalidField),
    }
}

fn parse_version(value: &[u8]) -> Result<Version, ManifestError> {
    let text = core::str::from_utf8(value).map_err(|_| ManifestError::InvalidVersion)?;
    Version::parse(text).ok_or(ManifestError::InvalidVersion)
}

fn tag_matches(tag: &str, version: Version) -> bool {
    tag.strip_prefix('v').and_then(Version::parse) == Some(version)
}

fn parse_sha256(value: &[u8]) -> Result<[u8; 32], ManifestError> {
    if value.len() != 64 {
        return Err(ManifestError::InvalidSha256);
    }
    let mut digest = [0u8; 32];
    for (index, pair) in value.chunks_exact(2).enumerate() {
        digest[index] = (hex(pair[0]).ok_or(ManifestError::InvalidSha256)? << 4)
            | hex(pair[1]).ok_or(ManifestError::InvalidSha256)?;
    }
    Ok(digest)
}

fn hex(value: u8) -> Option<u8> {
    match value {
        b'0'..=b'9' => Some(value - b'0'),
        b'a'..=b'f' => Some(value - b'a' + 10),
        b'A'..=b'F' => Some(value - b'A' + 10),
        _ => None,
    }
}

fn valid_package_file(file: &str, version: Version) -> bool {
    let prefix = "yvano-os-v";
    let suffix = "-uefi-update.zip";
    file.strip_prefix(prefix)
        .and_then(|value| value.strip_suffix(suffix))
        .and_then(Version::parse)
        == Some(version)
}

fn valid_download_url(url: &str, tag: &str, file: &str) -> bool {
    let Some(path) = url.strip_prefix("https://github.com/selimstone/yvano-os/releases/download/")
    else {
        return false;
    };
    path.len() == tag.len() + 1 + file.len()
        && path.get(..tag.len()) == Some(tag)
        && path.get(tag.len()..tag.len() + 1) == Some("/")
        && path.get(tag.len() + 1..) == Some(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID: &[u8] = br#"{
        "schema_version": 1,
        "product": "YVANO OS",
        "repository": "selimstone/yvano-os",
        "version": "0.3.2",
        "release_tag": "v0.3.2",
        "channel": "stable",
        "generated_at_utc": "2027-01-02T00:00:00Z",
        "architecture": "x86_64",
        "firmware": "UEFI",
        "boot_protocol_version": 1,
        "minimum_supported_version": "0.3.0",
        "critical": false,
        "compatibility": {
            "minimum_supported_version": "0.3.0",
            "architecture": "x86_64",
            "firmware": "UEFI",
            "boot_protocol_version": 1,
            "update_target": "UEFI removable USB"
        },
        "changelog": { "features": ["x"], "fixes": [], "security": [] },
        "release_url": "https://github.com/selimstone/yvano-os/releases/tag/v0.3.2",
        "release_notes_url": "https://github.com/selimstone/yvano-os/releases/tag/v0.3.2",
        "package": {
            "file": "yvano-os-v0.3.2-uefi-update.zip",
            "download_url": "https://github.com/selimstone/yvano-os/releases/download/v0.3.2/yvano-os-v0.3.2-uefi-update.zip",
            "size_bytes": 1024,
            "sha256": "0ec77647b018967b6e56575535a78e12c48d35d27550a8a89e1d39a7bea89788"
        },
        "payload": [
            {
                "path": "payload/yvano-bootloader.efi",
                "size_bytes": 10,
                "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
            },
            {
                "path": "payload/yvano-kernel.efi",
                "size_bytes": 20,
                "sha256": "829b19c8b46f4c950054a12f3e79076f4feb36b3317b172c0200431ca481f18d"
            },
            {
                "path": "payload/YVANO.VERSION",
                "size_bytes": 6,
                "sha256": "33cc4a00a0f04735602819132da3e3fac4cdeb8ec7aee92551dc79ba8488e722"
            }
        ],
        "security": {
            "provenance": "github-artifact-attestation",
            "attestation_required": true,
            "attestation_workflow": ".github/workflows/release.yml",
            "secure_boot_signing": "target-usb-mok-private-key-required"
        }
    }"#;

    #[test]
    fn manifest_json_diagnostic() {
        let mut cursor = 0usize;
        skip_ws(VALID, &mut cursor);
        let result = skip_value(VALID, &mut cursor, 0);
        assert!(result.is_ok(), "JSON parser error at {cursor}: {:?}", &VALID[cursor..VALID.len().min(cursor + 64)]);
        skip_ws(VALID, &mut cursor);
        assert_eq!(cursor, VALID.len(), "trailing JSON at {cursor}: {:?}", &VALID[cursor..VALID.len().min(cursor + 64)]);
    }

    #[test]
    fn parses_valid_stable_manifest() {
        let parsed = parse_manifest(VALID).unwrap();
        assert_eq!(parsed.version, Version::new(0, 3, 2));
        assert_eq!(parsed.package_size_bytes, 1024);
        assert_eq!(parsed.package_sha256, crate::sha256::digest(&[0xaa; 1024]));
        assert_eq!(parsed.payload[1].size_bytes, 20);
        assert_eq!(parsed.payload[1].sha256, crate::sha256::digest(&[0xbb; 20]));
        assert!(!parsed.critical);
    }

    #[test]
    fn verifies_package_and_payload_bytes() {
        let manifest = parse_manifest(VALID).unwrap();
        let package = [0xaau8; 1024];
        assert!(manifest.verify_package_bytes(&package));
        assert!(!manifest.verify_package_bytes(&package[..100]));
        let payload = [0xbbu8; 20];
        assert!(manifest.verify_payload_bytes(1, &payload));
        assert!(!manifest.verify_payload_bytes(1, &[0; 20]));
        assert!(!manifest.verify_payload_bytes(3, &payload));
    }

    #[test]
    fn rejects_incomplete_payload_metadata() {
        let changed = VALID
            .windows(b"payload/YVANO.VERSION".len())
            .position(|window| window == b"payload/YVANO.VERSION")
            .unwrap();
        let mut input = VALID.to_vec();
        input[changed..changed + b"payload/YVANO.VERSION".len()]
            .copy_from_slice(b"payload/OTHER.VERSION");
        assert_eq!(parse_manifest(&input), Err(ManifestError::InvalidField));
    }

    #[test]
    fn rejects_duplicate_required_fields() {
        let duplicate = br#"{"schema_version":1,"schema_version":1}"#;
        assert_eq!(
            Object::new(duplicate).unwrap().get(b"schema_version"),
            Err(ManifestError::DuplicateField)
        );
    }

    #[test]
    fn rejects_insecure_package_download_url() {
        let mut changed = VALID.to_vec();
        let marker = b"https://github.com/selimstone/yvano-os/releases/download";
        let start = changed
            .windows(marker.len())
            .position(|window| window == marker)
            .unwrap();
        changed[start..start + 5].copy_from_slice(b"http:");
        assert_eq!(
            parse_manifest(&changed),
            Err(ManifestError::InvalidDownloadUrl)
        );
    }
}
