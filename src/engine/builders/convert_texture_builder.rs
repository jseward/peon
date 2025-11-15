
mod folder_attributes;

// todo : put this behind a cargo "feature"?
mod mesh_material;

use serde::{Serialize, Deserialize};
use lazy_static::lazy_static;
use thiserror::Error;
use std::sync::Mutex;
use std::collections::{HashMap, HashSet, BTreeMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use folder_attributes::FolderAttributes;

use crate::engine::builders::run_tool_builder::RunToolError;

use super::*;
use super::copy_file_builder::copy_file;
use super::run_tool_builder::run_tool;

type TextureType = String;
type TextureTypeSet = HashSet<TextureType>;
type TextureTypeToolMap = HashMap<TextureType, TextureTypeTool>;
type TexConvFormat = String;

enum TextureTypeTool {
    TexConv,
    Cmft
}

#[derive(Debug, Error)]
enum ConvertTextureError {
    SideBySideSourceTextureFileWithDestinationExtension,
    FailedToRunTool(RunToolError),
    FailedToRenameFile
}

impl std::fmt::Display for ConvertTextureError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConvertTextureError::SideBySideSourceTextureFileWithDestinationExtension => write!(f, "SideBySideSourceTextureFileWithDestinationExtension"),
            ConvertTextureError::FailedToRunTool(e) => write!(f, "FailedToRunTool: {}", e),
            ConvertTextureError::FailedToRenameFile => write!(f, "FailedToRenameFile"),
        }
    }
}

#[derive(Serialize, Deserialize, Hash)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "camelCase")]
struct TexConvTool {
    exe_name : String,
    // Using BTreeMap as HashMap is not Hashable
    formats : BTreeMap<TextureType, TexConvFormat>
}

impl TexConvTool {
    pub fn convert_texture(&self, tool_folder_path : &Option<PathBuf>, source_file_path : &Path, destination_file_path : &Path, texture_type : &TextureType) -> Result<(), ConvertTextureError> {
        if let Some(destination_file_name) = destination_file_path.file_name() {
            let mut duplicate_source_file_path = source_file_path.to_path_buf();
            duplicate_source_file_path.pop();
            duplicate_source_file_path.push(destination_file_name);
            if duplicate_source_file_path.is_file() {
                log::error!("Duplicate texture file '{}' found side-by-side source file '{}'", duplicate_source_file_path.display(), source_file_path.display());
                return Err(ConvertTextureError::SideBySideSourceTextureFileWithDestinationExtension);
            }
        }

        // texconv doesn't let us specify the destination filename, so using dstFolderPath for process arguments
        // and have to rename afterwards by guessing the output.
        let mut destination_folder_path = destination_file_path.to_path_buf();
        destination_folder_path.pop();

        let format_arg = self.formats.get(texture_type).unwrap().to_string();
        let source_path_arg = format!("{}", source_file_path.as_os_str().to_string_lossy());
        let destiation_path_arg = format!("{}", destination_folder_path.as_os_str().to_string_lossy());
        let exe_args = ["-f", format_arg.as_str(), "-y", source_path_arg.as_str(), "-o", destiation_path_arg.as_str()];
        let run_tool_result = run_tool(tool_folder_path, self.exe_name.as_str(), &exe_args);
        if let Some(run_tool_err) = run_tool_result.err() {
            return Err(ConvertTextureError::FailedToRunTool(run_tool_err));
        }

        let mut texconv_out_path = destination_folder_path.clone();
        texconv_out_path.push(source_file_path.file_name().unwrap());
        texconv_out_path.set_extension("DDS");
        match std::fs::rename(&texconv_out_path, destination_file_path) {
            Ok(_) => {
                log::debug!("Renamed file after texconv : '{}' to '{}'", texconv_out_path.display(), destination_file_path.display());
            },
            Err(e) => { 
                log::error!("Failed post texconv rename '{}' to '{}' : {}", texconv_out_path.display(), destination_file_path.display(), e);
                return Err(ConvertTextureError::FailedToRenameFile);
            }
        }

        Ok(())
    }
}

#[derive(Serialize, Deserialize, Hash)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "camelCase")]
struct CmftTool {
    exe_name : String,
    texture_types : Vec<TextureType>
}

impl CmftTool {
    pub fn convert_texture(&self, tool_folder_path : &Option<PathBuf>, source_file_path : &Path, destination_file_path : &Path, _texture_type : &TextureType) -> Result<(), ConvertTextureError> {
        //cmft requires removal of the extension (see the --output description in the parameter listings)
        let mut destination_file_path_no_ext = destination_file_path.to_path_buf();
        destination_file_path_no_ext.set_extension("");
        
        let input_path_arg = format!("{}", source_file_path.as_os_str().to_string_lossy());
        let output_path_arg = format!("{}", destination_file_path_no_ext.as_os_str().to_string_lossy());
        let exe_args = ["--input", input_path_arg.as_str(), "--filter", "none", "--outputNum", "1", "--output0", output_path_arg.as_str(), "--output0params", "dds,bgra8,cubemap"];
        let run_tool_result = run_tool(tool_folder_path, &self.exe_name, &exe_args);
        if let Some(run_tool_err) = run_tool_result.err() {
            return Err(ConvertTextureError::FailedToRunTool(run_tool_err));
        }        

        Ok(())
    }
}

