pub mod builders;
pub mod config;
pub mod matchers;
pub mod history;

use std::env;
use std::str::FromStr;
use std::sync::atomic::{AtomicU32, Ordering};
use std::path::{Path, PathBuf};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::{Instant, Duration};
use rayon::prelude::*;
use history::{History, get_last_write_time, get_last_write_time_with_fallback};
use config::{Rule, Config};
use builders::{BuildFile, BuilderParams, BuildFileContext};

pub struct Engine {
    pub source_root_folder_path : PathBuf,
    pub destination_root_folder_path : PathBuf,
    pub num_walk_threads : usize,
    pub good_chars : HashSet<char>,
    pub ignore_bad_chars_in_file_name : bool,
    pub ignore_modified_destination_files : bool,
    pub ignore_history : bool,
    pub should_delete_unknown_destination_files : bool,
    pub include_glob_pattern : Option<glob::Pattern>,
    pub config : Config,
    pub history : Arc<Mutex<History>>,
    pub builder_params : BuilderParams
}

#[derive(Debug)]
pub enum InitEngineError {
    SourceRootFolderPathDoesNotExist,
    DestinationRootFolderPathDoesNotExistAndCouldNotBeCreated,
    ConfigCouldNotBeLoaded,
    RuleDestinationFolderCouldNotBeCreated,
    HistoryCouldNotBeCreated,
    BadIncludeGlobPattern
}

#[derive(Debug)]
enum BuildFileReason {
    IgnoreHistory,
    NoHistory,
    BuilderChanged,
    SourceFileModified,
    DestinationFileDoesNotExist,
    DestinationFileModified,
    IncludeFileChanged
}

struct BuildFileAction {
    source_file_path: PathBuf,
    destination_file_path: PathBuf,
    rule: Arc<Rule>,
    reason: Option<BuildFileReason>
}

impl BuildFileAction {
    pub fn new(source_file_path: &Path, destination_file_path: PathBuf, rule: &Arc<Rule>, reason: Option<BuildFileReason>) -> BuildFileAction {
        BuildFileAction {
            source_file_path: source_file_path.to_path_buf(),
            destination_file_path,
            rule: rule.clone(),
            reason
        }
    }
}

struct CollectResult
{
    files_to_build : Arc<Mutex<Vec<BuildFileAction>>>,
    all_destination_file_paths : Arc<Mutex<HashSet<PathBuf>>>,
    total_file_count : u32
}

pub const DEFAULT_CONFIG_FILE_NAME : &str = "peon-config.json";
pub const DEFAULT_HISTORY_FILE_NAME : &str = "peon.history";
pub const GOOD_FILE_NAME_CHARS : &str = "abcdefghijklmnopqrstuvwxyz1234567890_.";

