use std::time::{Duration, Instant};

use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Gauge, Paragraph, Sparkline};
use ratatui::{DefaultTerminal, Frame};

use sysinfo::{ProcessesToUpdate, System, MINIMUM_CPU_UPDATE_INTERVAL};

const TICK_RATE: Duration = Duration::from_millis(500);
const MUTED: Color = Color::DarkGray;
const ACCENT: Color = Color::Cyan;

const HISTORY_SIZE: usize = 60;
const PROCESS_LIMIT: usize = 8;

struct App {
    running: bool,
    ticks: u64,
    system: System,
    host_name: String,
    os_name: String,
    cpu_history: Vec<u64>,
    memory_history: Vec<u64>,
}

fn main() -> std::io::Result<()> {
    ratatui::run(|terminal| App::new().run(terminal))
}

impl App {
    fn new() -> Self {
        let mut system = System::new_all()
            .expect("Failed to initialize system information");

        std::thread::sleep(MINIMUM_CPU_UPDATE_INTERVAL);

        system.refresh_cpu_usage();
        system.refresh_memory();
        system.refresh_processes(ProcessesToUpdate::All, true);

        Self {
            running: true,
            ticks: 0,
            system,
            host_name: System::host_name()
                .unwrap_or_else(|_| "Unknown".into()),
            os_name: System::long_os_version()
                .unwrap_or_else(|_| "Unknown OS".into()),
            cpu_history: Vec::new(),
            memory_history: Vec::new(),
        }
    }

    fn run(&mut self, terminal: &mut DefaultTerminal) -> std::io::Result<()> {
        let mut last_tick = Instant::now();

        while self.running {
            terminal.draw(|frame| self.render(frame))?;

            let timeout = TICK_RATE.saturating_sub(last_tick.elapsed());

            if event::poll(timeout)? {
                if let Event::Key(key) = event::read()? {
                    self.handle_key(key);
                }
            }

            if last_tick.elapsed() >= TICK_RATE {
                self.on_tick();
                last_tick = Instant::now();
            }
        }

        Ok(())
    }

