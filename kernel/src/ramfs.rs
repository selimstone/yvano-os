//! Fixed-capacity RAM filesystem used by the early File Manager.
//!
//! The filesystem operates in RAM and can be snapshotted to the dedicated
//! YVANO DATA record store. Without that volume, changes remain volatile.
//! It supports directories, UTF-8 names, bounded file contents and CRUD.

const MAX_ENTRIES: usize = 48;
const NAME_CAPACITY: usize = 32;
const CONTENT_CAPACITY: usize = 256;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum EntryKind {
    Directory,
    File,
}

#[derive(Clone, Copy)]
struct Entry {
    used: bool,
    parent: u8,
    trashed_parent: u8,
    kind: EntryKind,
    name: [u8; NAME_CAPACITY],
    name_len: u8,
    content: [u8; CONTENT_CAPACITY],
    content_len: u16,
}

impl Entry {
    const EMPTY: Self = Self {
        used: false,
        parent: 0,
        trashed_parent: 0,
        kind: EntryKind::File,
        name: [0; NAME_CAPACITY],
        name_len: 0,
        content: [0; CONTENT_CAPACITY],
        content_len: 0,
    };
}

pub(super) struct RamFs {
    entries: [Entry; MAX_ENTRIES],
    next_folder_number: u8,
    next_copy_number: u8,
}

impl RamFs {
    pub(super) fn new() -> Self {
        let mut fs = Self {
            entries: [Entry::EMPTY; MAX_ENTRIES],
            next_folder_number: 1,
            next_copy_number: 1,
        };
        fs.entries[0] = Entry {
            used: true,
            parent: 0,
            trashed_parent: 0,
            kind: EntryKind::Directory,
            name: name_bytes("Home").0,
            name_len: name_bytes("Home").1,
            content: [0; CONTENT_CAPACITY],
            content_len: 0,
        };
        let _ = fs.create_directory(0, "Belgeler");
        let _ = fs.create_directory(0, "Projeler");
        let _ = fs.create_directory(0, "copkutusu");
        let _ = fs.create_file(
            0,
            "README.txt",
            "YVANO OS RAM dosya sistemi. Bu alan gecicidir.",
        );
        let _ = fs.create_file(1, "Notlar.txt", "Dosya yoneticisi hazir.");
        fs
    }

    /// Encode the complete filesystem into a bounded persistent record.
    pub(super) fn serialize(&self, output: &mut [u8]) -> Option<usize> {
        const MAGIC: &[u8; 8] = b"YVFS0001";
        let mut cursor = 0usize;

        fn put(output: &mut [u8], cursor: &mut usize, bytes: &[u8]) -> Option<()> {
            let end = cursor.checked_add(bytes.len())?;
            output.get_mut(*cursor..end)?.copy_from_slice(bytes);
            *cursor = end;
            Some(())
        }

        put(output, &mut cursor, MAGIC)?;
        put(
            output,
            &mut cursor,
            &[self.next_folder_number, self.next_copy_number],
        )?;
        let entry_count = self.entries.iter().filter(|entry| entry.used).count() as u8;
        put(output, &mut cursor, &[entry_count])?;

        for (index, entry) in self.entries.iter().enumerate() {
            if !entry.used {
                continue;
            }
            put(
                output,
                &mut cursor,
                &[
                    index as u8,
                    entry.parent,
                    entry.trashed_parent,
                    if entry.kind == EntryKind::Directory {
                        0
                    } else {
                        1
                    },
                    entry.name_len,
                ],
            )?;
            put(output, &mut cursor, &entry.content_len.to_le_bytes())?;
            put(
                output,
                &mut cursor,
                &entry.name[..usize::from(entry.name_len)],
            )?;
            put(
                output,
                &mut cursor,
                &entry.content[..usize::from(entry.content_len)],
            )?;
        }
        Some(cursor)
    }

