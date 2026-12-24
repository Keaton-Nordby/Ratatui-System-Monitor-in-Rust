# Ratatui System Monitor

A lightweight, real-time system monitor built with **Rust**, **Ratatui**, and **sysinfo**. Displays live system resource usage through a terminal-based dashboard.

## Features
- Live CPU usage and per-core statistics
- Memory usage and total system memory
- CPU and memory history graphs
- Top processes sorted by CPU usage
- Automatic refresh every 500ms
- Keyboard controls (`q` / `Esc` to exit)

<img width="1897" height="1107" alt="Screenshot 2026-12-24 174810" src="https://github.com/user-attachments/assets/84c71948-0b34-4e0f-9413-b583e583ff6a" />


## Tech Stack
- Rust
- Ratatui
- Crossterm
- sysinfo

## Run Locally

```bash
git clone https://github.com/YOUR_USERNAME/ratatui-monitor.git
cd ratatui-monitor
cargo run
```

## Purpose

Built as a hands-on Rust project to explore systems programming, terminal user interfaces, and real-time system monitoring.
