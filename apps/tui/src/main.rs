mod os;
mod screen;
mod tree;

use crossterm::event::{
    self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyCode, KeyEvent, KeyEventKind,
    KeyModifiers,
};
use crossterm::execute;
use ratatui::widgets::ListState;
use repo_explorer_lib::{
    domain::{RepositoryApp, RepositoryMetadata, RepositoryRecord, RepositoryScanProgress},
    terminal::{repository_path, RepositoryService, DEFAULT_SCAN_DEPTH},
};
use std::{
    collections::HashSet,
    env,
    io::{self, IsTerminal},
    path::PathBuf,
    process::ExitCode,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};
use tree::Row;

fn main() -> ExitCode {
    let result = run();
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("repo-explorer-tui: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> io::Result<()> {
    if env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--version")) {
        println!("repo-explorer {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if env::args_os()
        .nth(1)
        .as_deref()
        .is_some_and(|arg| arg == "--help" || arg == "-h")
    {
        println!("Usage: repo-explorer-tui\nBrowse the shared repository catalog. Press ? for shortcuts.");
        return Ok(());
    }
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(io::Error::other("An interactive terminal is required"));
    }

    let mut app = App::new();
    let mut terminal = ratatui::try_init()?;
    let result = (|| {
        execute!(io::stdout(), EnableBracketedPaste)?;
        let mut redraw = true;
        loop {
            if app.poll_job() || redraw {
                terminal.draw(|frame| screen::draw(frame, &mut app))?;
                redraw = false;
            }
            if event::poll(Duration::from_millis(50))? {
                match event::read()? {
                    Event::Key(key) if key.kind != KeyEventKind::Release => {
                        if app.handle_key(key) {
                            return Ok(());
                        }
                        redraw = true;
                    }
                    Event::Paste(text) => {
                        app.paste(&text);
                        redraw = true;
                    }
                    Event::Resize(..) => redraw = true,
                    _ => {}
                }
            }
        }
    })();
    let paste_result = execute!(io::stdout(), DisableBracketedPaste);
    let restore_result = ratatui::try_restore();
    result.and(paste_result).and(restore_result)
}

enum Job {
    Load,
    Scan {
        root: String,
        depth: usize,
    },
    Save {
        id: String,
        metadata: RepositoryMetadata,
    },
    Open {
        id: String,
        app: RepositoryApp,
    },
    Copy {
        id: String,
    },
}

enum Update {
    Progress(RepositoryScanProgress),
    Finished(Result<Outcome, String>),
}

enum Outcome {
    Catalog(Vec<RepositoryRecord>),
    Saved(Box<RepositoryRecord>),
    Action(String),
}

impl Job {
    fn run(self, progress: impl FnMut(RepositoryScanProgress)) -> Result<Outcome, String> {
        match self {
            Self::Open { id, app } => {
                os::SystemDesktop.open(&repository_path(&id)?, app)?;
                return Ok(Outcome::Action(format!("Opened in {}", app.label())));
            }
            Self::Copy { id } => {
                os::SystemDesktop.copy(&repository_path(&id)?.to_string_lossy())?;
                return Ok(Outcome::Action("Repository path copied".into()));
            }
            _ => {}
        }

        let service = RepositoryService::new(shared_catalog().map_err(|error| error.to_string())?);
        match self {
            Self::Load => service.list().map(Outcome::Catalog),
            Self::Scan { root, depth } => {
                service.scan(&root, depth, progress).map(Outcome::Catalog)
            }
            Self::Save { id, metadata } => service
                .update_metadata(&id, metadata)
                .map(|repository| Outcome::Saved(Box::new(repository))),
            Self::Open { .. } | Self::Copy { .. } => unreachable!(),
        }
        .map_err(|error| error.to_string())
    }
}

fn shared_catalog() -> io::Result<PathBuf> {
    let config: serde_json::Value =
        serde_json::from_str(include_str!("../../desktop/src-tauri/tauri.conf.json"))?;
    let identifier = config["identifier"]
        .as_str()
        .ok_or_else(|| io::Error::other("Application identifier is missing"))?;
    let data_dir = dirs::data_dir()
        .ok_or_else(|| io::Error::other("Application data directory is unavailable"))?;
    Ok(data_dir.join(identifier).join("repositories.json"))
}

enum Dialog {
    Scan {
        root: Input,
        depth: Input,
        field: usize,
    },
    Search(Input),
    Edit {
        id: String,
        description: Input,
        tags: Input,
        pinned: bool,
        field: usize,
    },
    Open(usize),
    Help,
}

#[derive(Default)]
struct Input {
    value: String,
    cursor: usize,
}

impl Input {
    fn new(value: String) -> Self {
        Self {
            cursor: value.len(),
            value,
        }
    }

    fn insert(&mut self, text: &str) {
        self.value.insert_str(self.cursor, text);
        self.cursor += text.len();
    }

    fn left(&self) -> usize {
        self.value[..self.cursor]
            .char_indices()
            .next_back()
            .map_or(0, |(index, _)| index)
    }

    fn right(&self) -> usize {
        self.cursor
            + self.value[self.cursor..]
                .chars()
                .next()
                .map_or(0, char::len_utf8)
    }

    fn key(&mut self, key: KeyEvent, multiline: bool) {
        match key.code {
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.value.clear();
                self.cursor = 0;
            }
            KeyCode::Left => self.cursor = self.left(),
            KeyCode::Right => self.cursor = self.right(),
            KeyCode::Home => {
                self.cursor = self.value[..self.cursor]
                    .rfind('\n')
                    .map_or(0, |index| index + 1);
            }
            KeyCode::End => {
                self.cursor += self.value[self.cursor..]
                    .find('\n')
                    .unwrap_or(self.value.len() - self.cursor);
            }
            KeyCode::Backspace if self.cursor > 0 => {
                let left = self.left();
                self.value.drain(left..self.cursor);
                self.cursor = left;
            }
            KeyCode::Delete => {
                self.value.drain(self.cursor..self.right());
            }
            KeyCode::Char(character)
                if !key
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
            {
                self.insert(character.encode_utf8(&mut [0; 4]));
            }
            KeyCode::Enter if multiline => self.insert("\n"),
            _ => {}
        }
    }

    fn paste(&mut self, text: &str, multiline: bool) {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let text: String = text
            .chars()
            .filter(|character| !character.is_control() || (multiline && *character == '\n'))
            .collect();
        self.insert(&text);
    }
}