impl Engine {
    #[allow(clippy::too_many_arguments)]
    pub fn new_and_init(
        source_root_folder_path : &Path,
        destination_root_folder_path : &Path,
        config_file_path: Option<PathBuf>,
        history_file_path: Option<PathBuf>,
        num_walk_threads : usize,
        ignore_bad_chars_in_file_name : bool,
        ignore_modified_destination_files : bool,
        ignore_history : bool,
        should_delete_unknown_destination_files : bool,
        include_glob_pattern : Option<String>,
        tool_folder_path : Option<PathBuf>,
        json_schema_folder_path : Option<PathBuf>) -> Result<Engine, InitEngineError> {

        // validate source path
        let mut abs_source_root_folder_path = source_root_folder_path.to_path_buf();
        match dunce::canonicalize(&abs_source_root_folder_path) {
            Ok(absolute_path) => {
                abs_source_root_folder_path = absolute_path;                
            }
            Err(e) => {
                log::error!("Source Root Folder not found : {} ({})", source_root_folder_path.display(), e);
                return Err(InitEngineError::SourceRootFolderPathDoesNotExist);
            }
        }        

        // validate destination path (create if doesn't exist)
        let mut abs_destination_root_folder_path = destination_root_folder_path.to_path_buf();
        match dunce::canonicalize(&abs_destination_root_folder_path) {
            Ok(absolute_path) => {
                abs_destination_root_folder_path = absolute_path;                
            }
            Err(_) => {                
                match std::fs::create_dir_all(destination_root_folder_path) {
                    Ok(_) => {
                        log::info!("Created Destination Folder '{0}'", destination_root_folder_path.display());
                        abs_destination_root_folder_path = dunce::canonicalize(&abs_destination_root_folder_path).expect("Destination Folder not Created?");
                    },
                    Err(e) => {
                        log::error!("Destination Root Folder not found and could not be created : {} ({})", destination_root_folder_path.display(), e);
                        return Err(InitEngineError::DestinationRootFolderPathDoesNotExistAndCouldNotBeCreated);
                    }
                }
            }
        }        

        let mut resolved_config_file_path = PathBuf::new();
        if config_file_path.is_some() {
            resolved_config_file_path = config_file_path.unwrap().to_path_buf();
        }
        else {
            resolved_config_file_path.push(env::current_dir().unwrap());
            resolved_config_file_path.push(DEFAULT_CONFIG_FILE_NAME);
        }

        let config_result = Config::from_file(resolved_config_file_path.as_path());
        if config_result.is_err() {
            return Err(InitEngineError::ConfigCouldNotBeLoaded);
        }

        let config = config_result.unwrap();

        // create all destination folders (if the do not exist)
        for rule in config.rules.iter() {
            let create_result = Self::create_rule_destination_folder_if_needed(abs_destination_root_folder_path.as_path(), rule);
            if create_result.is_some() {
                return Err(InitEngineError::RuleDestinationFolderCouldNotBeCreated);
            }
        }

        let mut resolved_history_file_path = PathBuf::new();
        if history_file_path.is_some() {
            resolved_history_file_path = history_file_path.unwrap().to_path_buf();
        }
        else {
            resolved_history_file_path.push(env::current_dir().unwrap());
            resolved_history_file_path.push(DEFAULT_HISTORY_FILE_NAME);
        }

        let create_history_result = History::new(resolved_history_file_path.as_path());
        if create_history_result.is_err() {
            return Err(InitEngineError::HistoryCouldNotBeCreated);
        }

        let mut resolved_include_glob_pattern : Option<glob::Pattern> = None;
        if let Some(p) = include_glob_pattern {
            match glob::Pattern::new(p.as_str()) {
                Ok(p) => {
                    resolved_include_glob_pattern = Some(p);
                },
                Err(e) => {
                    log::error!("include_glob_pattern '{}' is invalid : {:?}", p, e);
                    return Err(InitEngineError::BadIncludeGlobPattern);
                }
            }
        }

        return Ok(Engine {
            source_root_folder_path: abs_source_root_folder_path,
            destination_root_folder_path: abs_destination_root_folder_path,
            num_walk_threads,
            config,
            ignore_bad_chars_in_file_name,
            ignore_modified_destination_files,
            ignore_history,
            should_delete_unknown_destination_files,
            include_glob_pattern : resolved_include_glob_pattern,
            good_chars : HashSet::<char>::from_iter(GOOD_FILE_NAME_CHARS.chars()),
            history : Arc::new(Mutex::new(create_history_result.unwrap())),
            builder_params : BuilderParams
            {
                tool_folder_path: tool_folder_path.map(|p| p.to_path_buf()),
                json_schema_folder_path: json_schema_folder_path.map(|p| p.to_path_buf()),
            }
        });
    }

    fn create_rule_destination_folder_if_needed(root_path : &Path, rule: &Rule) -> Option<std::io::Error> {
        let mut folder_path = PathBuf::new();
        folder_path.push(root_path);
        folder_path.push(rule.builder.get_destination_folder_name());
        if !Path::is_dir(folder_path.as_path()) {
            match std::fs::create_dir(&folder_path) {
                Ok(_) => {
                    log::info!("Created Destination Folder for {} Builder : '{}'", rule.rule_name, folder_path.display());
                },
                Err(e) => {
                    log::error!("Failed to create Destination Folder for {} Builder : '{}' ({})", rule.rule_name, folder_path.display(), e);
                    return Some(e);
                }
            }
        }
        Option::None
    }

    fn does_file_name_have_any_bad_chars(self : &Engine, path : &Path) -> bool {
        let name_str = path.file_name().unwrap_or_default().to_string_lossy();
        name_str.chars().any(|c| !self.good_chars.contains(&c))
    }

