//! napa-tui — ratatui TUI: pick Region → District → Ward → Mtaa →
//! Barabara → Anwani and get the **POSTCODE** and the **ADDRESS CODE**.
//!
//! Everything is public: no session cookie is needed.
//!
//! Keys: ↑/↓ or j/k move · Enter select · Backspace/Esc back · q quit.

use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Layout};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, List, ListItem, ListState, Paragraph, Wrap};
use ratatui::DefaultTerminal;

use napa_rs::model::{Address, NapaItem, Road};
use napa_rs::{Error, NapaClient};

type TuiResult = std::result::Result<(), Box<dyn std::error::Error>>;

fn main() -> TuiResult {
    let client = NapaClient::new();
    let mut terminal = ratatui::init();
    let res = run(&mut terminal, &client);
    ratatui::restore();
    res
}

// ── state ────────────────────────────────────────────────────────────────────

#[derive(Clone)]
enum Item {
    Napa(NapaItem),
    Road(Road),
    Address(Address),
}

impl Item {
    fn id(&self) -> Option<i64> {
        match self {
            Item::Napa(n) => Some(n.id),
            Item::Road(r) => Some(r.id),
            Item::Address(a) => Some(a.id),
        }
    }
    fn label(&self) -> String {
        match self {
            Item::Napa(n) => n.display(),
            Item::Road(r) => r.display(),
            Item::Address(a) => a.display(),
        }
    }
}

struct Picker {
    title: String,
    items: Vec<Item>,
    state: ListState,
}

impl Picker {
    fn new(title: impl Into<String>, items: Vec<Item>) -> Self {
        let mut state = ListState::default();
        if !items.is_empty() {
            state.select(Some(0));
        }
        Self { title: title.into(), items, state }
    }
    fn selected(&self) -> Option<&Item> {
        self.state.selected().and_then(|i| self.items.get(i))
    }
    fn move_by(&mut self, d: i32) {
        if self.items.is_empty() {
            return;
        }
        let len = self.items.len() as i32;
        let cur = self.state.selected().unwrap_or(0) as i32;
        let next = (cur + d).rem_euclid(len);
        self.state.select(Some(next as usize));
    }
}

struct ResultScreen {
    postcode: String,
    address_code: Option<String>,
    note: Option<String>,
    trail: String,
}

struct App<'a> {
    client: &'a NapaClient,
    stack: Vec<Picker>,
    /// selected items along the path (regions, districts, wards, …)
    sel: Vec<Item>,
    status: String,
    result: Option<ResultScreen>,
}

impl<'a> App<'a> {
    fn current(&mut self) -> &mut Picker {
        self.stack.last_mut().expect("at least one level")
    }
    fn breadcrumb(&self) -> String {
        self.sel
            .iter()
            .map(short_label)
            .collect::<Vec<_>>()
            .join(" / ")
    }
}

fn short_label(i: &Item) -> String {
    match i {
        Item::Napa(n) => n.name.clone(),
        Item::Road(r) => r.name.clone(),
        Item::Address(a) => match a.number.clone().filter(|n| !n.is_empty()) {
            Some(n) => n,
            None => a
                .address_code()
                .map(str::to_string)
                .unwrap_or_else(|| a.id.to_string()),
        },
    }
}

fn wrap_napa(items: Vec<NapaItem>) -> Vec<Item> {
    items.into_iter().map(Item::Napa).collect()
}

fn wrap_roads(items: Vec<Road>) -> Vec<Item> {
    items.into_iter().map(Item::Road).collect()
}

fn wrap_addresses(items: Vec<Address>) -> Vec<Item> {
    items.into_iter().map(Item::Address).collect()
}

// ── run loop ─────────────────────────────────────────────────────────────────

fn run(terminal: &mut DefaultTerminal, client: &NapaClient) -> TuiResult {
    let regions = client.regions().map_err(|e| format!("NAPA fetch failed: {e}"))?;
    if regions.is_empty() {
        return Err("NAPA returned no regions — check NAPA_API_KEY".into());
    }
    let mut app = App {
        client,
        stack: vec![Picker::new("Chagua Mkoa — region", wrap_napa(regions))],
        sel: Vec::new(),
        status: String::new(),
        result: None,
    };

    loop {
        terminal.draw(|f| draw(f, &app))?;

        let ev = event::read()?;
        let Event::Key(key) = ev else { continue };
        if key.kind != KeyEventKind::Press {
            continue;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            return Ok(());
        }

        match key.code {
            KeyCode::Char('q') => return Ok(()),
            KeyCode::Down | KeyCode::Char('j') => app.current().move_by(1),
            KeyCode::Up | KeyCode::Char('k') => app.current().move_by(-1),
            KeyCode::Backspace | KeyCode::Esc => {
                if app.result.is_some() {
                    app.result = None;
                } else if app.stack.len() > 1 {
                    app.stack.pop();
                    app.sel.pop();
                }
                app.status.clear();
            }
            KeyCode::Enter => {
                let picked = app.current().selected().cloned();
                match picked {
                    Some(item) => drill(&mut app, item)?,
                    None => app.status = "nothing selected".into(),
                }
            }
            _ => {}
        }
    }
}

// ── drill (level dispatch) ───────────────────────────────────────────────────

