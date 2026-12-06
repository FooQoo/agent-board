//! A `multipart/form-data` body for the commands that call the board's own routes.

use crate::error::CliError;

/// A `multipart/form-data` body.
pub(super) struct Multipart {
    boundary: String,
    body: Vec<u8>,
}

impl Multipart {
    pub(super) fn new() -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        Self {
            boundary: format!("agboard-cli-{}-{nanos:x}", std::process::id()),
            body: Vec::new(),
        }
    }

    pub(super) fn content_type(&self) -> String {
        format!("multipart/form-data; boundary={}", self.boundary)
    }

    fn head(&mut self, disposition: &str) {
        self.body
            .extend_from_slice(format!("--{}\r\n{disposition}\r\n", self.boundary).as_bytes());
    }

    pub(super) fn text(&mut self, name: &str, value: &str) {
        self.head(&format!(
            "Content-Disposition: form-data; name=\"{name}\"\r\n"
        ));
        self.body.extend_from_slice(value.as_bytes());
        self.body.extend_from_slice(b"\r\n");
    }

    pub(super) fn file(
        &mut self,
        name: &str,
        file_name: &str,
        bytes: &[u8],
    ) -> Result<(), CliError> {
        // The name goes into a header; a quote or a line break would end it early.
        if file_name.contains(['\r', '\n', '"', '\\']) {
            return Err(CliError::InvalidValue {
                field: "image".into(),
                reason: format!("The image name {file_name:?} cannot be sent to the board."),
            });
        }
        self.head(&format!(
            "Content-Disposition: form-data; name=\"{name}\"; filename=\"{file_name}\"\r\nContent-Type: application/octet-stream\r\n"
        ));
        self.body.extend_from_slice(bytes);
        self.body.extend_from_slice(b"\r\n");
        Ok(())
    }

    pub(super) fn finish(mut self) -> Vec<u8> {
        self.body
            .extend_from_slice(format!("--{}--\r\n", self.boundary).as_bytes());
        self.body
    }
}