    fn handle_key(&mut self, key: KeyEvent) {
        if key.kind != KeyEventKind::Press {
            return;
        }

        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => self.running = false,
            _ => {}
        }
    }

    fn on_tick(&mut self) {
        self.ticks += 1;

        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.system.refresh_processes(ProcessesToUpdate::All, true);

        let cpu = self.system.global_cpu_usage() as u64;
        let total_memory = self.system.total_memory();
        let used_memory = self.system.used_memory();

        let memory = if total_memory > 0 {
            (used_memory as f64 / total_memory as f64 * 100.0) as u64
        } else {
            0
        };

        self.push_history(cpu, memory);
    }

    fn push_history(&mut self, cpu: u64, memory: u64) {
        self.cpu_history.push(cpu);
        self.memory_history.push(memory);

        if self.cpu_history.len() > HISTORY_SIZE {
            self.cpu_history.remove(0);
        }

        if self.memory_history.len() > HISTORY_SIZE {
            self.memory_history.remove(0);
        }
    }

    fn render(&mut self, frame: &mut Frame) {
        let [header, stats, history, processes, footer] = Layout::vertical([
            Constraint::Length(3),
            Constraint::Length(9),
            Constraint::Length(8),
            Constraint::Fill(1),
            Constraint::Length(1),
        ])
        .areas(frame.area());

        let [cpu, memory] = Layout::horizontal([
            Constraint::Percentage(50),
            Constraint::Percentage(50),
        ])
        .areas(stats);

        let [cpu_history, memory_history] = Layout::horizontal([
            Constraint::Percentage(50),
            Constraint::Percentage(50),
        ])
        .areas(history);

        self.render_header(frame, header);
        self.render_cpu(frame, cpu);
        self.render_memory(frame, memory);
        self.render_history(frame, cpu_history, memory_history);
        self.render_processes(frame, processes);
        self.render_footer(frame, footer);
    }

    fn render_header(&self, frame: &mut Frame, area: Rect) {
        let line = Line::from(vec![
            " RATATUI MONITOR ".bold().fg(ACCENT),
            Span::styled(" | ", MUTED),
            Span::raw(format!("{} | {}", self.host_name, self.os_name)),
            Span::styled(" | ", MUTED),
            Span::styled("LIVE", Style::new().fg(Color::Green).bold()),
        ]);

        frame.render_widget(Paragraph::new(line).block(panel("SYSTEM")), area);
    }

    fn render_cpu(&self, frame: &mut Frame, area: Rect) {
        let usage = self.system.global_cpu_usage();
        let ratio = (usage as f64 / 100.0).clamp(0.0, 1.0);

        let lines = vec![
            Line::from(vec![
                Span::styled("Overall Usage: ", MUTED),
                Span::styled(
                    format!("{usage:.1}%"),
                    Style::new().fg(ACCENT).bold(),
                ),
            ]),
            Line::from(""),
            Line::from(vec![
                Span::styled("Logical Cores: ", MUTED),
                Span::raw(self.system.cpus().len().to_string()),
            ]),
            Line::from(""),
            Line::from(
                self.system
                    .cpus()
                    .iter()
                    .enumerate()
                    .map(|(i, cpu)| format!("CPU {:02}: {:5.1}%", i, cpu.usage()))
                    .collect::<Vec<_>>()
                    .join("   "),
            ),
        ];

        let gauge = Gauge::default()
            .block(panel("CPU"))
            .gauge_style(ACCENT)
            .ratio(ratio)
            .label(format!("{usage:.1}%"));

        frame.render_widget(gauge, area);

        let inner = panel("CPU").inner(area);

        if inner.height > 2 {
            let content_area = Rect {
                x: inner.x,
                y: inner.y + 2,
                width: inner.width,
                height: inner.height.saturating_sub(2),
            };

            frame.render_widget(Paragraph::new(lines), content_area);
        }
    }

    fn render_memory(&self, frame: &mut Frame, area: Rect) {
        let total = self.system.total_memory();
        let used = self.system.used_memory();

        let percentage = if total > 0 {
            used as f64 / total as f64 * 100.0
        } else {
            0.0
        };

        let used_gb = used as f64 / 1_073_741_824.0;
        let total_gb = total as f64 / 1_073_741_824.0;

        let lines = vec![
            Line::from(vec![
                Span::styled("Used: ", MUTED),
                Span::styled(
                    format!("{used_gb:.2} GB"),
                    Style::new().fg(ACCENT).bold(),
                ),
            ]),
            Line::from(vec![
                Span::styled("Total: ", MUTED),
                Span::raw(format!("{total_gb:.2} GB")),
            ]),
            Line::from(""),
            Line::from(vec![
                Span::styled("Usage: ", MUTED),
                Span::styled(
                    format!("{percentage:.1}%"),
                    Style::new().fg(ACCENT).bold(),
                ),
            ]),
        ];

        frame.render_widget(Paragraph::new(lines).block(panel("MEMORY")), area);
    }

    fn render_history(
        &self,
        frame: &mut Frame,
        cpu_area: Rect,
        memory_area: Rect,
    ) {
        let cpu = Sparkline::default()
            .block(panel("CPU HISTORY"))
            .data(&self.cpu_history)
            .max(100)
            .style(ACCENT);

        let memory = Sparkline::default()
            .block(panel("MEMORY HISTORY"))
            .data(&self.memory_history)
            .max(100)
            .style(Color::Green);

        frame.render_widget(cpu, cpu_area);
        frame.render_widget(memory, memory_area);
    }

    fn render_processes(&self, frame: &mut Frame, area: Rect) {
        let mut processes: Vec<_> = self.system.processes().iter().collect();

        processes.sort_by(|a, b| {
            b.1.cpu_usage().total_cmp(&a.1.cpu_usage())
        });

        let header_style = Style::new().fg(ACCENT).bold();

        let mut lines = vec![
            Line::from(vec![
                Span::styled(format!("{:<8}", "PID"), header_style),
                Span::styled(format!("{:<32}", "PROCESS"), header_style),
                Span::styled(format!("{:>10}", "CPU"), header_style),
                Span::styled(format!("{:>12}", "MEMORY"), header_style),
            ]),
            Line::from(""),
        ];

        for (pid, process) in processes.iter().take(PROCESS_LIMIT) {
            let name = process.name().to_string_lossy();
            let memory_mb = process.memory() as f64 / 1_048_576.0;

            lines.push(Line::from(vec![
                Span::raw(format!("{:<8}", pid)),
                Span::raw(format!("{:<32.32}", name)),
                Span::styled(
                    format!("{:>9.1}%", process.cpu_usage()),
                    ACCENT,
                ),
                Span::raw(format!("{:>9.1} MB", memory_mb)),
            ]));
        }

        if processes.is_empty() {
            lines.push(Line::from("No process information available."));
        }

        frame.render_widget(
            Paragraph::new(lines).block(panel("TOP PROCESSES")),
            area,
        );
    }

    fn render_footer(&self, frame: &mut Frame, area: Rect) {
        let spans = vec![
            Span::styled(" q ", Style::new().fg(Color::Black).bg(ACCENT)),
            Span::styled(" quit  ", MUTED),
            Span::styled(" ESC ", Style::new().fg(Color::Black).bg(ACCENT)),
            Span::styled(" exit  ", MUTED),
            Span::styled(
                format!(" | Ticks: {} | Refresh: 500ms ", self.ticks),
                MUTED,
            ),
        ];

        frame.render_widget(Line::from(spans), area);
    }
}

fn panel(title: &'static str) -> Block<'static> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(MUTED)
        .title(Line::from(format!(" {title} ")).fg(ACCENT).bold())
}