fn drill(app: &mut App, item: Item) -> TuiResult {
    let id = match item.id() {
        Some(id) => id,
        None => {
            app.status = "item has no id".into();
            return Ok(());
        }
    };
    app.status.clear();
    // 0=regions, 1=districts, 2=wards, 3=mtaa, 4=roads, 5=addresses
    let depth = app.stack.len() - 1;

    let next = match depth {
        0 => {
            let name = short_label(&item);
            let items = wrap_napa(app_call(app, |c| c.districts(id), "districts"));
            Picker::new(format!("Wilaya — districts of {name}"), items)
        }
        1 => {
            let name = short_label(&item);
            let items = wrap_napa(app_call(app, |c| c.wards(id), "wards"));
            Picker::new(format!("Kata — wards of {name}"), items)
        }
        2 => {
            let name = short_label(&item);
            let items = wrap_napa(app_call(app, |c| c.streets(id), "mtaa"));
            Picker::new(format!("Mtaa — streets of {name}"), items)
        }
        3 => {
            // mtaa chosen → roads (Barabara); the postcode lives on the ward
            let name = short_label(&item);
            let items = wrap_roads(app_call(app, |c| c.roads(id), "roads"));
            if items.is_empty() {
                app.result = Some(ResultScreen {
                    trail: format!("{} / {name}", app.breadcrumb()),
                    postcode: ward_postcode(app),
                    address_code: None,
                    note: Some("no roads under this mtaa".into()),
                });
                return Ok(());
            }
            Picker::new(format!("Barabara — roads of {name}"), items)
        }
        4 => {
            let items = wrap_addresses(app_call(app, |c| c.addresses(id), "addresses"));
            if items.is_empty() {
                app.result = Some(ResultScreen {
                    trail: app.breadcrumb(),
                    postcode: ward_postcode(app),
                    address_code: None,
                    note: Some("no addresses under this road".into()),
                });
                return Ok(());
            }
            Picker::new("Anwani — house number + address code", items)
        }
        5 => {
            let code = match &item {
                Item::Address(a) => a.address_code().map(str::to_string),
                Item::Napa(n) => n.postcode_str(),
                Item::Road(r) => r.code.clone(),
            };
            app.result = Some(ResultScreen {
                trail: format!("{} / {}", app.breadcrumb(), short_label(&item)),
                postcode: ward_postcode(app),
                address_code: code,
                note: None,
            });
            return Ok(());
        }
        _ => return Ok(()),
    };

    app.sel.push(item);
    app.stack.push(next);
    Ok(())
}

fn ward_postcode(app: &App) -> String {
    app.sel
        .iter()
        .find_map(|i| match i {
            Item::Napa(n) if n.level_name() == "Ward" => n.postcode_str(),
            _ => None,
        })
        .unwrap_or_else(|| "?".into())
}

/// Fetch a level. On error the message is shown in the status bar and an
/// empty list is returned (the user can go back and pick something else).
fn app_call<T>(
    app: &mut App,
    f: impl FnOnce(&NapaClient) -> napa_rs::Result<Vec<T>>,
    what: &str,
) -> Vec<T> {
    match f(app.client) {
        Ok(v) => v,
        Err(Error::SessionRequired) => {
            app.status = format!("{what}: needs NAPA_SESSION");
            Vec::new()
        }
        Err(e) => {
            app.status = format!("{what}: {e}");
            Vec::new()
        }
    }
}

// ── draw ─────────────────────────────────────────────────────────────────────

fn draw(f: &mut ratatui::Frame, app: &App) {
    let [header, main, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(1),
    ])
    .areas(f.area());

    // header
    let hdr = Line::from(vec![
        Span::styled(" NaPA Tanzania ", Style::default().bg(Color::Rgb(28, 78, 138)).fg(Color::White).bold()),
        Span::raw(" "),
        Span::styled(app.breadcrumb(), Style::default().fg(Color::Gray)),
    ]);
    f.render_widget(hdr, header);

    // main
    if let Some(res) = &app.result {
        let mut lines = vec![
            Line::from(""),
            Line::from(Span::styled(res.trail.clone(), Style::default().fg(Color::Gray))),
            Line::from(""),
            Line::from(Span::styled(
                "POSTCODE",
                Style::default().fg(Color::Gray),
            )),
            Line::from(Span::styled(
                res.postcode.clone(),
                Style::default().fg(Color::Green).bold().add_modifier(Modifier::DIM),
            )),
        ];
        if let Some(code) = &res.address_code {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled("ADDRESS CODE", Style::default().fg(Color::Gray))));
            lines.push(Line::from(Span::styled(
                code.clone(),
                Style::default().fg(Color::Cyan).bold(),
            )));
        }
        if let Some(note) = &res.note {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                note.clone(),
                Style::default().fg(Color::Yellow),
            )));
        }
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            "Backspace = back · q = quit",
            Style::default().fg(Color::DarkGray),
        )));
        let p = Paragraph::new(lines)
            .block(Block::bordered().title(" result "))
            .wrap(Wrap { trim: false });
        f.render_widget(p, main);
    } else {
        let picker = app.stack.last().expect("picker");
        let items: Vec<ListItem> = picker
            .items
            .iter()
            .map(|i| ListItem::new(i.label()))
            .collect();
        let list = List::new(items)
            .block(Block::bordered().title(format!(" {} ", picker.title)))
            .highlight_style(Style::default().bg(Color::Rgb(28, 78, 138)).fg(Color::White).bold())
            .highlight_symbol("▸ ");
        let mut state = picker.state.clone();
        f.render_stateful_widget(list, main, &mut state);
    }

    // footer
    let status = if app.status.is_empty() {
        "public API — postcode + address code available".to_string()
    } else {
        app.status.clone()
    };
    let ftr = Line::from(vec![
        Span::styled(" ↑↓/jk move · Enter select · Backspace back · q quit ", Style::default().fg(Color::DarkGray)),
        Span::styled(status, Style::default().fg(Color::Gray)),
    ]);
    f.render_widget(ftr, footer);
}
