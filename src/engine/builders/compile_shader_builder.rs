use anyhow::Context;
use serde::{Serialize, Deserialize};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::fs::File;
use thiserror::Error;
use regex::Regex;

use super::*;

#[derive(Debug, Error)]
pub enum CompileShaderError {
    NoFilenamePostfixMatch,
    IncludeFolderPathDoesNotExist,
    IncludeFileDoesNotExist,
    IncludeFileReadFailed,
}

impl std::fmt::Display for CompileShaderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self)
    }
}

#[derive(Serialize, Deserialize, Hash)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "camelCase")]
pub struct ShaderType {
    postfixes : Vec<String>,
    profile : String
}

impl ShaderType {
    fn has_postfix(&self, path : &Path) -> bool {
        if let Some(name) = path.file_stem() {
            for postfix in self.postfixes.iter() {
                if name.to_string_lossy().ends_with(postfix) {
                    return true;
                }
            }
        }
        false
    }
}

#[derive(Serialize, Deserialize, Hash)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "camelCase")]
pub struct CompileShaderBuilder {
    destination_folder : String,
    destination_extension : String,
    fxc_exe_name : String,
    vertex_shader : ShaderType,
    pixel_shader : ShaderType,
    compute_shader : ShaderType,
    enable_strict_mode : bool,
    enable_warnings_as_errors : bool,
    enable_debugging_information : bool,
    enable_optimizations : bool
}

impl BuildFile for CompileShaderBuilder {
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
        let profile = self.resolve_shader_profile(context.source_file_path.as_path())?;
        let mut include_path = context.source_file_path.to_path_buf();
        include_path.pop(); // remove filename
        include_path.push("..");
        
        let abs_include_path = dunce::canonicalize(&include_path).with_context(|| format!("Failed to resolve include path : {}", include_path.display()))?;

        let include_path_arg = format!("{}", abs_include_path.as_os_str().to_string_lossy()); 
        let source_path_arg = format!("{}", context.source_file_path.as_os_str().to_string_lossy());
        let destination_path_arg = format!("{}", context.destination_file_path.as_os_str().to_string_lossy());

        let mut exe_args = vec!("/nologo", "/T", profile, "/Fo", destination_path_arg.as_str(), "/I", include_path_arg.as_str());
        if self.enable_strict_mode {
            exe_args.push("/Ges");
        }   
        if self.enable_debugging_information {
            exe_args.push("/Zi");
        }   
        if self.enable_warnings_as_errors {
            exe_args.push("/WX");
        }   
        if !self.enable_optimizations {
            exe_args.push("/Od");
        }
        exe_args.push(source_path_arg.as_str());

        run_tool_builder::run_tool(&params.tool_folder_path, self.fxc_exe_name.as_str(), &exe_args)?;

        let includes = parse_includes(context.source_file_path.as_path())?;
        log::debug!("Found includes : {:?}", includes);

        Ok(BuildFileOutput::new_with_includes(context, includes))
    }    
}

impl CompileShaderBuilder {
    fn resolve_shader_profile(&self, path : &Path) -> Result<&str, CompileShaderError> {
        if self.vertex_shader.has_postfix(path) {
            return Ok(self.vertex_shader.profile.as_str());
        }
        else if self.pixel_shader.has_postfix(path) {
            return Ok(self.pixel_shader.profile.as_str());
        }        
        else if self.compute_shader.has_postfix(path) {
            return Ok(self.compute_shader.profile.as_str());
        }
        Err(CompileShaderError::NoFilenamePostfixMatch)
    }
}

fn parse_includes(path : &Path) -> Result<Vec<PathBuf>, CompileShaderError> {
    let mut includes: Vec<PathBuf> = Vec::new();
    match parse_includes_recursive(path, &mut includes) {
        Ok(()) => Ok(includes),
        Err(e) => Err(e)
    }
}

fn parse_includes_recursive(path : &Path, includes : &mut Vec<PathBuf>) -> Result<(), CompileShaderError> {
    let re = Regex::new(r#"^#include "(\S+)""#).unwrap();
    match File::open(path) {
        Ok(mut file) => {
            // not using read_to_string() due to valid utf8 issues on some shader includes
            let mut buf = vec![];
            if file.read_to_end(&mut buf).is_err() {
                log::error!("#include file read failed : '{}'", path.display());
                return Err(CompileShaderError::IncludeFileReadFailed)    
            }
            let file_content = String::from_utf8_lossy (&buf);
            for line in file_content.lines() {
                if let Some(captures) = re.captures(line) {
                    if captures.len() == 2 {
                        let include_name = captures.get(1).unwrap().as_str();
        
                        let mut include_path = path.to_path_buf();
                        include_path.pop();
                        include_path.push(include_name);
        
                        match dunce::canonicalize(&include_path) {
                            Ok(abs_include_path) => {
                                if !includes.contains(&abs_include_path) {
                                    includes.push(include_path);
                                    parse_includes_recursive(abs_include_path.as_path(), includes)?
                                }
                            }
                            Err(e) => {
                                log::error!("#include file does not exist : '{}' ({})", include_path.display(), e);
                                return Err(CompileShaderError::IncludeFileDoesNotExist)    
                            }
                        }
                    }            
                }
            }                    
        },
        Err(e) => {
            log::error!("Failed to open include file '{}' ({})", path.display(), e);            
            return Err(CompileShaderError::IncludeFileReadFailed)
        }
    }

    Ok(())
}
