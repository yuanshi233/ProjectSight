//! Preview scanner entrypoint. This interface is completed by the MVP implementation.

use crate::{ScanError, ScanOptions, ScanReport};
use std::path::Path;

pub fn scan_directory(_root: &Path, _options: &ScanOptions) -> Result<ScanReport, ScanError> {
    Err(ScanError::new("not_implemented", "<root>", "MVP scanner is not wired yet"))
}
