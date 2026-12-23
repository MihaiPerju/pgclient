use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::{Core, Keychain, SavedQueries, ServerBook, login_path};

/// The desktop app's identifier; its config folder holds servers added in the app, which every shell must read.
pub const APP_ID: &str = "md.lucidtech.pgclient";

/// What a shell (the desktop window or the browser server) drives: the database core, the servers and the saved queries.
pub struct Workspace {
    pub core: Core,
    pub servers: ServerBook,
    pub queries: SavedQueries,
}

/// Like kubectl's KUBECONFIG: a variable can point somewhere else, and otherwise the usual place under the home folder is used.
fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(Into::into)
}

impl Workspace {
    /// The user's real servers, queries and Keychain. `saved` is the desktop app's own servers file.
    pub fn for_user(home: &Path, saved: PathBuf) -> Self {
        let tools_home = home.display().to_string();
        Self {
            // Opened from the Dock, the app is not given a terminal's PATH, and kubectl is on that one.
            core: Core::with_tunnel_path_resolver(move || {
                let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
                login_path::resolve(
                    &shell,
                    &std::env::var("PATH").unwrap_or_default(),
                    &tools_home,
                )
            }),
            servers: ServerBook::new(saved, Arc::new(Keychain))
                .with_file(
                    env_path("PGCLIENT_CONFIG")
                        .unwrap_or_else(|| home.join(".pgclient").join("servers.json")),
                )
                .with_passfile(env_path("PGPASSFILE").unwrap_or_else(|| home.join(".pgpass"))),
            queries: SavedQueries::new(
                env_path("PGCLIENT_QUERIES")
                    .unwrap_or_else(|| home.join(".pgclient").join("queries.json")),
            ),
        }
    }
}
