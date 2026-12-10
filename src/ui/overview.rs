//! Overview tab: CPU history, network sparklines, memory, and per-core bars.

use ratatui::prelude::*;
use ratatui::symbols::Marker;
use ratatui::widgets::{Axis, Chart, Dataset, GraphType, Sparkline};

use super::widgets::{block, usage_bar, usage_graph, usage_meter};
use crate::app::App;
use crate::history::{HISTORY_LEN, RingBuf};
use crate::util::{fmt_bytes, fmt_rate};

pub(super) fn render(frame: &mut Frame, area: Rect, app: &App) {
    let [left, right] =
        Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(area);
    let [cpu_area, net_area] =
        Layout::vertical([Constraint::Percentage(62), Constraint::Percentage(38)]).areas(left);
    let [mem_area, cores_area, battery_area] = Layout::vertical([
        Constraint::Length(4),
        Constraint::Min(3),
        Constraint::Length(3),
    ])
    .areas(right);

    render_cpu_chart(frame, cpu_area, app);
    render_network(frame, net_area, app);
    render_memory(frame, mem_area, app);
    render_cores(frame, cores_area, app);
    render_battery(frame, battery_area, app);
}

fn render_cpu_chart(frame: &mut Frame, area: Rect, app: &App) {
    let t = &app.theme;
    let snap = &app.snapshot;

    // Newest sample sits at the right edge; older ones scroll off the left.
    let len = app.history.cpu_total.len();
    let points: Vec<(f64, f64)> = app
        .history
        .cpu_total
        .iter()
        .enumerate()
        .map(|(i, v)| ((HISTORY_LEN - len + i) as f64, *v))
        .collect();

    let dataset = Dataset::default()
        .marker(Marker::Braille)
        .graph_type(GraphType::Line)
        .style(Style::new().fg(t.level(f64::from(snap.cpu_total))))
        .data(&points);

    let title = if snap.cpu_brand.is_empty() {
        format!(" CPU {:.0}%", snap.cpu_total)
    } else {
        format!(" CPU {:.0}% - {}", snap.cpu_total, snap.cpu_brand.trim())
    };

    let chart = Chart::new(vec![dataset])
        .block(block(title, t))
        .x_axis(Axis::default().bounds([0.0, (HISTORY_LEN - 1) as f64]))
        .y_axis(
            Axis::default()
                .bounds([0.0, 100.0])
                .labels(["0%", "50%", "100%"])
                .style(Style::new().fg(t.dim)),
        );
    frame.render_widget(chart, area);
}