    fn resolve_build_file_action(self : &Engine, source_file_path : &Path, rule : &Arc<Rule>) -> BuildFileAction {
        let destination_file_path = rule.builder.make_destination_file_path(self.destination_root_folder_path.as_path(), source_file_path);
        
        let new_action = |reason: BuildFileReason| {
            BuildFileAction::new(source_file_path, destination_file_path.clone(), rule, Some(reason))
        };

        if self.ignore_history {
            return new_action(BuildFileReason::IgnoreHistory);
        }

        // lock outside of the if statement to ensure lock is released immediately (otherwise held throughout if block to my understanding)
        let file_history_maybe = self.history.lock().unwrap().try_get_source_file(source_file_path);
        if let Some(file_history) = file_history_maybe {

            if file_history.builder_hash != rule.builder.get_builder_hash(&self.builder_params) {
                return new_action(BuildFileReason::BuilderChanged);
            }
    
            if file_history.source_last_write_time != get_last_write_time_with_fallback(source_file_path) {
                return new_action(BuildFileReason::SourceFileModified);
            }
    
            if !destination_file_path.exists() {
                return new_action(BuildFileReason::DestinationFileDoesNotExist);
            }
    
            if file_history.destination_last_write_time != get_last_write_time_with_fallback(&destination_file_path) {
                if self.ignore_modified_destination_files {
                    log::warn!("Ignoring Modified Destination File : '{}'", destination_file_path.display())
                }
                else {
                    return new_action(BuildFileReason::DestinationFileModified);
                }
            }
    
        }
        else {
            return new_action(BuildFileReason::NoHistory);
        };

        BuildFileAction::new(source_file_path, destination_file_path.clone(), rule, None)
    }

    pub fn log_setup(&self) {
        let width = 20;
        log::debug!("{0:<width$} = {1}", "Source Folder", &self.source_root_folder_path.display());
        log::debug!("{0:<width$} = {1}", "Destination Folder", &self.destination_root_folder_path.display());
        log::debug!("{0:<width$} = {1}", "Build History", &self.history.lock().unwrap().path.display());
    }

