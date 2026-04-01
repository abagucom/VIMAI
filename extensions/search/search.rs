// VIMAI Search Extension - Pipeline Based
use std::{
	any::Any,
	cmp,
	path::{Path, PathBuf},
	sync::mpsc::{self, Receiver, Sender},
};

use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::{
	layout::Rect,
	style::{Color, Modifier, Style},
	text::{Line, Span},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{
	contains_point, cursor_position_in_area, explorer::EXPLORER_SIDEBAR_EXTENSION_ID,
	SidebarCommand, SidebarExtension,
};

pub const SEARCH_SIDEBAR_EXTENSION_ID: &str = "search";
pub const SIDEBAR_NAV_ORDER: usize = 10;

pub const SEARCH_MAX_RESULTS: usize = 300;
pub const SEARCH_MAX_FILE_BYTES: u64 = 1024 * 1024;
pub const SEARCH_HEADER_LINES: usize = 6;
pub const SEARCH_PROMPT_PREFIX: &str = "search: ";
pub const SEARCH_SCANNING_STATUS_PREFIX: &str = "search: scanning '";
pub const SEARCH_REPLACING_STATUS_PREFIX: &str = "search: replacing '";
pub const SEARCH_BUSY_STATUS: &str = "search: background job already running";
pub const SEARCH_REPLACE_COMPLETED_STATUS: &str = "search: replace operation completed";

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct SearchFlagsConfig {
	pub case_insensitive: String,
	pub whole_word: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct SearchCommandsConfig {
	pub search: Vec<String>,
	pub replace: Vec<String>,
	pub replace_all: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct SearchConfig {
	pub commands: SearchCommandsConfig,
	pub flags: SearchFlagsConfig,
}

impl Default for SearchFlagsConfig {
	fn default() -> Self {
		Self {
			case_insensitive: "-i".to_string(),
			whole_word: "-w".to_string(),
		}
	}
}

impl Default for SearchCommandsConfig {
	fn default() -> Self {
		Self {
			search: vec![
				"grep $FLAGS -rnE \"$QUERY\" .".to_string(),
				"head -n 300".to_string(),
			],
			replace: vec!["sed -i \"s/$QUERY/$REPLACEMENT/g\" \"$FILE\"".to_string()],
			replace_all: vec![
				"grep $FLAGS -lRE \"$QUERY\" .".to_string(),
				"xargs sed -i \"s/$QUERY/$REPLACEMENT/g\"".to_string(),
			],
		}
	}
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchMatch {
	pub path: PathBuf,
	pub relative_path: String,
	pub line_number: usize,
	pub column: usize,
	pub preview: String,
}

#[derive(Debug, Clone, Default)]
pub struct SearchState {
	pub query: String,
	pub results: Vec<SearchMatch>,
	pub selected: usize,
	pub scroll: usize,
	pub searched: bool,
	pub replacement: String,
	pub whole_word: bool,
	pub case_sensitive: bool,
	pub preserve_case: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct PersistedSearchState {
	#[serde(default)]
	query: String,
	#[serde(default)]
	replacement: String,
	#[serde(default)]
	whole_word: bool,
	#[serde(default)]
	case_sensitive: bool,
	#[serde(default)]
	preserve_case: bool,
}

pub struct SearchSidebar {
	cwd: PathBuf,
	pub(crate) state: SearchState,
	focus: usize,
	config: SearchConfig,
	job_tx: Sender<SearchBackgroundEvent>,
	job_rx: Receiver<SearchBackgroundEvent>,
	next_request_id: u64,
	active_request_id: u64,
	refresh_in_progress: bool,
	pending_commands: Vec<SidebarCommand>,
}

#[derive(Debug)]
enum SearchBackgroundEvent {
	Refreshed {
		request_id: u64,
		query: String,
		results: Vec<SearchMatch>,
		status: Option<String>,
		error: Option<String>,
	},
}

pub(crate) fn create_extension(
	cwd: &Path,
	persisted: &crate::state::PersistedState,
	config: &crate::config::Config,
) -> Box<dyn SidebarExtension> {
	let search_config = if let Some(config_val) = config.extension_configs.get(SEARCH_SIDEBAR_EXTENSION_ID) {
		serde_json::from_value(config_val.clone()).unwrap_or_default()
	} else {
		SearchConfig::default()
	};
	let s = SearchSidebar::new(
		cwd,
		persisted
			.sidebar_extension_state
			.get(SEARCH_SIDEBAR_EXTENSION_ID),
		search_config,
	);
	crate::extensions::extension_log(SEARCH_SIDEBAR_EXTENSION_ID, "initialized");
	Box::new(s)
}

impl SearchSidebar {
	fn replace_selected(&mut self, all: bool) -> Vec<SidebarCommand> {
		self.drain_background_events();
		let query = self.state.query.trim().to_string();
		if query.is_empty() {
			return vec![SidebarCommand::ClearStatus];
		}
		if self.refresh_in_progress {
			return vec![SidebarCommand::SetStatus(SEARCH_BUSY_STATUS.to_string())];
		}

		let target_files = if all {
			self.state
				.results
				.iter()
				.map(|result| result.path.clone())
				.collect::<std::collections::BTreeSet<PathBuf>>()
				.into_iter()
				.collect::<Vec<PathBuf>>()
		} else {
			let Some(result) = self.state.results.get(self.state.selected) else {
				return vec![SidebarCommand::SetError("No result selected".to_string())];
			};
			vec![result.path.clone()]
		};

		if target_files.is_empty() {
			return vec![SidebarCommand::SetError("No result selected".to_string())];
		}

		let request_id = self.next_request_id;
		self.next_request_id = self.next_request_id.saturating_add(1);
		self.active_request_id = request_id;
		self.refresh_in_progress = true;

		let replacement = self.state.replacement.clone();
		let cwd = self.cwd.clone();
		let tx = self.job_tx.clone();
		let case_sensitive = self.state.case_sensitive;
		let whole_word = self.state.whole_word;

		if crate::extensions::extension_jobs_run_inline() {
			self.handle_background_event(run_search_replace_job(
				request_id,
				cwd,
				query.clone(),
				replacement,
				case_sensitive,
				whole_word,
				target_files,
			));
			return self.take_pending_commands();
		}

		std::thread::spawn(move || {
			let _ = tx.send(run_search_replace_job(
				request_id,
				cwd,
				query,
				replacement,
				case_sensitive,
				whole_word,
				target_files,
			));
		});

		vec![SidebarCommand::SetStatus(format!(
			"{SEARCH_REPLACING_STATUS_PREFIX}{}'",
			self.state.query.trim()
		))]
	}

	pub fn new(cwd: &Path, persisted: Option<&Value>, config: SearchConfig) -> Self {
		let (job_tx, job_rx) = mpsc::channel();
		let mut sidebar = Self {
			cwd: cwd.to_path_buf(),
			state: SearchState::default(),
			focus: 3,
			config,
			job_tx,
			job_rx,
			next_request_id: 1,
			active_request_id: 0,
			refresh_in_progress: false,
			pending_commands: Vec::new(),
		};
		sidebar.restore_state(cwd, persisted);
		sidebar
	}

	fn refresh_results(&mut self) -> Vec<SidebarCommand> {
		self.schedule_refresh()
	}

	fn move_selection(&mut self, delta: isize) {
		if self.state.results.is_empty() {
			self.state.selected = 0;
			return;
		}
		let max_index = self.state.results.len().saturating_sub(1) as isize;
		self.state.selected = (self.state.selected as isize + delta).clamp(0, max_index) as usize;
	}

	fn open_selected_result(&mut self) -> Vec<SidebarCommand> {
		self.drain_background_events();
		if self.state.results.is_empty() {
			return vec![SidebarCommand::SetStatus(
				std::io::Error::from(std::io::ErrorKind::NotFound).to_string(),
			)];
		}

		let selected = self
			.state
			.selected
			.min(self.state.results.len().saturating_sub(1));
		let result = &self.state.results[selected];
		vec![
			SidebarCommand::OpenFile {
				path: result.path.clone(),
				line_number: Some(result.line_number),
				focus: true,
				add_to_open_editors: true,
			},
			SidebarCommand::SetStatus(format!(
				"opened {}:{}",
				result.relative_path, result.line_number
			)),
		]
	}

	fn schedule_refresh(&mut self) -> Vec<SidebarCommand> {
		self.drain_background_events();
		let query = self.state.query.trim().to_string();
		if query.is_empty() {
			self.state.clear_results();
			self.refresh_in_progress = false;
			return vec![SidebarCommand::ClearStatus];
		}

		let request_id = self.next_request_id;
		self.next_request_id = self.next_request_id.saturating_add(1);
		self.active_request_id = request_id;
		self.refresh_in_progress = true;

		let cwd = self.cwd.clone();
		let tx = self.job_tx.clone();
		let case_sensitive = self.state.case_sensitive;
		let whole_word = self.state.whole_word;

		if crate::extensions::extension_jobs_run_inline() {
			self.handle_background_event(run_search_refresh_job(
				request_id,
				cwd,
				query,
				case_sensitive,
				whole_word,
			));
			return self.take_pending_commands();
		}

		std::thread::spawn(move || {
			let _ = tx.send(run_search_refresh_job(
				request_id,
				cwd,
				query,
				case_sensitive,
				whole_word,
			));
		});

		vec![SidebarCommand::SetStatus(format!(
			"{SEARCH_SCANNING_STATUS_PREFIX}{}'",
			self.state.query.trim()
		))]
	}

	fn drain_background_events(&mut self) {
		while let Ok(event) = self.job_rx.try_recv() {
			self.handle_background_event(event);
		}
	}

	fn handle_background_event(&mut self, event: SearchBackgroundEvent) {
		match event {
			SearchBackgroundEvent::Refreshed {
				request_id,
				query,
				results,
				status,
				error,
			} => {
				if request_id < self.active_request_id {
					return;
				}
				self.refresh_in_progress = false;
				self.active_request_id = request_id;
				self.state.query = query;
				self.state.results = results;
				self.state.selected = cmp::min(
					self.state.selected,
					self.state.results.len().saturating_sub(1),
				);
				self.state.scroll = 0;
				self.state.searched = true;
				if let Some(error) = error {
					self.pending_commands.push(SidebarCommand::SetError(error));
				} else {
					self.pending_commands.push(SidebarCommand::ClearError);
				}
				if let Some(status) = status {
					self.pending_commands.push(SidebarCommand::SetStatus(status));
				}
			}
		}
	}

	fn take_pending_commands(&mut self) -> Vec<SidebarCommand> {
		std::mem::take(&mut self.pending_commands)
	}
}

fn run_search_refresh_job(
	request_id: u64,
	cwd: PathBuf,
	query: String,
	case_sensitive: bool,
	whole_word: bool,
) -> SearchBackgroundEvent {
	let results = collect_search_matches(&cwd, &query, case_sensitive, whole_word);
	SearchBackgroundEvent::Refreshed {
		request_id,
		query: query.clone(),
		status: Some(format!("search: {} result(s) for '{}'", results.len(), query)),
		results,
		error: None,
	}
}

fn run_search_replace_job(
	request_id: u64,
	cwd: PathBuf,
	query: String,
	replacement: String,
	case_sensitive: bool,
	whole_word: bool,
	target_files: Vec<PathBuf>,
) -> SearchBackgroundEvent {
	match replace_search_matches(
		&target_files,
		&query,
		&replacement,
		case_sensitive,
		whole_word,
	) {
		Ok(_) => {
			let results = collect_search_matches(&cwd, &query, case_sensitive, whole_word);
			SearchBackgroundEvent::Refreshed {
				request_id,
				query,
				results,
				status: Some(SEARCH_REPLACE_COMPLETED_STATUS.to_string()),
				error: None,
			}
		}
		Err(error) => SearchBackgroundEvent::Refreshed {
			request_id,
			query,
			results: Vec::new(),
			status: None,
			error: Some(error),
		},
	}
}

include!("search_trait_impl.rs");
include!("search_engine.rs");
include!("search_tests.rs");
