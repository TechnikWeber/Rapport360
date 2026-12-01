//! Robust ADIF reader and writer (ADI format).
//!
//! Real-world ADIF files are frequently not specification compliant. They contain
//! UTF-8 or Windows-1252 text although ADI is defined as ASCII, they count data
//! lengths in bytes *or* in characters, omit the final `<EOR>`, start the header
//! with a tag, repeat fields or put free text between fields.
//!
//! [`read_adi`] accepts all of that, never panics on any input and reports every
//! deviation as a [`Warning`], so an import dialog can show what happened instead
//! of silently losing or corrupting data. [`write_adi`] produces files that other
//! programs can read, with a choice of character handling (see [`Charset`]).

mod reader;
mod writer;

pub use reader::read_adi;
pub use writer::{Charset, WriteOptions, transliterate, write_adi};

/// The ADIF version this crate writes.
pub const ADIF_VERSION: &str = "3.1.8";

/// One ADIF field: canonical upper-case name, raw value and optional type indicator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub value: String,
    pub type_indicator: Option<char>,
}

impl Field {
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into().to_ascii_uppercase(),
            value: value.into(),
            type_indicator: None,
        }
    }
}

/// One QSO record (or the header): an ordered list of fields.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Record {
    pub fields: Vec<Field>,
}

impl Record {
    pub fn new() -> Self {
        Self::default()
    }

    /// Value of a field (case-insensitive name), `None` if absent.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|f| f.name.eq_ignore_ascii_case(name))
            .map(|f| f.value.as_str())
    }

    /// Value of a field, treating empty or whitespace-only values as absent.
    pub fn get_nonempty(&self, name: &str) -> Option<&str> {
        self.get(name).map(str::trim).filter(|v| !v.is_empty())
    }

    /// Sets a field, replacing an existing one with the same name.
    pub fn set(&mut self, name: &str, value: impl Into<String>) {
        let value = value.into();
        match self
            .fields
            .iter_mut()
            .find(|f| f.name.eq_ignore_ascii_case(name))
        {
            Some(f) => f.value = value,
            None => self.fields.push(Field::new(name, value)),
        }
    }

    /// Removes a field and returns its value.
    pub fn remove(&mut self, name: &str) -> Option<String> {
        let idx = self
            .fields
            .iter()
            .position(|f| f.name.eq_ignore_ascii_case(name))?;
        Some(self.fields.remove(idx).value)
    }

    pub fn len(&self) -> usize {
        self.fields.len()
    }

    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }
}

/// The optional file header: free text before the first tag plus header fields.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Header {
    pub preamble: String,
    pub fields: Record,
}

/// Character encoding detected while reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceEncoding {
    Utf8,
    /// The file was not valid UTF-8 and was decoded as Windows-1252 (a superset of Latin-1).
    Windows1252,
}

/// What kind of irregularity the reader found and repaired.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarningKind {
    /// The file was not UTF-8; decoded as Windows-1252.
    NotUtf8,
    /// A data length counted UTF-8 bytes instead of characters; value recovered.
    ByteLength,
    /// A data length pointed beyond the end of the file; value truncated.
    LengthOverflow,
    /// A tag could not be parsed and was skipped.
    MalformedTag,
    /// A tag without data length that is neither `<EOH>` nor `<EOR>`; skipped.
    UnknownTag,
    /// A field appeared twice in one record; the first non-empty value was kept.
    DuplicateField,
    /// The last record had no `<EOR>`; it was kept anyway.
    MissingEor,
    /// An `<EOR>` without any field before it; ignored.
    EmptyRecord,
    /// A second `<EOH>` after records had started; ignored.
    UnexpectedEoh,
}

/// A repaired irregularity, with the record it belongs to (0-based) and the
/// character offset in the decoded text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    pub kind: WarningKind,
    pub record: Option<usize>,
    pub offset: usize,
    pub detail: String,
}

/// Result of reading an ADI file. Reading never fails: problems become warnings.
#[derive(Debug, Clone)]
pub struct AdifFile {
    pub header: Option<Header>,
    pub records: Vec<Record>,
    pub warnings: Vec<Warning>,
    pub encoding: SourceEncoding,
}
