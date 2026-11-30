mod app;
mod i18n;
mod ui;
mod virsh;

use std::process::ExitCode;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use crossterm::event::{self, Event, KeyEventKind};
use ratatui::DefaultTerminal;

use app::{App, state_label};
use i18n::Lang;
use virsh::Vm;

const REFRESH: Duration = Duration::from_secs(2);

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|a| a == "--help" || a == "-h") {
        print_help();
        return ExitCode::SUCCESS;
    }

    let mut lang = i18n::load_lang();
    if let Some(pos) = args.iter().position(|a| a == "--lang" || a == "-l")
        && let Some(l) = args.get(pos + 1).and_then(|s| Lang::parse(s))
    {
        lang = l;
    }

    if args.iter().any(|a| a == "--snapshot" || a == "-s") {
        return snapshot(lang);
    }

    if let Some(flag) = args.iter().find(|a| a.starts_with("--preview")) {
        let mode = flag.split_once('=').map(|(_, v)| v).unwrap_or("");
        return preview(lang, mode);
    }

    // Scripting escape hatch: the exact same calls the TUI issues, but without
    // a terminal (handy from cron or over ssh without -t).
    if let Some(pos) = args.iter().position(|a| a == "--run") {
        let (Some(action), Some(target)) = (args.get(pos + 1), args.get(pos + 2)) else {
            eprintln!(
                "usage: virsh-rs --run <start|shutdown|destroy|reboot|suspend|resume|autostart-on|autostart-off> <vm>"
            );
            return ExitCode::from(2);
        };
        return run_action(action, target, lang);
    }

    run_tui(lang)
}

fn print_help() {
    println!(
        "virsh-rs — TUI для управления виртуальными машинами libvirt (qemu:///system)\n\
         \n\
         Использование:\n\
         \x20 virsh-rs                 интерактивный интерфейс\n\
         \x20 virsh-rs --lang en       стартовать на английском\n\
         \x20 virsh-rs --snapshot      вывести список ВМ и выйти (без TUI)\n\
         \x20 virsh-rs --preview       отрисовать кадр TUI текстом (отладка)\n\
         \x20 virsh-rs --run ACTION VM выполнить действие и выйти:\n\
         \x20                         start|shutdown|destroy|reboot|suspend|resume|\n\
         \x20                         autostart-on|autostart-off\n\
         \n\
         В интерфейсе: l — переключение RU/EN, ? — справка, q — выход."
    );
}

fn snapshot(lang: Lang) -> ExitCode {
    let t = lang.text();
    match virsh::fetch_all() {
        Ok(vms) => {
            println!(
                "{:<4} {:<22} {:<14} {:<6} {:<6} {}",
                t.col_id, t.col_name, t.col_state, t.col_auto, t.lab_cpus, t.lab_mem
            );
            for vm in &vms {
                println!(
                    "{:<4} {:<22} {:<14} {:<6} {:<6} {}",
                    vm.id
                        .map(|i| i.to_string())
                        .unwrap_or_else(|| t.dash.into()),
                    vm.name,
                    state_label(lang, &vm.state),
                    if vm.autostart { t.yes } else { t.no },
                    vm.vcpus
                        .map(|c| c.to_string())
                        .unwrap_or_else(|| t.dash.into()),
                    vm.memory_mib()
                        .map(|m| format!("{m} MiB"))
                        .unwrap_or_else(|| t.dash.into()),
                );
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{}: {e}", t.conn_failed);
            ExitCode::FAILURE
        }
    }
}

/// Renders one frame into an off-screen buffer and prints it as text.
/// Needed to check the layout without a TTY (CI, ssh without -t, testing).
fn preview(lang: Lang, mode: &str) -> ExitCode {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    let mut app = App::new(lang);
    app.apply_snapshot(virsh::fetch_all());
    match mode {
        "help" => app.show_help = true,
        "confirm" => {
            if let Some(vm) = app.current() {
                app.confirm = Some(app::Confirm {
                    job: app::Job::Destroy,
                    vm: vm.name.clone(),
                });
            }
        }
        _ => {}
    }

    let mut terminal = Terminal::new(TestBackend::new(110, 26)).expect("test backend");
    terminal
        .draw(|frame| ui::draw(frame, &mut app))
        .expect("draw");

    let buffer = terminal.backend().buffer();
    let mut out = String::new();
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            out.push_str(buffer[(x, y)].symbol());
        }
        out.push('\n');
    }
    print!("{out}");
    ExitCode::SUCCESS
}

fn run_action(action: &str, target: &str, lang: Lang) -> ExitCode {
    let t = lang.text();
    let (result, verb) = match action {
        "start" => (virsh::start(target), t.act_started),
        "shutdown" => (virsh::shutdown(target), t.act_shutdown),
        "destroy" => (virsh::destroy(target), t.act_destroyed),
        "reboot" => (virsh::reboot(target), t.act_reboot),
        "suspend" => (virsh::suspend(target), t.act_paused),
        "resume" => (virsh::resume(target), t.act_resumed),
        "autostart-on" => (virsh::set_autostart(target, true), t.act_auto_on),
        "autostart-off" => (virsh::set_autostart(target, false), t.act_auto_off),
        other => {
            eprintln!("virsh-rs: unknown action '{other}'");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(_) => {
            println!("{verb}: {target}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{}: {target} — {e}", t.act_failed);
            ExitCode::FAILURE
        }
    }
}

fn run_tui(lang: Lang) -> ExitCode {
    let mut app = App::new(lang);

    let (tx, rx) = mpsc::channel::<Result<Vec<Vm>, String>>();
    let (refresh_tx, refresh_rx) = mpsc::channel::<()>();

    // One worker keeps the UI responsive: virsh calls spawn processes and must
    // never block the event loop.
    let worker = thread::spawn(move || {
        loop {
            if tx.send(virsh::fetch_all()).is_err() {
                break;
            }
            match refresh_rx.recv_timeout(REFRESH) {
                Ok(()) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    });

    let mut terminal = ratatui::init();
    let result = event_loop(&mut terminal, &mut app, &rx, &refresh_tx);
    ratatui::restore();

    drop(refresh_tx);
    let _ = worker.join();

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("virsh-rs: {e}");
            ExitCode::FAILURE
        }
    }
}

fn event_loop(
    terminal: &mut DefaultTerminal,
    app: &mut App,
    snapshots: &mpsc::Receiver<Result<Vec<Vm>, String>>,
    refresh_tx: &mpsc::Sender<()>,
) -> std::io::Result<()> {
    loop {
        while let Ok(snapshot) = snapshots.try_recv() {
            app.apply_snapshot(snapshot);
        }
        app.tick();

        terminal.draw(|frame| ui::draw(frame, app))?;

        if app.quit {
            return Ok(());
        }

        if event::poll(Duration::from_millis(150))?
            && let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
            && let Some(job) = app.on_key(key)
        {
            app.run_job(job);
            let _ = refresh_tx.send(());
        }
    }
}