    fn collect(self: &Engine) -> CollectResult {
        let total_file_count = AtomicU32::new(0);

        let (tx, rx) = crossbeam_channel::unbounded::<BuildFileAction>();
    
        let collected_files_to_build: Arc<Mutex<Vec<BuildFileAction>>> = Arc::new(Mutex::new(Vec::<BuildFileAction>::new()));
        let all_destination_file_paths = Arc::new(Mutex::new(HashSet::<PathBuf>::new()));

        let collected_files_to_build_clone = collected_files_to_build.clone();
        let all_destination_file_paths_clone = all_destination_file_paths.clone();

        let files_to_build_collector_thread = std::thread::spawn(move || {

            // should be safe to hold a lock for the duration of this thread because these collections aren't used again
            // until the thread is joined.
            let mut collected_files_to_build = collected_files_to_build_clone.lock().unwrap();
            let mut all_destination_file_paths = all_destination_file_paths_clone.lock().unwrap();

            let mut source_file_paths_to_build : HashSet<PathBuf> = HashSet::<PathBuf>::new();
            let mut destination_file_paths_to_build : HashSet<PathBuf> = HashSet::<PathBuf>::new();

            for file_to_build in rx {
                all_destination_file_paths.insert(file_to_build.destination_file_path.clone());

                if file_to_build.reason.is_some() {
                    if source_file_paths_to_build.contains(file_to_build.source_file_path.as_path()) {
                        log::debug!("Ignoring source file to build already added '{}' (most likely due to include file also changing)", file_to_build.source_file_path.display());
                    }
                    else if destination_file_paths_to_build.contains(file_to_build.destination_file_path.as_path()) {
                        if file_to_build.rule.builder.will_bundle_files() {
                            log::debug!("Ignoring source file '{}' due to another bundled file already building '{}'", file_to_build.source_file_path.display(), file_to_build.destination_file_path.display());
                        }
                        else {
                            // NOTE: this will only be caught on first build because after the files have been built once they will
                            // be filtered out so there will be no more duplicates. Instead the duplicates will build over eachother
                            // on each run. A proper fix might be to detect during the resolving phase of files_to_build but that would
                            // make the logic there more complicated to be thread safe...
                            log::error!("Duplicate destination files detected '{}' ({:?}). This is usually due to the same file being found in multiple source folders.", file_to_build.destination_file_path.display(), file_to_build.rule.rule_name);
                        }
                    }
                    else {
                        source_file_paths_to_build.insert(file_to_build.source_file_path.clone());
                        destination_file_paths_to_build.insert(file_to_build.destination_file_path.clone());
                        collected_files_to_build.push(file_to_build);
                    }
                }
                else {
                    log::debug!("Not building file '{}' (no reason)", file_to_build.source_file_path.display());
                }
            }
        });

        let mut walk_builder = ignore::WalkBuilder::new(&self.source_root_folder_path);
        walk_builder
            .follow_links(true)
            .git_ignore(true)
            .ignore(true)
            .hidden(false)
            .threads(self.num_walk_threads);
        let walker = walk_builder.build_parallel();
        walker.run(|| {
            let tx = tx.clone();
            let tc = &total_file_count;

            Box::new(move |result| {
                let de = match result {
                    Ok(de) => de,
                    Err(_) => return ignore::WalkState::Continue,
                };
    
                let path = de.path();
                if !path.is_file() {
                    log::trace!("Ignoring '{}' (not a file).", path.display());
                    return ignore::WalkState::Continue;
                }

                if let Some(glob_pattern) = &self.include_glob_pattern {
                    if !glob_pattern.matches_path(path) {
                        log::trace!("Ignoring '{}' due to not matching include_glob_pattern.", path.display());
                        return ignore::WalkState::Continue;
                    }
                }

                if self.config.is_file_ignored(path) {
                    log::trace!("Ignoring '{}' due to matching config.ignores.", path.display());
                    return ignore::WalkState::Continue;
                }

                tc.fetch_add(1, Ordering::SeqCst);

                if !self.ignore_bad_chars_in_file_name && self.does_file_name_have_any_bad_chars(path) {
                    log::error!("File name has bad chars '{}'", path.display());
                    return ignore::WalkState::Continue;
                }

                let Some(rule) = self.config.find_matching_rule(path) else {
                    log::warn!("No matching rule found for '{}'", path.display());
                    return ignore::WalkState::Continue;
                };

                match tx.send(self.resolve_build_file_action(path, rule)) {
                    Ok(_) => ignore::WalkState::Continue,
                    Err(_) => ignore::WalkState::Quit,
                }
            })
        });
    
        {
            let includes = self.history.lock().unwrap().get_all_includes();
            for include in includes {
                let include_path = PathBuf::from_str(&include.path).unwrap();
                match get_last_write_time(include_path.as_path()) {
                    Ok(time) => {
                        if time != include.last_write_time {
                            let files = self.history.lock().unwrap().update_include_and_get_all_files(&include);
                            log::info!("Include file '{}' has changed. (included by {} files)", include_path.display(), files.len());
                            for file in files {
                                let file_source_path = PathBuf::from_str(file.source_path.as_str()).unwrap();
                                let rule = self.config.find_matching_rule(file_source_path.as_path());
                                match rule {                            
                                    Some(rule) => {
                                        let destination_file_path = rule.builder.make_destination_file_path(
                                            self.destination_root_folder_path.as_path(), 
                                            file_source_path.as_path());            
                                        _ = tx.send(BuildFileAction::new(file_source_path.as_path(), destination_file_path.clone(), rule, Some(BuildFileReason::IncludeFileChanged)))
                                    }
                                    None => {
                                        log::warn!("No matching rule found for '{}' - triggered by include file change ({})", file_source_path.display(), include_path.display());
                                    }
                                }                    
                            }
                        }
                    },
                    Err(e) => {
                        log::warn!("Failed to get last write time from include file '{}' : {}", include_path.display(), e);
                    }
                }
            }
        }

        drop(tx);
        files_to_build_collector_thread.join().unwrap();       

        CollectResult{ files_to_build:collected_files_to_build, all_destination_file_paths, total_file_count: total_file_count.load(Ordering::SeqCst)}
    }

