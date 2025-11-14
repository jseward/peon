pub mod copy_file_builder;
pub mod copy_json_file_builder;
pub mod convert_texture_builder;
pub mod run_tool_builder;
pub mod compile_shader_builder;
pub mod copy_file_test_builder;
pub mod zip_folder_builder;

use enum_dispatch::enum_dispatch;
use serde::{Serialize, Deserialize};
use copy_file_builder::CopyFileBuilder;
use copy_json_file_builder::CopyJsonFileBuilder;
use convert_texture_builder::ConvertTextureBuilder;
use run_tool_builder::RunToolBuilder;
use compile_shader_builder::CompileShaderBuilder;
use copy_file_test_builder::CopyFileTestBuilder;
use zip_folder_builder::ZipFolderBuilder;
use std::path::{Path, PathBuf};

pub type BuilderHash = u64;

#[derive(Clone, Debug)]
pub struct BuildFileContext {
    pub source_file_path : PathBuf,
    pub destination_file_path : PathBuf,
    pub builder_hash : BuilderHash,
}

impl BuildFileContext {
    pub fn new(source_file_path: &Path, destination_file_path: &Path, builder_hash: BuilderHash) -> BuildFileContext {
        BuildFileContext {
            source_file_path : source_file_path.to_path_buf(),
            destination_file_path : destination_file_path.to_path_buf(),
            builder_hash,
        }
    }
}

#[derive(Debug)]
pub struct BuildFileOutput {
    pub context : BuildFileContext,
    pub includes : Vec<PathBuf>,
    pub bunded_files : Vec<PathBuf>
}

impl BuildFileOutput {
    pub fn new(context : BuildFileContext) -> BuildFileOutput {
        BuildFileOutput{
            context,
            includes : vec!(),
            bunded_files : vec!()
        }
    }

    pub fn new_with_includes(context : BuildFileContext, includes : Vec<PathBuf>) -> BuildFileOutput {
        BuildFileOutput{
            context,
            includes,
            bunded_files : vec!()
        }
    }
}

#[enum_dispatch]
pub trait BuildFile {
    fn get_builder_hash(&self, builder_params: &BuilderParams) -> BuilderHash;
    fn get_destination_folder_name(&self) -> &str;
    fn make_destination_file_path(&self, destination_root_folder_path: &Path, source_file_path: &Path) -> PathBuf;
    fn will_bundle_files(&self) -> bool;
    fn build_file(&self, params: &BuilderParams, context : BuildFileContext) -> anyhow::Result<BuildFileOutput>;
}

pub fn make_destination_file_path_for_file(destination_root_folder_path: &std::path::Path, destination_file_folder: &str, destination_extension: Option<&str>, source_file_path: &std::path::Path) -> std::path::PathBuf {
    let mut destination_file_path = PathBuf::new();
    destination_file_path.push(destination_root_folder_path);
    destination_file_path.push(destination_file_folder);
    destination_file_path.push(source_file_path.file_name().unwrap());
    if let Some(destination_extension) = destination_extension {
        destination_file_path.set_extension(destination_extension);
    }
    destination_file_path
}

#[enum_dispatch(BuildFile)]
#[derive(Serialize, Deserialize, Hash)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "camelCase")]
#[serde(tag = "type")]
pub enum Builder {
    CopyFile(CopyFileBuilder),
    CopyJsonFile(CopyJsonFileBuilder),
    ConvertTexture(ConvertTextureBuilder),
    CompileShader(CompileShaderBuilder),
    RunTool(RunToolBuilder),
    CopyFileTest(CopyFileTestBuilder),
    ZipFolder(ZipFolderBuilder)
}

pub struct BuilderParams {
    pub tool_folder_path : Option<PathBuf>,
    pub json_schema_folder_path : Option<PathBuf>
}
