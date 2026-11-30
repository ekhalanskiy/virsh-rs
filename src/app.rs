use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::widgets::TableState;

use crate::i18n::{self, Lang};
use crate::virsh::{self, Vm, VmState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    Start,
    Shutdown,
    Destroy,
    Reboot,
    Suspend,
    Resume,
    Autostart(bool),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NoticeLevel {
    Info,
    Warn,
    Error,
}

pub struct Notice {
    pub text: String,
    pub level: NoticeLevel,
    pub at: Instant,
}

/// How long a status line stays on screen before fading back to the hint.
const NOTICE_TTL: Duration = Duration::from_secs(12);

pub struct Confirm {
    pub job: Job,
    pub vm: String,
}

pub struct App {
    pub lang: Lang,
    pub vms: Option<Vec<Vm>>,
    pub selected: usize,
    pub table: TableState,
    pub notice: Option<Notice>,
    pub confirm: Option<Confirm>,
    pub conn_error: Option<String>,
    pub show_help: bool,
    pub quit: bool,
    pub last_update: Option<Instant>,
}

impl App {
    pub fn new(lang: Lang) -> Self {
        let mut table = TableState::default();
        table.select(Some(0));
        App {
            lang,
            vms: None,
            selected: 0,
            table,
            notice: None,
            confirm: None,
            conn_error: None,
            show_help: false,
            quit: false,
            last_update: None,
        }
    }

    pub fn current(&self) -> Option<&Vm> {
        self.vms.as_ref().and_then(|v| v.get(self.selected))
    }

    fn len(&self) -> usize {
        self.vms.as_ref().map(|v| v.len()).unwrap_or(0)
    }

    fn noop(&mut self) {
        let t = self.lang.text();
        let name = self.current().map(|v| v.name.clone()).unwrap_or_default();
        self.notice = Some(Notice {
            text: format!("{}: {name}", t.act_noop),
            level: NoticeLevel::Warn,
            at: Instant::now(),
        });
    }

    /// Ages out a stale status line so the footer returns to the key hint.
    pub fn tick(&mut self) {
        if let Some(notice) = &self.notice
            && notice.at.elapsed() > NOTICE_TTL
        {
            self.notice = None;
        }
    }

    pub fn apply_snapshot(&mut self, result: Result<Vec<Vm>, String>) {
        match result {
            Ok(vms) => {
                let keep = self.current().map(|vm| vm.name.clone());
                self.conn_error = None;
                self.vms = Some(vms);
                self.last_update = Some(Instant::now());
                if let Some(name) = keep
                    && let Some(pos) = self
                        .vms
                        .as_ref()
                        .and_then(|v| v.iter().position(|vm| vm.name == name))
                {
                    self.selected = pos;
                }
                self.clamp_selection();
            }
            Err(e) => {
                self.conn_error = Some(e);
                self.last_update = Some(Instant::now());
            }
        }
    }

    fn clamp_selection(&mut self) {
        let len = self.len();
        if len == 0 {
            self.selected = 0;
        } else if self.selected >= len {
            self.selected = len - 1;
        }
        self.table
            .select(if len == 0 { None } else { Some(self.selected) });
    }

    fn move_by(&mut self, delta: isize) {
        let len = self.len();
        if len == 0 {
            return;
        }
        let next = self.selected as isize + delta;
        self.selected = next.clamp(0, len as isize - 1) as usize;
        self.table.select(Some(self.selected));
    }

    fn toggle_autostart_job(&self) -> Option<Job> {
        self.current().map(|vm| Job::Autostart(!vm.autostart))
    }

    pub fn on_key(&mut self, key: KeyEvent) -> Option<Job> {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.quit = true;
            return None;
        }

        // modal: confirmation
        if let Some(confirm) = &self.confirm {
            match key.code {
                KeyCode::Char('y')
                | KeyCode::Char('Y')
                | KeyCode::Char('д')
                | KeyCode::Char('Д') => {
                    let job = confirm.job;
                    self.confirm = None;
                    return Some(job);
                }
                KeyCode::Char('n')
                | KeyCode::Char('N')
                | KeyCode::Char('н')
                | KeyCode::Char('Н')
                | KeyCode::Esc => {
                    self.confirm = None;
                }
                _ => {}
            }
            return None;
        }

        // modal: help
        if self.show_help {
            self.show_help = false;
            return None;
        }

        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => self.quit = true,
            KeyCode::Char('?') => self.show_help = true,
            KeyCode::Char('l') => {
                self.lang = self.lang.next();
                i18n::save_lang(self.lang);
            }
            KeyCode::Up | KeyCode::Char('k') => self.move_by(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_by(1),
            KeyCode::Home | KeyCode::Char('g') => {
                self.move_by(-(self.len() as isize));
            }
            KeyCode::End => {
                self.move_by(self.len() as isize);
            }
            KeyCode::Enter => {
                let vm = self.current()?;
                if vm.is_stopped() {
                    return Some(Job::Start);
                }
                if vm.is_running() {
                    return Some(Job::Shutdown);
                }
                self.noop();
            }
            KeyCode::Char('s') => {
                if self.current().map(|v| v.is_stopped()).unwrap_or(false) {
                    return Some(Job::Start);
                }
                self.noop();
            }
            KeyCode::Char('h') => {
                if self.current().map(|v| v.is_running()).unwrap_or(false) {
                    return Some(Job::Shutdown);
                }
                self.noop();
            }
            KeyCode::Char('f') => match self.current() {
                Some(vm) if !vm.is_stopped() => {
                    self.confirm = Some(Confirm {
                        job: Job::Destroy,
                        vm: vm.name.clone(),
                    });
                }
                _ => self.noop(),
            },
            KeyCode::Char('r') => {
                if self.current().map(|v| v.is_running()).unwrap_or(false) {
                    return Some(Job::Reboot);
                }
                self.noop();
            }
            KeyCode::Char('p') => {
                let vm = self.current()?;
                match vm.state {
                    VmState::Running => return Some(Job::Suspend),
                    VmState::Paused => return Some(Job::Resume),
                    _ => self.noop(),
                }
            }
            KeyCode::Char('a') => return self.toggle_autostart_job(),
            _ => {}
        }
        None
    }

    pub fn run_job(&mut self, job: Job) {
        let Some(vm) = self.current().cloned() else {
            return;
        };
        let t = self.lang.text();

        let (result, verb) = match job {
            Job::Start => (virsh::start(&vm.name), t.act_started),
            Job::Shutdown => (virsh::shutdown(&vm.name), t.act_shutdown),
            Job::Destroy => (virsh::destroy(&vm.name), t.act_destroyed),
            Job::Reboot => (virsh::reboot(&vm.name), t.act_reboot),
            Job::Suspend => (virsh::suspend(&vm.name), t.act_paused),
            Job::Resume => (virsh::resume(&vm.name), t.act_resumed),
            Job::Autostart(on) => (
                virsh::set_autostart(&vm.name, on),
                if on { t.act_auto_on } else { t.act_auto_off },
            ),
        };

        self.notice = Some(match result {
            Ok(_) => Notice {
                text: format!("{verb}: {}", vm.name),
                level: NoticeLevel::Info,
                at: Instant::now(),
            },
            Err(e) => Notice {
                text: format!("{}: {} — {}", t.act_failed, vm.name, e),
                level: NoticeLevel::Error,
                at: Instant::now(),
            },
        });
    }
}

pub fn state_label(lang: Lang, state: &VmState) -> &str {
    let t = lang.text();
    match state {
        VmState::Running => t.st_running,
        VmState::Blocked => t.st_blocked,
        VmState::Paused => t.st_paused,
        VmState::ShutOff => t.st_shutoff,
        VmState::Crashed => t.st_crashed,
        VmState::PmSuspended => t.st_pmsuspended,
        VmState::Other(_) => t.st_other,
    }
}