struct App {
    repositories: Vec<RepositoryRecord>,
    rows: Vec<Row>,
    collapsed: HashSet<String>,
    list: ListState,
    query: String,
    scan_root: String,
    scan_depth: usize,
    dialog: Option<Dialog>,
    readme: bool,
    scroll: u16,
    max_scroll: u16,
    wide_layout: bool,
    detail_on_small_screen: bool,
    status: String,
    is_error: bool,
    job: Option<Receiver<Update>>,
}

impl App {
    fn new() -> Self {
        let mut app = Self {
            repositories: Vec::new(),
            rows: Vec::new(),
            collapsed: HashSet::new(),
            list: ListState::default(),
            query: String::new(),
            scan_root: env::current_dir()
                .map_or_else(|_| ".".into(), |path| path.to_string_lossy().into_owned()),
            scan_depth: DEFAULT_SCAN_DEPTH,
            dialog: None,
            readme: false,
            scroll: 0,
            max_scroll: 0,
            wide_layout: true,
            detail_on_small_screen: false,
            status: String::new(),
            is_error: false,
            job: None,
        };
        app.start_job(Job::Load, "Loading catalog…");
        app
    }

    fn message(&mut self, message: impl Into<String>, error: bool) {
        self.status = message.into();
        self.is_error = error;
    }

    fn start_job(&mut self, job: Job, message: &str) {
        let (sender, receiver) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("repository-job".into())
            .spawn(move || {
                let mut last_progress = None;
                let outcome = job.run(|progress| {
                    let now = Instant::now();
                    if last_progress
                        .is_none_or(|last| now.duration_since(last) >= Duration::from_millis(50))
                    {
                        last_progress = Some(now);
                        let _ = sender.send(Update::Progress(progress));
                    }
                });
                let _ = sender.send(Update::Finished(outcome));
            });
        match worker {
            Ok(_) => {
                self.job = Some(receiver);
                self.message(message, false);
            }
            Err(error) => self.message(format!("Unable to start task: {error}"), true),
        }
    }