    /// Restore a filesystem snapshot only after validating every entry and parent.
    pub(super) fn deserialize(&mut self, input: &[u8]) -> bool {
        const MAGIC: &[u8; 8] = b"YVFS0001";
        if input.len() < 11 || &input[..8] != MAGIC || input[10] as usize > MAX_ENTRIES {
            return false;
        }

        let mut cursor = 8usize;
        let next_folder_number = input[cursor];
        let next_copy_number = input[cursor + 1];
        cursor += 2;
        let count = input[cursor] as usize;
        cursor += 1;
        let mut restored = [Entry::EMPTY; MAX_ENTRIES];

        for _ in 0..count {
            let Some(header) = input.get(cursor..cursor + 7) else {
                return false;
            };
            cursor += 7;
            let index = header[0] as usize;
            let parent = header[1];
            let trashed_parent = header[2];
            let kind = match header[3] {
                0 => EntryKind::Directory,
                1 => EntryKind::File,
                _ => return false,
            };
            let name_len = header[4] as usize;
            let content_len = u16::from_le_bytes([header[5], header[6]]) as usize;

            if index >= MAX_ENTRIES
                || restored[index].used
                || name_len == 0
                || name_len > NAME_CAPACITY
                || content_len > CONTENT_CAPACITY
                || (kind == EntryKind::Directory && content_len != 0)
            {
                return false;
            }

            let Some(name_data) = input.get(cursor..cursor + name_len) else {
                return false;
            };
            cursor += name_len;
            let Some(content_data) = input.get(cursor..cursor + content_len) else {
                return false;
            };
            cursor += content_len;

            let Ok(name) = core::str::from_utf8(name_data) else {
                return false;
            };
            if !valid_name(name)
                || (kind == EntryKind::File && core::str::from_utf8(content_data).is_err())
            {
                return false;
            }

            let (name_buffer, _) = name_bytes(name);
            let mut content = [0u8; CONTENT_CAPACITY];
            content[..content_len].copy_from_slice(content_data);
            restored[index] = Entry {
                used: true,
                parent,
                trashed_parent,
                kind,
                name: name_buffer,
                name_len: name_len as u8,
                content,
                content_len: content_len as u16,
            };
        }

        if cursor != input.len()
            || !restored[0].used
            || restored[0].kind != EntryKind::Directory
            || restored[0].parent != 0
        {
            return false;
        }

        for (index, entry) in restored.iter().enumerate() {
            if !entry.used || index == 0 {
                continue;
            }
            let parent = entry.parent as usize;
            if parent >= MAX_ENTRIES
                || !restored[parent].used
                || restored[parent].kind != EntryKind::Directory
                || parent == index
            {
                return false;
            }
            if entry.trashed_parent != 0 {
                let original = entry.trashed_parent as usize;
                if original >= MAX_ENTRIES
                    || !restored[original].used
                    || restored[original].kind != EntryKind::Directory
                {
                    return false;
                }
            }

            let mut ancestor = parent;
            let mut depth = 0usize;
            while ancestor != 0 {
                if depth >= MAX_ENTRIES {
                    return false;
                }
                let next = restored[ancestor].parent as usize;
                if next >= MAX_ENTRIES || !restored[next].used {
                    return false;
                }
                ancestor = next;
                depth += 1;
            }
        }

        self.entries = restored;
        self.next_folder_number = next_folder_number.max(1);
        self.next_copy_number = next_copy_number.max(1);
        true
    }

    pub(super) fn child_count(&self, parent: usize) -> usize {
        self.entries
            .iter()
            .enumerate()
            .skip(1)
            .filter(|(index, entry)| {
                entry.used
                    && usize::from(entry.parent) == parent
                    && !(parent == 0 && self.name(*index) == Some("copkutusu"))
            })
            .count()
    }

    pub(super) fn child_at(&self, parent: usize, ordinal: usize) -> Option<usize> {
        let mut seen = 0usize;
        for (index, entry) in self.entries.iter().enumerate().skip(1) {
            if entry.used
                && usize::from(entry.parent) == parent
                && !(parent == 0 && self.name(index) == Some("copkutusu"))
            {
                if seen == ordinal {
                    return Some(index);
                }
                seen += 1;
            }
        }
        None
    }

    pub(super) fn name(&self, index: usize) -> Option<&str> {
        let entry = self.entries.get(index)?;
        if !entry.used {
            return None;
        }
        core::str::from_utf8(&entry.name[..usize::from(entry.name_len)]).ok()
    }

    pub(super) fn kind(&self, index: usize) -> Option<EntryKind> {
        self.entries
            .get(index)
            .filter(|entry| entry.used)
            .map(|entry| entry.kind)
    }

    pub(super) fn content(&self, index: usize) -> Option<&str> {
        let entry = self.entries.get(index)?;
        if !entry.used || entry.kind != EntryKind::File {
            return None;
        }
        core::str::from_utf8(&entry.content[..usize::from(entry.content_len)]).ok()
    }

    pub(super) fn write_file(&mut self, index: usize, content: &str) -> bool {
        if content.len() > CONTENT_CAPACITY
            || self
                .entries
                .get(index)
                .is_none_or(|entry| !entry.used || entry.kind != EntryKind::File)
        {
            return false;
        }
        let entry = &mut self.entries[index];
        entry.content.fill(0);
        entry.content[..content.len()].copy_from_slice(content.as_bytes());
        entry.content_len = content.len() as u16;
        true
    }

    pub(super) fn create_directory(&mut self, parent: usize, name: &str) -> Option<usize> {
        self.create_entry(parent, name, EntryKind::Directory, "")
    }

