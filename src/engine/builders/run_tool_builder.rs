use serde::{Serialize, Deserialize};
use std::path::{Path, PathBuf};
use std::hash::{DefaultHasher, Hash, Hasher};
use bstr::ByteSlice;
use thiserror::Error;

use super::*;

#[derive(Serialize, Deserialize, Hash)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "camelCase")]
pub struct RunToolBuilder {
    destination_folder : String,
    destination_extension : String,
    tool_name : String,
    tool_arguments: Vec<String>
}

#[derive(Debug, Error)]
pub enum RunToolError {    
    FolderPathNotProvided,
    ExeNotFound(String),
    FailedToStart,
    BadExitStatus
}

impl std::fmt::Display for RunToolError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RunToolError::FolderPathNotProvided => write!(f, "ToolFolderPathNotProvided. use --tool-folder-path"),
            RunToolError::ExeNotFound(p) => write!(f, "ToolExeNotFound '{}'", p),
            RunToolError::FailedToStart => write!(f, "ToolFailedToStart"),
            RunToolError::BadExitStatus => write!(f, "ToolBadExitStatus"),
        }
    }
}

pub fn run_tool(tool_folder_path : &Option<PathBuf>, exe_name : &str, exe_args: &[&str]) -> Result<(), RunToolError> {
    if tool_folder_path.is_none() {
        return Err(RunToolError::FolderPathNotProvided);
    }

    let mut exe_path = tool_folder_path.as_ref().unwrap().clone();
    exe_path.push(exe_name);
    if !exe_path.is_file() {
        return Err(RunToolError::ExeNotFound(exe_path.display().to_string()));
    }

    log::debug!("Running '{} {}'", exe_path.display(), exe_args.join(" "));
    match std::process::Command::new(exe_path.as_path()).args(exe_args).output() {
        Err(e) => {
            log::error!("Failed to run '{} {}' : {:?}", exe_path.display(), exe_args.join(" "), e);
            return Err(RunToolError::FailedToStart);
        },
        Ok(output) => {
            if !output.stdout.is_empty() {
                log::trace!("{}", output.stdout.to_str_lossy());
            }

            if !output.stderr.is_empty() {
                log::error!("{}", output.stderr.to_str_lossy());
            }

            if !output.status.success() {
                log::error!("'{} {}' returned {}", exe_path.display(), exe_args.join(" "), output.status);
                return Err(RunToolError::BadExitStatus);
            }
        }
    }
    Ok(())
}


impl BuildFile for RunToolBuilder {
    fn get_builder_hash(&self, params : &BuilderParams) -> u64 {
        let mut s = DefaultHasher::new();
        self.hash(&mut s);
        params.tool_folder_path.hash(&mut s);
        s.finish()
    }

    fn get_destination_folder_name(&self) -> &str {
        return self.destination_folder.as_str();
    }

    fn make_destination_file_path(&self, destination_root_folder_path: &Path, source_file_path: &Path) -> PathBuf {
        super::make_destination_file_path_for_file(destination_root_folder_path, &self.destination_folder, Some(self.destination_extension.as_str()), source_file_path)
    }

    fn will_bundle_files(&self) -> bool {
        false
    }

    fn build_file(&self, params: &BuilderParams, context : BuildFileContext) -> anyhow::Result<BuildFileOutput> {
        let mut exe_args = Vec::<String>::new();
        for arg in &self.tool_arguments {
            exe_args.push(match arg.as_str() {
                "{source_file}" => context.source_file_path.as_os_str().to_string_lossy().to_string(),
                "{destination_file}" => context.destination_file_path.as_os_str().to_string_lossy().to_string(),
                "{destination_folder}" => context.destination_file_path.parent().unwrap().as_os_str().to_string_lossy().to_string(),
                _ => arg.to_string()
            });
        }

        // probably a better way of doing this by making run_tool() generic ...
        let exe_args_as_str : Vec<&str> = exe_args.iter().map(|s| s.as_str()).collect();

        run_tool(&params.tool_folder_path, self.tool_name.as_str(), &exe_args_as_str)?;

        Ok(BuildFileOutput::new(context))
    }
}