    fn poll_job(&mut self) -> bool {
        let mut changed = false;
        while let Some(receiver) = &self.job {
            let result = match receiver.try_recv() {
                Ok(Update::Progress(progress)) => {
                    let path = progress.current_path.as_deref().unwrap_or_default();
                    let status = match progress.phase {
                        "inspecting" => format!(
                            "{} · {path}",
                            progress.message.as_deref().unwrap_or("Inspecting")
                        ),
                        _ => format!(
                            "Scanning · {} directories · {} repositories · {path}",
                            progress.visited_directories, progress.discovered_repositories
                        ),
                    };
                    self.message(status, false);
                    changed = true;
                    continue;
                }
                Ok(Update::Finished(result)) => result,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    Err("Repository task stopped unexpectedly".into())
                }
            };
            self.job = None;
            changed = true;
            match result {
                Ok(Outcome::Catalog(repositories)) => {
                    let selected = self.selected().map(|repo| repo.id.clone());
                    self.repositories = repositories;
                    self.rebuild(selected.as_deref());
                    self.message(
                        format!("{} repositories loaded", self.repositories.len()),
                        false,
                    );
                }
                Ok(Outcome::Saved(repository)) => {
                    let id = repository.id.clone();
                    if let Some(row) = self.repositories.iter_mut().find(|row| row.id == id) {
                        // A scan can show a subset of the shared catalog.
                        row.metadata = repository.metadata;
                        row.git_status = repository.git_status;
                        row.last_seen_at = repository.last_seen_at;
                    }
                    self.dialog = None;
                    self.rebuild(Some(&id));
                    self.message("Metadata saved", false);
                }
                Ok(Outcome::Action(message)) => self.message(message, false),
                Err(error) => self.message(error, true),
            }
        }
        changed
    }

    fn selected(&self) -> Option<&RepositoryRecord> {
        let row = self.rows.get(self.list.selected()?)?;
        self.repositories.get(row.repository)
    }

    fn rebuild(&mut self, selected: Option<&str>) {
        self.rows = tree::build(&self.repositories, &self.query, &self.collapsed);
        let index = selected.and_then(|id| {
            self.rows
                .iter()
                .position(|row| self.repositories[row.repository].id == id)
        });
        self.list
            .select(index.or_else(|| (!self.rows.is_empty()).then_some(0)));
        if index.is_none() {
            self.scroll = 0;
        }
    }

    fn select(&mut self, index: usize) {
        if index < self.rows.len() && self.list.selected() != Some(index) {
            self.list.select(Some(index));
            self.scroll = 0;
        }
    }

    fn toggle_tree(&mut self, expand: bool) {
        let Some(index) = self.list.selected() else {
            return;
        };
        let row = &self.rows[index];
        let id = self.repositories[row.repository].id.clone();
        if expand {
            if self.collapsed.remove(&id) {
                self.rebuild(Some(&id));
            } else if row.has_children {
                self.select(index + 1);
            }
        } else if row.has_children && self.query.is_empty() && self.collapsed.insert(id.clone()) {
            self.rebuild(Some(&id));
        } else if let Some(parent) = row.parent_row {
            self.select(parent);
        }
    }

    fn handle_key(&mut self, key: KeyEvent) -> bool {
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return true;
        }
        if self.dialog.is_some() {
            if self.job.is_none() {
                self.handle_dialog_key(key);
            }
            return false;
        }

        let selected = self.list.selected().unwrap_or(0);
        match key.code {
            KeyCode::Char('q') => return true,
            KeyCode::Char('?') if self.job.is_none() => self.dialog = Some(Dialog::Help),
            KeyCode::Down | KeyCode::Char('j')
                if self.detail_on_small_screen && !self.wide_layout =>
            {
                self.scroll = self.scroll.saturating_add(1).min(self.max_scroll);
            }
            KeyCode::Up | KeyCode::Char('k')
                if self.detail_on_small_screen && !self.wide_layout =>
            {
                self.scroll = self.scroll.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => self.select(selected + 1),
            KeyCode::Up | KeyCode::Char('k') => self.select(selected.saturating_sub(1)),
            KeyCode::Home => self.select(0),
            KeyCode::End => self.select(self.rows.len().saturating_sub(1)),
            KeyCode::Left | KeyCode::Char('h') => self.toggle_tree(false),
            KeyCode::Right | KeyCode::Char('l') => self.toggle_tree(true),
            KeyCode::Enter | KeyCode::Esc if !self.wide_layout => {
                self.detail_on_small_screen = key.code == KeyCode::Enter;
            }
            KeyCode::Tab => {
                self.readme = !self.readme;
                self.detail_on_small_screen = true;
                self.scroll = 0;
            }
            KeyCode::PageDown => self.scroll = self.scroll.saturating_add(8).min(self.max_scroll),
            KeyCode::PageUp => self.scroll = self.scroll.saturating_sub(8),
            KeyCode::Char('/') if self.job.is_none() => {
                self.dialog = Some(Dialog::Search(Input::new(self.query.clone())))
            }
            KeyCode::Char('s') if self.job.is_none() => {
                self.dialog = Some(Dialog::Scan {
                    root: Input::new(self.scan_root.clone()),
                    depth: Input::new(self.scan_depth.to_string()),
                    field: 0,
                });
            }
            KeyCode::Char('r') if self.job.is_none() => {
                self.start_job(Job::Load, "Refreshing catalog…")
            }
            KeyCode::Char('e') if self.job.is_none() => {
                if let Some(repo) = self.selected() {
                    self.dialog = Some(Dialog::Edit {
                        id: repo.id.clone(),
                        description: Input::new(repo.metadata.description.clone()),
                        tags: Input::new(repo.metadata.tags.join(", ")),
                        pinned: repo.metadata.pinned,
                        field: 0,
                    });
                }
            }
            KeyCode::Char('o') if self.job.is_none() && self.selected().is_some() => {
                self.dialog = Some(Dialog::Open(0));
            }
            KeyCode::Char('c') if self.job.is_none() => {
                if let Some(repo) = self.selected() {
                    self.start_job(
                        Job::Copy {
                            id: repo.id.clone(),
                        },
                        "Copying path…",
                    );
                }
            }
            _ => {}
        }
        false
    }

    fn handle_dialog_key(&mut self, key: KeyEvent) {
        if key.code == KeyCode::Esc {
            self.dialog = None;
            return;
        }

        match &mut self.dialog {
            Some(Dialog::Help) if matches!(key.code, KeyCode::Enter | KeyCode::Char('?')) => {
                self.dialog = None;
            }
            Some(Dialog::Search(_)) if key.code == KeyCode::Enter => {
                let selected = self.selected().map(|repo| repo.id.clone());
                let Some(Dialog::Search(input)) = self.dialog.take() else {
                    unreachable!()
                };
                self.query = input.value.trim().to_lowercase();
                self.rebuild(selected.as_deref());
                self.detail_on_small_screen = false;
            }
            Some(Dialog::Search(input)) => input.key(key, false),
            Some(Dialog::Scan { root, depth, field }) => match key.code {
                KeyCode::Tab | KeyCode::BackTab => *field = 1 - *field,
                KeyCode::Enter => {
                    let Ok(max_depth) = depth.value.parse::<usize>() else {
                        self.message("Scan depth must be a non-negative integer", true);
                        return;
                    };
                    if root.value.is_empty() {
                        self.message("A scan directory is required", true);
                        return;
                    }
                    let path = PathBuf::from(&root.value);
                    let path = path
                        .strip_prefix("~")
                        .ok()
                        .and_then(|suffix| dirs::home_dir().map(|home| home.join(suffix)))
                        .unwrap_or(path);
                    self.scan_root = root.value.clone();
                    self.scan_depth = max_depth;
                    self.dialog = None;
                    self.detail_on_small_screen = false;
                    self.start_job(
                        Job::Scan {
                            root: path.to_string_lossy().into_owned(),
                            depth: max_depth,
                        },
                        "Scanning…",
                    );
                }
                _ if *field == 0 => root.key(key, false),
                _ => depth.key(key, false),
            },
            Some(Dialog::Edit {
                id,
                description,
                tags,
                pinned,
                field,
            }) => match key.code {
                KeyCode::Tab => *field = (*field + 1) % 3,
                KeyCode::BackTab => *field = (*field + 2) % 3,
                KeyCode::Char('s') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    let job = Job::Save {
                        id: id.clone(),
                        metadata: RepositoryMetadata {
                            description: description.value.clone(),
                            tags: tags.value.split(',').map(str::to_owned).collect(),
                            pinned: *pinned,
                        },
                    };
                    self.start_job(job, "Saving metadata…");
                }
                _ if *field == 0 => description.key(key, true),
                _ if *field == 1 => tags.key(key, false),
                KeyCode::Char(' ') => *pinned = !*pinned,
                _ => {}
            },
            Some(Dialog::Open(index)) => match key.code {
                KeyCode::Down | KeyCode::Char('j') => {
                    *index = (*index + 1).min(RepositoryApp::ALL.len() - 1)
                }
                KeyCode::Up | KeyCode::Char('k') => *index = index.saturating_sub(1),
                KeyCode::Enter => {
                    let app = RepositoryApp::ALL[*index];
                    self.dialog = None;
                    if let Some(repo) = self.selected() {
                        self.start_job(
                            Job::Open {
                                id: repo.id.clone(),
                                app,
                            },
                            "Opening repository…",
                        );
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }

    fn paste(&mut self, text: &str) {
        if self.job.is_some() {
            return;
        }
        match &mut self.dialog {
            Some(Dialog::Scan { root, field: 0, .. }) | Some(Dialog::Search(root)) => {
                root.paste(text, false)
            }
            Some(Dialog::Scan { depth, .. }) => depth.paste(text, false),
            Some(Dialog::Edit {
                description,
                field: 0,
                ..
            }) => description.paste(text, true),
            Some(Dialog::Edit { tags, field: 1, .. }) => tags.paste(text, false),
            _ => {}
        }
    }
}
