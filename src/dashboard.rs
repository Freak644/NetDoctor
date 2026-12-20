use crossterm::{
    event::{self, Event, KeyCode},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use netdoctor::{
    presentation::{self, Sample},
    Check,
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout},
    style::{Color, Style},
    widgets::{Block, Borders, Paragraph, Sparkline, Wrap},
    Terminal,
};
use std::{
    io,
    sync::mpsc,
    time::{Duration, Instant},
};
struct Restore;
impl Drop for Restore {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen, crossterm::cursor::Show);
    }
}
pub fn run<F>(probe: F, interval: u64, record: bool) -> io::Result<()>
where
    F: Fn() -> Vec<Check> + Send + 'static,
{
    enable_raw_mode()?;
    let _restore = Restore;
    execute!(io::stdout(), EnterAlternateScreen)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
    let (tx, rx) = mpsc::channel();
    let (request, work) = mpsc::sync_channel::<()>(1);
    std::thread::spawn(move || {
        while work.recv().is_ok() {
            if tx.send(probe()).is_err() {
                break;
            }
        }
    });
    let mut checks = Vec::new();
    let mut samples: Vec<Sample> = if record {
        presentation::history().unwrap_or_default()
    } else {
        vec![]
    };
    let mut offset = 0u16;
    let mut busy = true;
    let _ = request.try_send(());
    let mut last = Instant::now();
    let mut details = false;
    let mut notice = String::new();
    loop {
        if let Ok(c) = rx.try_recv() {
            checks = c;
            let s = presentation::metrics(&checks);
            if record {
                if let Err(e) = presentation::save(&s) {
                    notice = format!("History: {e}");
                }
            }
            samples.push(s);
            if samples.len() > 120 {
                samples.remove(0);
            }
            busy = false;
            last = Instant::now();
        }
        if !busy && last.elapsed() >= Duration::from_secs(interval) {
            busy = request.try_send(()).is_ok();
        }
        terminal.draw(|f| {
            let areas = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(3),
                    Constraint::Length(5),
                    Constraint::Min(5),
                    Constraint::Length(5),
                    Constraint::Length(2),
                ])
                .split(f.area());
            let m = presentation::metrics(&checks);
            f.render_widget(
                Paragraph::new(format!(
                    "NETDOCTOR v{} | {} | {}",
                    env!("CARGO_PKG_VERSION"),
                    m.state,
                    if busy { "Scanning" } else { "Ready" }
                ))
                .block(Block::default().borders(Borders::ALL)),
                areas[0],
            );
            let values: Vec<u64> = samples
                .iter()
                .filter_map(|s| s.latency_ms.map(|v| v.max(0.0) as u64))
                .collect();
            f.render_widget(
                Sparkline::default()
                    .block(
                        Block::default()
                            .title(format!(
                                " RTT {} | Loss {} ",
                                m.latency_ms
                                    .map(|x| format!("{x:.1} ms"))
                                    .unwrap_or_else(|| "—".into()),
                                m.loss_pct
                                    .map(|x| format!("{x:.1}%"))
                                    .unwrap_or_else(|| "—".into())
                            ))
                            .borders(Borders::ALL),
                    )
                    .data(&values)
                    .style(Style::default().fg(Color::Cyan)),
                areas[1],
            );
            let text = checks
                .iter()
                .map(|c| {
                    format!(
                        "[{:?}] {}: {}",
                        c.status,
                        c.name,
                        if details {
                            c.detail.clone()
                        } else {
                            presentation::summary(c)
                        }
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            f.render_widget(
                Paragraph::new(text)
                    .scroll((offset, 0))
                    .wrap(Wrap { trim: false })
                    .block(Block::default().title(" Checks ").borders(Borders::ALL)),
                areas[2],
            );
            f.render_widget(
                Paragraph::new(presentation::findings(&checks).join("\n"))
                    .wrap(Wrap { trim: true })
                    .block(Block::default().title(" Findings ").borders(Borders::ALL)),
                areas[3],
            );
            f.render_widget(
                Paragraph::new(format!(
                    "R Refresh | D Details | ↑↓ Scroll | Q Quit  {notice}"
                )),
                areas[4],
            );
        })?;
        if event::poll(Duration::from_millis(150))? {
            if let Event::Key(k) = event::read()? {
                match k.code {
                    KeyCode::Char('q') | KeyCode::Esc => break,
                    KeyCode::Char('c') if k.modifiers.contains(event::KeyModifiers::CONTROL) => {
                        break
                    }
                    KeyCode::Char('d') => {
                        details = !details;
                        offset = 0;
                    }
                    KeyCode::Up => offset = offset.saturating_sub(1),
                    KeyCode::Down => offset = offset.saturating_add(1),
                    KeyCode::Char('r') if !busy => busy = request.try_send(()).is_ok(),
                    _ => {}
                }
            }
        }
    }
    Ok(())
}
