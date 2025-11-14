use serde::{Serialize, Deserialize};
use std::{path::{Path, PathBuf}};
use std::hash::{DefaultHasher, Hash, Hasher};

use super::*;
use super::copy_file_builder::copy_file;

// Builder for integration tests to add in includes for testing.
#[derive(Serialize, Deserialize, Hash)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "camelCase")]
pub struct CopyFileTestBuilder {
    pub destination_folder : String,
    pub include_extension : String
}

impl BuildFile for CopyFileTestBuilder {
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
        let mut source_folder_path = context.source_file_path.clone();
        source_folder_path.pop();

        let copy_result = copy_file(context.clone());
        if copy_result.is_ok() {
            // add in includes to the output
            if !self.include_extension.is_empty() {
                let includes : Vec<PathBuf> = std::fs::read_dir(source_folder_path).unwrap().filter_map(|e| {
                    e.ok().and_then(|d| {
                        let p = d.path();
                        if p.is_file() && p.extension().map(|ext| ext == self.include_extension.as_str()).unwrap_or(false) {
                            return Some(p);
                        }
                        None
                    })
                }).collect();
                return Ok(BuildFileOutput::new_with_includes(context, includes));
            }
        }    
        copy_result
    }
}
