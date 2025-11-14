use anyhow::Context;
use serde::{Serialize, Deserialize};
use std::{fs, path::{Path, PathBuf}};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::thread;

use super::*;

#[derive(Serialize, Deserialize, Hash)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "camelCase")]
pub struct CopyFileBuilder {
    destination_folder : String
}

pub fn copy_file(context : BuildFileContext) -> anyhow::Result<BuildFileOutput> {
    let num_bytes = fs::copy(context.source_file_path.as_path(), context.destination_file_path.as_path()).with_context(|| format!("Failed to copy '{}' -> '{}'", context.source_file_path.display(), context.destination_file_path.display()))?;
    log::debug!("{:?} Copied {} bytes from '{}' to '{}'", thread::current().id(), num_bytes, context.source_file_path.display(), context.destination_file_path.display());
    Ok(BuildFileOutput::new(context))
}

impl BuildFile for CopyFileBuilder {
    fn get_builder_hash(&self, _ : &BuilderParams) -> u64 {
        let mut s = DefaultHasher::new();
        self.hash(&mut s);
        s.finish()
    }

    fn get_destination_folder_name(&self) -> &str {
        return self.destination_folder.as_str();
    }

    fn make_destination_file_path(&self, destination_root_folder_path: &Path, source_file_path: &Path) -> PathBuf {
        super::make_destination_file_path_for_file(destination_root_folder_path, &self.destination_folder, None, source_file_path)
    }

    fn will_bundle_files(&self) -> bool {
        false
    }

    fn build_file(&self, _: &BuilderParams, context : BuildFileContext) -> anyhow::Result<BuildFileOutput> {
        copy_file(context)
    }
}