    fn build_files(self: &mut Engine, files_to_build : &Vec<BuildFileAction>) -> Vec<String> {
        let built_file_names = Arc::new(Mutex::new(Vec::<String>::new()));
        let build_err_count = AtomicU32::new(0);

        let (tx, rx) = crossbeam_channel::unbounded();

        let built_file_names_clone = built_file_names.clone();
        let save_history_thread_history_clone = self.history.clone();
        let save_history_thread = std::thread::spawn(move || {
            
            let flush = move |built_files : &mut Vec<builders::BuildFileOutput>| {
                save_history_thread_history_clone.lock().unwrap().save_changes(built_files);
                let mut built_file_names_in_flush = built_files.iter().map(|f| f.context.source_file_path.file_name().unwrap().to_string_lossy().to_string()).collect::<Vec<String>>();
                built_file_names_clone.lock().unwrap().append(&mut built_file_names_in_flush);
                built_files.clear();
            };

            let mut built_files : Vec<builders::BuildFileOutput> = Vec::new();
            let mut now = Instant::now();
            for file_to_build in rx {
                built_files.push(file_to_build);
                if now.elapsed() > Duration::from_secs(30) { // periodically update build history so if run is aborted halfway through all progress isn't lost
                    flush(&mut built_files);
                    now = Instant::now();
                }
            }            
            flush(&mut built_files);
        });

        files_to_build.par_iter().for_each(|f| {
            log::info!("Building File ({:?}) : '{}' -> '{}'", f.reason.as_ref().unwrap(), f.source_file_path.display(), f.destination_file_path.display());
            let context = BuildFileContext::new(
                &f.source_file_path,
                &f.destination_file_path,
                f.rule.builder.get_builder_hash(&self.builder_params)
            );
            match f.rule.builder.build_file(&self.builder_params, context) {
                Ok(result) => {
                    if tx.send(result).is_ok() {}
                },
                Err(e) => {
                    log::error!("Failed to build '{}' -> '{}' : {:?}", f.source_file_path.display(), f.destination_file_path.display(), e);
                    build_err_count.fetch_add(1, Ordering::SeqCst);
                }
            }
        });

        drop(tx);
        save_history_thread.join().unwrap();

        let build_err_count_val = build_err_count.load(Ordering::SeqCst);
        if build_err_count_val > 0 {
            log::error!("Failed to build {} files!", build_err_count_val);
        }

        let cloned_built_file_names = built_file_names.lock().unwrap().iter().map(|n| n.clone()).collect();
        cloned_built_file_names
    }

    fn delete_unknown_destination_files(&self, known_destination_file_paths : &HashSet<PathBuf>) -> u32 {
        let deleted_file_count = AtomicU32::new(0);

        let mut walk_builder = ignore::WalkBuilder::new(&self.destination_root_folder_path);
        walk_builder
            .follow_links(false)
            .git_ignore(true)
            .ignore(false)
            .hidden(false)
            .threads(self.num_walk_threads);
        let walker = walk_builder.build_parallel();
        walker.run(|| {
            Box::new(move |result| {

                let de = match result {
                    Ok(de) => de,
                    Err(_) => return ignore::WalkState::Continue,
                };
                
                let path = de.path();
                if !path.is_file() {
                    return ignore::WalkState::Continue;
                }

                // ignore files located at the root (typically game exe and dlls)
                if let Some(parent) = path.parent() {
                    if parent == self.destination_root_folder_path {
                        return ignore::WalkState::Continue;
                    }
                }

                if !known_destination_file_paths.contains(path) {
                    log::warn!("Deleting unknown Destination file : '{}'", path.display());
                    std::fs::remove_file(path).unwrap_or_else(|error| {
                        log::error!("Failed to delete unknown Destination file : '{}' ({})", path.display(), error);
                    });
                }

                ignore::WalkState::Continue
            })
        });

        deleted_file_count.load(Ordering::SeqCst)
    }

    pub fn run(&mut self) -> Vec<String> {
        let now = Instant::now();
        
        let collect_result: CollectResult = self.collect();
        
        if self.should_delete_unknown_destination_files {
            let delete_count = self.delete_unknown_destination_files(&collect_result.all_destination_file_paths.lock().unwrap());
            if delete_count > 0 {
                log::info!("Deleted {delete_count} Unknown Files!");
            }
        }

        let built_file_names = self.build_files(&collect_result.files_to_build.lock().unwrap());
        log::info!("Built {} / {} Files ({:?})", built_file_names.len(), collect_result.total_file_count, now.elapsed());
        
        built_file_names
    }
}
