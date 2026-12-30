//! Native Shell bridge. The UI lives entirely in the TSX application.
mod files;
mod migrate;
mod platform;
mod session;
mod settings;

use nsh_core::prelude::*;

/// SQLite, images, and portable settings for the Fragmenta desktop application.
#[module]
pub struct Fragmenta;

#[module]
impl Fragmenta {
    /// Dispatch a JSON request synchronously, returning a JSON value or throwing an error.
    pub fn request(route: String, body: String) -> Result<String, String> {
        session::request(&route, &body)
    }
}

#[native_module("fragmenta-native")]
fn native(registry: &mut Registry) {
    registry.module::<Fragmenta>();
}
