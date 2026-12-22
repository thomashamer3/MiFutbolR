//! Calendario mensual (IMP-02).

use crate::domain::dates;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::symbols::merge::MergeStrategy;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Paragraph, Wrap};

use crate::app::App;
use crate::domain::calendario::{EventoCalendario, EventoTipo};
use crate::ui::theme::paleta;

const MESES: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];
const DIAS: [&str; 7] = ["Lu", "Ma", "Mi", "Ju", "Vi", "Sá", "Do"];

/// Dibuja el calendario.
pub fn draw(frame: &mut Frame, area: Rect, app: &App) {
    let colors = paleta(&app.settings);
    let [cabecera, cuerpo] =
        Layout::vertical([Constraint::Length(2), Constraint::Min(0)]).areas(area);

    let titulo = format!(
        " {} {} ",
        MESES[(app.calendario.month as usize).saturating_sub(1) % 12],
        app.calendario.year
    );
    let hoy = dates::today();
    let seleccionada = app.calendario.seleccionada();
    let cabecera_texto = Line::from(vec![
        Span::styled(
            titulo,
            Style::default()
                .fg(colors.highlight_fg)
                .bg(colors.accent)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!(
                "  seleccionado {} · hoy {} ",
                seleccionada.strftime("%d/%m/%Y"),
                hoy.strftime("%d/%m/%Y")
            ),
            Style::default().fg(colors.muted),
        ),
    ]);
    frame.render_widget(Paragraph::new(cabecera_texto), cabecera);

    if area.width >= 110 {
        let [grilla, panel] = Layout::horizontal([Constraint::Percentage(68), Constraint::Min(30)])
            .spacing(1)
            .areas(cuerpo);
        draw_grilla(frame, grilla, app);
        draw_panel(frame, panel, app);
    } else {
        draw_grilla(frame, cuerpo, app);
    }
}

fn draw_grilla(frame: &mut Frame, area: Rect, app: &App) {
    let colors = paleta(&app.settings);
    let primer = app.calendario.primer_dia();
    let offset = dates::dia_semana_desde_lunes(primer);
    let dias = app.calendario.dias_del_mes();
    let hoy = dates::today();

    let semanas = (offset + dias).div_ceil(7) as usize;
    let [cabecera, cuerpo] =
        Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(area);
    // Con cuadrícula cada semana ocupa al menos una línea de texto y una de borde.
    let con_grilla = cuerpo.height as usize > semanas * 2;
    let solape = if con_grilla { -1 } else { 0 };
    let filas = Layout::vertical(vec![Constraint::Fill(1); semanas])
        .spacing(solape)
        .split(cuerpo);
    let columnas_de = |fila: Rect| {
        Layout::horizontal([Constraint::Fill(1); 7])
            .spacing(solape)
            .split(fila)
    };

    let etiquetas: Vec<Line> = DIAS
        .iter()
        .map(|dia| {
            Line::from(Span::styled(
                format!("{} {dia}", if con_grilla { " " } else { "" }),
                Style::default()
                    .fg(colors.muted)
                    .add_modifier(Modifier::BOLD),
            ))
        })
        .collect();
    let columnas = columnas_de(cabecera);
    for (indice, etiqueta) in etiquetas.into_iter().enumerate() {
        frame.render_widget(Paragraph::new(etiqueta), columnas[indice]);
    }

    for semana in 0..semanas {
        let columnas = columnas_de(filas[semana]);
        for dia_semana in 0..7u32 {
            let mut celda = columnas[dia_semana as usize];
            if con_grilla {
                let borde = Block::bordered()
                    .border_style(Style::default().fg(colors.border))
                    .merge_borders(MergeStrategy::Exact);
                let interior = borde.inner(celda);
                frame.render_widget(borde, celda);
                celda = interior;
            }
            let indice = semana as u32 * 7 + dia_semana;
            let Some(dia) = indice.checked_sub(offset).map(|d| d + 1) else {
                continue;
            };
            if dia > dias {
                continue;
            }
            let fecha = crate::domain::dates::fecha(app.calendario.year, app.calendario.month, dia)
                .unwrap_or(primer);
            let eventos: Vec<&EventoCalendario> = app
                .calendario
                .eventos
                .iter()
                .filter(|evento| evento.fecha == fecha)
                .collect();
            let mut marcas = String::new();
            if eventos
                .iter()
                .any(|evento| evento.tipo == EventoTipo::Partido)
            {
                marcas.push('P');
            }
            if eventos
                .iter()
                .any(|evento| evento.tipo == EventoTipo::Financiamiento)
            {
                marcas.push('$');
            }
            let seleccionado = fecha == app.calendario.seleccionada();
            let es_hoy = fecha == hoy;
            let estilo = if seleccionado {
                Style::default()
                    .fg(colors.highlight_fg)
                    .bg(colors.accent)
                    .add_modifier(Modifier::BOLD)
            } else if es_hoy {
                Style::default()
                    .fg(colors.accent)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(colors.fg)
            };
            let texto = Line::from(vec![
                Span::styled(format!(" {dia:>2} "), estilo),
                Span::styled(marcas, Style::default().fg(colors.warning)),
            ]);
            frame.render_widget(Paragraph::new(texto), celda);
        }
    }
}

fn draw_panel(frame: &mut Frame, area: Rect, app: &App) {
    let colors = paleta(&app.settings);
    let fecha = app.calendario.seleccionada();
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .title(format!(" {} ", fecha.strftime("%d/%m/%Y")))
        .border_style(Style::default().fg(colors.border))
        .title_style(colors.muted_style())
        .style(Style::default().bg(colors.bg));
    let interior = block.inner(area);
    frame.render_widget(block, area);

    let eventos = app.calendario.eventos_del_dia();
    if eventos.is_empty() {
        frame.render_widget(
            Paragraph::new(
                "Sin eventos.

c: calendario · Esc: volver",
            )
            .style(Style::default().fg(colors.muted))
            .wrap(Wrap { trim: true }),
            interior,
        );
        return;
    }
    let mut lineas = Vec::new();
    for evento in eventos {
        lineas.push(Line::from(vec![
            Span::styled(
                format!("[{}] ", evento.tipo.label()),
                Style::default().fg(match evento.tipo {
                    EventoTipo::Partido => colors.accent,
                    EventoTipo::Financiamiento => colors.warning,
                    EventoTipo::Recordatorio => colors.muted,
                }),
            ),
            Span::styled(evento.titulo.clone(), Style::default().fg(colors.fg)),
        ]));
        if !evento.detalle.is_empty() {
            lineas.push(Line::from(Span::styled(
                format!("    {}", evento.detalle),
                Style::default().fg(colors.muted),
            )));
        }
        lineas.push(Line::from(""));
    }
    frame.render_widget(Paragraph::new(lineas).wrap(Wrap { trim: false }), interior);
}