#[derive(Default)]
struct TextureTypeResolver {
    folder_attributes_map : Mutex<HashMap<String, FolderAttributes>>
}

impl TextureTypeResolver {
    pub fn resolve_texture_type(self : &mut TextureTypeResolver, path: &Path, texture_types: &TextureTypeSet) -> Option<Arc<TextureType>> {
        match path.parent() {
            Some(folder_path) => {
                if let Some(folder_path_str) = folder_path.as_os_str().to_str() {
                    let folder_key = folder_path_str.to_lowercase();
                    let mut locked_map = self.folder_attributes_map.lock().unwrap();
                    let folder_attributes = locked_map.entry(folder_key).or_insert_with(|| { FolderAttributes::new(folder_path, texture_types) });
                    folder_attributes.resolve_texture_type(path).clone()
                }
                else {
                    log::error!("Folder path not convertable to str : '{}'", folder_path.display());
                    None
                }
            }
            None => None
        }
    }
}

lazy_static! {
    static ref TEXTURE_TYPE_RESOLVER : Mutex<TextureTypeResolver> = Mutex::new(TextureTypeResolver::default());
}

pub struct TextureTypeData {
    texture_types : TextureTypeSet,    
    texture_type_tools : TextureTypeToolMap
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "camelCase")]
pub struct ConvertTextureBuilder {
    destination_folder : String,
    destination_extension : String,
    tex_conv : TexConvTool,
    cmft : Option<CmftTool>,

    #[serde(skip)]
    texture_type_data : lazy_init::Lazy<TextureTypeData>,    
}

impl ConvertTextureBuilder {
    pub fn get_texture_type_data(&self) -> &TextureTypeData {
        self.texture_type_data.get_or_create(|| {
            log::debug!("Lazily adding TextureTypes for ConvertTextureBuilder...");
            let mut data = TextureTypeData {
                texture_types : TextureTypeSet::new(),
                texture_type_tools : TextureTypeToolMap::new()
            };
            for texture_type in self.tex_conv.formats.keys() {
                data.texture_types.insert(texture_type.clone());
                data.texture_type_tools.insert(texture_type.to_string(), TextureTypeTool::TexConv);
                log::debug!("Added TexConv:TextureType : '{}'", texture_type);
            }
            if let Some(cmft) = &self.cmft {
                for cmft_texture_type in &cmft.texture_types {
                    if data.texture_types.contains(cmft_texture_type) {
                        log::error!("Duplicate teture_type : {cmft_texture_type}");
                    }
                    else {
                        data.texture_types.insert(cmft_texture_type.clone());
                        data.texture_type_tools.insert(cmft_texture_type.to_string(), TextureTypeTool::Cmft);
                        log::debug!("Added Cmft:TextureType : '{}'", cmft_texture_type);
                    }
                }                
            }
            data
        })
    }
}

impl Hash for ConvertTextureBuilder {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.destination_folder.hash(h);
        self.tex_conv.hash(h);
        self.cmft.hash(h);        
        // ignore texture_type_data
    }    
}

impl BuildFile for ConvertTextureBuilder {
    fn get_builder_hash(&self, builder_params : &BuilderParams) -> BuilderHash {
        let mut s = DefaultHasher::new();
        self.hash(&mut s);
        builder_params.tool_folder_path.hash(&mut s);
        s.finish()
    }

    fn get_destination_folder_name(&self) -> &str {
        return self.destination_folder.as_str();
    }

    fn make_destination_file_path(&self, destination_root_folder_path: &Path, source_file_path: &Path) -> PathBuf {
        let destination_extension = TEXTURE_TYPE_RESOLVER.lock().unwrap().resolve_texture_type(source_file_path, &self.get_texture_type_data().texture_types).map(|_| self.destination_extension.as_str());
        super::make_destination_file_path_for_file(destination_root_folder_path, &self.destination_folder, destination_extension, source_file_path)
    }

    fn will_bundle_files(&self) -> bool {
        false
    }

    fn build_file(&self, params: &BuilderParams, context : BuildFileContext) -> anyhow::Result<BuildFileOutput> {
        let texture_type_data = self.get_texture_type_data();
        match TEXTURE_TYPE_RESOLVER.lock().unwrap().resolve_texture_type(context.source_file_path.as_path(), &texture_type_data.texture_types) {            
            None => {
                copy_file(context)
            },
            Some(texture_type) => {
                match texture_type_data.texture_type_tools.get(texture_type.as_str()) {
                    None => { panic!("texture_type({}) was resolved but not in tools map???", texture_type); }
                    Some(tool) => {
                        match tool {
                            TextureTypeTool::TexConv => {
                                self.tex_conv.convert_texture(&params.tool_folder_path, context.source_file_path.as_path(), context.destination_file_path.as_path(), &texture_type)?;
                                Ok(BuildFileOutput::new(context))
                            },
                            TextureTypeTool::Cmft => {
                                if let Some(cmft_tool) = &self.cmft {
                                    cmft_tool.convert_texture(&params.tool_folder_path, context.source_file_path.as_path(), context.destination_file_path.as_path(), &texture_type)?;
                                    Ok(BuildFileOutput::new(context))
                                }
                                else {
                                    panic!("cmft not configured!"); // should be impossible to get here (where is TextureTypeTool::Cmft coming from???)
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