fn render_network(frame: &mut Frame, area: Rect, app: &App) {
    let t = &app.theme;
    let [down, up] =
        Layout::vertical([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(area);

    let rx_now = app.history.net_rx.last().copied().unwrap_or(0);
    let tx_now = app.history.net_tx.last().copied().unwrap_or(0);

    for (rect, title, history, now, color) in [
        (down, "↓ Download", &app.history.net_rx, rx_now, t.rx),
        (up, "↑ Upload", &app.history.net_tx, tx_now, t.tx),
    ] {
        let outer = block(format!(" {title} {}", fmt_rate(now)), t);
        let inner = outer.inner(rect);
        frame.render_widget(outer, rect);

        // Left-pad with zeroes so that newest sample sits at the right edge.
        // matching the line charts.
        let width = usize::from(inner.width);
        let recent = tail(history, width);
        let mut data = vec![0; width.saturating_sub(recent.len())];
        data.extend(recent);

        // Keep a floor on the scale so idel noise doesn't fill the bar.
        let max = data.iter().copied().max().unwrap_or(0).max(1024);

        frame.render_widget(
            Sparkline::default()
                .data(data)
                .max(max)
                .style(Style::new().fg(color)),
            inner,
        );
    }
}

fn render_memory(frame: &mut Frame, area: Rect, app: &App) {
    let t = &app.theme;
    let mem = &app.snapshot.mem;
    let outer = block(" Memory ", t);
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    let [ram, swap] = Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).areas(inner);

    frame.render_widget(
        usage_bar(
            format!("RAM  {} / {}", fmt_bytes(mem.used), fmt_bytes(mem.total)),
            mem.used_ratio(),
            t,
        ),
        ram,
    );

    frame.render_widget(
        usage_bar(
            format!(
                "Swap {} / {}",
                fmt_bytes(mem.swap_used),
                fmt_bytes(mem.swap_total)
            ),
            mem.swap_ratio(),
            t,
        ),
        swap,
    );
}

/// One bar per core, flowing into extra colums when there are many cores.
fn render_cores(frame: &mut Frame, area: Rect, app: &App) {
    let t = &app.theme;
    let snap = &app.snapshot;
    let sys = &app.snapshot.sys;
    let cores = &app.snapshot.cpu_cores;
    let outer = block(format!(" Cores ({}) ", cores.len()), t);
    let inner = outer.inner(area);
    frame.render_widget(outer, area);
    let sep = Span::styled(" . ", Style::new().fg(t.dim));

    let [table_area, total_area, graph_area, stats_area] = Layout::vertical([
        Constraint::Min(3),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(inner);

    let rows = usize::from(table_area.height);
    if rows == 0 || cores.is_empty() {
        return;
    }

    let columns = cores.len().div_ceil((rows).max(1));
    let per_column = cores.len().div_ceil(columns);
    let column_areas =
        Layout::horizontal(vec![Constraint::Ratio(1, columns as u32); columns]).split(table_area);

    for (c, column) in column_areas.iter().enumerate() {
        for r in 0..per_column {
            let Some(&usage) = cores.get(c * per_column + r) else {
                break;
            };
            let cell = Rect {
                x: column.x,
                y: column.y + r as u16,
                width: column.width.saturating_sub(1),
                height: 1,
            };
            let label = format!("C{:>1} {:>3.0}%", c * per_column + r + 1, usage);
            frame.render_widget(usage_bar(label, f64::from(usage) / 100.0, t), cell);
        }
    }

    frame.render_widget(
        usage_meter(
            format!("CPU {:>3.0}%", snap.cpu_total as f64),
            snap.cpu_total as u16,
            t,
        ),
        total_area,
    );

    let data: Vec<f64> = app
        .history
        .cpu_total
        .iter()
        .enumerate()
        .map(|(_, v)| *v)
        .collect();

    frame.render_widget(
        usage_graph(format!("CPU {}", data.len()), data, t),
        graph_area,
    );

    let mut spans = vec![Span::raw(format!(
        "Load avg: {:.0}% {:.0}% {:.0}%",
        sys.load[0] * 100.0,
        sys.load[1] * 100.0,
        sys.load[2] * 100.0
    ))];
    spans.push(sep.clone());
    if sys.temp.is_some() {
        spans.push(Span::raw(format!("Temp {:.0}°C", sys.temp.unwrap_or(0.0))));
    } else {
        spans.push(Span::raw("Temp --°C".to_string()));
    }

    frame.render_widget(Line::from(spans).alignment(Alignment::Right), stats_area);
}

fn render_battery(frame: &mut Frame, area: Rect, app: &App) {
    let t = &app.theme;
    let outer = block(" Battery ", t);
    let inner = outer.inner(area);
    frame.render_widget(outer, area);
    let sep = Span::styled(" . ", Style::new().fg(t.dim));

    let Some(batt) = &app.snapshot.batt else {
        let line = Line::raw("No Battery Present").style(Style::new().fg(t.dim));
        frame.render_widget(line, inner);
        return;
    };

    let mut spans = vec![Span::raw(format!("State: {}", batt.state))];
    if batt.state.to_string() != "full" {
        spans.push(sep.clone());
        let charge: f32 = batt.state_of_charge.value;
        spans.push(Span::raw(format!("Remaining: {:.0}%", charge * 100.0)));
    }

    frame.render_widget(Line::from(spans), inner);
}

/// The most recent `width` samples, oldest first.
fn tail(history: &RingBuf<u64>, width: usize) -> Vec<u64> {
    let skip = history.len().saturating_sub(width);
    history.iter().skip(skip).copied().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tail_keeps_newest_samples() {
        let mut r = RingBuf::new(10);
        for v in 1..=6 {
            r.push(v);
        }
        assert_eq!(tail(&r, 3), vec![4, 5, 6]);
        assert_eq!(tail(&r, 100), vec![1, 2, 3, 4, 5, 6]);
        assert!(tail(&r, 0).is_empty());
    }
}
