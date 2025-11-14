use serde::{Serialize, Deserialize};
use std::path::{Path, PathBuf};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::fs;
use std::fs::File;
use std::io::{Read, Write};
use walkdir;

use super::*;

#[derive(Serialize, Deserialize, Hash)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "camelCase")]
pub struct ZipFolderBuilder {
    destination_folder : String,
    destination_extension : String
}

fn get_parent_folder_name(file_path : &Path) -> Option<String> {
    let mut path_buf = file_path.to_path_buf();
    path_buf.pop();
    path_buf.iter().rev().take(1).next().map(|folder_name| folder_name.to_os_string().to_string_lossy().to_string())
}

impl BuildFile for ZipFolderBuilder {
    fn get_builder_hash(&self, _ : &BuilderParams) -> u64 {
        let mut s = DefaultHasher::new();
        self.hash(&mut s);
        s.finish()
    }

    fn get_destination_folder_name(&self) -> &str {
        return self.destination_folder.as_str();
    }

    fn will_bundle_files(&self) -> bool {
        true
    }

    fn make_destination_file_path(&self, destination_root_folder_path: &Path, source_file_path: &Path) -> PathBuf {
        let mut destination_file_path = destination_root_folder_path.to_path_buf();
        destination_file_path.push(&self.destination_folder);
        if let Some(folder_name) = get_parent_folder_name(source_file_path) {
            destination_file_path.push(&folder_name);
        }
        else {
            log::error!("Failed to extract parent folder name from '{}'", source_file_path.display());
            destination_file_path.push("error_no_parent_folder");
        }
        destination_file_path.set_extension(&self.destination_extension);
        destination_file_path
    }

    fn build_file(&self, _: &BuilderParams, context : BuildFileContext) -> anyhow::Result<BuildFileOutput> {
        let zip_file = fs::OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(context.destination_file_path.as_path())?;

        let mut zip = zip::ZipWriter::new(zip_file);

        let options = zip::write::SimpleFileOptions::default();
        let mut buffer = Vec::new();

        let mut source_folder_path = context.source_file_path.clone();
        source_folder_path.pop();

        let mut bunded_files = vec!();

        for entry in walkdir::WalkDir::new(source_folder_path.as_path()).into_iter().filter_map(|e| e.ok()) {
            let path = entry.path();
            let name = path.strip_prefix(source_folder_path.as_path()).unwrap();
            if let Some(path_as_string) = name.to_str().map(str::to_owned) {
                if path.is_file() {
                    log::debug!("Adding file {path:?} as {name:?} to zip.");
                    zip.start_file(path_as_string, options)?;
                    let mut f = File::open(path)?;
                    f.read_to_end(&mut buffer)?;
                    zip.write_all(&buffer)?;
                    buffer.clear();
                    bunded_files.push(path.to_path_buf());
                } else if !name.as_os_str().is_empty() {
                    // Only if not root! Avoids path spec / warning
                    // and mapname conversion failed error on unzip
                    log::debug!("Adding dir {path_as_string:?} as {name:?} to zip.");
                    zip.add_directory(path_as_string, options)?;
                }                        
            }
            else {
                log::error!("Zip folder DirEntry path not converable to string '{}'", path.display());
            }
        }

        let mut output = BuildFileOutput::new(context);
        output.bunded_files = bunded_files;
        Ok(output)
    }
}

#[test]
fn test_get_parent_folder_name() {
    assert_eq!(get_parent_folder_name(&Path::new("a/b/c/foo.bar")), Some("c".to_string()));
    assert_eq!(get_parent_folder_name(&Path::new("c/foo.bar")), Some("c".to_string()));
    assert_eq!(get_parent_folder_name(&Path::new("foo.bar")), None);
}
