use std::fs;
use std::path::PathBuf;

use anyhow::{Context as _, bail};
use capsule_authoring::writing::table_text;
use capsule_content::definition::common::DefinitionId;
use clap::Args;
use tracing::info;

use super::ContentOptions;
use crate::settings::PlayerSettings;

/// Write the definitions in use as files, as a base for mods.
#[derive(Debug, Clone, Args)]
pub struct ExportCommand {
    /// Folder to write in.
    #[arg(long, env = "CAPSULE_EXPORT_OUTPUT", value_name = "FOLDER")]
    pub output: PathBuf,
    /// Kinds to write, such as `borgs`, or every kind.
    #[arg(long, env = "CAPSULE_EXPORT_KINDS", value_delimiter = ',')]
    pub kind: Vec<String>,
    /// Definitions to write, such as `pl0000`, or all of them.
    #[arg(long, env = "CAPSULE_EXPORT_IDS", value_delimiter = ',')]
    pub id: Vec<DefinitionId>,
    /// Replace the files that exist.
    #[arg(long, env = "CAPSULE_EXPORT_OVERWRITE")]
    pub overwrite: bool,
}

impl ExportCommand {
    /// Writes the files.
    ///
    /// # Errors
    /// Fails when the content cannot be loaded, nothing matches, or a file exists or cannot be written.
    pub fn run(&self, content: &ContentOptions) -> anyhow::Result<()> {
        let settings = PlayerSettings::read(&content.user_folder()?.settings())?;
        let library = content.library(&settings)?;
        let mut count = 0;
        for (key, definition) in library.tables.definitions() {
            let kind = key.kind.folder();
            let is_wanted = (self.kind.is_empty() || self.kind.iter().any(|wanted| wanted == kind))
                && (self.id.is_empty() || self.id.contains(&key.id));
            if !is_wanted {
                continue;
            }
            let folder = self.output.join(kind);
            let path = folder.join(format!("{}.toml", key.id));
            if path.exists() && !self.overwrite {
                bail!(
                    "`{}` already exists: use `--overwrite` to replace it",
                    path.display()
                );
            }
            let text = table_text("", &definition.table)?;
            fs::create_dir_all(&folder)
                .and_then(|()| fs::write(&path, text))
                .with_context(|| format!("cannot write `{}`", path.display()))?;
            count += 1;
        }
        if count == 0 {
            bail!("no definition matches");
        }
        info!(count, folder = %self.output.display(), "definitions written");
        Ok(())
    }
}