    pub(super) fn create_file(
        &mut self,
        parent: usize,
        name: &str,
        content: &str,
    ) -> Option<usize> {
        self.create_entry(parent, name, EntryKind::File, content)
    }

    fn create_entry(
        &mut self,
        parent: usize,
        name: &str,
        kind: EntryKind,
        content: &str,
    ) -> Option<usize> {
        if !self.is_directory(parent)
            || !valid_name(name)
            || content.len() > CONTENT_CAPACITY
            || self.find_child(parent, name).is_some()
        {
            return None;
        }

        let index = self.entries.iter().position(|entry| !entry.used)?;
        let (name_bytes, name_len) = name_bytes(name);
        let mut data = [0; CONTENT_CAPACITY];
        data[..content.len()].copy_from_slice(content.as_bytes());
        self.entries[index] = Entry {
            used: true,
            parent: parent as u8,
            trashed_parent: 0,
            kind,
            name: name_bytes,
            name_len,
            content: data,
            content_len: content.len() as u16,
        };
        Some(index)
    }

    pub(super) fn create_numbered_folder(&mut self, parent: usize) -> Option<usize> {
        let number = self.next_folder_number;
        self.next_folder_number = self.next_folder_number.saturating_add(1);
        let mut name = [0u8; NAME_CAPACITY];
        let prefix = b"Yeni Klasor ";
        name[..prefix.len()].copy_from_slice(prefix);
        let (digits, digit_count) = decimal(number);
        name[prefix.len()..prefix.len() + digit_count].copy_from_slice(&digits[..digit_count]);
        let length = prefix.len() + digit_count;
        let name = core::str::from_utf8(&name[..length]).ok()?;
        self.create_directory(parent, name)
    }

    pub(super) fn create_numbered_file(&mut self, parent: usize) -> Option<usize> {
        let number = self.next_folder_number;
        self.next_folder_number = self.next_folder_number.saturating_add(1);
        let mut name = [0u8; NAME_CAPACITY];
        let prefix = b"Yeni Dosya ";
        name[..prefix.len()].copy_from_slice(prefix);
        let (digits, digit_count) = decimal(number);
        let start = prefix.len();
        name[start..start + digit_count].copy_from_slice(&digits[..digit_count]);
        let extension_start = start + digit_count;
        let extension = b".txt";
        name[extension_start..extension_start + extension.len()].copy_from_slice(extension);
        let length = extension_start + extension.len();
        let name = core::str::from_utf8(&name[..length]).ok()?;
        self.create_file(parent, name, "Yeni dosya.")
    }

    pub(super) fn parent(&self, index: usize) -> Option<usize> {
        if index == 0 || index >= MAX_ENTRIES || !self.entries[index].used {
            return None;
        }
        Some(usize::from(self.entries[index].parent))
    }

    pub(super) fn rename(&mut self, index: usize, name: &str) -> bool {
        if index == 0 || index >= MAX_ENTRIES || !self.entries[index].used || !valid_name(name) {
            return false;
        }
        let parent = usize::from(self.entries[index].parent);
        if self.find_child_except(parent, name, index).is_some() {
            return false;
        }
        let (bytes, length) = name_bytes(name);
        self.entries[index].name = bytes;
        self.entries[index].name_len = length;
        true
    }

    /// Move an entry into the dedicated trash directory without destroying it.
    /// The original parent is retained so restoration returns it to its location.
    pub(super) fn move_to_trash(&mut self, index: usize, trash: usize) -> bool {
        if index == 0
            || index == trash
            || index >= MAX_ENTRIES
            || !self.entries[index].used
            || !self.is_directory(trash)
            || self.parent(index) == Some(trash)
        {
            return false;
        }

        // Do not move a directory that contains the trash directory; that
        // would create a parent cycle and make path traversal unsafe.
        let mut ancestor = Some(trash);
        while let Some(current) = ancestor {
            if current == index {
                return false;
            }
            ancestor = self.parent(current);
        }

        let parent = usize::from(self.entries[index].parent);
        let Some(name) = self.name(index) else {
            return false;
        };
        if self.find_child(trash, name).is_some() {
            return false;
        }

        self.entries[index].trashed_parent = parent as u8;
        self.entries[index].parent = trash as u8;
        true
    }

    /// Restore a trashed entry to its original parent when that location remains valid.
    pub(super) fn restore_from_trash(&mut self, index: usize, trash: usize) -> bool {
        if index == 0
            || index >= MAX_ENTRIES
            || !self.entries[index].used
            || usize::from(self.entries[index].parent) != trash
        {
            return false;
        }

        let parent = usize::from(self.entries[index].trashed_parent);
        if !self.is_directory(parent) {
            return false;
        }
        let Some(name) = self.name(index) else {
            return false;
        };
        if self.find_child_except(parent, name, index).is_some() {
            return false;
        }

        self.entries[index].parent = parent as u8;
        self.entries[index].trashed_parent = 0;
        true
    }

