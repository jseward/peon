use clap::Parser;
use std::path::{Path, PathBuf};
use peon::engine::Engine;

/// Simple program to greet a person
#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    /// Source Folder
    #[arg(short = 's', long = "source", value_name = "DIRECTORY", value_hint = clap::ValueHint::DirPath)]
    source_root_folder: String,

    /// Destination Folder
    #[arg(short = 'd', long = "destination", value_name = "DIRECTORY", value_hint = clap::ValueHint::DirPath)]
    destination_root_folder: String,

    /// Config File
    #[arg(short = 'c', long = "config", value_name = "FILE", value_hint = clap::ValueHint::FilePath)]
    config_file: Option<String>,

    /// History File
    #[arg(short = 'r', long = "history", value_name = "FILE", value_hint = clap::ValueHint::FilePath)]
    history_file: Option<String>,

    /// Path to tools folder (for RunTool, ConvertTexture builders)
    #[arg(short = 't', long = "tool-folder-path", value_name = "FILE", value_hint = clap::ValueHint::FilePath)]
    tool_folder_path: Option<String>,    

    /// path to json schema folder (needed if using CopyJsonFile + SchemaFileName)
    #[arg(short = 'j', long = "json-schema-folder-path", value_name = "DIRECTORY", value_hint = clap::ValueHint::DirPath)]
    json_schema_folder_path: Option<String>,    

    /// Number of threads to use
    #[arg(long = "threads")]
    num_threads: Option<usize>,

    /// Verbose
    #[arg(short= 'v', long = "verbose", action)]
    verbose: bool,

    /// Ignore Modified Destination Files. By default any modified destination files will be overwritten. But sometimes desirable to disable this behavior if directly touching these files.
    #[arg(short = 'm', long = "ignore-modified-destination-files", action)]
    ignore_modified_destination_files: bool,    

    /// Ignore Bad Chars in File Names. By default all files with "bad" chars will trigger an error.
    #[arg(short = 'b', long = "ignore-bad-chars", action)]
    ignore_bad_chars_in_file_name: bool,    

    /// Skip check if file is modified (will always build all files)
    #[arg(long = "ignore-history", action)]
    ignore_history: bool,

   /// Include Filter - if provided only files that pass this glob filter will be included.
   #[arg(short = 'i', long = "include", action)]
   include_glob_pattern: Option<String>,

    /// Delete unkown (old) destination files
    #[arg(short = 'u', long = "delete-unknown-destination-files", action)]
    should_delete_unknown_destination_files: bool,       
}

fn main() {
    let args = Args::parse();

    env_logger::builder()
        .filter_level(match args.verbose { 
            true => log::LevelFilter::Debug,
            false => log::LevelFilter::Info
        })
        .format_timestamp(None)
        .format_target(false)
        .init();

    if args.num_threads.is_some() {
        rayon::ThreadPoolBuilder::new()
            .num_threads(args.num_threads.unwrap())
            .build().unwrap();
    }

    match Engine::new_and_init(
        Path::new(&args.source_root_folder),
        Path::new(&args.destination_root_folder),
        args.config_file.map(|p| PathBuf::from(&p)),
        args.history_file.map(|p| PathBuf::from(&p)),
        args.num_threads.unwrap_or(num_cpus::get()),
        args.ignore_bad_chars_in_file_name,
        args.ignore_modified_destination_files,
        args.ignore_history,
        args.should_delete_unknown_destination_files,
        args.include_glob_pattern,
        args.tool_folder_path.map(|p| PathBuf::from(&p)),
        args.json_schema_folder_path.map(|p| PathBuf::from(&p)),
        ) {
        Err(e) => {
            log::error!("Failed to initialize : {:?}", e);
        },
        Ok(mut engine) => {
            engine.log_setup();
            engine.run();
        }
    }
}