    /// Permanently remove every direct trash child and its descendants.
    pub(super) fn empty_trash(&mut self, trash: usize) -> usize {
        if !self.is_directory(trash) {
            return 0;
        }
        let mut removed = 0usize;
        while let Some(entry) = self.child_at(trash, 0) {
            if self.delete(entry) {
                removed = removed.saturating_add(1);
            } else {
                break;
            }
        }
        removed
    }

    pub(super) fn delete(&mut self, index: usize) -> bool {
        if index == 0 || index >= MAX_ENTRIES || !self.entries[index].used {
            return false;
        }
        if self.entries[index].parent == 0 && self.name(index) == Some("copkutusu") {
            return false;
        }
        for child in 1..MAX_ENTRIES {
            if self.entries[child].used && usize::from(self.entries[child].parent) == index {
                let _ = self.delete(child);
            }
        }
        self.entries[index] = Entry::EMPTY;
        true
    }

    pub(super) fn copy_entry(&mut self, index: usize) -> Option<usize> {
        if index == 0 || index >= MAX_ENTRIES || !self.entries[index].used {
            return None;
        }

        let source = self.entries[index];
        let number = self.next_copy_number;
        self.next_copy_number = self.next_copy_number.saturating_add(1);
        let (digits, digit_count) = decimal(number);
        let prefix = b"Kopya ";
        let mut name_bytes = [0; NAME_CAPACITY];
        name_bytes[..prefix.len()].copy_from_slice(prefix);
        name_bytes[prefix.len()..prefix.len() + digit_count]
            .copy_from_slice(&digits[..digit_count]);
        let name_len = prefix.len() + digit_count;
        let name = core::str::from_utf8(&name_bytes[..name_len]).ok()?;

        self.copy_entry_named(index, usize::from(source.parent), name)
    }

    fn copy_entry_named(
        &mut self,
        source_index: usize,
        destination_parent: usize,
        destination_name: &str,
    ) -> Option<usize> {
        let source = *self.entries.get(source_index)?;
        if !source.used {
            return None;
        }

        let content = if source.kind == EntryKind::File {
            core::str::from_utf8(&source.content[..usize::from(source.content_len)]).ok()?
        } else {
            ""
        };
        let copy_index =
            self.create_entry(destination_parent, destination_name, source.kind, content)?;

        if source.kind == EntryKind::Directory {
            let mut ordinal = 0usize;
            while let Some(child_index) = self.child_at(source_index, ordinal) {
                let child = self.entries[child_index];
                let child_name =
                    core::str::from_utf8(&child.name[..usize::from(child.name_len)]).ok()?;

                if self
                    .copy_entry_named(child_index, copy_index, child_name)
                    .is_none()
                {
                    let _ = self.delete(copy_index);
                    return None;
                }
                ordinal += 1;
            }
        }

        Some(copy_index)
    }

    pub(super) fn is_directory(&self, index: usize) -> bool {
        self.entries
            .get(index)
            .is_some_and(|entry| entry.used && entry.kind == EntryKind::Directory)
    }

    pub(super) fn find_child(&self, parent: usize, name: &str) -> Option<usize> {
        self.entries
            .iter()
            .enumerate()
            .skip(1)
            .find_map(|(index, entry)| {
                (entry.used
                    && usize::from(entry.parent) == parent
                    && self.name(index) == Some(name))
                .then_some(index)
            })
    }

    fn find_child_except(&self, parent: usize, name: &str, except: usize) -> Option<usize> {
        self.entries
            .iter()
            .enumerate()
            .skip(1)
            .find_map(|(index, entry)| {
                (index != except
                    && entry.used
                    && usize::from(entry.parent) == parent
                    && self.name(index) == Some(name))
                .then_some(index)
            })
    }
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= NAME_CAPACITY
        && !name.contains('/')
        && !name.contains('\\')
        && !name.chars().any(char::is_control)
}

fn name_bytes(name: &str) -> ([u8; NAME_CAPACITY], u8) {
    let mut bytes = [0; NAME_CAPACITY];
    bytes[..name.len()].copy_from_slice(name.as_bytes());
    (bytes, name.len() as u8)
}

fn decimal(value: u8) -> ([u8; 3], usize) {
    if value >= 100 {
        (
            [
                b'0' + value / 100,
                b'0' + (value / 10) % 10,
                b'0' + value % 10,
            ],
            3,
        )
    } else if value >= 10 {
        ([b'0' + value / 10, b'0' + value % 10, 0], 2)
    } else {
        ([b'0' + value, 0, 0], 1)
    }
}
